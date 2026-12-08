"""Types for ferrokit's native module (the Rust engine). Import from
`ferrokit`, not from here."""
import datetime
import os
from collections.abc import Callable, Iterable, Mapping, Sequence
from typing import Any, Generic, Literal, Protocol, TypeVar, final

_T = TypeVar("_T")

_FontStyle = Literal[
    "large_title", "title", "title2", "title3", "headline", "subheadline",
    "body", "callout", "footnote", "caption", "caption2", "monospaced",
]
# A text style or a size in points, optionally with words after it
# ("body bold", "13 monospaced digits"): see `View.font`.
_Font = _FontStyle | str | float
_ColorName = Literal[
    "primary", "secondary", "tertiary", "quaternary",
    "fill", "secondary_fill", "tertiary_fill", "quaternary_fill",
    "accent", "link", "red", "orange", "yellow", "green", "mint", "teal",
    "cyan", "blue", "indigo", "purple", "pink", "brown",
    "background", "window_background", "control_background", "separator", "clear",
]
# A name (following Dark Mode), "#rrggbb" or "#rrggbbaa", or an (r, g, b) or
# (r, g, b, a) tuple of 0–1 components.
_Color = _ColorName | str | tuple[float, float, float] | tuple[float, float, float, float]
_Weight = Literal["ultralight", "thin", "light", "regular", "medium", "semibold", "bold", "heavy", "black"]
_Align = Literal["start", "center", "end"]
_ControlSize = Literal["mini", "small", "regular", "large"]
_ButtonStyle = Literal["standard", "borderless", "inline", "recessed", "circular", "toolbar", "glass"]
_Action = Callable[[], object]
_Bool = bool | Callable[[], object]
_Text = str | Callable[[], object]
_Path = str | os.PathLike[str]


class _ArrowStream(Protocol):
    """A data frame Ferrokit can read: Polars, pandas, pyarrow, anything
    with `__arrow_c_stream__`."""

    def __arrow_c_stream__(self, requested_schema: object | None = None) -> object: ...


_TableSource = _ArrowStream | Callable[[], _ArrowStream]
_ChartData = dict[str, float] | list[tuple[str, float]] | _ArrowStream
# Options for `picker` and `segmented`: (title, value) pairs, {title: value},
# or strings (each its own value).
_Options = Sequence[tuple[str, _T]] | Mapping[str, _T] | Sequence[str]


# ---- state ----

@final
class Signal(Generic[_T]):
    """Mutable state. Reading it inside a computed view (a function passed to
    `text`, `table`, `dynamic`...) subscribes that view: it updates when the
    signal is set. Controls bind to it two ways (`text_field(Signal[str])`,
    `checkbox(..., Signal[bool])`, `slider(Signal[float])`)."""

    def __new__(cls, value: _T) -> Signal[_T]: ...
    def get(self) -> _T:
        """The value (subscribing the view or effect computing now)."""
    def set(self, value: _T) -> None:
        """Sets the value; views reading it update."""
    def update(self, f: Callable[[_T], _T]) -> None:
        """Sets it to `f(value)`."""


@final
class Computed(Generic[_T]):
    """A value computed from signals, once per change, however many views
    read it."""

    def get(self) -> _T:
        """The value (subscribing the view or effect computing now)."""
    def __call__(self) -> _T:
        """The same as `get()`, so it can be passed where a function is
        expected (`table(rows)`)."""


def computed(f: Callable[[], _T]) -> Computed[_T]:
    """A value computed by `f` from signals; usable as a decorator."""
def batch(f: Callable[[], _T]) -> _T:
    """Runs `f`; signals set inside update the views once, at the end."""
def stored(key: str, default: _T) -> Signal[_T]:
    """A Signal holding the user-defaults value under `key` (or `default`
    until one is set); every change is written back. The default's type
    (bool, int, float or str) is the value's."""
def remove_stored(key: str) -> None:
    """Removes the user-defaults value under `key`."""
def undoable(title: str, apply: _Action, revert: _Action) -> None:
    """Runs `apply()` now and records `revert` under `title` in the front
    window's undo history (⌘Z)."""
