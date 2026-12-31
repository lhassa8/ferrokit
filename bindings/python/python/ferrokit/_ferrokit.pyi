"""Types for ferrokit's native module (the Rust engine). Import from
`ferrokit`, not from here."""
import datetime
import os
from collections.abc import Callable, Iterable, Mapping, Sequence
from typing import Any, Generic, Literal, Protocol, TypedDict, TypeVar, final

_T = TypeVar("_T")
_S = TypeVar("_S")

_FontStyle = Literal[
    "large_title", "title", "title2", "title3", "headline", "subheadline",
    "body", "callout", "footnote", "caption", "caption2", "monospaced",
]
# A text style or a size in points, optionally with words after it
# ("body bold", "13 monospaced digits"): see `View.font`.
_Font = _FontStyle | str | float | tuple[str, float] | tuple[str, float, str]  # (name, size[, words])
_ColorName = Literal[
    "primary", "secondary", "tertiary", "quaternary",
    "fill", "secondary_fill", "tertiary_fill", "quaternary_fill",
    "accent", "link", "red", "orange", "yellow", "green", "mint", "teal",
    "cyan", "blue", "indigo", "purple", "pink", "brown",
    "background", "window_background", "control_background", "separator", "clear",
]
# A name (following Dark Mode), "#rrggbb" or "#rrggbbaa", or an (r, g, b) or
# (r, g, b, a) tuple of 0–1 components.
_Color = _ColorName | str | tuple[float, float, float] | tuple[float, float, float, float] | tuple[str, float]  # (colour, opacity)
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


_TableSource = _ArrowStream | Signal[Any] | Callable[[], _ArrowStream]
_ChartData = dict[str, float] | list[tuple[str, float]] | _ArrowStream
# Options for `picker` and `segmented`: (title, value) pairs, {title: value},
# or strings (each its own value).
_Edge = Literal["below", "above", "leading", "trailing"]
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
    def peek(self) -> _T:
        """The value, without subscribing: an effect or view reading it this
        way doesn't re-run when it changes."""


@final
class Computed(Generic[_T]):
    """A value computed from signals, once per change, however many views
    read it."""

    def get(self) -> _T:
        """The value (subscribing the view or effect computing now)."""
    def peek(self) -> _T:
        """The value, without subscribing (see `Signal.peek`)."""
    def __call__(self) -> _T:
        """The same as `get()`, so it can be passed where a function is
        expected (`table(rows)`)."""


def computed(f: Callable[[], _T]) -> Computed[_T]:
    """A value computed by `f` from signals; usable as a decorator."""
def batch(f: Callable[[], _T]) -> _T:
    """Runs `f`; signals set inside update the views once, at the end."""
def untrack(f: Callable[[], _T]) -> _T:
    """Runs `f` without subscribing to the signals it reads: the effect or
    view running it doesn't re-run when they change."""
def stored(key: str, default: _T) -> Signal[_T]:
    """A Signal holding the user-defaults value under `key` (or `default`
    until one is set); every change is written back. The default's type
    (bool, int, float or str) is the value's."""
def remove_stored(key: str) -> None:
    """Removes the user-defaults value under `key`."""
def read_stored(key: str, type: type[_T]) -> _T | None:
    """The user-defaults value under `key`, read as `type` (bool, int,
    float or str), or None: for values kept per document or per item."""
def write_stored(key: str, value: bool | int | float | str) -> None:
    """Writes `value` under `key` in user defaults now."""
def undoable(title: str, apply: _Action, revert: _Action, *, window: WindowRef | None = None) -> None:
    """Runs `apply()` now and records `revert` under `title` in the front
    window's undo history (⌘Z), or in `window`'s (one per document window)."""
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
        "italic", "monospaced", "digits" (e.g. "body monospaced"). A font
        by name is a tuple: ("Avenir Next", 14), ("Georgia", 15, "bold")."""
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
    def shadow(self, shadow: Literal["soft", "floating"] | Shadow) -> View:
        """A drop shadow: "soft", "floating" or a `Shadow`."""
    def material(self, material: str) -> View:
        """A system material behind the view: "sidebar", "header",
        "titlebar", "menu", "popover", "hud", "sheet", "window", "content",
        "under_window", "under_page", "selection" or "tooltip"."""
    def glass(self, glass: Literal["regular", "clear"] | _Color | None = None) -> View:
        """Liquid Glass behind the view (macOS 26; a material before):
        "regular", "clear", or a colour to tint it."""
    def transition(self, transition: str) -> View:
        """How the view comes and goes in an `animated` change: "fade",
        "slide" or "slide:leading" (below, above, leading, trailing)."""
    def matched_geometry(self, id: str) -> View:
        """Views with the same id morph into each other in an `animated` change."""
    def hover_highlight(self, color: _Color) -> View:
        """A background of `color` while the pointer is over the view."""
    def popover(self, shown: Signal[bool], content: Callable[[], View], *, edge: _Edge = "below") -> View:
        """A popover with `content()` anchored to the view while `shown`."""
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
    def focused_value(self, name: str, value: object) -> View:
        """Publishes `value` under `name` while the focus is inside, for
        `focused_value(name)`."""


_Children = View | list[View]


def text(content: _Text, *, font: _Font | None = None, color: _Color | Callable[[], _Color] | None = None,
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
_ColumnKind = Literal["text", "number", "check", "progress", "date"]
class _CellStyle(TypedDict, total=False):
    """A cell's look, from a column's `style(row)`: every key optional."""
    color: _Color
    background: _Color
    italic: bool
    strikethrough: bool


@final
class Column:
    """A table column's settings, made by `column`."""


def column(name: str, title: str | None = None, *, kind: _ColumnKind | None = None, width: float | None = None,
           min_width: float | None = None, decimals: int | None = None, grouped: bool | None = None,
           fit: bool | None = None,
           editable: bool = False, sortable: bool = True, with_time: bool | None = None, short_dates: bool = True,
           none_text: str | None = None, style: Callable[[int], _CellStyle | None] | None = None,
           icon: Callable[[int], str | None] | None = None, icon_action: str | None = None) -> Column:
    """How `table` shows the data's column `name`: its title, kind (from the
    data's type by default: numbers right-aligned, booleans as checkboxes,
    dates), width, decimals, `grouped` digits as the user's region writes
    them (1,234,567; on for floats by default, off for whole numbers, as ids
    and years would read 2,026), whether cells are editable. `style(row)` and
    `icon(row)` (an SF Symbol) style a row's cell. With `icon_action` (what
    VoiceOver says for it, "Open"), the icon is a button that calls the
    table's `on_icon_click(row, column)` instead of selecting the row."""
