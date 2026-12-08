"""Types for ferrokit's native module (the Rust engine). Import from
`ferrokit`, not from here."""
from collections.abc import Callable, Iterable
from typing import Generic, Literal, Protocol, TypeVar, final

_T = TypeVar("_T")

_FontStyle = Literal[
    "large_title", "title", "title2", "title3", "headline", "subheadline",
    "body", "callout", "footnote", "caption", "monospaced",
]
_ColorName = Literal["secondary", "accent", "red", "green", "blue", "orange", "purple"]


class _ArrowStream(Protocol):
    """A data frame Ferrokit can read: Polars, pandas, pyarrow, anything
    with `__arrow_c_stream__`."""

    def __arrow_c_stream__(self, requested_schema: object | None = None) -> object: ...


_TableSource = _ArrowStream | Callable[[], _ArrowStream]
_ChartData = dict[str, float] | list[tuple[str, float]] | _ArrowStream
_Text = str | Callable[[], object]


@final
class Signal(Generic[_T]):
    """Mutable state. Reading it inside a computed view (a function passed to
    `text`, `table`, `dynamic`...) subscribes that view: it updates when the
    signal is set."""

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


@final
class View:
    """A native view. Each modifier returns a new view; a view can be placed
    once."""

    def padding(self, points: float) -> View:
        """Inset on all sides, in points."""
    def width(self, points: float) -> View:
        """A fixed width."""
    def height(self, points: float) -> View:
        """A fixed height."""
    def fill_width(self) -> View:
        """Takes all the width its container offers."""
    def font(self, style: _FontStyle) -> View:
        """The font of the text inside."""
    def color(self, name: _ColorName) -> View:
        """The colour of the text inside."""
    def on_click(self, action: Callable[[], object]) -> View:
        """Makes the whole view clickable."""


def text(content: _Text, font: _FontStyle | None = None, color: _ColorName | None = None, wrap: bool = False) -> View:
    """_Text: fixed, or a function computing it (updated in place)."""
def button(title: _Text, action: Callable[[], object]) -> View:
    """A push button."""
def text_field(value: Signal[str], placeholder: str | None = None, on_submit: Callable[[], object] | None = None) -> View:
    """A text field bound two ways to `value`."""
def search_field(value: Signal[str], placeholder: str | None = None) -> View:
    """A search field bound two ways to `value`."""
def vstack(*views: View, spacing: float | None = None) -> View:
    """Children top to bottom."""
def hstack(*views: View, spacing: float | None = None) -> View:
    """Children left to right."""
def split(*views: View, position: float | None = None) -> View:
    """Panes side by side with draggable dividers; `position` is the first
    divider's, in points."""
def spacer() -> View:
    """Flexible empty space."""
def scroll(view: View) -> View:
    """Vertically scrolling content."""
def dynamic(build: Callable[[], View]) -> View:
    """A region rebuilt from `build()` whenever the signals it reads change.
    Prefer views that update in place (`text(lambda: ...)`) where you can."""
def bar_chart(data: Callable[[], _ChartData]) -> View:
    """A bar chart of what `data()` returns, updated in place."""
def table(source: _TableSource, selection: Signal[list[int]] | None = None,
          on_activate: Callable[[int], object] | None = None) -> View:
    """A native table (`NSTableView`) of a data frame, or of a function
    returning one (re-run when the signals it reads change): millions of rows,
    sorting by any column, ⌘C, type-select and VoiceOver. Cells are read in
    Rust; Python isn't called per cell."""


def spawn(work: Callable[[], _T], then: Callable[[_T], object]) -> None:
    """Runs `work()` on a background thread, then `then(result)` on the main
    thread, where it can set signals."""
def stream(iterable: Iterable[_T], on_item: Callable[[_T], object], on_done: Callable[[], object] | None = None) -> None:
    """Pulls items from `iterable` on a background thread and calls
    `on_item(item)` on the main thread for each, then `on_done()`."""
def later(f: Callable[[], object]) -> None:
    """Runs `f` on a later pass of the main run loop."""
def quit() -> None:
    """Ends the app."""


@final
class Window:
    """A window to open when the app starts."""

    def __new__(cls, title: str, size: tuple[float, float] | None = None, view: View | None = None) -> Window: ...
    def view(self, view: View) -> Window:
        """The window's content."""
    def sidebar(self, view: View) -> Window:
        """A sidebar beside the content, as in Mail and the Finder."""
    def toolbar_search(self, query: Signal[str]) -> Window:
        """A search field in the toolbar, bound to `query`."""


@final
class App:
    """The app: its windows, then `run()`, which returns when the app quits.
    `on_error(place, message)` hears of every failure where Ferrokit called
    into the app (a Python exception in a callback, an Objective-C exception,
    a panic); the app goes on."""

    def __new__(cls, name: str, on_error: Callable[[str, str], object] | None = None) -> App: ...
    def window(self, window: Window) -> App:
        """Adds a window to open at launch."""
    def run(self, on_launch: Callable[[], object] | None = None) -> None:
        """Shows the windows and runs until the app quits; `on_launch()` runs
        once they're on screen."""


def _timings() -> list[tuple[str, float]]: ...
def _snapshot(dir: str) -> None: ...
def _footprint_mb() -> float: ...
def _scroll_bench(rows: int, jumps: int) -> tuple[float, float]: ...
def _failures() -> list[tuple[str, str]]: ...