def set_undoable(title: str, signal: Signal[_T], value: _T) -> None:
    """Sets `signal` to `value` as an undoable change named `title`."""


# ---- views ----

@final
class View:
    """A native view. Each modifier returns a new view; a view can be placed
    once."""

    def padding(self, points: float | tuple[float, float]) -> View:
        """Inset on all sides, or (horizontal, vertical), in points."""
    def width(self, points: float) -> View:
        """A fixed width."""
    def height(self, points: float) -> View:
        """A fixed height."""
    def frame(self, width: float, height: float) -> View:
        """A fixed size."""
    def min_width(self, points: float) -> View:
        """At least this wide."""
    def min_height(self, points: float) -> View:
        """At least this tall."""
    def fill_width(self) -> View:
        """Takes all the width its container offers."""
    def fill_height(self) -> View:
        """Takes all the height its container offers."""
    def font(self, font: _Font) -> View:
        """The font of the text inside: a text style ("headline"), or a size
        in points, with words after it: a weight ("semibold"), "bold",
        "italic", "monospaced", "digits" (e.g. "body monospaced")."""
    def color(self, color: _Color | Callable[[], _Color]) -> View:
        """The colour of the text inside."""
    def background(self, color: _Color | Callable[[], _Color]) -> View:
        """A background colour."""
    def corner_radius(self, points: float) -> View:
        """Rounded corners."""
    def border(self, color: _Color, width: float = 1.0) -> View:
        """A border."""
    def opacity(self, opacity: float | Callable[[], float]) -> View:
        """How opaque it is, 0–1."""
    def disabled(self, when: _Bool) -> View:
        """Disables every control inside while `when` is true."""
    def hidden(self, when: _Bool) -> View:
        """Hidden (and taking no space) while `when` is true."""
    def tooltip(self, text: _Text) -> View:
        """A tooltip."""
    def accessibility_label(self, label: str) -> View:
        """What VoiceOver calls it."""
    def accessibility_value(self, value: _Text) -> View:
        """What VoiceOver reads as its value."""
    def on_click(self, action: _Action) -> View:
        """Makes the whole view clickable."""
    def on_hover(self, action: Callable[[bool], object]) -> View:
        """`action(inside)` as the pointer enters and leaves."""
    def context_menu(self, items: Sequence[MenuItem]) -> View:
        """A menu on right-click (Control-click)."""
    def on_command(self, command: str, action: _Action, enabled: Callable[[], object] | None = None) -> View:
        """Handles the command named `command` while the focus is inside."""


_Children = View | list[View]


def text(content: _Text, font: _Font | None = None, color: _Color | Callable[[], _Color] | None = None,
         wrap: bool = False, truncate: bool = False) -> View:
    """Text: fixed, or a function computing it (updated in place)."""
def vstack(*views: _Children, spacing: float | None = None, align: _Align | None = None) -> View:
    """Children top to bottom (a list among them is spliced in)."""
def hstack(*views: _Children, spacing: float | None = None, align: _Align | None = None) -> View:
    """Children left to right."""
def zstack(*views: _Children, align: tuple[_Align, _Align] | None = None) -> View:
    """Children on top of each other; `align` is (horizontal, vertical)."""
def grid(rows: Sequence[Sequence[View]], spacing: tuple[float, float] | None = None,
         align: Mapping[int, _Align] | None = None) -> View:
    """Rows of cells in aligned columns; `align` maps a column to an
    alignment (`{0: "end"}`)."""
def split(*views: _Children, position: float | None = None, trailing: float | None = None,
          stacked: bool = False, remember: str | None = None,
          collapsible: Mapping[int, Signal[bool]] | None = None) -> View:
    """Panes side by side with draggable dividers; a `collapsible` pane
    collapses while its signal is true."""
def spacer() -> View:
    """Flexible empty space."""
def divider() -> View:
    """A separator line."""
def scroll(view: View) -> View:
    """Vertically scrolling content."""