def table(source: _TableSource, selection: Signal[list[int]] | None = None,
          *, on_activate: Callable[[int], object] | None = None, columns: Sequence[Column] | None = None,
          on_select: Callable[[list[int]], object] | None = None,
          on_sort: Callable[[str, bool], object] | None = None, sort_in_place: bool = True,
          on_edit: Callable[[int, str, str], object] | None = None,
          on_toggle: Callable[[int, str, bool], object] | None = None,
          row_menu: Mapping[str, Callable[[int], object]] | Sequence[tuple[str, Callable[[int], object]]] | None = None,
          on_delete: Callable[[list[int]], object] | None = None,
          on_space: Callable[[list[int]], object] | None = None, row_drag: bool = False,
          reorderable: Callable[[list[int], int], object] | None = None,
          on_files_dropped: Callable[[list[str], int], object] | None = None,
          extensions: Sequence[str] | None = None, on_paste: Callable[[str], object] | None = None,
          group_by: Callable[[int], object] | None = None, alternating_rows: bool = True,
          column_lines: bool = False, cell_spacing: float | None = None,
          on_columns_changed: Callable[[list[tuple[str, float]]], object] | None = None,
          cell_focus: Signal[str | None] | None = None,
          on_icon_click: Callable[[int, str], object] | None = None,
          on_urls_dropped: Callable[[list[str], int | None], object] | None = None) -> View:
    """A native table (`NSTableView`) of a data frame, a Signal holding one,
    or a function returning one (re-run when the signals it reads change):
    millions of rows, sorting by any column, ⌘C, type-select and VoiceOver.
    Cells are read in Rust; Python isn't called per cell. Rows passed to
    callbacks are the data's row numbers, whatever the sort. `columns`
    picks and sets up columns; `sort_in_place=False` with `on_sort` sorts
    elsewhere (in a database); `on_edit(row, column, text)` hears edited
    cells; `row_menu` is the rows' context menu. `cell_focus` focuses one
    column, as a spreadsheet does (the column's name, both ways; ← and →
    move it); `on_urls_dropped(urls, before)` takes web links dragged from
    a browser."""


# ---- outlines, sidebars, collections ----

@final
class Node:
    """An item with children, for `outline` and `sidebar`."""


def node(item: object, children: Sequence[object] | None = None) -> Node:
    """An item and its children (items or nodes)."""
def outline(items: Callable[[], Sequence[object]], title: Callable[[Any], str] | None = None, *,
            key: Callable[[Any], object] | None = None, selection: Signal[Any] | None = None,
            icon: Callable[[Any], str | None] | None = None, icon_color: Callable[[Any], _Color | None] | None = None,
            badge: Callable[[Any], str | None] | None = None,
            columns: Sequence[tuple[str, float, Callable[[Any], object]]] | None = None,
            number_columns: Sequence[tuple[str, float, Callable[[Any], object]]] | None = None,
            expanded: bool = False, on_activate: Callable[[Any], object] | None = None,
            has_children: Callable[[Any], bool] | None = None,
            load_children: Callable[[Any], object] | None = None,
            transparent: bool = False) -> View:
    """A tree (`NSOutlineView`): `items()` returns items and `node`s.
    `selection` holds the selected item's key (the item itself by default)
    or None; `title`, `icon` (an SF Symbol) and `badge` describe an item;
    `columns` are (title, width, value(item)) beside the tree."""
def sidebar(sections: Callable[[], Sequence[Node]], title: Callable[[Any], str] | None = None, *,
            key: Callable[[Any], object] | None = None, selection: Signal[Any] | None = None,
            icon: Callable[[Any], str | None] | None = None, icon_color: Callable[[Any], _Color | None] | None = None,
            badge: Callable[[Any], str | None] | None = None,
            on_activate: Callable[[Any], object] | None = None) -> View:
    """A Mac sidebar (a source list, as in Mail and the Finder):
    `sections()` returns `node(heading, items)`s. Options as for `outline`;
    a heading shows its own text, and `title`, `icon` and `badge` see only
    the items."""
def collection(items: Callable[[], Sequence[_T]], title: Callable[[_T], str] | None = None, *,
               subtitle: Callable[[_T], str | None] | None = None, symbol: Callable[[_T], str | None] | None = None,
               file: Callable[[_T], _Path | None] | None = None, swatch: Callable[[_T], _Color | None] | None = None,
               key: Callable[[_T], object] | None = None, item_size: tuple[float, float] | None = None,
               selection: Signal[list[Any]] | None = None, multiple: bool = False,
               on_activate: Callable[[_T], object] | None = None) -> View:
    """A grid of tiles (`NSCollectionView`): a symbol, a file's thumbnail or
    a colour swatch, a title and subtitle per item; `selection` holds the
    selected items' keys."""


# ---- filters ----

_FilterOp = Literal["contains", "begins_with", "ends_with", "is", "is_not", "==", "!=", "<", ">", "<=", ">="]
_FilterRule = tuple[str, _FilterOp, object]


@final
class Filter:
    """Rules a row must pass, as a filter editor makes them."""

    def __new__(cls, rules: Sequence[_FilterRule | Filter] | None = None,
                combine: Literal["all", "any", "none"] = "all") -> Filter: ...
    @property
    def rules(self) -> list[_FilterRule | Filter]:
        """The rules: (key, op, value) tuples, and Filters for groups."""
    @property
    def combine(self) -> Literal["all", "any", "none"]:
        """How the rules combine."""
    @property
    def is_empty(self) -> bool:
        """Whether it has no rules (every row passes)."""
    def matches(self, row: Mapping[str, object] | Callable[[str], object]) -> bool:
        """Whether `row` passes: a mapping from field keys to values, or a
        function from a key to its value."""
    def to_sql(self) -> str:
        """The filter as a SQL condition (for a WHERE)."""


@final
class FilterField:
    """A field the filter editor offers, made by `filter_field`."""


def filter_field(key: str, title: str | None = None,
                 kind: Literal["text", "number"] | Sequence[str] | None = None) -> FilterField:
    """A field the filter editor offers: its key, title, and kind ("text",
    "number", or a list of choices)."""
def filter_editor(value: Signal[Filter], fields: Sequence[FilterField]) -> View:
    """AppKit's filter builder (`NSPredicateEditor`, as Mail's rules use),
    bound two ways to `value`."""


# ---- text, clipboard ----

@final
class TextStyle:
    """How a run of text looks: what it leaves unset stays the editor's own."""

    def __new__(cls, color: _Color | None = None, *, background: _Color | None = None, bold: bool = False,
                italic: bool = False, underline: bool = False) -> TextStyle: ...
    @property
    def color(self) -> str | None:
        """The text colour as "#rrggbb", or None."""
    @property
    def background(self) -> str | None:
        """The background as "#rrggbb", or None."""
    @property
    def bold(self) -> bool: ...
    @property
    def italic(self) -> bool: ...
    @property
    def underline(self) -> bool: ...


_Run = tuple[int, int, TextStyle]


@final
class Syntax:
    """How to colour a language; each method returns a new Syntax."""

    def __new__(cls) -> Syntax: ...
    @staticmethod
    def sql() -> Syntax:
        """SQL (SQLite's dialect)."""
    @staticmethod
    def rust() -> Syntax:
        """Rust."""
    def keywords(self, words: Sequence[str], style: TextStyle) -> Syntax:
        """Words shown in `style`."""
    def ignore_case(self) -> Syntax:
        """Keywords match in any case (call before `keywords`)."""
    def strings(self, quotes: str, style: TextStyle) -> Syntax:
        """String literals opened by each character of `quotes`."""
    def escape(self, escape: str) -> Syntax:
        """Inside strings, `escape` makes the next character literal."""
    def doubled_quotes(self) -> Syntax:
        """Inside strings, a doubled quote is a literal quote."""
    def quoted_identifiers(self, pairs: Sequence[tuple[str, str]]) -> Syntax:
        """Quoted identifiers, left unstyled."""
    def line_comment(self, prefix: str, style: TextStyle) -> Syntax:
        """Comments from `prefix` to the end of the line."""
    def block_comment(self, open: str, close: str, style: TextStyle) -> Syntax:
        """Comments from `open` to `close`."""
    def numbers(self, style: TextStyle) -> Syntax:
        """Numbers."""
    def highlight(self, text: str) -> list[_Run]:
        """The styled runs of `text`: (start, end, TextStyle), string indices."""


