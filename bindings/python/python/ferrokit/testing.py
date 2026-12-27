"""Helpers for checking a Ferrokit app from Python: what failed, how long
things took, window images. Used by the pytest harness (`tests/`)."""
from ._ferrokit import CrashReport, WindowRef, _failures, _footprint_mb, _pending_crash_reports, _scroll_bench, _snapshot, _timings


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


def crash_reports(folder: str) -> list[CrashReport]:
    """The crash reports in `folder` not yet marked sent, oldest first: what
    `App.crash_reports` hands the app at launch. Checks point
    `FERROKIT_CRASH_DIR` at a folder of their own."""
    return _pending_crash_reports(folder)


def scroll_bench(rows: int, jumps: int, *, index: int = 0, window: WindowRef | None = None) -> tuple[float, float]:
    """Scrolls a table (an `fk.table`, picked by `index` and `window` as in the
    other table helpers) through `rows` rows in `jumps` jumps, drawing each:
    (total ms, worst ms). ValueError if the table shows fewer than `rows` rows."""
    return _scroll_bench(rows, jumps, index=index, window=window)


# ---- self-checks: drive the app as a user would, report as `cargo ferrokit check` reads ----
#
# Controls are found by the name VoiceOver reads: a form row's label, a
# button's title, a field's placeholder, or `.accessibility_label(..)`.
# `window` is the focused window unless given.

import random  # noqa: E402
from typing import Any, Callable  # noqa: E402

