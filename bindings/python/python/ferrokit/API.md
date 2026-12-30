# Ferrokit for Python: the API

Every public function and class, with its signature and docs. Generated
from the type stubs by `api_md.py`; don't edit. `import ferrokit as fk`;
the self-check helpers are `from ferrokit import testing`.

## Types used in the signatures

Names starting with `_` are aliases for what an argument accepts:

- `_FontStyle` = `Literal['large_title', 'title', 'title2', 'title3', 'headline', 'subheadline', 'body', 'callout', 'footnote', 'caption', 'caption2', 'monospaced']`
- `_Font` = `_FontStyle | str | float | tuple[str, float] | tuple[str, float, str]` ((name, size[, words]))
- `_ColorName` = `Literal['primary', 'secondary', 'tertiary', 'quaternary', 'fill', 'secondary_fill', 'tertiary_fill', 'quaternary_fill', 'accent', 'link', 'red', 'orange', 'yellow', 'green', 'mint', 'teal', 'cyan', 'blue', 'indigo', 'purple', 'pink', 'brown', 'background', 'window_background', 'control_background', 'separator', 'clear']`
- `_Color` = `_ColorName | str | tuple[float, float, float] | tuple[float, float, float, float] | tuple[str, float]` ((colour, opacity))
- `_Weight` = `Literal['ultralight', 'thin', 'light', 'regular', 'medium', 'semibold', 'bold', 'heavy', 'black']`
- `_Align` = `Literal['start', 'center', 'end']`
- `_ControlSize` = `Literal['mini', 'small', 'regular', 'large']`
- `_ButtonStyle` = `Literal['standard', 'borderless', 'inline', 'recessed', 'circular', 'toolbar', 'glass']`
- `_Action` = `Callable[[], object]`
- `_Bool` = `bool | Callable[[], object]`
- `_Text` = `str | Callable[[], object]`
- `_Path` = `str | os.PathLike[str]`
- `_TableSource` = `_ArrowStream | Signal[Any] | Callable[[], _ArrowStream]`
- `_ChartData` = `dict[str, float] | list[tuple[str, float]] | _ArrowStream`
- `_Edge` = `Literal['below', 'above', 'leading', 'trailing']`
- `_Options` = `Sequence[tuple[str, _T]] | Mapping[str, _T] | Sequence[str]`
- `_Children` = `View | list[View]`
- `_ColumnKind` = `Literal['text', 'number', 'check', 'progress', 'date']`
- `_CellStyle` = a dict with any of `color: _Color, background: _Color, italic: bool, strikethrough: bool` (A cell's look, from a column's `style(row)`: every key optional.)
- `_FilterOp` = `Literal['contains', 'begins_with', 'ends_with', 'is', 'is_not', '==', '!=', '<', '>', '<=', '>=']`
- `_FilterRule` = `tuple[str, _FilterOp, object]`
- `_Run` = `tuple[int, int, TextStyle]`
- `_Format` = `int | Literal['number', 'percent', 'date', 'datetime'] | str` (or "currency:USD")
- `_Rule` = a dict with any of `y: float, x: float, label: str, color: _Color` (A chart's reference line: "y" (across) or "x" (down), one of the two, with an optional "label" and "color".)
- `_Points` = `Sequence[tuple[float, float]] | Mapping[float, float]`
- `_Series` = `Mapping[str, _Points] | Sequence[tuple[str, _Points] | tuple[str, _Points, _Color]]`
- `_SymbolEffect` = `Literal['bounce', 'pulse', 'variable_color', 'scale', 'wiggle', 'rotate', 'breathe']`
- `_Modifier` = `Literal['command', 'cmd', 'shift', 'option', 'alt', 'control', 'ctrl']`
- `_DragItem` = `str | bytes | os.PathLike[str] | tuple[str, Callable[[str], object]]`

## State

**class `fk.Signal`**: Mutable state. Reading it inside a computed view (a function passed to `text`, `table`, `dynamic`...) subscribes that view: it updates when the signal is set. Controls bind to it two ways (`text_field(Signal[str])`, `checkbox(..., Signal[bool])`, `slider(Signal[float])`).
  - `Signal(value: _T)`
  - `.get() -> _T`: The value (subscribing the view or effect computing now).
  - `.set(value: _T) -> None`: Sets the value; views reading it update.
  - `.update(f: Callable[[_T], _T]) -> None`: Sets it to `f(value)`.
  - `.peek() -> _T`: The value, without subscribing: an effect or view reading it this way doesn't re-run when it changes.

**class `fk.Computed`**: A value computed from signals, once per change, however many views read it.
  - `.get() -> _T`: The value (subscribing the view or effect computing now).
  - `.peek() -> _T`: The value, without subscribing (see `Signal.peek`).
  - `.__call__() -> _T`: The same as `get()`, so it can be passed where a function is expected (`table(rows)`).
- `fk.computed(f: Callable[[], _T]) -> Computed[_T]`: A value computed by `f` from signals; usable as a decorator.
- `fk.batch(f: Callable[[], _T]) -> _T`: Runs `f`; signals set inside update the views once, at the end.
- `fk.untrack(f: Callable[[], _T]) -> _T`: Runs `f` without subscribing to the signals it reads: the effect or view running it doesn't re-run when they change.
- `fk.stored(key: str, default: _T) -> Signal[_T]`: A Signal holding the user-defaults value under `key` (or `default` until one is set); every change is written back. The default's type (bool, int, float or str) is the value's.
- `fk.remove_stored(key: str) -> None`: Removes the user-defaults value under `key`.
- `fk.read_stored(key: str, type: type[_T]) -> _T | None`: The user-defaults value under `key`, read as `type` (bool, int, float or str), or None: for values kept per document or per item.
- `fk.write_stored(key: str, value: bool | int | float | str) -> None`: Writes `value` under `key` in user defaults now.
- `fk.undoable(title: str, apply: _Action, revert: _Action, *, window: WindowRef | None=None) -> None`: Runs `apply()` now and records `revert` under `title` in the front window's undo history (⌘Z), or in `window`'s (one per document window).
- `fk.set_undoable(title: str, signal: Signal[_T], value: _T) -> None`: Sets `signal` to `value` as an undoable change named `title`.

## Views

**class `fk.View`**: A native view. Each modifier returns a new view; a view can be placed once.
  - `.padding(points: float | tuple[float, float]) -> View`: Inset on all sides, or (horizontal, vertical), in points.
  - `.width(points: float) -> View`: A fixed width.
  - `.height(points: float) -> View`: A fixed height.
  - `.frame(width: float, height: float) -> View`: A fixed size.
  - `.min_width(points: float) -> View`: At least this wide.
  - `.min_height(points: float) -> View`: At least this tall.
  - `.fill_width() -> View`: Takes all the width its container offers.
  - `.fill_height() -> View`: Takes all the height its container offers.
  - `.font(font: _Font) -> View`: The font of the text inside: a text style ("headline"), or a size in points, with words after it: a weight ("semibold"), "bold", "italic", "monospaced", "digits" (e.g. "body monospaced"). A font by name is a tuple: ("Avenir Next", 14), ("Georgia", 15, "bold").
  - `.color(color: _Color | Callable[[], _Color]) -> View`: The colour of the text inside.
  - `.background(color: _Color | Callable[[], _Color]) -> View`: A background colour.
  - `.corner_radius(points: float) -> View`: Rounded corners.
  - `.border(color: _Color, width: float=1.0) -> View`: A border.
  - `.opacity(opacity: float | Callable[[], float]) -> View`: How opaque it is, 0–1.
  - `.disabled(when: _Bool) -> View`: Disables every control inside while `when` is true.
  - `.hidden(when: _Bool) -> View`: Hidden (and taking no space) while `when` is true.
  - `.tooltip(text: _Text) -> View`: A tooltip.
  - `.shadow(shadow: Literal['soft', 'floating'] | Shadow) -> View`: A drop shadow: "soft", "floating" or a `Shadow`.
  - `.material(material: str) -> View`: A system material behind the view: "sidebar", "header", "titlebar", "menu", "popover", "hud", "sheet", "window", "content", "under_window", "under_page", "selection" or "tooltip".
  - `.glass(glass: Literal['regular', 'clear'] | _Color | None=None) -> View`: Liquid Glass behind the view (macOS 26; a material before): "regular", "clear", or a colour to tint it.
  - `.transition(transition: str) -> View`: How the view comes and goes in an `animated` change: "fade", "slide" or "slide:leading" (below, above, leading, trailing).
  - `.matched_geometry(id: str) -> View`: Views with the same id morph into each other in an `animated` change.
  - `.hover_highlight(color: _Color) -> View`: A background of `color` while the pointer is over the view.
  - `.popover(shown: Signal[bool], content: Callable[[], View], *, edge: _Edge='below') -> View`: A popover with `content()` anchored to the view while `shown`.
  - `.accessibility_label(label: str) -> View`: What VoiceOver calls it.
  - `.accessibility_value(value: _Text) -> View`: What VoiceOver reads as its value.
  - `.on_click(action: _Action) -> View`: Makes the whole view clickable.
  - `.on_hover(action: Callable[[bool], object]) -> View`: `action(inside)` as the pointer enters and leaves.
  - `.context_menu(items: Sequence[MenuItem]) -> View`: A menu on right-click (Control-click).
  - `.on_command(command: str, action: _Action, enabled: Callable[[], object] | None=None) -> View`: Handles the command named `command` while the focus is inside.
  - `.focused_value(name: str, value: object) -> View`: Publishes `value` under `name` while the focus is inside, for `focused_value(name)`.
- `fk.text(content: _Text, *, font: _Font | None=None, color: _Color | Callable[[], _Color] | None=None, wrap: bool=False, truncate: bool=False) -> View`: Text: fixed, or a function computing it (updated in place).
- `fk.vstack(*views: _Children, spacing: float | None=None, align: _Align | None=None) -> View`: Children top to bottom (a list among them is spliced in).
- `fk.hstack(*views: _Children, spacing: float | None=None, align: _Align | None=None) -> View`: Children left to right.
- `fk.zstack(*views: _Children, align: tuple[_Align, _Align] | None=None) -> View`: Children on top of each other; `align` is (horizontal, vertical).
- `fk.grid(rows: Sequence[Sequence[View]], spacing: tuple[float, float] | None=None, align: Mapping[int, _Align] | None=None) -> View`: Rows of cells in aligned columns; `align` maps a column to an alignment (`{0: "end"}`).
- `fk.split(*views: _Children, position: float | None=None, trailing: float | None=None, stacked: bool=False, remember: str | None=None, collapsible: Mapping[int, Signal[bool]] | None=None) -> View`: Panes side by side with draggable dividers; a `collapsible` pane collapses while its signal is true.
- `fk.spacer() -> View`: Flexible empty space.
- `fk.divider() -> View`: A separator line.
- `fk.scroll(view: View) -> View`: Vertically scrolling content.
- `fk.dynamic(build: Callable[[], View]) -> View`: A region rebuilt from `build()` whenever the signals it reads change. Prefer views that update in place (`text(lambda: ...)`) where you can.
- `fk.for_each(items: Callable[[], Iterable[_T]], row: Callable[[_T], View], key: Callable[[_T], object] | None=None) -> View`: One view per item: kept while its key is still there.
- `fk.watch(f: Callable[[], object]) -> View`: Runs `f()` now and whenever the signals it reads change; shows nothing.

**class `fk.Column`**: A table column's settings, made by `column`.
- `fk.column(name: str, title: str | None=None, *, kind: _ColumnKind | None=None, width: float | None=None, min_width: float | None=None, decimals: int | None=None, grouped: bool | None=None, fit: bool | None=None, editable: bool=False, sortable: bool=True, with_time: bool | None=None, short_dates: bool=True, none_text: str | None=None, style: Callable[[int], _CellStyle | None] | None=None, icon: Callable[[int], str | None] | None=None, icon_action: str | None=None) -> Column`: How `table` shows the data's column `name`: its title, kind (from the data's type by default: numbers right-aligned, booleans as checkboxes, dates), width, decimals, `grouped` digits as the user's region writes them (1,234,567; on for floats by default, off for whole numbers, as ids and years would read 2,026), whether cells are editable. `style(row)` and `icon(row)` (an SF Symbol) style a row's cell. With `icon_action` (what VoiceOver says for it, "Open"), the icon is a button that calls the table's `on_icon_click(row, column)` instead of selecting the row.
- `fk.table(source: _TableSource, selection: Signal[list[int]] | None=None, *, on_activate: Callable[[int], object] | None=None, columns: Sequence[Column] | None=None, on_select: Callable[[list[int]], object] | None=None, on_sort: Callable[[str, bool], object] | None=None, sort_in_place: bool=True, on_edit: Callable[[int, str, str], object] | None=None, on_toggle: Callable[[int, str, bool], object] | None=None, row_menu: Mapping[str, Callable[[int], object]] | Sequence[tuple[str, Callable[[int], object]]] | None=None, on_delete: Callable[[list[int]], object] | None=None, on_space: Callable[[list[int]], object] | None=None, row_drag: bool=False, reorderable: Callable[[list[int], int], object] | None=None, on_files_dropped: Callable[[list[str], int], object] | None=None, extensions: Sequence[str] | None=None, on_paste: Callable[[str], object] | None=None, group_by: Callable[[int], object] | None=None, alternating_rows: bool=True, column_lines: bool=False, cell_spacing: float | None=None, on_columns_changed: Callable[[list[tuple[str, float]]], object] | None=None, cell_focus: Signal[str | None] | None=None, on_icon_click: Callable[[int, str], object] | None=None, on_urls_dropped: Callable[[list[str], int | None], object] | None=None) -> View`: A native table (`NSTableView`) of a data frame, a Signal holding one, or a function returning one (re-run when the signals it reads change): millions of rows, sorting by any column, ⌘C, type-select and VoiceOver. Cells are read in Rust; Python isn't called per cell. Rows passed to callbacks are the data's row numbers, whatever the sort. `columns` picks and sets up columns; `sort_in_place=False` with `on_sort` sorts elsewhere (in a database); `on_edit(row, column, text)` hears edited cells; `row_menu` is the rows' context menu. `cell_focus` focuses one column, as a spreadsheet does (the column's name, both ways; ← and → move it); `on_urls_dropped(urls, before)` takes web links dragged from a browser.

