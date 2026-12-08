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
    """Scrolls the first window's first table (an `fk.table`) through `rows` rows in `jumps` jumps,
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
    _t_light_views,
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
    _t_table_rows,
    _t_table_columns,
    _t_table_row,
    _t_table_selection,
    _t_outline_select,
    _t_outline_selected,
    _t_table_sort,
    _t_table_select,
    _t_table_key,
    _t_table_edit,
    _t_table_menu,
    _t_sheet_window,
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


def light_views(*, window: WindowRef | None = None) -> list[str]:
    """The class names of the window's views that draw light now."""
    return _t_light_views(window=window)


# ---- tables (the `index`-th table in the window, 0 the first) ----

def table_rows(*, index: int = 0, window: WindowRef | None = None) -> int:
    """How many rows the table shows (group headers included)."""
    return _t_table_rows(index=index, window=window)


def table_columns(*, index: int = 0, window: WindowRef | None = None) -> list[str]:
    """The column titles, in the order shown."""
    return _t_table_columns(index=index, window=window)


def table_row(position: int, *, index: int = 0, window: WindowRef | None = None) -> list[str]:
    """The cells of the row shown at `position` (0 the top), as ⌘C copies them."""
    return _t_table_row(position, index=index, window=window)


def table_selection(*, index: int = 0, window: WindowRef | None = None) -> list[int]:
    """The selected rows (row numbers of the data)."""
    return _t_table_selection(index=index, window=window)


def outline_select(name: str, *, index: int = 0, window: WindowRef | None = None) -> bool:
    """Selects the row titled `name` in an outline or sidebar, as a click
    does; False if no shown row has that title."""
    return _t_outline_select(name, index=index, window=window)


def outline_selected(*, index: int = 0, window: WindowRef | None = None) -> str | None:
    """The title of the outline's or sidebar's selected row."""
    return _t_outline_selected(index=index, window=window)


def table_sort(column: str, ascending: bool = True, *, index: int = 0, window: WindowRef | None = None) -> None:
    """Sorts by `column`, as a header click does."""
    _t_table_sort(column, ascending, index=index, window=window)


def table_select(positions: list[int], *, index: int = 0, window: WindowRef | None = None) -> None:
    """Selects the rows shown at `positions`, as clicks do."""
    _t_table_select(positions, index=index, window=window)


def table_key(name: str, *, index: int = 0, window: WindowRef | None = None) -> None:
    """Presses "return", "delete" or "space" in the table."""
    _t_table_key(name, index=index, window=window)


def table_edit(position: int, column: str, text: str, *, index: int = 0, window: WindowRef | None = None) -> bool:
    """Edits a cell as the user does: double-click, type, Return."""
    return _t_table_edit(position, column, text, index=index, window=window)


def table_menu(position: int, title: str, *, index: int = 0, window: WindowRef | None = None) -> bool:
    """Chooses `title` in the row's right-click menu."""
    return _t_table_menu(position, title, index=index, window=window)


def sheet_window(*, window: WindowRef | None = None) -> WindowRef | None:
    """The sheet showing on the window (an alert, a sheet), if any."""
    return _t_sheet_window(window=window)


# ---- documents: editors, the File menu, sheets, the title bar ----

from ._ferrokit import (  # noqa: E402
    _remember_open_documents,
    _t_edited_dot,
    _t_menu_titles,
    _t_perform_close,
    _t_represented_path,
    _t_set_window_frame,
    _t_sheet_buttons,
    _t_type_text,
    _t_undo,
    _t_window_frame,
)


def type_text(text: str, *, name: str | None = None, window: WindowRef | None = None) -> None:
    """Types `text` at the end of a text editor (the one named `name`, or the
    window's first), as one undoable step."""
    _t_type_text(text, name=name, window=window)


def undo(*, name: str | None = None, window: WindowRef | None = None) -> None:
    """Undoes a text editor's latest step."""
    _t_undo(name=name, window=window)


def menu_titles(*path: str) -> list[str]:
    """The titles in a menu of the menu bar, by path: `menu_titles("File")`,
    `menu_titles("File", "Open Recent")` (as it shows when opened)."""
    return _t_menu_titles(list(path))


def sheet_buttons(*, window: WindowRef | None = None) -> list[str]:
    """The button titles of the sheet on the window, sorted."""
    return _t_sheet_buttons(window=window)


def perform_close(*, window: WindowRef | None = None) -> None:
    """Closes the window as its close button does (a changed document asks)."""
    _t_perform_close(window=window)


def edited_dot(*, window: WindowRef | None = None) -> bool:
    """Whether the window's close button shows the edited dot."""
    return _t_edited_dot(window=window)


def represented_path(*, window: WindowRef | None = None) -> str | None:
    """The file the window's title bar stands for (its proxy icon)."""
    return _t_represented_path(window=window)


def window_frame(*, window: WindowRef | None = None) -> tuple[float, float, float, float]:
    """The window's frame on screen: x, y (up from the bottom), width, height."""
    return _t_window_frame(window=window)


def set_window_frame(x: float, y: float, width: float, height: float, *, window: WindowRef | None = None) -> None:
    """Moves and sizes the window."""
    _t_set_window_frame(x, y, width, height, window=window)


def remember_open_documents() -> None:
    """Remembers the documents open now, as quitting does (they reopen at the
    next launch when the user keeps windows)."""
    _remember_open_documents()


from ._ferrokit import _t_complete, _t_select_text, _t_style_at, TextStyle  # noqa: E402


def style_at(at: int, *, name: str | None = None, window: WindowRef | None = None) -> TextStyle:
    """The style of a text editor's character at index `at`, as shown."""
    return _t_style_at(at, name=name, window=window)


def complete(*, name: str | None = None, window: WindowRef | None = None) -> list[str]:
    """Opens a text editor's completion list at the caret; the words offered."""
    return _t_complete(name=name, window=window)


def select_text(start: int, end: int, *, name: str | None = None, window: WindowRef | None = None) -> None:
    """Selects `text[start:end]` in a text editor, as the user would."""
    _t_select_text(start, end, name=name, window=window)