def text_editor(value: Signal[str] | None = None, *, rtf: Signal[bytes] | None = None, editable: _Bool | None = None,
                on_change: Callable[[str], object] | None = None,
                on_selection: Callable[[int, int], object] | None = None,
                on_composition: Callable[[str | None], object] | None = None, code: bool = False,
                syntax: Literal["sql", "rust"] | Syntax | None = None,
                highlight: Callable[[str], Iterable[_Run]] | None = None, rich: bool = False, ruler: bool = False,
                format_bar: bool = False, shared_undo: bool = False,
                complete: Callable[[str, int], tuple[int, Sequence[str]] | None] | None = None,
                font: str | float | None = None) -> View:
    """A native text editor (`NSTextView`): plain text bound to `value`, or
    rich text's RTF bound to `rtf`. Offsets are string indices.
    `on_composition(text)` hears an input method's marked text while it
    composes (Japanese, Chinese), and `None` when it stops."""


@final
class Clipboard:
    """A pasteboard: the system's, or one of the app's own."""

    @staticmethod
    def general() -> Clipboard:
        """The system clipboard."""
    @staticmethod
    def private() -> Clipboard:
        """A new pasteboard of the app's own."""
    def set_text(self, text: str) -> None: ...
    def text(self) -> str | None: ...
    def set_png(self, png: bytes) -> None: ...
    def png(self) -> bytes | None: ...
    def set_files(self, paths: Sequence[_Path]) -> None: ...
    def files(self) -> list[str]: ...
    def clear(self) -> None: ...
    def set(self, item: _DragItem | None) -> None:
        """Puts `item` on it, as a drag would carry it: text, a PNG, a path,
        or a promised file `(name, write)`, written now into the temporary
        folder. `None` empties it."""


# ---- charts ----

_Format = int | Literal["number", "percent", "date", "datetime"] | str  # or "currency:USD"
class _Rule(TypedDict, total=False):
    """A chart's reference line: "y" (across) or "x" (down), one of the two,
    with an optional "label" and "color"."""
    y: float
    x: float
    label: str
    color: _Color
_Points = Sequence[tuple[float, float]] | Mapping[float, float]
_Series = Mapping[str, _Points] | Sequence[tuple[str, _Points] | tuple[str, _Points, _Color]]


def bar_chart(data: Callable[[], _ChartData], *, value_format: _Format | None = None, x_format: _Format | None = None, colors: Sequence[_Color] | None = None, rules: Sequence[_Rule] | None = None, selection: Signal[int | None] | None = None, x_selection: Signal[float | None] | None = None, x_range: Signal[tuple[float, float] | None] | None = None, zoomable: bool = False, legend: bool = True, min_size: tuple[float, float] | None = None, exportable: str | None = None) -> View:
    """A bar chart: `data()` returns {label: value}, (label, value) pairs or
    a two-column frame. Every chart takes `value_format` and `x_format` (an
    int for decimals, "number", "percent", "date", "datetime",
    "currency:USD"), `colors`, `rules` ({"y": 2, "label": ...}), `selection`
    (the picked bar or point), `x_selection`, `x_range` and `zoomable`,
    `legend`, `min_size`, and `exportable` (a file name for the context menu's Export)."""
def pie_chart(data: Callable[[], _ChartData], *, value_format: _Format | None = None, x_format: _Format | None = None, colors: Sequence[_Color] | None = None, rules: Sequence[_Rule] | None = None, selection: Signal[int | None] | None = None, x_selection: Signal[float | None] | None = None, x_range: Signal[tuple[float, float] | None] | None = None, zoomable: bool = False, legend: bool = True, min_size: tuple[float, float] | None = None, exportable: str | None = None, donut: bool = False) -> View:
    """Shares of a whole; `donut` makes a ring."""
def line_chart(data: Callable[[], _Series], *, value_format: _Format | None = None, x_format: _Format | None = None, colors: Sequence[_Color] | None = None, rules: Sequence[_Rule] | None = None, selection: Signal[int | None] | None = None, x_selection: Signal[float | None] | None = None, x_range: Signal[tuple[float, float] | None] | None = None, zoomable: bool = False, legend: bool = True, min_size: tuple[float, float] | None = None, exportable: str | None = None) -> View:
    """Lines: {name: points} or (name, points[, colour]) series."""
def area_chart(data: Callable[[], _Series], *, value_format: _Format | None = None, x_format: _Format | None = None, colors: Sequence[_Color] | None = None, rules: Sequence[_Rule] | None = None, selection: Signal[int | None] | None = None, x_selection: Signal[float | None] | None = None, x_range: Signal[tuple[float, float] | None] | None = None, zoomable: bool = False, legend: bool = True, min_size: tuple[float, float] | None = None, exportable: str | None = None) -> View:
    """Lines filled down to zero."""
def scatter_chart(data: Callable[[], _Series], *, value_format: _Format | None = None, x_format: _Format | None = None, colors: Sequence[_Color] | None = None, rules: Sequence[_Rule] | None = None, selection: Signal[int | None] | None = None, x_selection: Signal[float | None] | None = None, x_range: Signal[tuple[float, float] | None] | None = None, zoomable: bool = False, legend: bool = True, min_size: tuple[float, float] | None = None, exportable: str | None = None) -> View:
    """Points."""
def histogram(data: Callable[[], Sequence[float]], *, value_format: _Format | None = None, x_format: _Format | None = None, colors: Sequence[_Color] | None = None, rules: Sequence[_Rule] | None = None, selection: Signal[int | None] | None = None, x_selection: Signal[float | None] | None = None, x_range: Signal[tuple[float, float] | None] | None = None, zoomable: bool = False, legend: bool = True, min_size: tuple[float, float] | None = None, exportable: str | None = None, bins: int | None = None) -> View:
    """How values spread, in `bins` bins."""
def sparkline(data: Callable[[], Sequence[float]], *, value_format: _Format | None = None, x_format: _Format | None = None, colors: Sequence[_Color] | None = None, rules: Sequence[_Rule] | None = None, selection: Signal[int | None] | None = None, x_selection: Signal[float | None] | None = None, x_range: Signal[tuple[float, float] | None] | None = None, zoomable: bool = False, legend: bool = True, min_size: tuple[float, float] | None = None, exportable: str | None = None) -> View:
    """A small line without axes."""
def heatmap(data: Callable[[], Sequence[tuple[str, str, float]]], *, value_format: _Format | None = None, x_format: _Format | None = None, colors: Sequence[_Color] | None = None, rules: Sequence[_Rule] | None = None, selection: Signal[int | None] | None = None, x_selection: Signal[float | None] | None = None, x_range: Signal[tuple[float, float] | None] | None = None, zoomable: bool = False, legend: bool = True, min_size: tuple[float, float] | None = None, exportable: str | None = None) -> View:
    """(row, column, value) cells, coloured by value."""