## Outlines, sidebars, collections

**class `fk.Node`**: An item with children, for `outline` and `sidebar`.
- `fk.node(item: object, children: Sequence[object] | None=None) -> Node`: An item and its children (items or nodes).
- `fk.outline(items: Callable[[], Sequence[object]], title: Callable[[Any], str] | None=None, *, key: Callable[[Any], object] | None=None, selection: Signal[Any] | None=None, icon: Callable[[Any], str | None] | None=None, icon_color: Callable[[Any], _Color | None] | None=None, badge: Callable[[Any], str | None] | None=None, columns: Sequence[tuple[str, float, Callable[[Any], object]]] | None=None, number_columns: Sequence[tuple[str, float, Callable[[Any], object]]] | None=None, expanded: bool=False, on_activate: Callable[[Any], object] | None=None, has_children: Callable[[Any], bool] | None=None, load_children: Callable[[Any], object] | None=None, transparent: bool=False) -> View`: A tree (`NSOutlineView`): `items()` returns items and `node`s. `selection` holds the selected item's key (the item itself by default) or None; `title`, `icon` (an SF Symbol) and `badge` describe an item; `columns` are (title, width, value(item)) beside the tree.
- `fk.sidebar(sections: Callable[[], Sequence[Node]], title: Callable[[Any], str] | None=None, *, key: Callable[[Any], object] | None=None, selection: Signal[Any] | None=None, icon: Callable[[Any], str | None] | None=None, icon_color: Callable[[Any], _Color | None] | None=None, badge: Callable[[Any], str | None] | None=None, on_activate: Callable[[Any], object] | None=None) -> View`: A Mac sidebar (a source list, as in Mail and the Finder): `sections()` returns `node(heading, items)`s. Options as for `outline`; a heading shows its own text, and `title`, `icon` and `badge` see only the items.
- `fk.collection(items: Callable[[], Sequence[_T]], title: Callable[[_T], str] | None=None, *, subtitle: Callable[[_T], str | None] | None=None, symbol: Callable[[_T], str | None] | None=None, file: Callable[[_T], _Path | None] | None=None, swatch: Callable[[_T], _Color | None] | None=None, key: Callable[[_T], object] | None=None, item_size: tuple[float, float] | None=None, selection: Signal[list[Any]] | None=None, multiple: bool=False, on_activate: Callable[[_T], object] | None=None) -> View`: A grid of tiles (`NSCollectionView`): a symbol, a file's thumbnail or a colour swatch, a title and subtitle per item; `selection` holds the selected items' keys.

## Filters

**class `fk.Filter`**: Rules a row must pass, as a filter editor makes them.
  - `Filter(rules: Sequence[_FilterRule | Filter] | None=None, combine: Literal['all', 'any', 'none']='all')`
  - `.rules() -> list[_FilterRule | Filter]` (property): The rules: (key, op, value) tuples, and Filters for groups.
  - `.combine() -> Literal['all', 'any', 'none']` (property): How the rules combine.
  - `.is_empty() -> bool` (property): Whether it has no rules (every row passes).
  - `.matches(row: Mapping[str, object] | Callable[[str], object]) -> bool`: Whether `row` passes: a mapping from field keys to values, or a function from a key to its value.
  - `.to_sql() -> str`: The filter as a SQL condition (for a WHERE).

**class `fk.FilterField`**: A field the filter editor offers, made by `filter_field`.
- `fk.filter_field(key: str, title: str | None=None, kind: Literal['text', 'number'] | Sequence[str] | None=None) -> FilterField`: A field the filter editor offers: its key, title, and kind ("text", "number", or a list of choices).
- `fk.filter_editor(value: Signal[Filter], fields: Sequence[FilterField]) -> View`: AppKit's filter builder (`NSPredicateEditor`, as Mail's rules use), bound two ways to `value`.

## Text, clipboard

**class `fk.TextStyle`**: How a run of text looks: what it leaves unset stays the editor's own.
  - `TextStyle(color: _Color | None=None, *, background: _Color | None=None, bold: bool=False, italic: bool=False, underline: bool=False)`
  - `.color() -> str | None` (property): The text colour as "#rrggbb", or None.
  - `.background() -> str | None` (property): The background as "#rrggbb", or None.
  - `.bold() -> bool` (property)
  - `.italic() -> bool` (property)
  - `.underline() -> bool` (property)