def dynamic(build: Callable[[], View]) -> View:
    """A region rebuilt from `build()` whenever the signals it reads change.
    Prefer views that update in place (`text(lambda: ...)`) where you can."""
def for_each(items: Callable[[], Iterable[_T]], row: Callable[[_T], View],
             key: Callable[[_T], object] | None = None) -> View:
    """One view per item: kept while its key is still there."""
def watch(f: Callable[[], object]) -> View:
    """Runs `f()` now and whenever the signals it reads change; shows
    nothing."""
def bar_chart(data: Callable[[], _ChartData]) -> View:
    """A bar chart of what `data()` returns, updated in place."""
def table(source: _TableSource, selection: Signal[list[int]] | None = None,
          on_activate: Callable[[int], object] | None = None) -> View:
    """A native table (`NSTableView`) of a data frame, or of a function
    returning one (re-run when the signals it reads change): millions of rows,
    sorting by any column, ⌘C, type-select and VoiceOver. Cells are read in
    Rust; Python isn't called per cell."""


# ---- controls ----

def button(title: _Text, action: _Action, *, default: bool = False, cancel: bool = False,
           destructive: bool = False, symbol: _Text | None = None, style: _ButtonStyle | None = None,
           size: _ControlSize | None = None, disabled: _Bool | None = None) -> View:
    """A push button."""
def menu_button(title: str, items: Sequence[MenuItem], *, symbol: str | None = None,
                style: _ButtonStyle | None = None, size: _ControlSize | None = None,
                disabled: _Bool | None = None) -> View:
    """A button showing a menu."""
def help_button(action: _Action) -> View:
    """The round "?" button."""
def text_field(value: Signal[str], placeholder: str | None = None, *, on_submit: _Action | None = None,
               on_commit: _Action | None = None) -> View:
    """A text field bound two ways to `value`."""
def secure_field(value: Signal[str], placeholder: str | None = None, *, on_submit: _Action | None = None,
                 on_commit: _Action | None = None) -> View:
    """A password field bound two ways to `value`."""
def search_field(value: Signal[str], placeholder: str | None = None, *, on_submit: _Action | None = None) -> View:
    """A search field bound two ways to `value`."""
def combo_box(value: Signal[str], suggestions: Sequence[str] | Callable[[], Sequence[str]],
              placeholder: str | None = None) -> View:
    """A text field with suggestions."""
def checkbox(title: str, value: Signal[bool]) -> View:
    """A checkbox bound two ways to `value`."""
def toggle(title: str, value: Signal[bool]) -> View:
    """A labelled switch bound two ways to `value`."""
def slider(value: Signal[float], min: float = 0.0, max: float = 1.0, *, ticks: int | None = None,
           snap: bool = False, vertical: bool = False, circular: bool = False,
           size: _ControlSize | None = None) -> View:
    """A slider over min..max."""
def stepper(value: Signal[float], min: float, max: float, step: float = 1.0) -> View:
    """Up and down arrows stepping `value`."""
def picker(value: Signal[_T], options: _Options[_T]) -> View:
    """A pop-up menu choosing `value` from `options`."""
def segmented(value: Signal[_T], options: _Options[_T]) -> View:
    """A segmented control choosing `value` from `options`."""
def date_picker(value: Signal[datetime.datetime], *, with_time: bool = False, calendar: bool = False,
                min: datetime.datetime | None = None, max: datetime.datetime | None = None) -> View:
    """A date picker bound two ways to `value`."""
def time_picker(value: Signal[datetime.time]) -> View:
    """A time-of-day picker bound two ways to `value`."""
def color_well(value: Signal[str]) -> View:
    """A colour well bound two ways to `value` (a hex string)."""
def progress(value: float | None | Callable[[], float | None], *, spinner: bool = False,
             size: _ControlSize | None = None) -> View:
    """A progress bar: 0–1, or None while the amount is unknown."""
def image(symbol: str | None = None, *, file: _Path | None = None, description: str | None = None,
          size: float | None = None, weight: _Weight | None = None, color: _Color | None = None,
          multicolor: bool = False, fill: bool = False, corner_radius: float | None = None) -> View:
    """An SF Symbol, or a picture from a file."""


