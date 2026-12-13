"""Deprecated names and calling styles from the 0.1.0 alphas (the API
review of 0.1.0a5). Each warns and forwards to its replacement; all of this
goes in 0.1.0b1.

The wrappers keep the new signature for type checkers (`ParamSpec`), so a
checker flags the old style while it still runs."""
from __future__ import annotations

import functools
import warnings
from collections.abc import Callable
from typing import Any, ParamSpec, TypeVar

from . import _ferrokit as _fk

_P = ParamSpec("_P")
_R = TypeVar("_R")


def _warn(old: str, new: str, *, depth: int = 1) -> None:
    """Warns at the caller of the function `depth` frames up from here."""
    warnings.warn(f"{old} is deprecated: use {new} (it goes in ferrokit 0.1.0b1)",
                  DeprecationWarning, stacklevel=2 + depth)


def _reshaped(f: Callable[_P, _R], *, keep: int | None = None, moved: tuple[str, ...] = (),
              renamed: dict[str, str] | None = None) -> Callable[_P, _R]:
    """`f`, also taking its old style for one release: `moved` are the names,
    in order, of arguments that were positional after the first `keep`;
    `renamed` maps old keyword names to new ones."""
    renamed = renamed or {}
    name = f.__name__

    @functools.wraps(f)
    def wrapper(*args: Any, **kwargs: Any) -> Any:
        if keep is not None and len(args) > keep:
            extra = args[keep:]
            if len(extra) > len(moved):
                raise TypeError(f"{name}() takes at most {keep + len(moved)} positional arguments")
            names = moved[:len(extra)]
            _warn(f"passing {', '.join(names)} to {name}() by position",
                  f"keywords ({', '.join(n + '=' for n in names)})")
            for n, v in zip(names, extra):
                if n in kwargs:
                    raise TypeError(f"{name}() got {n} twice")
                kwargs[n] = v
            args = args[:keep]
        for old, new in renamed.items():
            if old in kwargs:
                _warn(f"{name}({old}=)", f"{name}({new}=)")
                if new in kwargs:
                    raise TypeError(f"{name}() got both {old}= and {new}=")
                kwargs[new] = kwargs.pop(old)
        return f(*args, **kwargs)

    return wrapper  # type: ignore[return-value]


def _renamed(old: str, new: Callable[_P, _R]) -> Callable[_P, _R]:
    """`new` under its old name `old`, warning when called."""

    @functools.wraps(new)
    def wrapper(*args: Any, **kwargs: Any) -> Any:
        _warn(f"{old}()", f"{new.__name__}()")
        return new(*args, **kwargs)

    wrapper.__name__ = wrapper.__qualname__ = old
    wrapper.__doc__ = f"Deprecated: use `{new.__name__}`."
    return wrapper  # type: ignore[return-value]


# ---- new signatures, old styles still accepted ----

text = _reshaped(_fk.text, keep=1, moved=("font", "color", "wrap", "truncate"))
table = _reshaped(_fk.table, keep=2, moved=("on_activate",), renamed={"file_types": "extensions"})
combo_box = _reshaped(_fk.combo_box, keep=2, moved=("placeholder",))
stacked_bar_chart = _reshaped(_fk.stacked_bar_chart, renamed={"grouped": "side_by_side"})
perform = _reshaped(_fk.perform, renamed={"name": "command"})
can_perform = _reshaped(_fk.can_perform, renamed={"name": "command"})
spawn = _reshaped(_fk.spawn, renamed={"then": "on_done"})
spawn_with_progress = _reshaped(_fk.spawn_with_progress, renamed={"then": "on_done"})

# ---- old names ----

reduce_motion = _renamed("reduce_motion", _fk.prefers_reduced_motion)
right_to_left = _renamed("right_to_left", _fk.is_right_to_left)


def perform_in(window: _fk.WindowRef | None, command: str) -> bool:
    """Deprecated: use `perform(command, window=window)`."""
    _warn("perform_in(window, command)", "perform(command, window=window)")
    return _fk.perform(command, window=window)


def can_perform_in(window: _fk.WindowRef | None, command: str) -> bool:
    """Deprecated: use `can_perform(command, window=window)`."""
    _warn("can_perform_in(window, command)", "can_perform(command, window=window)")
    return _fk.can_perform(command, window=window)


def focused_value_in(window: _fk.WindowRef, name: str) -> Any:
    """Deprecated: use `focused_value(name, window=window)`."""
    _warn("focused_value_in(window, name)", "focused_value(name, window=window)")
    return _fk.focused_value(name, window=window)


def undoable_in(window: _fk.WindowRef, title: str, apply: Callable[[], object],
                revert: Callable[[], object]) -> None:
    """Deprecated: use `undoable(title, apply, revert, window=window)`."""
    _warn("undoable_in(window, ...)", "undoable(..., window=window)")
    _fk.undoable(title, apply, revert, window=window)