**class `fk.Syntax`**: How to colour a language; each method returns a new Syntax.
  - `Syntax()`
  - `.sql() -> Syntax`: SQL (SQLite's dialect).
  - `.rust() -> Syntax`: Rust.
  - `.keywords(words: Sequence[str], style: TextStyle) -> Syntax`: Words shown in `style`.
  - `.ignore_case() -> Syntax`: Keywords match in any case (call before `keywords`).
  - `.strings(quotes: str, style: TextStyle) -> Syntax`: String literals opened by each character of `quotes`.
  - `.escape(escape: str) -> Syntax`: Inside strings, `escape` makes the next character literal.
  - `.doubled_quotes() -> Syntax`: Inside strings, a doubled quote is a literal quote.
  - `.quoted_identifiers(pairs: Sequence[tuple[str, str]]) -> Syntax`: Quoted identifiers, left unstyled.
  - `.line_comment(prefix: str, style: TextStyle) -> Syntax`: Comments from `prefix` to the end of the line.
  - `.block_comment(open: str, close: str, style: TextStyle) -> Syntax`: Comments from `open` to `close`.
  - `.numbers(style: TextStyle) -> Syntax`: Numbers.
  - `.highlight(text: str) -> list[_Run]`: The styled runs of `text`: (start, end, TextStyle), string indices.
- `fk.text_editor(value: Signal[str] | None=None, *, rtf: Signal[bytes] | None=None, editable: _Bool | None=None, on_change: Callable[[str], object] | None=None, on_selection: Callable[[int, int], object] | None=None, on_composition: Callable[[str | None], object] | None=None, code: bool=False, syntax: Literal['sql', 'rust'] | Syntax | None=None, highlight: Callable[[str], Iterable[_Run]] | None=None, rich: bool=False, ruler: bool=False, format_bar: bool=False, shared_undo: bool=False, complete: Callable[[str, int], tuple[int, Sequence[str]] | None] | None=None, font: str | float | None=None) -> View`: A native text editor (`NSTextView`): plain text bound to `value`, or rich text's RTF bound to `rtf`. Offsets are string indices. `on_composition(text)` hears an input method's marked text while it composes (Japanese, Chinese), and `None` when it stops.

**class `fk.Clipboard`**: A pasteboard: the system's, or one of the app's own.
  - `.general() -> Clipboard`: The system clipboard.
  - `.private() -> Clipboard`: A new pasteboard of the app's own.
  - `.set_text(text: str) -> None`
  - `.text() -> str | None`
  - `.set_png(png: bytes) -> None`
  - `.png() -> bytes | None`
  - `.set_files(paths: Sequence[_Path]) -> None`
  - `.files() -> list[str]`
  - `.clear() -> None`
  - `.set(item: _DragItem | None) -> None`: Puts `item` on it, as a drag would carry it: text, a PNG, a path, or a promised file `(name, write)`, written now into the temporary folder. `None` empties it.

## Charts

- `fk.bar_chart(data: Callable[[], _ChartData], *, value_format: _Format | None=None, x_format: _Format | None=None, colors: Sequence[_Color] | None=None, rules: Sequence[_Rule] | None=None, selection: Signal[int | None] | None=None, x_selection: Signal[float | None] | None=None, x_range: Signal[tuple[float, float] | None] | None=None, zoomable: bool=False, legend: bool=True, min_size: tuple[float, float] | None=None, exportable: str | None=None) -> View`: A bar chart: `data()` returns {label: value}, (label, value) pairs or a two-column frame. Every chart takes `value_format` and `x_format` (an int for decimals, "number", "percent", "date", "datetime", "currency:USD"), `colors`, `rules` ({"y": 2, "label": ...}), `selection` (the picked bar or point), `x_selection`, `x_range` and `zoomable`, `legend`, `min_size`, and `exportable` (a file name for the context menu's Export).
- `fk.pie_chart(data: Callable[[], _ChartData], *, value_format: _Format | None=None, x_format: _Format | None=None, colors: Sequence[_Color] | None=None, rules: Sequence[_Rule] | None=None, selection: Signal[int | None] | None=None, x_selection: Signal[float | None] | None=None, x_range: Signal[tuple[float, float] | None] | None=None, zoomable: bool=False, legend: bool=True, min_size: tuple[float, float] | None=None, exportable: str | None=None, donut: bool=False) -> View`: Shares of a whole; `donut` makes a ring.
- `fk.line_chart(data: Callable[[], _Series], *, value_format: _Format | None=None, x_format: _Format | None=None, colors: Sequence[_Color] | None=None, rules: Sequence[_Rule] | None=None, selection: Signal[int | None] | None=None, x_selection: Signal[float | None] | None=None, x_range: Signal[tuple[float, float] | None] | None=None, zoomable: bool=False, legend: bool=True, min_size: tuple[float, float] | None=None, exportable: str | None=None) -> View`: Lines: {name: points} or (name, points[, colour]) series.
- `fk.area_chart(data: Callable[[], _Series], *, value_format: _Format | None=None, x_format: _Format | None=None, colors: Sequence[_Color] | None=None, rules: Sequence[_Rule] | None=None, selection: Signal[int | None] | None=None, x_selection: Signal[float | None] | None=None, x_range: Signal[tuple[float, float] | None] | None=None, zoomable: bool=False, legend: bool=True, min_size: tuple[float, float] | None=None, exportable: str | None=None) -> View`: Lines filled down to zero.
- `fk.scatter_chart(data: Callable[[], _Series], *, value_format: _Format | None=None, x_format: _Format | None=None, colors: Sequence[_Color] | None=None, rules: Sequence[_Rule] | None=None, selection: Signal[int | None] | None=None, x_selection: Signal[float | None] | None=None, x_range: Signal[tuple[float, float] | None] | None=None, zoomable: bool=False, legend: bool=True, min_size: tuple[float, float] | None=None, exportable: str | None=None) -> View`: Points.
- `fk.histogram(data: Callable[[], Sequence[float]], *, value_format: _Format | None=None, x_format: _Format | None=None, colors: Sequence[_Color] | None=None, rules: Sequence[_Rule] | None=None, selection: Signal[int | None] | None=None, x_selection: Signal[float | None] | None=None, x_range: Signal[tuple[float, float] | None] | None=None, zoomable: bool=False, legend: bool=True, min_size: tuple[float, float] | None=None, exportable: str | None=None, bins: int | None=None) -> View`: How values spread, in `bins` bins.
- `fk.sparkline(data: Callable[[], Sequence[float]], *, value_format: _Format | None=None, x_format: _Format | None=None, colors: Sequence[_Color] | None=None, rules: Sequence[_Rule] | None=None, selection: Signal[int | None] | None=None, x_selection: Signal[float | None] | None=None, x_range: Signal[tuple[float, float] | None] | None=None, zoomable: bool=False, legend: bool=True, min_size: tuple[float, float] | None=None, exportable: str | None=None) -> View`: A small line without axes.
- `fk.heatmap(data: Callable[[], Sequence[tuple[str, str, float]]], *, value_format: _Format | None=None, x_format: _Format | None=None, colors: Sequence[_Color] | None=None, rules: Sequence[_Rule] | None=None, selection: Signal[int | None] | None=None, x_selection: Signal[float | None] | None=None, x_range: Signal[tuple[float, float] | None] | None=None, zoomable: bool=False, legend: bool=True, min_size: tuple[float, float] | None=None, exportable: str | None=None) -> View`: (row, column, value) cells, coloured by value.
- `fk.stacked_bar_chart(data: Callable[[], Mapping[str, Sequence[float]] | Sequence[tuple[str, Sequence[float]]]], *, value_format: _Format | None=None, x_format: _Format | None=None, colors: Sequence[_Color] | None=None, rules: Sequence[_Rule] | None=None, selection: Signal[int | None] | None=None, x_selection: Signal[float | None] | None=None, x_range: Signal[tuple[float, float] | None] | None=None, zoomable: bool=False, legend: bool=True, min_size: tuple[float, float] | None=None, exportable: str | None=None, series_names: Sequence[str] | None=None, side_by_side: bool=False) -> View`: Bars of several series each, stacked (or side by side, `grouped`).
- `fk.button(title: _Text, action: _Action, *, default: bool=False, cancel: bool=False, destructive: bool=False, symbol: _Text | None=None, style: _ButtonStyle | None=None, size: _ControlSize | None=None, disabled: _Bool | None=None) -> View`: A push button.
- `fk.menu_button(title: str, items: Sequence[MenuItem], *, symbol: str | None=None, style: _ButtonStyle | None=None, size: _ControlSize | None=None, disabled: _Bool | None=None) -> View`: A button showing a menu.
- `fk.help_button(action: _Action) -> View`: The round "?" button.
- `fk.text_field(value: Signal[str], placeholder: str | None=None, *, on_submit: _Action | None=None, on_commit: _Action | None=None, on_arrows: Callable[[int], object] | None=None) -> View`: A text field bound two ways to `value`; `on_arrows(-1 | 1)` takes ↑ and ↓ while typing (a field filtering a list moves its selection).
- `fk.secure_field(value: Signal[str], placeholder: str | None=None, *, on_submit: _Action | None=None, on_commit: _Action | None=None) -> View`: A password field bound two ways to `value`.
- `fk.search_field(value: Signal[str], placeholder: str | None=None, *, on_submit: _Action | None=None, on_arrows: Callable[[int], object] | None=None) -> View`: A search field bound two ways to `value`; `on_arrows` as for `text_field`.
- `fk.combo_box(value: Signal[str], suggestions: Sequence[str] | Callable[[], Sequence[str]], *, placeholder: str | None=None) -> View`: A text field with suggestions.
- `fk.checkbox(title: str, value: Signal[bool]) -> View`: A checkbox bound two ways to `value`.
- `fk.toggle(title: str, value: Signal[bool]) -> View`: A labelled switch bound two ways to `value`.
- `fk.slider(value: Signal[float], min: float=0.0, max: float=1.0, *, ticks: int | None=None, snap: bool=False, vertical: bool=False, circular: bool=False, size: _ControlSize | None=None) -> View`: A slider over min..max.
- `fk.stepper(value: Signal[float], min: float, max: float, step: float=1.0) -> View`: Up and down arrows stepping `value`.
- `fk.picker(value: Signal[_T], options: _Options[_T]) -> View`: A pop-up menu choosing `value` from `options`.
- `fk.segmented(value: Signal[_T], options: _Options[_T] | Callable[[], _Options[_T]]) -> View`: A segmented control choosing `value` from `options`, or from a function returning them (re-read when the signals it reads change).
- `fk.date_picker(value: Signal[datetime.datetime], *, with_time: bool=False, calendar: bool=False, min: datetime.datetime | None=None, max: datetime.datetime | None=None) -> View`: A date picker bound two ways to `value`.
- `fk.time_picker(value: Signal[datetime.time]) -> View`: A time-of-day picker bound two ways to `value`.
- `fk.color_well(value: Signal[str]) -> View`: A colour well bound two ways to `value` (a hex string).
- `fk.progress(value: float | None | Callable[[], float | None], *, spinner: bool=False, size: _ControlSize | None=None) -> View`: A progress bar: 0–1, or None while the amount is unknown.
- `fk.image(symbol: str | None=None, *, file: _Path | None=None, data: bytes | None=None, description: str | None=None, size: float | None=None, weight: _Weight | None=None, color: _Color | None=None, hierarchical: _Color | None=None, palette: Sequence[_Color] | None=None, multicolor: bool=False, fill: bool=False, corner_radius: float | None=None, effect: _SymbolEffect | None=None, effect_while: _Bool | None=None, effect_on: Callable[[], object] | None=None) -> View`: An SF Symbol, or a picture from a file or bytes; a symbol's colours (`color`, `hierarchical`, `palette`, `multicolor`) and its effect, while `effect_while` is true or once each time `effect_on()` changes.

## Forms

**class `fk.FormRow`**: A row of a `section` (from `form_row` or `form_content`).

**class `fk.Section`**: A section of a `form` (from `section`).
- `fk.form_row(label: str, control: View, *, help: str | None=None) -> FormRow`: A row with a label and its control (VoiceOver's name for it).
- `fk.form_content(content: View, *, help: str | None=None) -> FormRow`: A row of content without a label.
- `fk.section(title: str, rows: Sequence[FormRow], *, footer: str | None=None) -> Section`: A titled section of rows.
- `fk.form(sections: Sequence[Section], *, style: Literal['grouped', 'columns']='grouped') -> View`: Settings laid out as Mac apps lay them out.
- `fk.group_box(title: str, content: View) -> View`: A titled box.
- `fk.disclosure(title: str, expanded: Signal[bool], content: Callable[[], View]) -> View`: A title with a disclosure triangle showing or hiding `content()`.

## Menus, commands, toolbars

**class `fk.MenuItem`**: An item of a menu; each goes into one menu.

**class `fk.ToolbarItem`**: An item of a window's toolbar.
  - `.disabled(when: _Bool) -> ToolbarItem`: Disabled while `when` is true.
  - `.optional() -> ToolbarItem`: Offered in the customisation sheet only.
- `fk.menu_item(title: _Text, action: _Action, *, key: str | None=None, modifiers: Sequence[_Modifier] | None=None, checked: _Bool | None=None, disabled: _Bool | None=None) -> MenuItem`: A menu command; `key` is a ⌘ shortcut: a letter ("n" ⌘N, "N" ⇧⌘N) or a key's character ("\r" ⌘↩, "\x08" ⌘⌫, "\x7f" ⌘⌦, "\x1b" ⌘⎋, "\uf700"–"\uf703" ⌘↑ ↓ ← →); `modifiers` add shift, option or control.
- `fk.menu_command(title: _Text, command: str, *, key: str | None=None, modifiers: Sequence[_Modifier] | None=None) -> MenuItem`: A menu item performing a command on whatever has focus; `key` as for `menu_item`.
- `fk.menu_separator() -> MenuItem`: A separator line.
- `fk.submenu(title: str, items: Sequence[MenuItem]) -> MenuItem`: A submenu.
- `fk.dynamic_submenu(title: str, items: Callable[[], Sequence[MenuItem]]) -> MenuItem`: A submenu built each time it opens.
- `fk.perform(command: str, *, window: WindowRef | None=None) -> bool`: Runs the command `command` in the focused window, or as if `window` were focused; False if nothing handles it.
- `fk.can_perform(command: str, *, window: WindowRef | None=None) -> bool`: Whether `perform(command, window=window)` would run something.
- `fk.toolbar_button(id: str, label: str, symbol: str, action: _Action) -> ToolbarItem`: A toolbar button: identifier, label, SF Symbol, action.
- `fk.toolbar_command(id: str, label: str, symbol: str, command: str) -> ToolbarItem`: A toolbar button performing a command.
- `fk.toolbar_search(id: str, query: Signal[str]) -> ToolbarItem`: A toolbar search field.
- `fk.toolbar_group(id: str, label: str, buttons: Sequence[ToolbarItem]) -> ToolbarItem`: Related buttons in one capsule.
- `fk.toolbar_picker(id: str, label: str, value: Signal[_T], choices: Sequence[tuple[str, str, _T]]) -> ToolbarItem`: Segments with SF Symbols: (label, symbol, value) choices.
- `fk.toolbar_space() -> ToolbarItem`: Flexible space.
- `fk.toolbar_fixed_space() -> ToolbarItem`: A fixed space.

## Windows and the app

**class `fk.Window`**: A window: built with options, then given to `App.window`, `App.settings`, `open_window` or `sheet`.
  - `Window(title: str, size: tuple[float, float] | None=None, view: View | None=None)`
  - `.size(width: float, height: float) -> Window`: The content size in points.
  - `.view(view: View) -> Window`: The window's content.
  - `.sidebar(view: View, *, hidden: Signal[bool] | None=None) -> Window`: A sidebar beside the content, as in Mail and the Finder.
  - `.inspector(view: View, *, hidden: Signal[bool] | None=None) -> Window`: An inspector after the content, as in Keynote.
  - `.toolbar(items: Sequence[ToolbarItem], *, style: Literal['unified', 'unified_compact', 'expanded', 'preference'] | None=None, customizable: str | None=None) -> Window`: A toolbar of `items`.
  - `.toolbar_search(query: Signal[str]) -> Window`: A search field in the toolbar, bound to `query`.
  - `.hide_title() -> Window`: Hides the title in the title bar.
  - `.transparent_title_bar() -> Window`: A title bar without its own background.
  - `.full_size_content() -> Window`: Content under the title bar and toolbar.
  - `.background(color: _Color) -> Window`: The window's background colour.
  - `.panel(style: Literal['floating', 'utility', 'hud']) -> Window`: Makes it a panel.
  - `.no_full_screen() -> Window`: No full screen: the green button only zooms.
  - `.remember_frame(name: str) -> Window`: Reopens it where the user left it.
  - `.tabbing(tabbing: Literal['automatic', 'preferred', 'disallowed'], group: str | None=None) -> Window`: How it joins the app's other windows as tabs.
  - `.on_command(command: str, action: _Action, enabled: Callable[[], object] | None=None) -> Window`: Handles the command `command` while this window is focused.
  - `.on_files_dropped(extensions: Sequence[str], action: Callable[[list[str]], object]) -> Window`: Files dropped on the window go to `action`: those with one of `extensions`, or any file if it's empty.
  - `.on_drop_files(extensions: Sequence[str], action: Callable[[list[str]], object]) -> Window`: Deprecated: `on_files_dropped`.

**class `fk.WindowRef`**: One of the app's open windows.
  - `.title: str` (attribute): The title; set it to change the title bar.
  - `.size() -> tuple[float, float]` (property): The content size in points.
  - `.is_open() -> bool` (property): Whether it's still open.
  - `.is_key() -> bool` (property): Whether it's the key window.
  - `.is_full_screen() -> bool` (property): Whether it's in full screen.
  - `.set_size(width: float, height: float) -> None`: Resizes the content.
  - `.close() -> None`: Closes it.
  - `.bring_to_front() -> None`: Brings it to the front and makes it key.
  - `.toggle_full_screen() -> None`: Into full screen, or out.

**class `fk.SheetHandle`**: A sheet showing a window's views.
  - `.window() -> WindowRef` (property): The sheet's window.
  - `.close() -> None`: Closes the sheet.

**class `fk.App`**: The app: its windows and menus, then `run()`, which returns when the app quits. `on_error(place, message)` hears of every failure where Ferrokit called into the app (a Python exception in a callback, an Objective-C exception, a panic); the app goes on.
  - `App(name: str, on_error: Callable[[str, str], object] | None=None)`
  - `.window(window: Window) -> App`: Adds a window to open at launch.
  - `.menu_bar_extra(extra: MenuBarExtra) -> App`: Adds an item to the right side of the menu bar.
  - `.menu_bar_only() -> App`: No Dock icon or main menu: the app is only its menu-bar extras (and any windows it opens).
  - `.settings(window: Window) -> App`: The app's Settings window (⌘,).
  - `.menu(title: str, items: Sequence[MenuItem]) -> App`: Adds a menu to the menu bar.
  - `.about(credits: str, link: tuple[str, str] | None=None) -> App`: Credits for About {app}.
  - `.dock_menu(items: Callable[[], Sequence[MenuItem]]) -> App`: Items for the Dock icon's menu.
  - `.documents(kind: DocumentType) -> App`: Makes this a document app for `kind`.
  - `.welcome(make: Callable[[], Window]) -> App`: A welcome window shown at launch instead of an untitled document.
  - `.on_command(command: str, action: _Action) -> App`: Handles a command when nothing nearer the focus does.
  - `.translations(tables: Mapping[str, str] | _Path) -> App`: The app's translations: {language: a `.strings` table's text} (`"Save" = "Sichern";`), or a folder of `<language>.strings` files. They name the languages the app speaks; `t` uses the first of the user's preferred languages it has. Added at once, so `t` translates before `run()` too. Declare them in `[tool.ferrokit] languages` for the bundle.
  - `.on_appearance_change(action: _Action) -> App`: Calls `action()` when Dark Mode or the accent colour changes (the user's setting, or `set_appearance`). Native views follow by themselves; this is for what the app draws or picks itself. Read `is_dark()` and `system_colors()` there.
  - `.on_open_url(action: Callable[[str], object]) -> App`: Links in the app's own URL schemes (`[tool.ferrokit] url-schemes`): `action(url)` gets each one opened while the app runs or that launched it (`myapp://open?id=3`), after its windows are up. macOS sends links only to the bundled app. The link comes percent-encoded, scheme first; anyone can send one, so read it as untrusted input.
  - `.crash_reports(handler: Callable[[CrashReport], object]) -> App`: Crash reports: from now on an exception nothing caught (outside Ferrokit's callbacks, which `on_error` hears about) on any thread, a panic in Ferrokit, or a hard crash in native code writes a report in `~/Library/Logs/<app>/Crashes` (`FERROKIT_CRASH_DIR` if set). At the next launch, once the windows are up, `handler(report)` gets each report not yet marked sent.
  - `.run(on_launch: _Action | None=None) -> None`: Shows the windows and runs until the app quits; `on_launch()` runs once they're on screen.
- `fk.windows() -> list[WindowRef]`: The app's windows, in the order they opened.
- `fk.focused_window() -> WindowRef | None`: The window commands go to.
- `fk.open_window(window: Window | Callable[[], Window]) -> WindowRef`: Opens a window now and returns it.
- `fk.open_tab(beside: WindowRef, window: Window) -> WindowRef`: Opens `window` as a new tab of `beside`.
- `fk.open_settings() -> WindowRef | None`: Opens the Settings window, if the app has one.
- `fk.set_dock_badge(badge: str | None) -> None`: The Dock icon's badge.
- `fk.dock_badge() -> str | None`: The Dock icon's badge, if any.

## Dialogs and services

- `fk.alert(title: str, message: str='', buttons: Sequence[str] | None=None, on_response: Callable[[int], object] | None=None, *, window: WindowRef | None=None, destructive: int | None=None, warning: bool=False) -> None`: An alert as a sheet; `on_response(index)` gets the button chosen.
- `fk.open_panel(on_done: Callable[[list[str] | None], object], *, window: WindowRef | None=None, extensions: Sequence[str] | None=None, multiple: bool=False, directories: bool=False, folder: _Path | None=None, message: str | None=None, prompt: str | None=None) -> None`: The Open panel as a sheet; `on_done` gets the paths, or None.
- `fk.save_panel(name: str, on_done: Callable[[str | None], object], *, window: WindowRef | None=None, directory: _Path | None=None) -> None`: The Save panel as a sheet; `on_done` gets the path, or None.
- `fk.sheet(window: Window | Callable[[], Window], *, parent: WindowRef | None=None, on_close: _Action | None=None) -> SheetHandle`: Shows a window's views as a sheet.
- `fk.set_appearance(appearance: Literal['system', 'light', 'dark']) -> None`: The app's appearance.
- `fk.is_dark() -> bool`: Whether the app looks dark now.
- `fk.open_url(url: str) -> bool`: Opens `url` in the app that handles it.
- `fk.move_to_trash(path: _Path) -> str`: Moves `path` to the Trash; where it is now.

## Translations and the user's locale

- `fk.t(key: str, **args: object) -> str`: `key` (the English text) translated into the app's language, or `key` itself. `{name}` placeholders are filled from the keyword arguments (`t("Open “{file}”", file=name)`), in whatever order the translation puts them.
- `fk.t_plural(n: int, one: str, other: str) -> str`: A count in the app's language: `t_plural(n, "{n} row", "{n} rows")`. A table keys every form by the English plural: `"{n} rows#one"`, `"{n} rows#few"`, `"{n} rows#many"`, and `"{n} rows"` (or `"{n} rows#other"`) for the rest. `{n}` is the number as the user's region writes it.
- `fk.language() -> str`: The language the app's strings are in: "de", "pt-BR"…, or "en".
- `fk.is_right_to_left() -> bool`: Whether the app lays out right to left (Arabic, Hebrew, Persian or Urdu): Ferrokit mirrors its layout then, as AppKit does.
- `fk.set_language(language: str | None=None) -> None`: Uses `language` instead of the user's choice, or the user's again with None: for checks and in-app language pickers. Strings already shown stay as they are.
- `fk.plural_category(language: str, n: int) -> Literal['one', 'few', 'many', 'other']`: The plural category of `n` in `language` (CLDR's rules for integers).
- `fk.parse_strings(text: str) -> dict[str, str]`: Parses a `.strings` table (`"key" = "value";`) into a dict.
- `fk.format_number(value: float, decimals: int=0, locale: str | None=None) -> str`: `value` with `decimals` decimals, grouped and pointed as the user's region writes numbers (1,234.5; 1.234,5 in Germany), or as `locale` ("de_DE") does.
- `fk.format_date(when: datetime.datetime | float, template: str) -> str`: `when` (a datetime, or seconds since 1970; a naive datetime is local time) as the user's locale writes the date format `template`: "EEEEdMMMM" is "Friday, 31 October" in English and "Freitag, 31. Oktober" in German; also "MMMd", "yMMM", "EEE", "jm".
- `fk.local_day(when: datetime.datetime | float) -> int`: The calendar day `seconds` since 1970 falls on in the user's time zone, in days from 1 January 1970: a key for "done today" and streaks that stays right through daylight saving.
- `fk.local_day_start(day: int) -> float`: Local midnight at the start of `day` (a `local_day`), in seconds since 1970.
- `fk.today() -> int`: Today, as a `local_day`.
- `fk.weekday(day: int) -> int`: The weekday of a `local_day`: 0 for Monday to 6 for Sunday.

## Work off the main thread

- `fk.spawn(work: Callable[[], _T], on_done: Callable[[_T], object]) -> None`: Runs `work()` on a background thread, then `on_done(result)` on the main thread, where it can set signals.

**class `fk.Stream`**: A running `stream`.
  - `.cancel() -> None`: Stops it: no more items reach `on_item`, `on_done` doesn't run, and the generator is closed once the item it's computing is ready.
  - `.is_cancelled() -> bool` (property): Whether `cancel()` was called.
  - `.is_finished() -> bool` (property): Whether the generator is done (exhausted, failed or closed).
  - `.cancelled() -> bool` (property): Deprecated: `is_cancelled`.
  - `.finished() -> bool` (property): Deprecated: `is_finished`.
- `fk.stream(iterable: Iterable[_T], on_item: Callable[[_T], object], on_done: _Action | None=None) -> Stream`: Pulls items from `iterable` on a background thread and calls `on_item(item)` on the main thread for each, then `on_done()`; returns a `Stream` whose `cancel()` stops it.

**class `fk.Reporter`**: What `spawn_with_progress`'s work reports how far it is through.
  - `.report(fraction: float) -> None`: How far the job is, 0 to 1 (cheap to call often).
- `fk.spawn_with_progress(progress: Signal[float | None], work: Callable[[Reporter], _T], on_done: Callable[[_T], object]) -> None`: `spawn` for a long job: `progress` reads 0.0 at once, the fractions `work` reports, and None once it's done, just before `on_done(result)`.

**class `fk.Cancel`**: Tells a resource's load whether its result is still wanted.
  - `.is_cancelled() -> bool`: Whether a newer load replaced this one.

**class `fk.Resource`**: A value loaded on a background thread: `fetch(source(), cancel)`, again whenever the signals `source` reads change; only the newest result shows.
  - `Resource(source: Callable[[], _S], fetch: Callable[[_S, Cancel], _T])`
  - `.get() -> _T | None`: The latest loaded value (subscribing); None before the first.
  - `.peek() -> _T | None`: The latest value, without subscribing.
  - `.is_loading() -> bool`: Whether a load is running (subscribing).
  - `.loading() -> bool`: Deprecated: `is_loading()`.
  - `.error() -> str | None`: The latest finished load's error text, if it failed.
  - `.refetch() -> None`: Loads again with the same inputs.
- `fk.later(f: _Action) -> None`: Runs `f` on a later pass of the main run loop.
- `fk.quit() -> None`: Ends the app.

## Measurements and self-checks

**class `fk.CrashReport`**: A report of a crash in an earlier run (see `App.crash_reports`).
  - `.path() -> str` (property): The report's file.
  - `.text() -> str` (property): What it says: the app and its version, macOS, when, the thread, the exception or panic and where, and the traceback.
  - `.when() -> float | None` (property): When the app crashed, in seconds since 1970.
  - `.mark_sent() -> None`: Moves the report to the `Sent` folder beside it, so it isn't handed to the app again: call it once it's sent (or the user declined).

## Documents

**class `fk.Document`**: An open document: its content and its file.
  - `.content() -> Signal[Any]` (property): The content: bind views to it, or set it, to edit the document.
  - `.path() -> str | None` (property): The file, once opened or saved.
  - `.title() -> str` (property): The name in the title bar.
  - `.window() -> WindowRef | None` (property): The document's window, while it's open.
  - `.is_edited() -> bool`: Whether the content differs from the file.

**class `fk.DocumentType`**: One kind of document, for `App.documents`: its file extensions (the first for new files), `empty()` (a new document's content) and `view(document)` (its window's views; `document.content` is a signal). - `read(path)` returns a file's content (Open…, Open Recent, Revert); raise to refuse it (not UTF-8, say). - `write(content, path)` saves it, given a new file in a temporary folder that replaces the document's once it returns. `write_returning(content, path)` instead writes in place and returns the content the document holds after saving (a database whose staged changes saving commits). - Without either, documents are read-only (a viewer): the File menu still offers New, Save and Save As…, and saving raises OSError. - `related`: suffixes of files beside each document that it reads and writes too (a SQLite database's "-wal"); see `related_files`. - `toolbar(document)` returns each window's toolbar items; `size` is new windows' size; `window(w)` styles each window (`Window`'s methods). It isn't given the document, so per-document panes go in the view (an `fk.split`), not `Window.sidebar`.
  - `DocumentType(extensions: Sequence[str], empty: Callable[[], Any], view: Callable[[Document], View], *, read: Callable[[str], Any] | None=None, write: Callable[[Any, str], object] | None=None, write_returning: Callable[[Any, str], Any] | None=None, related: Sequence[str] | None=None, toolbar: Callable[[Document], Sequence[ToolbarItem]] | None=None, size: tuple[float, float] | None=None, window: Callable[[Window], Window] | None=None)`

**class `fk.RelatedFiles`**: Access to the files beside a document, until `close()`.
  - `.paths() -> list[str]` (property)
  - `.close() -> None`
- `fk.new_document() -> WindowRef | None`: Opens a new, empty document.
- `fk.open_document(path: _Path) -> WindowRef`: Opens the document at `path` (OSError if it can't be read).
- `fk.choose_documents() -> None`: Shows the Open panel for the app's document types.
- `fk.save_document(window: WindowRef) -> None`: Saves the document in `window` to its file.
- `fk.save_document_as(window: WindowRef, path: _Path) -> None`: Saves the document in `window` to `path`.
- `fk.revert_document(window: WindowRef) -> None`: Reads the document back from its file.
- `fk.document_edited(window: WindowRef) -> bool`: Whether the document in `window` has unsaved changes.
- `fk.recent_documents() -> list[str]`: The recent documents, newest first.
- `fk.set_recent_documents(paths: Sequence[_Path]) -> None`: Replaces File ▸ Open Recent's list.
- `fk.remember_access(path: _Path) -> None`: Keeps access to `path` for later launches (App Sandbox).
- `fk.regain_access(path: _Path) -> bool`: Reaches `path` again in the App Sandbox.
- `fk.show_welcome() -> bool`: Shows the welcome window.
- `fk.welcome_window() -> WindowRef | None`: The welcome window, while it's open.
- `fk.related_files(document: _Path, suffixes: Sequence[str]) -> RelatedFiles`: Access to the files beside `document` named by these suffixes.
- `fk.quick_look(paths: Sequence[_Path], index: int=0) -> None`: Opens the Quick Look panel on `paths`.
- `fk.close_quick_look() -> None`: Closes the Quick Look panel.
- `fk.is_quick_look_open() -> bool`: Whether the Quick Look panel is open.
- `fk.thumbnail(path: _Path | Callable[[], _Path | None], *, size: tuple[float, float] | None=None) -> View`: A file's thumbnail, as the Finder draws it.
- `fk.focused_value(name: str, *, window: WindowRef | None=None) -> Any`: The value published under `name` nearest the focus (or as if `window` were focused), or None.
- `fk.format_menu() -> list[MenuItem]`: TextEdit's Format menu, for rich text editors.
- `fk.customize_toolbar_item() -> MenuItem`: Customize Toolbar…, for a View menu.

## The visual layer

**class `fk.Shadow`**: A drop shadow: blur `radius`, offset `y` (down) and `x`, `color`.
  - `Shadow(radius: float, y: float, *, x: float=0.0, color: _Color | None=None)`
  - `.radius() -> float` (property)
  - `.x() -> float` (property)
  - `.y() -> float` (property)

**class `fk.Animation`**: How an animated change moves: `Animation.ease_in_out(0.3)`, `Animation.spring(0.5, 0.7)`, `Animation.bouncy()`…
  - `.ease_in_out(seconds: float) -> Animation`
  - `.ease_out(seconds: float) -> Animation`
  - `.ease_in(seconds: float) -> Animation`
  - `.linear(seconds: float) -> Animation`
  - `.spring(response: float, damping: float) -> Animation`
  - `.bouncy() -> Animation`
  - `.snappy() -> Animation`
  - `.smooth() -> Animation`
  - `.progress(seconds: float) -> float`: How far along it is `seconds` in: 0 at the start, 1 at the end.
  - `.duration() -> float` (property): How long it takes, in seconds.

**class `fk.Keyframes`**: Values a signal goes through, each with its own animation: `Keyframes(1).to(1.2, 0.1).to(1, 0.2)`.
  - `Keyframes(value: float | None=None)`
  - `.to(value: float, seconds: float) -> Keyframes`
  - `.linear(value: float, seconds: float) -> Keyframes`
  - `.with_animation(value: float, animation: Animation) -> Keyframes`
  - `.repeating() -> Keyframes`
  - `.duration() -> float` (property)
- `fk.animate(value: Signal[float], to: float, animation: Animation | None=None) -> None`: Animates the float signal `value` to `to`, setting it every frame.
- `fk.keyframes(value: Signal[float], frames: Keyframes) -> None`: Runs `value` through `frames`.
- `fk.stop_animation(value: Signal[float]) -> None`: Stops what's animating `value`, leaving it where it is.
- `fk.animated(f: Callable[[], _T], animation: Animation | None=None) -> _T`: Runs `f`; the views its changes add, remove or move animate.
- `fk.prefers_reduced_motion() -> bool`: Whether the user asked for less motion (Accessibility settings).
- `fk.has_liquid_glass() -> bool`: Whether this Mac draws Liquid Glass (macOS 26 or later).
- `fk.system_colors() -> dict[str, str | bool]`: The system colours as shown now (hex), and "dark".
- `fk.toolbar_popover(id: str, label: str, symbol: str, content: Callable[[], View]) -> ToolbarItem`: A toolbar button showing `content()` in a popover.

**class `fk.Painter`**: Draws on a canvas; valid only while its draw function runs.
  - `.width() -> float` (property)
  - `.height() -> float` (property)
  - `.set_opacity(opacity: float) -> None`
  - `.fill_rect(x: float, y: float, w: float, h: float, color: _Color, *, radius: float=0.0) -> None`
  - `.stroke_rect(x: float, y: float, w: float, h: float, color: _Color, width: float=1.0) -> None`
  - `.fill_circle(cx: float, cy: float, r: float, color: _Color) -> None`
  - `.stroke_circle(cx: float, cy: float, r: float, color: _Color, width: float=1.0) -> None`
  - `.stroke_arc(cx: float, cy: float, r: float, start: float, end: float, color: _Color, width: float=1.0) -> None`: An arc from `start` to `end` degrees, clockwise from twelve o'clock.
  - `.line(x1: float, y1: float, x2: float, y2: float, color: _Color, width: float=1.0) -> None`
  - `.polyline(points: Iterable[tuple[float, float]], color: _Color, width: float=1.0) -> None`
  - `.fill_polygon(points: Iterable[tuple[float, float]], color: _Color) -> None`
  - `.text(x: float, y: float, text: str, *, size: float=13.0, color: _Color | None=None, align: _Align='start', bold: bool=False) -> None`
  - `.measure(text: str, size: float=13.0) -> tuple[float, float]`
- `fk.canvas(draw: Callable[[Painter], object], *, on_hover: Callable[[tuple[float, float] | None], object] | None=None, on_click: Callable[[float, float], object] | None=None, on_double_click: Callable[[float, float], object] | None=None, on_drag: Callable[[str, float, float], object] | None=None, on_scroll: Callable[[float, float], object] | None=None, on_magnify: Callable[[float], object] | None=None, description: _Text | None=None, draggable: Callable[[], _DragItem | None] | None=None, exportable: str | None=None, min_size: tuple[float, float] | None=None) -> View`: A view drawn by `draw(painter)`, redrawn when the signals it reads change.
- `fk.native(make: Callable[[], Any], *, update: Callable[[Any], object] | None=None, measure: Callable[[Any], tuple[float, float]] | None=None, flexible: tuple[bool, bool]=..., on_remove: Callable[[Any], object] | None=None) -> View`: Wraps an NSView Ferrokit doesn't have: `make()` returns a PyObjC view (or a live NSView's address as an int), built once; `update(view)` changes it in place whenever a signal it read changes; `flexible` (across, down) is (True, True) by default.

## Controls

- `fk.gauge(value: float | Callable[[], float], max: float, *, warning: float | None=None, critical: float | None=None, discrete: bool=False) -> View`: A level meter, yellow past `warning` and red past `critical`.
- `fk.rating(value: Signal[float], max: int=5) -> View`: Stars bound two ways to `value`.
- `fk.link(title: str, url: str) -> View`: A link that opens `url`.
- `fk.path_control(path: Signal[str]) -> View`: A folder path; clicking a folder chooses it.
- `fk.radio_group(value: Signal[_T], options: _Options[_T], *, horizontal: bool=False) -> View`: Radio buttons bound by value to `value`.
- `fk.tabs(value: Signal[_T], pages: Sequence[tuple[str, _T, View]], *, style: Literal['bordered', 'segmented']='bordered') -> View`: Pages under tabs, bound by value to `value`.
- `fk.token_field(value: Signal[list[str]], placeholder: str | None=None, *, suggestions: Sequence[str] | None=None) -> View`: Tokens bound two ways to `value`, completing from `suggestions`.

## Media and services

- `fk.pdf_view(source: Callable[[], _Path | bytes | None], *, page: Signal[int] | None=None, page_count: Signal[int] | None=None, highlight: Callable[[], str | None] | None=None, layout: Literal['continuous', 'single', 'two_up']='continuous') -> View`: A PDF (from a path or bytes), with its page bound to `page`.
- `fk.video_player(path: Callable[[], _Path | None] | None=None, *, url: Callable[[], str | None] | None=None, playing: Signal[bool] | None=None, time: Signal[float] | None=None, duration: Signal[float] | None=None, muted: _Bool | None=None, loops: bool=False, controls: Literal['inline', 'floating', 'none']='inline') -> View`: A video, from a file or a URL.

**class `fk.WebPage`**: A web page to show in `web_view`, steered from Python.
  - `WebPage()`
  - `.load(url: str) -> None`: Loads a web address or a `file://` URL.
  - `.load_html(html: str, base_url: str | None=None) -> None`
  - `.load_file(path: _Path) -> None`: Shows a local HTML file, allowed to read its folder.
  - `.title() -> str` (property)
  - `.url() -> str` (property)
  - `.is_loading() -> bool` (property)
  - `.can_go_back() -> bool` (property)
  - `.can_go_forward() -> bool` (property)
  - `.back() -> None`
  - `.forward() -> None`
  - `.reload() -> None`
  - `.evaluate(script: str, on_done: Callable[[str | None, str | None], object] | None=None, *, then: Callable[[str | None, str | None], object] | None=None) -> None`: Runs JavaScript; `on_done(result, error)`. (`then=` is deprecated.)
- `fk.web_view(page: WebPage, *, links_open_in_browser: bool=False) -> View`: Shows `page`.
- `fk.column_browser(items: Callable[[], Sequence[_T]], *, title: Callable[[_T], str] | None=None, key: Callable[[_T], object] | None=None, icon: Callable[[_T], str | None] | None=None, selection: Signal[Any] | None=None, on_activate: Callable[[_T], object] | None=None, column_width: float | None=None) -> View`: Finder's column view over a tree (items with `children`).
- `fk.notify(title: str, *, subtitle: str | None=None, body: str | None=None, sound: bool=False, id: str | None=None, daily_at: tuple[int, int] | None=None, on_click: _Action | None=None) -> None`: Posts a notification, now or every day at `daily_at` (hour, minute).
- `fk.cancel_notification(id: str) -> None`
- `fk.notifications_supported() -> bool`: Whether the app can post notifications (it must be a bundle).
- `fk.print_view(window: WindowRef, title: str, view: View) -> None`: Prints `view` from `window` (the Print sheet).
- `fk.pdf_data(view: View) -> bytes`: `view` laid out on pages, as a PDF.
- `fk.save_pdf(view: View, path: _Path) -> None`
- `fk.reveal_in_finder(paths: Sequence[_Path]) -> None`
- `fk.file_dates(path: _Path) -> dict[str, datetime.datetime | None]`: A file's "created", "modified" and "opened" dates.
- `fk.has_full_disk_access() -> bool`
- `fk.asks_before_reading(path: _Path, full_disk_access: bool) -> bool`: Whether macOS asks the user before the app reads `path`.
- `fk.share_button(items: Callable[[], Sequence[str | _Path]], *, title: str | None=None) -> View`: The Share button (text, URLs, files).
- `fk.FULL_DISK_ACCESS_SETTINGS: str`

**class `fk.MenuBarExtra`**: An item on the right side of the menu bar: a menu or a panel.
  - `MenuBarExtra(symbol: str, *, title: _Text | None=None, accessibility_label: str | None=None, menu: Sequence[MenuItem] | None=None, panel: View | None=None)`

## DataFrames at a glance

- `fk.show(data, title='Data', *, process=None)`: Shows a data frame (anything with __arrow_c_stream__: Polars, pandas, pyarrow) in a native window: every row, sortable by any column, a toolbar search over the text columns, a filter editor over every column (the toolbar's Filter), and the selected row in an inspector. Returns when the app quits; called while an app is running, it opens a window and returns at once. With `process=True` (the default in a Jupyter notebook, whose kernel can't run an app) the window opens in a separate Python process, which gets a copy of the data, and `show` returns the process (a `subprocess.Popen`). An app made with `ferrokit bundle` has no interpreter to start, so there it's a RuntimeError.

## asyncio in the app

- `fk.spawn_local(coro: Coroutine[Any, Any, _T]) -> asyncio.Task[_T]`: Runs the coroutine `coro` on the main thread, in the app's run loop: between its awaits it can set signals and touch views, and everything asyncio offers works inside it (`asyncio.sleep`, `asyncio.to_thread` for blocking work, sockets, task groups). Returns its `asyncio.Task`: `cancel()` stops it at the await it's waiting at. An exception it raises is reported, as a callback's is. Call from the main thread.
- `async fk.alert_async(title: str, message: str='', buttons: Sequence[str] | None=None, *, window: _fk.WindowRef | None=None, destructive: int | None=None, warning: bool=False) -> int`: `alert` for a `spawn_local` task: the index of the button chosen.
- `async fk.open_panel_async(*, window: _fk.WindowRef | None=None, extensions: Sequence[str] | None=None, multiple: bool=False, directories: bool=False, folder: str | None=None, message: str | None=None, prompt: str | None=None) -> list[str] | None`: `open_panel` for a `spawn_local` task: the chosen paths, or None.
- `async fk.save_panel_async(name: str, *, window: _fk.WindowRef | None=None, directory: str | None=None) -> str | None`: `save_panel` for a `spawn_local` task: the chosen path, or None.

**class `fk.Reply`**: How a sheet from `sheet_async` answers: `send(value)` or `cancel()`; either closes the sheet. For the sheet's buttons.
  - `Reply(fut: asyncio.Future[Any])`
  - `.send(value: object) -> None`: Answers with `value` and closes the sheet.
  - `.cancel() -> None`: Answers None and closes the sheet.
- `async fk.sheet_async(make: Callable[[Reply], _fk.Window], *, parent: _fk.WindowRef | None=None) -> Any`: Shows the window `make(reply)` builds as a sheet and waits for its answer: what its buttons `reply.send(...)`, or None if it was cancelled or closed another way. Cancelling the task closes the sheet. As with `sheet`, the signals `make` creates belong to the sheet.

## Updates through Sparkle: `ferrokit.updates`

`from ferrokit import updates`. Ferrokit starts Sparkle by itself when the bundle has it (`[tool.ferrokit.updates]`); these do nothing without it.

**class `updates.Found`**: The feed has a newer version than this one.
  - `.version: str` (attribute)

**class `updates.UpToDate`**: The check found nothing newer.

**class `updates.ReadyOnQuit`**: The update is downloaded and checked, and installs when the app quits (Sparkle's automatic updates, or the user chose Install on Quit).
  - `.version: str` (attribute)

**class `updates.Failed`**: A check or an update failed: the feed couldn't be read, the download or its signature was bad, the install failed.
  - `.message: str` (attribute)
- `updates.available() -> bool`: Whether the app has Sparkle (it was bundled with updates).
- `updates.check() -> None`: Checks for updates as **Check for Updates…** does: Sparkle shows its progress and what it finds.
- `updates.check_in_background() -> None`: Checks without showing anything unless there's an update (as Sparkle's scheduled checks do). With automatic checks and downloads both on, an update is downloaded and installed when the app quits.
- `updates.can_check() -> bool`: Whether a check can start now (there's Sparkle and none is running).
- `updates.automatic_checks() -> bool`: Whether Sparkle checks on its schedule (daily by default). Sparkle asks the user at the second launch; this is their answer, or what the app set.
- `updates.set_automatic_checks(on: bool) -> None`: Turns scheduled checks on or off (a setting in the app's Settings).
- `updates.automatic_downloads() -> bool`: Whether updates found by scheduled checks download on their own and install when the app quits (only while automatic checks are on too).
- `updates.set_automatic_downloads(on: bool) -> None`: Turns automatic downloads on or off.
- `updates.last_check() -> datetime | None`: When Sparkle last checked, if it has.
- `updates.on_event(f: Callable[[UpdateEvent], object]) -> None`: Calls `f` with what the updater does: `Found(version)`, `UpToDate()`, `ReadyOnQuit(version)`, `Failed(message)`. Sparkle shows its own windows for checks the user starts; this is for the app's own status (a line in Settings) and for checks. If the bundle is set up for updates but Sparkle couldn't start, `f` hears that first, as `Failed`.

## Self-checks: `ferrokit.testing`

- `testing.failures() -> list[tuple[str, str]]`: Every failure reported so far (the last 100), oldest first: where it happened ("a button's action") and what (the traceback).
- `testing.timings() -> list[tuple[str, float]]`: Timings Ferrokit recorded (milliseconds): data handover, launch...
- `testing.footprint_mb() -> float`: The process's memory footprint, in MB (as Activity Monitor shows).
- `testing.snapshot(directory: str) -> None`: Saves each window's image as `<directory>/<title>.png` (AppKit's own drawing; no screen-recording permission needed), creating the folder.
- `testing.crash_reports(folder: str) -> list[CrashReport]`: The crash reports in `folder` not yet marked sent, oldest first: what `App.crash_reports` hands the app at launch. Checks point `FERROKIT_CRASH_DIR` at a folder of their own.
- `testing.scroll_bench(rows: int, jumps: int, *, index: int=0, window: WindowRef | None=None) -> tuple[float, float]`: Scrolls a table (an `fk.table`, picked by `index` and `window` as in the other table helpers) through `rows` rows in `jumps` jumps, drawing each: (total ms, worst ms). ValueError if the table shows fewer than `rows` rows.
- `testing.check(name: str, ok: bool, note: str='') -> None`: Reports one check: `[check] <name> PASS|FAIL <note>`.
- `testing.skip(name: str, why: str) -> None`: Reports a check that couldn't run here (not a failure).
- `testing.finish() -> None`: Prints `[check] done, <n> failed` and exits (non-zero on failures).
- `testing.wait_until(seconds: float, condition: Callable[[], Any], on_done: Callable[[bool], Any] | None=None, *, timeout_ms: int | None=None, then: Callable[[bool], Any] | None=None) -> None`: Calls `on_done(True)` once `condition()` is true, or `on_done(False)` after `seconds`, without blocking the app. (`timeout_ms=` and `then=` are deprecated; a whole number of 100 or more is read as milliseconds, with a warning, as the alphas took it.)
- `testing.soak(actions: dict[str, tuple[int, Callable[[random.Random], Any]]], *, minutes: float | None=None, interval: float | None=None, seed: int | None=None, interval_ms: int | None=None) -> None`: Runs a soak test, then exits: random user actions for a long time, watching for hangs and growth. `actions` maps a name to its weight (how often it's picked, relative to the others) and what it does, given a `random.Random` seeded from the run, so a run's seed repeats it. One action runs every `interval` seconds (default 0.12) for `minutes` (default 10); the environment's `SOAK`, `SOAK_MS`, `SOAK_SEED` and `SOAK_ONLY=<action>` set them when the arguments don't. It logs to stderr: `[soak] start seed ...`, a `sample` (footprint, live views and signals) every 30 s, `hang` when the main thread stalls past 2 s, `exception in <action>` for an action that raised, then `growth` and `done`. Call it once the windows are up (from `on_launch`); the exit status is 1 if a hang was seen. (`interval_ms=` is deprecated.)
- `testing.edit(name: str, text: str, *, window: WindowRef | None=None) -> None`: Sets the text of the field `name`, as typing it would.
- `testing.compose(name: str, marked: str, commit: str, *, window: WindowRef | None=None) -> None`: Types into the text editor `name` as an input method does: `marked` while composing ("とうきょう"), then `commit` in its place ("東京").
- `testing.text_of(name: str, *, window: WindowRef | None=None) -> str`: The text in the field `name`.
- `testing.press(name: str, *, window: WindowRef | None=None) -> bool`: Clicks the control `name`; False if it's disabled.
- `testing.is_enabled(name: str, *, window: WindowRef | None=None) -> bool`: Whether the control `name` is enabled.
- `testing.exists(name: str, *, window: WindowRef | None=None) -> bool`: Whether a control named `name` is showing.
- `testing.labels(*, window: WindowRef | None=None) -> list[str]`: The text of every label showing.
- `testing.frame(name: str, *, window: WindowRef | None=None) -> tuple[float, float, float, float]`: (x, y, width, height) of the view `name` in the window, from its top left.
- `testing.focus(name: str, *, window: WindowRef | None=None) -> bool`: Puts the keyboard focus in the control `name`.
- `testing.focused(*, window: WindowRef | None=None) -> str | None`: The name of the field being typed in, if any.
- `testing.tab(*, window: WindowRef | None=None) -> bool`: Presses Tab in the field being typed in.
- `testing.selection(*, window: WindowRef | None=None) -> tuple[int, int] | None`: (start, length) of the selection in the field being typed in.
- `testing.shortcut(key: str, shift: bool=False, *, window: WindowRef | None=None) -> bool`: Performs ⌘key (⇧⌘ with shift) through the menu bar.
- `testing.click_sheet_button(title: str, *, window: WindowRef | None=None) -> bool`: Clicks the button titled `title` of the sheet (an alert) on the window. Given the sheet itself (the focused window can be), its parent's sheet. (Finds by title, as `click_button` does; `press` finds a control by its accessibility name.)
- `testing.press_sheet_button(title: str, *, window: WindowRef | None=None) -> bool`: Deprecated: `click_sheet_button`.
- `testing.ax_elements(*, window: WindowRef | None=None) -> list[dict[str, Any]]`: The accessibility tree as VoiceOver sees it: role, subrole, name, label, value, depth.
- `testing.ax_audit(*, window: WindowRef | None=None) -> list[str]`: What VoiceOver users would miss; empty when all is well.
- `testing.dark_views(*, window: WindowRef | None=None) -> tuple[int, int]`: (dark, total) views in the window.
- `testing.light_views(*, window: WindowRef | None=None) -> list[str]`: The class names of the window's views that draw light now.
- `testing.table_rows(*, index: int=0, window: WindowRef | None=None) -> int`: The number of rows the table shows. `index` (here and in the other table helpers) picks a table when the window has several: 0 is the first in layout order.
- `testing.table_columns(*, index: int=0, window: WindowRef | None=None) -> list[str]`: The column titles, in the order shown.
- `testing.table_row(position: int, *, index: int=0, window: WindowRef | None=None) -> list[str]`: The cells of the row shown at `position` (0 the top), as ⌘C copies them.
- `testing.table_selection(*, index: int=0, window: WindowRef | None=None) -> list[int]`: The selected rows (row numbers of the data).
- `testing.outline_select(name: str, *, index: int=0, window: WindowRef | None=None) -> bool`: Selects the row titled `name` in an outline or sidebar, as a click does; False if no shown row has that title.
- `testing.outline_selected(*, index: int=0, window: WindowRef | None=None) -> str | None`: The title of the outline's or sidebar's selected row.
- `testing.table_sort(column: str, ascending: bool=True, *, index: int=0, window: WindowRef | None=None) -> None`: Sorts by `column`, as a header click does.
- `testing.table_select(positions: list[int], *, index: int=0, window: WindowRef | None=None) -> None`: Selects the rows shown at `positions`, as clicks do.
- `testing.table_key(name: str, *, index: int=0, window: WindowRef | None=None) -> None`: Presses "return", "delete", "space", "left" or "right" in the table (left and right move the focused cell, with `cell_focus`).
- `testing.table_edit(position: int, column: str, text: str, *, finish: bool=True, index: int=0, window: WindowRef | None=None) -> bool`: Edits a cell as the user does: double-click, type, Return. `finish=False` leaves out the Return: the text is still being typed, to check what saving, closing or quitting then does.
- `testing.table_menu(position: int, title: str, *, index: int=0, window: WindowRef | None=None) -> bool`: Chooses `title` in the row's right-click menu.
- `testing.table_icon_click(position: int, column: str, *, index: int=0, window: WindowRef | None=None) -> bool`: Clicks the icon button of a column made with `icon_action`, in the row shown at `position`. False if that cell shows no icon.
- `testing.table_drop_urls(urls: list[str], position: int, *, index: int=0, window: WindowRef | None=None) -> bool`: Drops web addresses above the row shown at `position`, as a link dragged from a browser. Returns whether the table took them.
- `testing.table_focused_column(*, index: int=0, window: WindowRef | None=None) -> str | None`: The focused cell's column, for a table with `cell_focus`.
- `testing.sheet_window(*, window: WindowRef | None=None) -> WindowRef | None`: The sheet showing on the window (an alert, a sheet), if any. Given the sheet itself (the focused window can be), that sheet.
- `testing.type_text(text: str, *, name: str | None=None, window: WindowRef | None=None) -> None`: Types `text` at the end of a text editor (the one named `name`, or the window's first), as one undoable step.
- `testing.undo(*, name: str | None=None, window: WindowRef | None=None) -> None`: Undoes a text editor's latest step.
- `testing.menu_titles(*path: str) -> list[str]`: The titles in a menu of the menu bar, by path: `menu_titles("File")`, `menu_titles("File", "Open Recent")` (as it shows when opened).
- `testing.sheet_buttons(*, window: WindowRef | None=None) -> list[str]`: The button titles of the sheet on the window, sorted. Given the sheet itself (the focused window can be), its own.
- `testing.perform_close(*, window: WindowRef | None=None) -> None`: Closes the window as its close button does (a changed document asks).
- `testing.edited_dot(*, window: WindowRef | None=None) -> bool`: Whether the window's close button shows the edited dot.
- `testing.represented_path(*, window: WindowRef | None=None) -> str | None`: The file the window's title bar stands for (its proxy icon).
- `testing.window_frame(*, window: WindowRef | None=None) -> tuple[float, float, float, float]`: The window's frame on screen: x, y (up from the bottom), width, height.
- `testing.open_urls(urls: list[str]) -> bool`: Hands `urls` to the app as macOS does when links in its schemes are opened, so `App.on_open_url` can be checked from source (macOS sends real links only to the bundled app). False if one isn't a URL or the app has no `on_open_url`.
- `testing.set_window_frame(x: float, y: float, width: float, height: float, *, window: WindowRef | None=None) -> None`: Moves and sizes the window.
- `testing.remember_open_documents() -> None`: Remembers the documents open now, as quitting does (they reopen at the next launch when the user keeps windows).
- `testing.style_at(at: int, *, name: str | None=None, window: WindowRef | None=None) -> TextStyle`: The style of a text editor's character at index `at`, as shown.
- `testing.complete(*, name: str | None=None, window: WindowRef | None=None) -> list[str]`: Opens a text editor's completion list at the caret; the words offered.
- `testing.select_text(start: int, end: int, *, name: str | None=None, window: WindowRef | None=None) -> None`: Selects `text[start:end]` in a text editor, as the user would.
- `testing.canvases(prefix: str='', *, window: WindowRef | None=None) -> list[tuple[str, list[str]]]`: (description, drawing) of each canvas or chart whose VoiceOver description starts with `prefix`: the drawing is one line per operation (`fill rect 10,20 30x40 Blue`, `stroke arc 50,50 r40 0-144 Green`).
- `testing.canvas_click(prefix: str, x: float, y: float, *, index: int=0, window: WindowRef | None=None) -> bool`: Clicks a canvas (found by its description) at `x, y`, running its `on_click`; False if it has none.
- `testing.canvas_png(prefix: str, *, index: int=0, window: WindowRef | None=None) -> bytes | None`: A canvas or chart as PNG bytes (what its Copy Image copies).
- `testing.click_view(name: str, *, starts_with: bool=False, window: WindowRef | None=None, prefix: bool | None=None) -> bool`: Clicks the clickable view (`on_click`) VoiceOver names `name` (with `starts_with`, whose name starts with "`name`, ": a card named by its text), as the mouse does. False if there's none. (`prefix=` is deprecated.)
- `testing.hover_view(name: str, inside: bool=True, *, starts_with: bool=False, window: WindowRef | None=None, prefix: bool | None=None) -> bool`: Moves the pointer into (or out of) a clickable view (see `click_view`).
- `testing.visible_labels(*, window: WindowRef | None=None) -> list[str]`: The labels shown fully (not hidden or faded), outside sidebars.
- `testing.outline_icon_color(name: str, *, index: int=0, window: WindowRef | None=None) -> str | None`: The colour of the icon on the outline's row `name` ("Green"), or None.
- `testing.set_time(hour: int, minute: int, *, window: WindowRef | None=None) -> bool`: Sets the window's time picker, as picking a time does.
- `testing.hold_notifications() -> None`: From now on `notify` records notifications instead of posting them.
- `testing.sent_notifications() -> list[dict[str, Any]]`: The notifications recorded since `hold_notifications`: id, title, subtitle, body, sound, daily ((hour, minute) or None).
- `testing.click_notification(id: str) -> bool`: Runs the notification's click action, as clicking it would.
- `testing.menu_bar_titles() -> list[str]`: The menu-bar extras' titles.
- `testing.menu_bar_click(index: int=0) -> bool`: Clicks a menu-bar extra: its panel or menu opens.
- `testing.menu_bar_panel_shown(index: int=0) -> bool`: Whether a menu-bar extra's panel is showing.
- `testing.menu_bar_panel_labels(index: int=0) -> list[tuple[str, bool]]`: The labels in a menu-bar extra's panel, each with whether it lies wholly inside the panel.
- `testing.menu_bar_close(index: int=0) -> None`: Closes a menu-bar extra's panel.
- `testing.pdf_text(data: bytes) -> str`: A PDF's text, as PDFKit reads it ("" if unreadable).
- `testing.canvas_info(prefix: str='', *, window: WindowRef | None=None) -> list[tuple[str, str, float, float]]`: (description, VoiceOver role, width, height) of each canvas or chart whose description starts with `prefix`.
- `testing.canvas_scroll(prefix: str, dx: float, dy: float, x: float, y: float, *, index: int=0, window: WindowRef | None=None) -> bool`: Scrolls a canvas or chart as a trackpad does; whether it used it.
- `testing.canvas_magnify(prefix: str, amount: float, x: float, y: float, *, index: int=0, window: WindowRef | None=None) -> bool`: Pinches a canvas or chart (0.5 is 50% larger); whether it used it.
- `testing.tab_view(*, window: WindowRef | None=None) -> dict[str, Any]`: The window's tab view: style ("segmented", "bordered"), tabs, selected, and segments (of a segmented control, or None).
- `testing.select_tab(index: int, *, window: WindowRef | None=None) -> None`: Chooses the tab at `index`, as a click on it does.
- `testing.level_indicators(*, window: WindowRef | None=None) -> list[dict[str, Any]]`: Gauges and ratings: style, value, warning, critical, editable.
- `testing.set_level(style: str, value: float, *, window: WindowRef | None=None) -> bool`: Sets the first level indicator of `style` ("rating") as a click does.
- `testing.tokens(*, window: WindowRef | None=None) -> list[str]`: The token field's tokens.
- `testing.set_tokens(tokens: list[str], *, window: WindowRef | None=None) -> None`: Sets the token field's tokens as editing does.
- `testing.token_completions(typed: str, *, window: WindowRef | None=None) -> list[str]`: The completions the token field offers for `typed`.
- `testing.path_shown(*, window: WindowRef | None=None) -> tuple[str | None, float]`: The path control's path and height.
- `testing.choose_path(path: str, *, window: WindowRef | None=None) -> bool`: Chooses `path` in the path control, as clicking a folder does.
- `testing.link_info(title: str, *, window: WindowRef | None=None) -> tuple[str | None, str, bool] | None`: The link titled `title`: (URL, VoiceOver role, selectable).
- `testing.tooltip_of(title: str, *, window: WindowRef | None=None) -> str | None`: The tooltip of the button titled `title`.
- `testing.is_on(title: str, *, window: WindowRef | None=None) -> bool | None`: Whether the radio button or checkbox titled `title` is on.
- `testing.click_button(title: str, *, window: WindowRef | None=None) -> bool`: Clicks the button titled `title` (in any tab pane).
- `testing.button_width(title: str, *, window: WindowRef | None=None) -> float`: The width of the button titled `title` (0 before it's laid out).