# ---- forms ----

@final
class FormRow:
    """A row of a `section` (from `form_row` or `form_content`)."""


@final
class Section:
    """A section of a `form` (from `section`)."""


def form_row(label: str, control: View, *, help: str | None = None) -> FormRow:
    """A row with a label and its control (VoiceOver's name for it)."""
def form_content(content: View, *, help: str | None = None) -> FormRow:
    """A row of content without a label."""
def section(title: str, rows: Sequence[FormRow], *, footer: str | None = None) -> Section:
    """A titled section of rows."""
def form(sections: Sequence[Section], *, style: Literal["grouped", "columns"] = "grouped") -> View:
    """Settings laid out as Mac apps lay them out."""
def group_box(title: str, content: View) -> View:
    """A titled box."""
def disclosure(title: str, expanded: Signal[bool], content: Callable[[], View]) -> View:
    """A title with a disclosure triangle showing or hiding `content()`."""


# ---- menus, commands, toolbars ----

@final
class MenuItem:
    """An item of a menu; each goes into one menu."""


@final
class ToolbarItem:
    """An item of a window's toolbar."""

    def disabled(self, when: _Bool) -> ToolbarItem:
        """Disabled while `when` is true."""
    def optional(self) -> ToolbarItem:
        """Offered in the customisation sheet only."""


_Modifier = Literal["command", "cmd", "shift", "option", "alt", "control", "ctrl"]


def menu_item(title: _Text, action: _Action, *, key: str | None = None, modifiers: Sequence[_Modifier] | None = None,
              checked: _Bool | None = None, disabled: _Bool | None = None) -> MenuItem:
    """A menu command; `key` is a ⌘ shortcut ("n" ⌘N, "N" ⇧⌘N)."""
def menu_command(title: _Text, command: str, *, key: str | None = None,
                 modifiers: Sequence[_Modifier] | None = None) -> MenuItem:
    """A menu item performing a command on whatever has focus."""
def menu_separator() -> MenuItem:
    """A separator line."""
def submenu(title: str, items: Sequence[MenuItem]) -> MenuItem:
    """A submenu."""
def dynamic_submenu(title: str, items: Callable[[], Sequence[MenuItem]]) -> MenuItem:
    """A submenu built each time it opens."""
def perform(name: str) -> bool:
    """Runs the command `name` in the focused window."""
def can_perform(name: str) -> bool:
    """Whether `perform(name)` would run something."""
def toolbar_button(id: str, label: str, symbol: str, action: _Action) -> ToolbarItem:
    """A toolbar button: identifier, label, SF Symbol, action."""
def toolbar_command(id: str, label: str, symbol: str, command: str) -> ToolbarItem:
    """A toolbar button performing a command."""
def toolbar_search(id: str, query: Signal[str]) -> ToolbarItem:
    """A toolbar search field."""
def toolbar_group(id: str, label: str, buttons: Sequence[ToolbarItem]) -> ToolbarItem:
    """Related buttons in one capsule."""
def toolbar_picker(id: str, label: str, value: Signal[_T], choices: Sequence[tuple[str, str, _T]]) -> ToolbarItem:
    """Segments with SF Symbols: (label, symbol, value) choices."""
def toolbar_space() -> ToolbarItem:
    """Flexible space."""
def toolbar_fixed_space() -> ToolbarItem:
    """A fixed space."""


# ---- windows and the app ----