def stacked_bar_chart(data: Callable[[], Mapping[str, Sequence[float]] | Sequence[tuple[str, Sequence[float]]]], *, value_format: _Format | None = None, x_format: _Format | None = None, colors: Sequence[_Color] | None = None, rules: Sequence[_Rule] | None = None, selection: Signal[int | None] | None = None, x_selection: Signal[float | None] | None = None, x_range: Signal[tuple[float, float] | None] | None = None, zoomable: bool = False, legend: bool = True, min_size: tuple[float, float] | None = None, exportable: str | None = None, series_names: Sequence[str] | None = None, side_by_side: bool = False) -> View:
    """Bars of several series each, stacked (or side by side, `grouped`)."""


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
               on_commit: _Action | None = None, on_arrows: Callable[[int], object] | None = None) -> View:
    """A text field bound two ways to `value`; `on_arrows(-1 | 1)` takes ↑
    and ↓ while typing (a field filtering a list moves its selection)."""
def secure_field(value: Signal[str], placeholder: str | None = None, *, on_submit: _Action | None = None,
                 on_commit: _Action | None = None) -> View:
    """A password field bound two ways to `value`."""
def search_field(value: Signal[str], placeholder: str | None = None, *, on_submit: _Action | None = None,
                 on_arrows: Callable[[int], object] | None = None) -> View:
    """A search field bound two ways to `value`; `on_arrows` as for
    `text_field`."""
