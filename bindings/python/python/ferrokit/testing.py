"""Helpers for checking a Ferrokit app from Python: what failed, how long
things took, window images. Used by the pytest harness (`tests/`)."""
from ._ferrokit import _failures, _footprint_mb, _scroll_bench, _snapshot, _timings


def failures() -> list[tuple[str, str]]:
    """Every failure reported so far (the last 100), oldest first: where it
    happened ("a button's action") and what (the traceback)."""
    return _failures()


def timings() -> list[tuple[str, float]]:
    """Timings Ferrokit recorded (milliseconds): data handover, launch..."""
    return _timings()


def footprint_mb() -> float:
    """The process's memory footprint, in MB (as Activity Monitor shows)."""
    return _footprint_mb()


def snapshot(directory: str) -> None:
    """Saves each window's image as `<directory>/<title>.png` (AppKit's own
    drawing; no screen-recording permission needed), creating the folder."""
    import os

    os.makedirs(directory, exist_ok=True)
    _snapshot(directory)


def scroll_bench(rows: int, jumps: int) -> tuple[float, float]:
    """Scrolls the first window's table through `rows` rows in `jumps` jumps,
    drawing each: (total ms, worst ms)."""
    return _scroll_bench(rows, jumps)


# ---- self-checks: drive the app as a user would, report as `cargo ferrokit check` reads ----
#
# Controls are found by the name VoiceOver reads: a form row's label, a
# button's title, a field's placeholder, or `.accessibility_label(..)`.
# `window` is the focused window unless given.

from typing import Any, Callable  # noqa: E402

from ._ferrokit import (  # noqa: E402
    WindowRef,
    _t_ax_audit,
    _t_ax_elements,
    _t_check,
    _t_dark_views,
    _t_edit,
    _t_exists,
    _t_finish,
    _t_focus,
    _t_frame_of,
    _t_focused,
    _t_is_enabled,
    _t_labels,
    _t_press,
    _t_press_sheet_button,
    _t_selection,
    _t_shortcut,
    _t_skip,
    _t_tab,
    _t_text_of,
    _t_wait_until,
)


def check(name: str, ok: bool, note: str = "") -> None:
    """Reports one check: `[check] <name> PASS|FAIL <note>`."""
    _t_check(name, ok, note)


def skip(name: str, why: str) -> None:
    """Reports a check that couldn't run here (not a failure)."""
    _t_skip(name, why)


def finish() -> None:
    """Prints `[check] done, <n> failed` and exits (non-zero on failures)."""
    _t_finish()


def wait_until(timeout_ms: int, condition: Callable[[], Any], then: Callable[[bool], Any]) -> None:
    """Calls `then(True)` once `condition()` is true, or `then(False)` after
    `timeout_ms`, without blocking the app."""
    _t_wait_until(timeout_ms, condition, then)


def edit(name: str, text: str, *, window: WindowRef | None = None) -> None:
    """Sets the text of the field `name`, as typing it would."""
    _t_edit(name, text, window=window)


def text_of(name: str, *, window: WindowRef | None = None) -> str:
    """The text in the field `name`."""
    return _t_text_of(name, window=window)


def press(name: str, *, window: WindowRef | None = None) -> bool:
    """Clicks the control `name`; False if it's disabled."""
    return _t_press(name, window=window)


def is_enabled(name: str, *, window: WindowRef | None = None) -> bool:
    """Whether the control `name` is enabled."""
    return _t_is_enabled(name, window=window)


def exists(name: str, *, window: WindowRef | None = None) -> bool:
    """Whether a control named `name` is showing."""
    return _t_exists(name, window=window)


def labels(*, window: WindowRef | None = None) -> list[str]:
    """The text of every label showing."""
    return _t_labels(window=window)


def frame(name: str, *, window: WindowRef | None = None) -> tuple[float, float, float, float]:
    """(x, y, width, height) of the view `name` in the window, from its top left."""
    return _t_frame_of(name, window=window)


def focus(name: str, *, window: WindowRef | None = None) -> bool:
    """Puts the keyboard focus in the control `name`."""
    return _t_focus(name, window=window)


def focused(*, window: WindowRef | None = None) -> str | None:
    """The name of the field being typed in, if any."""
    return _t_focused(window=window)


def tab(*, window: WindowRef | None = None) -> bool:
    """Presses Tab in the field being typed in."""
    return _t_tab(window=window)


def selection(*, window: WindowRef | None = None) -> tuple[int, int] | None:
    """(start, length) of the selection in the field being typed in."""
    return _t_selection(window=window)


def shortcut(key: str, shift: bool = False, *, window: WindowRef | None = None) -> bool:
    """Performs ⌘key (⇧⌘ with shift) through the menu bar."""
    return _t_shortcut(key, shift, window=window)


def press_sheet_button(title: str, *, window: WindowRef | None = None) -> bool:
    """Presses a button of the sheet (an alert) on the window."""
    return _t_press_sheet_button(title, window=window)


def ax_elements(*, window: WindowRef | None = None) -> list[dict[str, Any]]:
    """The accessibility tree as VoiceOver sees it: role, subrole, name,
    label, value, depth."""
    return _t_ax_elements(window=window)


def ax_audit(*, window: WindowRef | None = None) -> list[str]:
    """What VoiceOver users would miss; empty when all is well."""
    return _t_ax_audit(window=window)


def dark_views(*, window: WindowRef | None = None) -> tuple[int, int]:
    """(dark, total) views in the window."""
    return _t_dark_views(window=window)