@final
class Window:
    """A window: built with options, then given to `App.window`,
    `App.settings`, `open_window` or `sheet`."""

    def __new__(cls, title: str, size: tuple[float, float] | None = None, view: View | None = None) -> Window: ...
    def size(self, width: float, height: float) -> Window:
        """The content size in points."""
    def view(self, view: View) -> Window:
        """The window's content."""
    def sidebar(self, view: View, *, hidden: Signal[bool] | None = None) -> Window:
        """A sidebar beside the content, as in Mail and the Finder."""
    def inspector(self, view: View, *, hidden: Signal[bool] | None = None) -> Window:
        """An inspector after the content, as in Keynote."""
    def toolbar(self, items: Sequence[ToolbarItem], *,
                style: Literal["unified", "unified_compact", "expanded", "preference"] | None = None,
                customizable: str | None = None) -> Window:
        """A toolbar of `items`."""
    def toolbar_search(self, query: Signal[str]) -> Window:
        """A search field in the toolbar, bound to `query`."""
    def hide_title(self) -> Window:
        """Hides the title in the title bar."""
    def transparent_title_bar(self) -> Window:
        """A title bar without its own background."""
    def full_size_content(self) -> Window:
        """Content under the title bar and toolbar."""
    def background(self, color: _Color) -> Window:
        """The window's background colour."""
    def panel(self, style: Literal["floating", "utility", "hud"]) -> Window:
        """Makes it a panel."""
    def no_full_screen(self) -> Window:
        """No full screen: the green button only zooms."""
    def remember_frame(self, name: str) -> Window:
        """Reopens it where the user left it."""
    def tabbing(self, tabbing: Literal["automatic", "preferred", "disallowed"], group: str | None = None) -> Window:
        """How it joins the app's other windows as tabs."""
    def on_command(self, command: str, action: _Action, enabled: Callable[[], object] | None = None) -> Window:
        """Handles the command `command` while this window is focused."""
    def on_drop_files(self, extensions: Sequence[str], action: Callable[[list[str]], object]) -> Window:
        """Files dropped on the window go to `action`."""


@final
class WindowRef:
    """One of the app's open windows."""

    title: str
    @property
    def size(self) -> tuple[float, float]:
        """The content size in points."""
    @property
    def is_open(self) -> bool:
        """Whether it's still open."""
    @property
    def is_key(self) -> bool:
        """Whether it's the key window."""
    @property
    def is_full_screen(self) -> bool:
        """Whether it's in full screen."""
    def set_size(self, width: float, height: float) -> None:
        """Resizes the content."""
    def close(self) -> None:
        """Closes it."""
    def bring_to_front(self) -> None:
        """Brings it to the front and makes it key."""
    def toggle_full_screen(self) -> None:
        """Into full screen, or out."""


@final
class SheetHandle:
    """A sheet showing a window's views."""

    @property
    def window(self) -> WindowRef:
        """The sheet's window."""
    def close(self) -> None:
        """Closes the sheet."""


@final
class App:
    """The app: its windows and menus, then `run()`, which returns when the
    app quits. `on_error(place, message)` hears of every failure where
    Ferrokit called into the app (a Python exception in a callback, an
    Objective-C exception, a panic); the app goes on."""

    def __new__(cls, name: str, on_error: Callable[[str, str], object] | None = None) -> App: ...
    def window(self, window: Window) -> App:
        """Adds a window to open at launch."""
    def settings(self, window: Window) -> App:
        """The app's Settings window (⌘,)."""
    def menu(self, title: str, items: Sequence[MenuItem]) -> App:
        """Adds a menu to the menu bar."""
    def about(self, credits: str, link: tuple[str, str] | None = None) -> App:
        """Credits for About {app}."""
    def dock_menu(self, items: Callable[[], Sequence[MenuItem]]) -> App:
        """Items for the Dock icon's menu."""
    def on_command(self, command: str, action: _Action) -> App:
        """Handles a command when nothing nearer the focus does."""
    def run(self, on_launch: _Action | None = None) -> None:
        """Shows the windows and runs until the app quits; `on_launch()` runs
        once they're on screen."""


def windows() -> list[WindowRef]:
    """The app's windows, in the order they opened."""
def focused_window() -> WindowRef | None:
    """The window commands go to."""
def open_window(window: Window | Callable[[], Window]) -> WindowRef:
    """Opens a window now and returns it."""
def open_settings() -> WindowRef | None:
    """Opens the Settings window, if the app has one."""
def set_dock_badge(badge: str | None) -> None:
    """The Dock icon's badge."""
def dock_badge() -> str | None:
    """The Dock icon's badge, if any."""


# ---- dialogs and services ----