def combo_box(value: Signal[str], suggestions: Sequence[str] | Callable[[], Sequence[str]], *,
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
def segmented(value: Signal[_T], options: _Options[_T] | Callable[[], _Options[_T]]) -> View:
    """A segmented control choosing `value` from `options`, or from a
    function returning them (re-read when the signals it reads change)."""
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
_SymbolEffect = Literal["bounce", "pulse", "variable_color", "scale", "wiggle", "rotate", "breathe"]

def image(symbol: str | None = None, *, file: _Path | None = None, data: bytes | None = None,
          description: str | None = None, size: float | None = None, weight: _Weight | None = None,
          color: _Color | None = None, hierarchical: _Color | None = None, palette: Sequence[_Color] | None = None,
          multicolor: bool = False, fill: bool = False, corner_radius: float | None = None,
          effect: _SymbolEffect | None = None, effect_while: _Bool | None = None,
          effect_on: Callable[[], object] | None = None) -> View:
    """An SF Symbol, or a picture from a file or bytes; a symbol's colours
    (`color`, `hierarchical`, `palette`, `multicolor`) and its effect, while
    `effect_while` is true or once each time `effect_on()` changes."""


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
    """A menu command; `key` is a ⌘ shortcut: a letter ("n" ⌘N, "N" ⇧⌘N) or a
    key's character ("\\r" ⌘↩, "\\x08" ⌘⌫, "\\x7f" ⌘⌦, "\\x1b" ⌘⎋,
    "\\uf700"–"\\uf703" ⌘↑ ↓ ← →); `modifiers` add shift, option or control."""
def menu_command(title: _Text, command: str, *, key: str | None = None,
                 modifiers: Sequence[_Modifier] | None = None) -> MenuItem:
    """A menu item performing a command on whatever has focus; `key` as for
    `menu_item`."""
def menu_separator() -> MenuItem:
    """A separator line."""
def submenu(title: str, items: Sequence[MenuItem]) -> MenuItem:
    """A submenu."""
def dynamic_submenu(title: str, items: Callable[[], Sequence[MenuItem]]) -> MenuItem:
    """A submenu built each time it opens."""
def perform(command: str, *, window: WindowRef | None = None) -> bool:
    """Runs the command `command` in the focused window, or as if `window`
    were focused; False if nothing handles it."""
def can_perform(command: str, *, window: WindowRef | None = None) -> bool:
    """Whether `perform(command, window=window)` would run something."""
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
    def on_files_dropped(self, extensions: Sequence[str], action: Callable[[list[str]], object]) -> Window:
        """Files dropped on the window go to `action`: those with one of
        `extensions`, or any file if it's empty."""
    def on_drop_files(self, extensions: Sequence[str], action: Callable[[list[str]], object]) -> Window:
        """Deprecated: `on_files_dropped`."""


@final
class WindowRef:
    """One of the app's open windows."""

    title: str
    """The title; set it to change the title bar."""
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
    def menu_bar_extra(self, extra: MenuBarExtra) -> App:
        """Adds an item to the right side of the menu bar."""
    def menu_bar_only(self) -> App:
        """No Dock icon or main menu: the app is only its menu-bar extras
        (and any windows it opens)."""
    def settings(self, window: Window) -> App:
        """The app's Settings window (⌘,)."""
    def menu(self, title: str, items: Sequence[MenuItem]) -> App:
        """Adds a menu to the menu bar."""
    def about(self, credits: str, link: tuple[str, str] | None = None) -> App:
        """Credits for About {app}."""
    def dock_menu(self, items: Callable[[], Sequence[MenuItem]]) -> App:
        """Items for the Dock icon's menu."""
    def documents(self, kind: DocumentType) -> App:
        """Makes this a document app for `kind`."""
    def welcome(self, make: Callable[[], Window]) -> App:
        """A welcome window shown at launch instead of an untitled document."""
    def on_command(self, command: str, action: _Action) -> App:
        """Handles a command when nothing nearer the focus does."""
    def translations(self, tables: Mapping[str, str] | _Path) -> App:
        """The app's translations: {language: a `.strings` table's text}
        (`"Save" = "Sichern";`), or a folder of `<language>.strings` files.
        They name the languages the app speaks; `t` uses the first of the
        user's preferred languages it has. Added at once, so `t` translates
        before `run()` too. Declare them in `[tool.ferrokit] languages` for
        the bundle."""
    def on_appearance_change(self, action: _Action) -> App:
        """Calls `action()` when Dark Mode or the accent colour changes (the
        user's setting, or `set_appearance`). Native views follow by
        themselves; this is for what the app draws or picks itself. Read
        `is_dark()` and `system_colors()` there."""
    def on_open_url(self, action: Callable[[str], object]) -> App:
        """Links in the app's own URL schemes (`[tool.ferrokit] url-schemes`):
        `action(url)` gets each one opened while the app runs or that launched
        it (`myapp://open?id=3`), after its windows are up. macOS sends links
        only to the bundled app. The link comes percent-encoded, scheme first;
        anyone can send one, so read it as untrusted input."""
    def crash_reports(self, handler: Callable[[CrashReport], object]) -> App:
        """Crash reports: from now on an exception nothing caught (outside
        Ferrokit's callbacks, which `on_error` hears about) on any thread, a
        panic in Ferrokit, or a hard crash in native code writes a report in
        `~/Library/Logs/<app>/Crashes` (`FERROKIT_CRASH_DIR` if set). At the
        next launch, once the windows are up, `handler(report)` gets each
        report not yet marked sent."""
    def run(self, on_launch: _Action | None = None) -> None:
        """Shows the windows and runs until the app quits; `on_launch()` runs
        once they're on screen."""


def windows() -> list[WindowRef]:
    """The app's windows, in the order they opened."""
def focused_window() -> WindowRef | None:
    """The window commands go to."""
def open_window(window: Window | Callable[[], Window]) -> WindowRef:
    """Opens a window now and returns it."""
def open_tab(beside: WindowRef, window: Window) -> WindowRef:
    """Opens `window` as a new tab of `beside`."""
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


# ---- translations and the user's locale ----

def t(key: str, **args: object) -> str:
    """`key` (the English text) translated into the app's language, or `key`
    itself. `{name}` placeholders are filled from the keyword arguments
    (`t("Open “{file}”", file=name)`), in whatever order the translation
    puts them."""
def t_plural(n: int, one: str, other: str) -> str:
    """A count in the app's language: `t_plural(n, "{n} row", "{n} rows")`.
    A table keys every form by the English plural: `"{n} rows#one"`,
    `"{n} rows#few"`, `"{n} rows#many"`, and `"{n} rows"` (or
    `"{n} rows#other"`) for the rest. `{n}` is the number as the user's
    region writes it."""
def language() -> str:
    """The language the app's strings are in: "de", "pt-BR"…, or "en"."""
def is_right_to_left() -> bool:
    """Whether the app lays out right to left (Arabic, Hebrew, Persian or
    Urdu): Ferrokit mirrors its layout then, as AppKit does."""
def set_language(language: str | None = None) -> None:
    """Uses `language` instead of the user's choice, or the user's again with
    None: for checks and in-app language pickers. Strings already shown stay
    as they are."""
def plural_category(language: str, n: int) -> Literal["one", "few", "many", "other"]:
    """The plural category of `n` in `language` (CLDR's rules for integers)."""
def parse_strings(text: str) -> dict[str, str]:
    """Parses a `.strings` table (`"key" = "value";`) into a dict."""
def format_number(value: float, decimals: int = 0, locale: str | None = None) -> str:
    """`value` with `decimals` decimals, grouped and pointed as the user's
    region writes numbers (1,234.5; 1.234,5 in Germany), or as `locale`
    ("de_DE") does."""
def format_date(when: datetime.datetime | float, template: str) -> str:
    """`when` (a datetime, or seconds since 1970; a naive datetime is local
    time) as the user's locale writes the date format `template`:
    "EEEEdMMMM" is "Friday, 31 October" in English and "Freitag, 31.
    Oktober" in German; also "MMMd", "yMMM", "EEE", "jm"."""
def local_day(when: datetime.datetime | float) -> int:
    """The calendar day `seconds` since 1970 falls on in the user's time zone,
    in days from 1 January 1970: a key for "done today" and streaks that
    stays right through daylight saving."""
def local_day_start(day: int) -> float:
    """Local midnight at the start of `day` (a `local_day`), in seconds since 1970."""
def today() -> int:
    """Today, as a `local_day`."""
def weekday(day: int) -> int:
    """The weekday of a `local_day`: 0 for Monday to 6 for Sunday."""


# ---- work off the main thread ----

def spawn(work: Callable[[], _T], on_done: Callable[[_T], object]) -> None:
    """Runs `work()` on a background thread, then `on_done(result)` on the
    main thread, where it can set signals."""
@final
class Stream:
    """A running `stream`."""

    def cancel(self) -> None:
        """Stops it: no more items reach `on_item`, `on_done` doesn't run, and
        the generator is closed once the item it's computing is ready."""
    @property
    def is_cancelled(self) -> bool:
        """Whether `cancel()` was called."""
    @property
    def is_finished(self) -> bool:
        """Whether the generator is done (exhausted, failed or closed)."""
    @property
    def cancelled(self) -> bool:
        """Deprecated: `is_cancelled`."""
    @property
    def finished(self) -> bool:
        """Deprecated: `is_finished`."""


def stream(iterable: Iterable[_T], on_item: Callable[[_T], object], on_done: _Action | None = None) -> Stream:
    """Pulls items from `iterable` on a background thread and calls
    `on_item(item)` on the main thread for each, then `on_done()`; returns a
    `Stream` whose `cancel()` stops it."""


@final
class Reporter:
    """What `spawn_with_progress`'s work reports how far it is through."""

    def report(self, fraction: float) -> None:
        """How far the job is, 0 to 1 (cheap to call often)."""


def spawn_with_progress(progress: Signal[float | None], work: Callable[[Reporter], _T],
                        on_done: Callable[[_T], object]) -> None:
    """`spawn` for a long job: `progress` reads 0.0 at once, the fractions
    `work` reports, and None once it's done, just before `on_done(result)`."""


@final
class Cancel:
    """Tells a resource's load whether its result is still wanted."""

    def is_cancelled(self) -> bool:
        """Whether a newer load replaced this one."""


@final
class Resource(Generic[_T]):
    """A value loaded on a background thread: `fetch(source(), cancel)`, again
    whenever the signals `source` reads change; only the newest result shows."""

    def __new__(cls, source: Callable[[], _S], fetch: Callable[[_S, Cancel], _T]) -> Resource[_T]: ...
    def get(self) -> _T | None:
        """The latest loaded value (subscribing); None before the first."""
    def peek(self) -> _T | None:
        """The latest value, without subscribing."""
    def is_loading(self) -> bool:
        """Whether a load is running (subscribing)."""
    def loading(self) -> bool:
        """Deprecated: `is_loading()`."""
    def error(self) -> str | None:
        """The latest finished load's error text, if it failed."""
    def refetch(self) -> None:
        """Loads again with the same inputs."""
def later(f: _Action) -> None:
    """Runs `f` on a later pass of the main run loop."""
def quit() -> None:
    """Ends the app."""


# ---- private: measurements and self-checks (see `ferrokit.testing`) ----

def _timings() -> list[tuple[str, float]]: ...
def _record_failure(place: str, message: str) -> None: ...
def _snapshot(dir: str) -> None: ...
def _footprint_mb() -> float: ...
def _t_open_urls(urls: Sequence[str]) -> bool: ...
def _pending_crash_reports(folder: str) -> list[CrashReport]: ...
def _remove_at_exit(path: str) -> None: ...
def _scroll_bench(rows: int, jumps: int, *, index: int = 0, window: WindowRef | None = None) -> tuple[float, float]: ...
def _failures() -> list[tuple[str, str]]: ...
def _kept_effects() -> int: ...
def _updates_available() -> bool: ...
def _updates_check() -> None: ...
def _updates_check_in_background() -> None: ...
def _updates_can_check() -> bool: ...
def _updates_automatic_checks() -> bool: ...
def _updates_set_automatic_checks(on: bool) -> None: ...
def _updates_automatic_downloads() -> bool: ...
def _updates_set_automatic_downloads(on: bool) -> None: ...
def _updates_last_check() -> float | None: ...
def _updates_on_event(f: Callable[[str, str], object]) -> None: ...
def _t_check(name: str, ok: bool, note: str = "") -> None: ...
def _t_skip(name: str, why: str) -> None: ...
def _t_finish() -> None: ...
def _t_wait_until(timeout_ms: int, condition: Callable[[], object], then: Callable[[bool], object]) -> None: ...
def _t_soak(actions: list[tuple[str, int, Callable[[Any], object]]], minutes: float | None = None, interval_ms: int | None = None, seed: int | None = None) -> None: ...
def _t_edit(name: str, text: str, *, window: WindowRef | None = None) -> None: ...
def _t_compose(name: str, marked: str, commit: str, *, window: WindowRef | None = None) -> None: ...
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
def _t_light_views(*, window: WindowRef | None = None) -> list[str]: ...
def _t_table_rows(*, index: int = 0, window: WindowRef | None = None) -> int: ...
def _t_table_columns(*, index: int = 0, window: WindowRef | None = None) -> list[str]: ...
def _t_table_row(position: int, *, index: int = 0, window: WindowRef | None = None) -> list[str]: ...
def _t_table_selection(*, index: int = 0, window: WindowRef | None = None) -> list[int]: ...
def _t_table_sort(column: str, ascending: bool = True, *, index: int = 0, window: WindowRef | None = None) -> None: ...
def _t_table_select(positions: Sequence[int], *, index: int = 0, window: WindowRef | None = None) -> None: ...
def _t_table_key(name: str, *, index: int = 0, window: WindowRef | None = None) -> None: ...
def _t_table_edit(position: int, column: str, text: str, *, finish: bool = True, index: int = 0, window: WindowRef | None = None) -> bool: ...
def _t_table_menu(position: int, title: str, *, index: int = 0, window: WindowRef | None = None) -> bool: ...
def _t_table_icon_click(position: int, column: str, *, index: int = 0, window: WindowRef | None = None) -> bool: ...
def _t_table_drop_urls(urls: list[str], position: int, *, index: int = 0, window: WindowRef | None = None) -> bool: ...
def _t_table_focused_column(*, index: int = 0, window: WindowRef | None = None) -> str | None: ...
def _t_outline_select(name: str, *, index: int = 0, window: WindowRef | None = None) -> bool: ...
def _t_outline_selected(*, index: int = 0, window: WindowRef | None = None) -> str | None: ...
def _t_sheet_window(*, window: WindowRef | None = None) -> WindowRef | None: ...
def _t_type_text(text: str, *, name: str | None = None, window: WindowRef | None = None) -> None: ...
def _t_undo(*, name: str | None = None, window: WindowRef | None = None) -> None: ...
def _t_menu_titles(path: Sequence[str]) -> list[str]: ...
def _t_sheet_buttons(*, window: WindowRef | None = None) -> list[str]: ...
def _t_perform_close(*, window: WindowRef | None = None) -> None: ...
def _t_edited_dot(*, window: WindowRef | None = None) -> bool: ...
def _t_represented_path(*, window: WindowRef | None = None) -> str | None: ...
def _t_window_frame(*, window: WindowRef | None = None) -> tuple[float, float, float, float]: ...
def _t_set_window_frame(x: float, y: float, width: float, height: float, *, window: WindowRef | None = None) -> None: ...
def _t_style_at(at: int, *, name: str | None = None, window: WindowRef | None = None) -> TextStyle: ...
def _t_complete(*, name: str | None = None, window: WindowRef | None = None) -> list[str]: ...
def _t_select_text(start: int, end: int, *, name: str | None = None, window: WindowRef | None = None) -> None: ...
def _remember_open_documents() -> None: ...


@final
class CrashReport:
    """A report of a crash in an earlier run (see `App.crash_reports`)."""

    @property
    def path(self) -> str:
        """The report's file."""
    @property
    def text(self) -> str:
        """What it says: the app and its version, macOS, when, the thread, the
        exception or panic and where, and the traceback."""
    @property
    def when(self) -> float | None:
        """When the app crashed, in seconds since 1970."""
    def mark_sent(self) -> None:
        """Moves the report to the `Sent` folder beside it, so it isn't handed
        to the app again: call it once it's sent (or the user declined)."""


# ---- documents (Py5) ----


@final
class Document:
    """An open document: its content and its file."""

    @property
    def content(self) -> Signal[Any]:
        """The content: bind views to it, or set it, to edit the document."""
    @property
    def path(self) -> str | None:
        """The file, once opened or saved."""
    @property
    def title(self) -> str:
        """The name in the title bar."""
    @property
    def window(self) -> WindowRef | None:
        """The document's window, while it's open."""
    def is_edited(self) -> bool:
        """Whether the content differs from the file."""


@final
class DocumentType:
    """One kind of document, for `App.documents`: its file extensions (the
    first for new files), `empty()` (a new document's content) and
    `view(document)` (its window's views; `document.content` is a signal).

    - `read(path)` returns a file's content (Open…, Open Recent, Revert);
      raise to refuse it (not UTF-8, say).
    - `write(content, path)` saves it, given a new file in a temporary folder
      that replaces the document's once it returns. `write_returning(content,
      path)` instead writes in place and returns the content the document
      holds after saving (a database whose staged changes saving commits).
    - Without either, documents are read-only (a viewer): the File menu still
      offers New, Save and Save As…, and saving raises OSError.
    - `related`: suffixes of files beside each document that it reads and
      writes too (a SQLite database's "-wal"); see `related_files`.
    - `toolbar(document)` returns each window's toolbar items; `size` is new
      windows' size; `window(w)` styles each window (`Window`'s methods). It
      isn't given the document, so per-document panes go in the view (an
      `fk.split`), not `Window.sidebar`.
    """

    def __new__(cls, extensions: Sequence[str], empty: Callable[[], Any], view: Callable[[Document], View], *,
                read: Callable[[str], Any] | None = None, write: Callable[[Any, str], object] | None = None,
                write_returning: Callable[[Any, str], Any] | None = None, related: Sequence[str] | None = None,
                toolbar: Callable[[Document], Sequence[ToolbarItem]] | None = None,
                size: tuple[float, float] | None = None,
                window: Callable[[Window], Window] | None = None) -> DocumentType: ...


@final
class RelatedFiles:
    """Access to the files beside a document, until `close()`."""

    @property
    def paths(self) -> list[str]: ...
    def close(self) -> None: ...
    def __enter__(self) -> RelatedFiles: ...
    def __exit__(self, a: object, b: object, c: object) -> None: ...


def new_document() -> WindowRef | None:
    """Opens a new, empty document."""
def open_document(path: _Path) -> WindowRef:
    """Opens the document at `path` (OSError if it can't be read)."""
def choose_documents() -> None:
    """Shows the Open panel for the app's document types."""
def save_document(window: WindowRef) -> None:
    """Saves the document in `window` to its file."""
def save_document_as(window: WindowRef, path: _Path) -> None:
    """Saves the document in `window` to `path`."""
def revert_document(window: WindowRef) -> None:
    """Reads the document back from its file."""
def document_edited(window: WindowRef) -> bool:
    """Whether the document in `window` has unsaved changes."""
def recent_documents() -> list[str]:
    """The recent documents, newest first."""
def set_recent_documents(paths: Sequence[_Path]) -> None:
    """Replaces File ▸ Open Recent's list."""
def remember_access(path: _Path) -> None:
    """Keeps access to `path` for later launches (App Sandbox)."""
def regain_access(path: _Path) -> bool:
    """Reaches `path` again in the App Sandbox."""
def show_welcome() -> bool:
    """Shows the welcome window."""
def welcome_window() -> WindowRef | None:
    """The welcome window, while it's open."""
def related_files(document: _Path, suffixes: Sequence[str]) -> RelatedFiles:
    """Access to the files beside `document` named by these suffixes."""
def quick_look(paths: Sequence[_Path], index: int = 0) -> None:
    """Opens the Quick Look panel on `paths`."""
def close_quick_look() -> None:
    """Closes the Quick Look panel."""
def is_quick_look_open() -> bool:
    """Whether the Quick Look panel is open."""
def thumbnail(path: _Path | Callable[[], _Path | None], *, size: tuple[float, float] | None = None) -> View:
    """A file's thumbnail, as the Finder draws it."""
def focused_value(name: str, *, window: WindowRef | None = None) -> Any:
    """The value published under `name` nearest the focus (or as if `window`
    were focused), or None."""
def format_menu() -> list[MenuItem]:
    """TextEdit's Format menu, for rich text editors."""
def customize_toolbar_item() -> MenuItem:
    """Customize Toolbar…, for a View menu."""


# ---- Py6: the visual layer ----

@final
class Shadow:
    """A drop shadow: blur `radius`, offset `y` (down) and `x`, `color`."""
    def __new__(cls, radius: float, y: float, *, x: float = 0.0, color: _Color | None = None) -> Shadow: ...
    @property
    def radius(self) -> float: ...
    @property
    def x(self) -> float: ...
    @property
    def y(self) -> float: ...

@final
class Animation:
    """How an animated change moves: `Animation.ease_in_out(0.3)`,
    `Animation.spring(0.5, 0.7)`, `Animation.bouncy()`…"""
    @staticmethod
    def ease_in_out(seconds: float) -> Animation: ...
    @staticmethod
    def ease_out(seconds: float) -> Animation: ...
    @staticmethod
    def ease_in(seconds: float) -> Animation: ...
    @staticmethod
    def linear(seconds: float) -> Animation: ...
    @staticmethod
    def spring(response: float, damping: float) -> Animation: ...
    @staticmethod
    def bouncy() -> Animation: ...
    @staticmethod
    def snappy() -> Animation: ...
    @staticmethod
    def smooth() -> Animation: ...
    def progress(self, seconds: float) -> float:
        """How far along it is `seconds` in: 0 at the start, 1 at the end."""
    @property
    def duration(self) -> float:
        """How long it takes, in seconds."""

@final
class Keyframes:
    """Values a signal goes through, each with its own animation:
    `Keyframes(1).to(1.2, 0.1).to(1, 0.2)`."""
    def __new__(cls, value: float | None = None) -> Keyframes: ...
    def to(self, value: float, seconds: float) -> Keyframes: ...
    def linear(self, value: float, seconds: float) -> Keyframes: ...
    def with_animation(self, value: float, animation: Animation) -> Keyframes: ...
    def repeating(self) -> Keyframes: ...
    @property
    def duration(self) -> float: ...

def animate(value: Signal[float], to: float, animation: Animation | None = None) -> None:
    """Animates the float signal `value` to `to`, setting it every frame."""
def keyframes(value: Signal[float], frames: Keyframes) -> None:
    """Runs `value` through `frames`."""
def stop_animation(value: Signal[float]) -> None:
    """Stops what's animating `value`, leaving it where it is."""
def animated(f: Callable[[], _T], animation: Animation | None = None) -> _T:
    """Runs `f`; the views its changes add, remove or move animate."""
def prefers_reduced_motion() -> bool:
    """Whether the user asked for less motion (Accessibility settings)."""
def has_liquid_glass() -> bool:
    """Whether this Mac draws Liquid Glass (macOS 26 or later)."""
def system_colors() -> dict[str, str | bool]:
    """The system colours as shown now (hex), and "dark"."""
def toolbar_popover(id: str, label: str, symbol: str, content: Callable[[], View]) -> ToolbarItem:
    """A toolbar button showing `content()` in a popover."""

@final
class Painter:
    """Draws on a canvas; valid only while its draw function runs."""
    @property
    def width(self) -> float: ...
    @property
    def height(self) -> float: ...
    def set_opacity(self, opacity: float) -> None: ...
    def fill_rect(self, x: float, y: float, w: float, h: float, color: _Color, *, radius: float = 0.0) -> None: ...
    def stroke_rect(self, x: float, y: float, w: float, h: float, color: _Color, width: float = 1.0) -> None: ...
    def fill_circle(self, cx: float, cy: float, r: float, color: _Color) -> None: ...
    def stroke_circle(self, cx: float, cy: float, r: float, color: _Color, width: float = 1.0) -> None: ...
    def stroke_arc(self, cx: float, cy: float, r: float, start: float, end: float, color: _Color, width: float = 1.0) -> None:
        """An arc from `start` to `end` degrees, clockwise from twelve o'clock."""
    def line(self, x1: float, y1: float, x2: float, y2: float, color: _Color, width: float = 1.0) -> None: ...
    def polyline(self, points: Iterable[tuple[float, float]], color: _Color, width: float = 1.0) -> None: ...
    def fill_polygon(self, points: Iterable[tuple[float, float]], color: _Color) -> None: ...
    def text(self, x: float, y: float, text: str, *, size: float = 13.0, color: _Color | None = None,
             align: _Align = "start", bold: bool = False) -> None: ...
    def measure(self, text: str, size: float = 13.0) -> tuple[float, float]: ...

_DragItem = str | bytes | os.PathLike[str] | tuple[str, Callable[[str], object]]

def canvas(draw: Callable[[Painter], object], *, on_hover: Callable[[tuple[float, float] | None], object] | None = None,
           on_click: Callable[[float, float], object] | None = None,
           on_double_click: Callable[[float, float], object] | None = None,
           on_drag: Callable[[str, float, float], object] | None = None,
           on_scroll: Callable[[float, float], object] | None = None,
           on_magnify: Callable[[float], object] | None = None,
           description: _Text | None = None, draggable: Callable[[], _DragItem | None] | None = None,
           exportable: str | None = None, min_size: tuple[float, float] | None = None) -> View:
    """A view drawn by `draw(painter)`, redrawn when the signals it reads change."""

def native(make: Callable[[], Any], *, update: Callable[[Any], object] | None = None,
           measure: Callable[[Any], tuple[float, float]] | None = None,
           flexible: tuple[bool, bool] = ..., on_remove: Callable[[Any], object] | None = None) -> View:
    """Wraps an NSView Ferrokit doesn't have: `make()` returns a PyObjC
    view (or a live NSView's address as an int), built once; `update(view)`
    changes it in place whenever a signal it read changes; `flexible`
    (across, down) is (True, True) by default."""

# ---- Py6: controls ----

def gauge(value: float | Callable[[], float], max: float, *, warning: float | None = None,
          critical: float | None = None, discrete: bool = False) -> View:
    """A level meter, yellow past `warning` and red past `critical`."""
def rating(value: Signal[float], max: int = 5) -> View:
    """Stars bound two ways to `value`."""
def link(title: str, url: str) -> View:
    """A link that opens `url`."""
def path_control(path: Signal[str]) -> View:
    """A folder path; clicking a folder chooses it."""
def radio_group(value: Signal[_T], options: _Options[_T], *, horizontal: bool = False) -> View:
    """Radio buttons bound by value to `value`."""
def tabs(value: Signal[_T], pages: Sequence[tuple[str, _T, View]], *,
         style: Literal["bordered", "segmented"] = "bordered") -> View:
    """Pages under tabs, bound by value to `value`."""
def token_field(value: Signal[list[str]], placeholder: str | None = None, *,
                suggestions: Sequence[str] | None = None) -> View:
    """Tokens bound two ways to `value`, completing from `suggestions`."""

# ---- Py6: media and services ----

def pdf_view(source: Callable[[], _Path | bytes | None], *, page: Signal[int] | None = None,
             page_count: Signal[int] | None = None, highlight: Callable[[], str | None] | None = None,
             layout: Literal["continuous", "single", "two_up"] = "continuous") -> View:
    """A PDF (from a path or bytes), with its page bound to `page`."""
def video_player(path: Callable[[], _Path | None] | None = None, *, url: Callable[[], str | None] | None = None,
                 playing: Signal[bool] | None = None, time: Signal[float] | None = None,
                 duration: Signal[float] | None = None, muted: _Bool | None = None, loops: bool = False,
                 controls: Literal["inline", "floating", "none"] = "inline") -> View:
    """A video, from a file or a URL."""

@final
class WebPage:
    """A web page to show in `web_view`, steered from Python."""
    def __new__(cls) -> WebPage: ...
    def load(self, url: str) -> None:
        """Loads a web address or a `file://` URL."""
    def load_html(self, html: str, base_url: str | None = None) -> None: ...
    def load_file(self, path: _Path) -> None:
        """Shows a local HTML file, allowed to read its folder."""
    @property
    def title(self) -> str: ...
    @property
    def url(self) -> str: ...
    @property
    def is_loading(self) -> bool: ...
    @property
    def can_go_back(self) -> bool: ...
    @property
    def can_go_forward(self) -> bool: ...
    def back(self) -> None: ...
    def forward(self) -> None: ...
    def reload(self) -> None: ...
    def evaluate(self, script: str, on_done: Callable[[str | None, str | None], object] | None = None, *,
                 then: Callable[[str | None, str | None], object] | None = None) -> None:
        """Runs JavaScript; `on_done(result, error)`. (`then=` is deprecated.)"""

def web_view(page: WebPage, *, links_open_in_browser: bool = False) -> View:
    """Shows `page`."""
def column_browser(items: Callable[[], Sequence[_T]], *, title: Callable[[_T], str] | None = None,
                   key: Callable[[_T], object] | None = None, icon: Callable[[_T], str | None] | None = None,
                   selection: Signal[Any] | None = None, on_activate: Callable[[_T], object] | None = None,
                   column_width: float | None = None) -> View:
    """Finder's column view over a tree (items with `children`)."""
def notify(title: str, *, subtitle: str | None = None, body: str | None = None, sound: bool = False,
           id: str | None = None, daily_at: tuple[int, int] | None = None,
           on_click: _Action | None = None) -> None:
    """Posts a notification, now or every day at `daily_at` (hour, minute)."""
def cancel_notification(id: str) -> None: ...
def notifications_supported() -> bool:
    """Whether the app can post notifications (it must be a bundle)."""
def print_view(window: WindowRef, title: str, view: View) -> None:
    """Prints `view` from `window` (the Print sheet)."""
def pdf_data(view: View) -> bytes:
    """`view` laid out on pages, as a PDF."""
def save_pdf(view: View, path: _Path) -> None: ...
def reveal_in_finder(paths: Sequence[_Path]) -> None: ...
def file_dates(path: _Path) -> dict[str, datetime.datetime | None]:
    """A file's "created", "modified" and "opened" dates."""
def has_full_disk_access() -> bool: ...
def asks_before_reading(path: _Path, full_disk_access: bool) -> bool:
    """Whether macOS asks the user before the app reads `path`."""
def share_button(items: Callable[[], Sequence[str | _Path]], *, title: str | None = None) -> View:
    """The Share button (text, URLs, files)."""
FULL_DISK_ACCESS_SETTINGS: str

@final
class MenuBarExtra:
    """An item on the right side of the menu bar: a menu or a panel."""
    def __new__(cls, symbol: str, *, title: _Text | None = None, accessibility_label: str | None = None,
                menu: Sequence[MenuItem] | None = None, panel: View | None = None) -> MenuBarExtra: ...

# Probes for ferrokit.testing (Py6).
def _t_canvases(prefix: str = "", *, window: WindowRef | None = None) -> list[tuple[str, list[str]]]: ...
def _t_canvas_click(prefix: str, x: float, y: float, *, index: int = 0, window: WindowRef | None = None) -> bool: ...
def _t_canvas_png(prefix: str, *, index: int = 0, window: WindowRef | None = None) -> list[int] | None: ...
def _t_canvas_info(prefix: str = "", *, window: WindowRef | None = None) -> list[tuple[str, str, float, float]]: ...
def _t_canvas_scroll(prefix: str, dx: float, dy: float, x: float, y: float, *, index: int = 0, window: WindowRef | None = None) -> bool: ...
def _t_canvas_magnify(prefix: str, amount: float, x: float, y: float, *, index: int = 0, window: WindowRef | None = None) -> bool: ...
def _t_click_view(name: str, *, prefix: bool = False, window: WindowRef | None = None) -> bool: ...
def _t_hover_view(name: str, inside: bool = True, *, prefix: bool = False, window: WindowRef | None = None) -> bool: ...
def _t_visible_labels(*, window: WindowRef | None = None) -> list[str]: ...
def _t_outline_icon_color(name: str, *, index: int = 0, window: WindowRef | None = None) -> str | None: ...
def _t_set_time(hour: int, minute: int, *, window: WindowRef | None = None) -> bool: ...
def _t_hold_notifications() -> None: ...
def _t_sent_notifications() -> list[dict[str, Any]]: ...
def _t_click_notification(id: str) -> bool: ...
def _t_menu_bar_titles() -> list[str]: ...
def _t_menu_bar_click(index: int = 0) -> bool: ...
def _t_menu_bar_panel_shown(index: int = 0) -> bool: ...
def _t_menu_bar_panel_labels(index: int = 0) -> list[tuple[str, bool]]: ...
def _t_menu_bar_close(index: int = 0) -> None: ...
def _t_pdf_text(data: bytes) -> str: ...
def _t_tab_view(*, window: WindowRef | None = None) -> dict[str, Any]: ...
def _t_select_tab(index: int, *, window: WindowRef | None = None) -> None: ...
def _t_level_indicators(*, window: WindowRef | None = None) -> list[dict[str, Any]]: ...
def _t_set_level(style: str, value: float, *, window: WindowRef | None = None) -> bool: ...
def _t_tokens(*, window: WindowRef | None = None) -> list[str]: ...
def _t_set_tokens(tokens: list[str], *, window: WindowRef | None = None) -> None: ...
def _t_token_completions(typed: str, *, window: WindowRef | None = None) -> list[str]: ...
def _t_path_shown(*, window: WindowRef | None = None) -> tuple[str | None, float]: ...
def _t_choose_path(path: str, *, window: WindowRef | None = None) -> bool: ...
def _t_link_info(title: str, *, window: WindowRef | None = None) -> tuple[str | None, str, bool] | None: ...
def _t_tooltip_of(title: str, *, window: WindowRef | None = None) -> str | None: ...
def _t_is_on(title: str, *, window: WindowRef | None = None) -> bool | None: ...
def _t_click_button(title: str, *, window: WindowRef | None = None) -> bool: ...
def _t_button_width(title: str, *, window: WindowRef | None = None) -> float: ...