from ._ferrokit import (  # noqa: E402
    WindowRef,
    _t_ax_audit,
    _t_ax_elements,
    _t_check,
    _t_dark_views,
    _t_light_views,
    _t_edit,
    _t_compose,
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
    _t_soak,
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
    _t_table_icon_click,
    _t_table_drop_urls,
    _t_table_focused_column,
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


def wait_until(seconds: float, condition: Callable[[], Any], on_done: Callable[[bool], Any] | None = None, *,
               timeout_ms: int | None = None, then: Callable[[bool], Any] | None = None) -> None:
    """Calls `on_done(True)` once `condition()` is true, or `on_done(False)`
    after `seconds`, without blocking the app. (`timeout_ms=` and `then=`
    are deprecated; a whole number of 100 or more is read as milliseconds,
    with a warning, as the alphas took it.)"""
    from ._compat import _warn
    if then is not None:
        _warn("wait_until(then=)", "wait_until(on_done=)")
        on_done = then if on_done is None else on_done
    if on_done is None:
        raise TypeError("wait_until() needs on_done")
    if timeout_ms is not None:
        _warn("wait_until(timeout_ms=)", "wait_until(seconds)")
        ms = timeout_ms
    elif isinstance(seconds, int) and seconds >= 100:
        _warn(f"wait_until({seconds}, ...) in milliseconds", f"seconds: wait_until({seconds / 1000:g}, ...)")
        ms = seconds
    else:
        ms = round(seconds * 1000)
    _t_wait_until(ms, condition, on_done)


def soak(actions: dict[str, tuple[int, Callable[[random.Random], Any]]], *, minutes: float | None = None,
         interval: float | None = None, seed: int | None = None, interval_ms: int | None = None) -> None:
    """Runs a soak test, then exits: random user actions for a long time,
    watching for hangs and growth. `actions` maps a name to its weight (how
    often it's picked, relative to the others) and what it does, given a
    `random.Random` seeded from the run, so a run's seed repeats it. One
    action runs every `interval` seconds (default 0.12) for `minutes` (default
    10); the environment's `SOAK`, `SOAK_MS`, `SOAK_SEED` and
    `SOAK_ONLY=<action>` set them when the arguments don't. It logs to
    stderr: `[soak] start seed ...`, a `sample` (footprint, live views and
    signals) every 30 s, `hang` when the main thread stalls past 2 s,
    `exception in <action>` for an action that raised, then `growth` and
    `done`. Call it once the windows are up (from `on_launch`); the exit
    status is 1 if a hang was seen. (`interval_ms=` is deprecated.)"""
    if interval_ms is not None:
        from ._compat import _warn
        _warn("soak(interval_ms=)", "soak(interval=) in seconds")
    elif interval is not None:
        interval_ms = round(interval * 1000)
    _t_soak([(name, weight, run) for name, (weight, run) in actions.items()], minutes, interval_ms, seed)


def edit(name: str, text: str, *, window: WindowRef | None = None) -> None:
    """Sets the text of the field `name`, as typing it would."""
    _t_edit(name, text, window=window)


def compose(name: str, marked: str, commit: str, *, window: WindowRef | None = None) -> None:
    """Types into the text editor `name` as an input method does: `marked`
    while composing ("とうきょう"), then `commit` in its place ("東京")."""
    _t_compose(name, marked, commit, window=window)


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


def click_sheet_button(title: str, *, window: WindowRef | None = None) -> bool:
    """Clicks the button titled `title` of the sheet (an alert) on the
    window. Given the sheet itself (the focused window can be), its
    parent's sheet. (Finds by title, as `click_button` does; `press` finds
    a control by its accessibility name.)"""
    return _t_press_sheet_button(title, window=window)


def press_sheet_button(title: str, *, window: WindowRef | None = None) -> bool:
    """Deprecated: `click_sheet_button`."""
    from ._compat import _warn
    _warn("press_sheet_button()", "click_sheet_button()")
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
    """The number of rows the table shows. `index` (here and in the other
    table helpers) picks a table when the window has several: 0 is the
    first in layout order."""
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
    """Presses "return", "delete", "space", "left" or "right" in the table
    (left and right move the focused cell, with `cell_focus`)."""
    _t_table_key(name, index=index, window=window)


def table_edit(position: int, column: str, text: str, *, finish: bool = True, index: int = 0,
               window: WindowRef | None = None) -> bool:
    """Edits a cell as the user does: double-click, type, Return.
    `finish=False` leaves out the Return: the text is still being typed, to
    check what saving, closing or quitting then does."""
    return _t_table_edit(position, column, text, finish=finish, index=index, window=window)


def table_menu(position: int, title: str, *, index: int = 0, window: WindowRef | None = None) -> bool:
    """Chooses `title` in the row's right-click menu."""
    return _t_table_menu(position, title, index=index, window=window)


def table_icon_click(position: int, column: str, *, index: int = 0, window: WindowRef | None = None) -> bool:
    """Clicks the icon button of a column made with `icon_action`, in the
    row shown at `position`. False if that cell shows no icon."""
    return _t_table_icon_click(position, column, index=index, window=window)


def table_drop_urls(urls: list[str], position: int, *, index: int = 0, window: WindowRef | None = None) -> bool:
    """Drops web addresses above the row shown at `position`, as a link
    dragged from a browser. Returns whether the table took them."""
    return _t_table_drop_urls(urls, position, index=index, window=window)


def table_focused_column(*, index: int = 0, window: WindowRef | None = None) -> str | None:
    """The focused cell's column, for a table with `cell_focus`."""
    return _t_table_focused_column(index=index, window=window)


def sheet_window(*, window: WindowRef | None = None) -> WindowRef | None:
    """The sheet showing on the window (an alert, a sheet), if any. Given
    the sheet itself (the focused window can be), that sheet."""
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
    _t_open_urls,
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
    """The button titles of the sheet on the window, sorted. Given the sheet
    itself (the focused window can be), its own."""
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


def open_urls(urls: list[str]) -> bool:
    """Hands `urls` to the app as macOS does when links in its schemes are
    opened, so `App.on_open_url` can be checked from source (macOS sends
    real links only to the bundled app). False if one isn't a URL or the app
    has no `on_open_url`."""
    return _t_open_urls(urls)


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


# ---- Py6: canvases, clickable views, notifications, menu-bar extras ----

from ._ferrokit import (  # noqa: E402
    _t_canvas_click,
    _t_canvas_png,
    _t_canvases,
    _t_click_notification,
    _t_click_view,
    _t_hold_notifications,
    _t_hover_view,
    _t_menu_bar_click,
    _t_menu_bar_close,
    _t_menu_bar_panel_labels,
    _t_menu_bar_panel_shown,
    _t_menu_bar_titles,
    _t_outline_icon_color,
    _t_pdf_text,
    _t_sent_notifications,
    _t_set_time,
    _t_visible_labels,
)


def canvases(prefix: str = "", *, window: WindowRef | None = None) -> list[tuple[str, list[str]]]:
    """(description, drawing) of each canvas or chart whose VoiceOver
    description starts with `prefix`: the drawing is one line per operation
    (`fill rect 10,20 30x40 Blue`, `stroke arc 50,50 r40 0-144 Green`)."""
    return _t_canvases(prefix, window=window)


def canvas_click(prefix: str, x: float, y: float, *, index: int = 0, window: WindowRef | None = None) -> bool:
    """Clicks a canvas (found by its description) at `x, y`, running its
    `on_click`; False if it has none."""
    return _t_canvas_click(prefix, x, y, index=index, window=window)


def canvas_png(prefix: str, *, index: int = 0, window: WindowRef | None = None) -> bytes | None:
    """A canvas or chart as PNG bytes (what its Copy Image copies)."""
    png = _t_canvas_png(prefix, index=index, window=window)
    return None if png is None else bytes(png)


def click_view(name: str, *, starts_with: bool = False, window: WindowRef | None = None,
               prefix: bool | None = None) -> bool:
    """Clicks the clickable view (`on_click`) VoiceOver names `name` (with
    `starts_with`, whose name starts with "`name`, ": a card named by its
    text), as the mouse does. False if there's none. (`prefix=` is
    deprecated.)"""
    return _t_click_view(name, prefix=_starts_with("click_view", starts_with, prefix), window=window)


def hover_view(name: str, inside: bool = True, *, starts_with: bool = False, window: WindowRef | None = None,
               prefix: bool | None = None) -> bool:
    """Moves the pointer into (or out of) a clickable view (see `click_view`)."""
    return _t_hover_view(name, inside, prefix=_starts_with("hover_view", starts_with, prefix), window=window)


def _starts_with(name: str, starts_with: bool, prefix: bool | None) -> bool:
    if prefix is None:
        return starts_with
    from ._compat import _warn
    _warn(f"{name}(prefix=)", f"{name}(starts_with=)", depth=2)
    return prefix


def visible_labels(*, window: WindowRef | None = None) -> list[str]:
    """The labels shown fully (not hidden or faded), outside sidebars."""
    return _t_visible_labels(window=window)


def outline_icon_color(name: str, *, index: int = 0, window: WindowRef | None = None) -> str | None:
    """The colour of the icon on the outline's row `name` ("Green"), or None."""
    return _t_outline_icon_color(name, index=index, window=window)


def set_time(hour: int, minute: int, *, window: WindowRef | None = None) -> bool:
    """Sets the window's time picker, as picking a time does."""
    return _t_set_time(hour, minute, window=window)


def hold_notifications() -> None:
    """From now on `notify` records notifications instead of posting them."""
    _t_hold_notifications()


def sent_notifications() -> list[dict[str, Any]]:
    """The notifications recorded since `hold_notifications`: id, title,
    subtitle, body, sound, daily ((hour, minute) or None)."""
    return _t_sent_notifications()


def click_notification(id: str) -> bool:
    """Runs the notification's click action, as clicking it would."""
    return _t_click_notification(id)


def menu_bar_titles() -> list[str]:
    """The menu-bar extras' titles."""
    return _t_menu_bar_titles()


def menu_bar_click(index: int = 0) -> bool:
    """Clicks a menu-bar extra: its panel or menu opens."""
    return _t_menu_bar_click(index)


def menu_bar_panel_shown(index: int = 0) -> bool:
    """Whether a menu-bar extra's panel is showing."""
    return _t_menu_bar_panel_shown(index)


def menu_bar_panel_labels(index: int = 0) -> list[tuple[str, bool]]:
    """The labels in a menu-bar extra's panel, each with whether it lies
    wholly inside the panel."""
    return _t_menu_bar_panel_labels(index)


def menu_bar_close(index: int = 0) -> None:
    """Closes a menu-bar extra's panel."""
    _t_menu_bar_close(index)


def pdf_text(data: bytes) -> str:
    """A PDF's text, as PDFKit reads it ("" if unreadable)."""
    return _t_pdf_text(data)


# ---- Py6: chart gestures, tabs, the standard controls ----

from ._ferrokit import (  # noqa: E402
    _t_button_width,
    _t_canvas_info,
    _t_canvas_magnify,
    _t_canvas_scroll,
    _t_choose_path,
    _t_click_button,
    _t_is_on,
    _t_level_indicators,
    _t_link_info,
    _t_path_shown,
    _t_select_tab,
    _t_set_level,
    _t_set_tokens,
    _t_tab_view,
    _t_token_completions,
    _t_tokens,
    _t_tooltip_of,
)


def canvas_info(prefix: str = "", *, window: WindowRef | None = None) -> list[tuple[str, str, float, float]]:
    """(description, VoiceOver role, width, height) of each canvas or chart
    whose description starts with `prefix`."""
    return _t_canvas_info(prefix, window=window)


def canvas_scroll(prefix: str, dx: float, dy: float, x: float, y: float, *, index: int = 0, window: WindowRef | None = None) -> bool:
    """Scrolls a canvas or chart as a trackpad does; whether it used it."""
    return _t_canvas_scroll(prefix, dx, dy, x, y, index=index, window=window)


def canvas_magnify(prefix: str, amount: float, x: float, y: float, *, index: int = 0, window: WindowRef | None = None) -> bool:
    """Pinches a canvas or chart (0.5 is 50% larger); whether it used it."""
    return _t_canvas_magnify(prefix, amount, x, y, index=index, window=window)


def tab_view(*, window: WindowRef | None = None) -> dict[str, Any]:
    """The window's tab view: style ("segmented", "bordered"), tabs,
    selected, and segments (of a segmented control, or None)."""
    return _t_tab_view(window=window)


def select_tab(index: int, *, window: WindowRef | None = None) -> None:
    """Chooses the tab at `index`, as a click on it does."""
    _t_select_tab(index, window=window)


def level_indicators(*, window: WindowRef | None = None) -> list[dict[str, Any]]:
    """Gauges and ratings: style, value, warning, critical, editable."""
    return _t_level_indicators(window=window)


def set_level(style: str, value: float, *, window: WindowRef | None = None) -> bool:
    """Sets the first level indicator of `style` ("rating") as a click does."""
    return _t_set_level(style, value, window=window)


def tokens(*, window: WindowRef | None = None) -> list[str]:
    """The token field's tokens."""
    return _t_tokens(window=window)


def set_tokens(tokens: list[str], *, window: WindowRef | None = None) -> None:
    """Sets the token field's tokens as editing does."""
    _t_set_tokens(tokens, window=window)


def token_completions(typed: str, *, window: WindowRef | None = None) -> list[str]:
    """The completions the token field offers for `typed`."""
    return _t_token_completions(typed, window=window)


def path_shown(*, window: WindowRef | None = None) -> tuple[str | None, float]:
    """The path control's path and height."""
    return _t_path_shown(window=window)


def choose_path(path: str, *, window: WindowRef | None = None) -> bool:
    """Chooses `path` in the path control, as clicking a folder does."""
    return _t_choose_path(path, window=window)


def link_info(title: str, *, window: WindowRef | None = None) -> tuple[str | None, str, bool] | None:
    """The link titled `title`: (URL, VoiceOver role, selectable)."""
    return _t_link_info(title, window=window)


def tooltip_of(title: str, *, window: WindowRef | None = None) -> str | None:
    """The tooltip of the button titled `title`."""
    return _t_tooltip_of(title, window=window)


def is_on(title: str, *, window: WindowRef | None = None) -> bool | None:
    """Whether the radio button or checkbox titled `title` is on."""
    return _t_is_on(title, window=window)


def click_button(title: str, *, window: WindowRef | None = None) -> bool:
    """Clicks the button titled `title` (in any tab pane)."""
    return _t_click_button(title, window=window)


def button_width(title: str, *, window: WindowRef | None = None) -> float:
    """The width of the button titled `title` (0 before it's laid out)."""
    return _t_button_width(title, window=window)