def alert(title: str, message: str = "", buttons: Sequence[str] | None = None,
          on_response: Callable[[int], object] | None = None, *, window: WindowRef | None = None,
          destructive: int | None = None, warning: bool = False) -> None:
    """An alert as a sheet; `on_response(index)` gets the button chosen."""
def open_panel(on_done: Callable[[list[str] | None], object], *, window: WindowRef | None = None,
               extensions: Sequence[str] | None = None, multiple: bool = False, directories: bool = False,
               folder: _Path | None = None, message: str | None = None, prompt: str | None = None) -> None:
    """The Open panel as a sheet; `on_done` gets the paths, or None."""
def save_panel(name: str, on_done: Callable[[str | None], object], *, window: WindowRef | None = None,
               directory: _Path | None = None) -> None:
    """The Save panel as a sheet; `on_done` gets the path, or None."""
def sheet(window: Window | Callable[[], Window], *, parent: WindowRef | None = None,
          on_close: _Action | None = None) -> SheetHandle:
    """Shows a window's views as a sheet."""
def set_appearance(appearance: Literal["system", "light", "dark"]) -> None:
    """The app's appearance."""
def is_dark() -> bool:
    """Whether the app looks dark now."""
def open_url(url: str) -> bool:
    """Opens `url` in the app that handles it."""
def move_to_trash(path: _Path) -> str:
    """Moves `path` to the Trash; where it is now."""


# ---- work off the main thread ----

def spawn(work: Callable[[], _T], then: Callable[[_T], object]) -> None:
    """Runs `work()` on a background thread, then `then(result)` on the main
    thread, where it can set signals."""
def stream(iterable: Iterable[_T], on_item: Callable[[_T], object], on_done: _Action | None = None) -> None:
    """Pulls items from `iterable` on a background thread and calls
    `on_item(item)` on the main thread for each, then `on_done()`."""
def later(f: _Action) -> None:
    """Runs `f` on a later pass of the main run loop."""
def quit() -> None:
    """Ends the app."""


# ---- private: measurements and self-checks (see `ferrokit.testing`) ----

def _timings() -> list[tuple[str, float]]: ...
def _snapshot(dir: str) -> None: ...
def _footprint_mb() -> float: ...
def _scroll_bench(rows: int, jumps: int) -> tuple[float, float]: ...
def _failures() -> list[tuple[str, str]]: ...
def _t_check(name: str, ok: bool, note: str = "") -> None: ...
def _t_skip(name: str, why: str) -> None: ...
def _t_finish() -> None: ...
def _t_wait_until(timeout_ms: int, condition: Callable[[], object], then: Callable[[bool], object]) -> None: ...
def _t_edit(name: str, text: str, *, window: WindowRef | None = None) -> None: ...
def _t_text_of(name: str, *, window: WindowRef | None = None) -> str: ...
def _t_press(name: str, *, window: WindowRef | None = None) -> bool: ...
def _t_is_enabled(name: str, *, window: WindowRef | None = None) -> bool: ...
def _t_exists(name: str, *, window: WindowRef | None = None) -> bool: ...
def _t_labels(*, window: WindowRef | None = None) -> list[str]: ...
def _t_frame_of(name: str, *, window: WindowRef | None = None) -> tuple[float, float, float, float]: ...
def _t_focus(name: str, *, window: WindowRef | None = None) -> bool: ...
def _t_focused(*, window: WindowRef | None = None) -> str | None: ...
def _t_tab(*, window: WindowRef | None = None) -> bool: ...
def _t_selection(*, window: WindowRef | None = None) -> tuple[int, int] | None: ...
def _t_shortcut(key: str, shift: bool = False, *, window: WindowRef | None = None) -> bool: ...
def _t_press_sheet_button(title: str, *, window: WindowRef | None = None) -> bool: ...
def _t_ax_elements(*, window: WindowRef | None = None) -> list[dict[str, Any]]: ...
def _t_ax_audit(*, window: WindowRef | None = None) -> list[str]: ...
def _t_dark_views(*, window: WindowRef | None = None) -> tuple[int, int]: ...
