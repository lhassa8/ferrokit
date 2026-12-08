# Python parity with the Rust API

One row per module of `crates/ferrokit/API.md`. `parity.py --check`
(run by `check.sh`) fails if a module is missing here or listed here but
gone from `API.md`.

Statuses:
- **bound**: everything Python needs is bound.
- **partial**: some of it is bound; the notes say what.
- **planned PyN**: not yet; the phase that will bind it.
- **not planned**: not useful from Python; the notes say why.

| Module | Status | Notes |
| --- | --- | --- |
| App and windows (lib) | partial | `App` (window, settings, menu, about, dock_menu, on_command, on_error, run), `Window` (size, view, sidebar and inspector with `hidden`, toolbar with style and customising, title bar options, background, panel, no_full_screen, remember_frame, tabbing, on_command, on_drop_files), `windows`, `focused_window`, `open_window`, `open_settings`, Dock badge, `later`, `quit`, `spawn`, `spawn_with_progress` (a `Reporter`), `stream` (cancellable), `open_tab`. Py6: `embed` (with wrapping NSViews); Py5: documents, welcome; Py6: menu-bar extras, URL schemes; Py7: crash reports, translations |
| signal | partial | `Signal` (get, set, update, `peek`), `Memo` (`computed`, `peek`), `batch`, `untrack`. Effects stay internal: views are the readers |
| view | partial | stacks with spacing and alignment, zstack, grid (column alignment), spacer, dynamic, for_each (keyed), watch; modifiers: padding (and x/y), width, height, frame, min sizes, fill, font, color, background, corner_radius, border, opacity, disabled, hidden, tooltip, accessibility label and value, on_click, on_hover, context_menu, on_command. Py6: shadow, material, glass, transitions, hover_highlight, popovers; Py5: focused_value |
| appkit_views | bound | text (font, colour, wrap, truncate), button (default, cancel, destructive, symbol, style, size, disabled), divider, help_button, menu_button, scroll |
| controls | partial | text, secure and search fields (placeholder, on_submit, on_commit), combo_box (fixed or computed suggestions), checkbox, toggle, slider (ticks, snap, vertical, circular, size), stepper, picker, segmented (values compared with `==`), date_picker (time, calendar, range), time_picker, color_well, progress (spinner, size), image (symbol or file, size, weight, colour, multicolor, fill, corner radius). Py6: symbol effects, hierarchical and palette symbols, `image_data`; `on_arrows` on text and search fields, `segmented` with computed options (`segmented_with`) |
| models | partial | `Table` options through `table`: selection, on_select, on_activate, on_sort (and sorting elsewhere), on_edit, on_toggle, row_menu, Delete and Space keys, row_drag, reorderable, files dropped, on_paste, group_by, alternating_rows, column_lines, cell_spacing, on_columns_changed. `TextEditor` through `text_editor`: bound to a `Signal[str]`, on_change, on_selection, editable (fixed or computed), code, syntax, highlight, rich text, ruler, format bar, shared undo, completion, font. Later: header menus, custom formatters, cell_focus, on_icon_click, urls dropped, animated |
| table | partial | `table` from Arrow (a frame, a Signal holding one, or a function returning one) and `column`: kind (text, number, check, progress, date), title, width, min_width, decimals, fit, editable, sortable, dates with or without time, none_text, per-row style and icon. Py5: header menus, custom formatters |
| outline | bound | `outline` (items and `node`s, key, selection, title, icon, icon colour, badge, extra and number columns, expanded, on_activate, lazy children, transparent) and `sidebar` (sections) |
| text | bound | `text_editor`: plain or rich text (RTF bytes), editable, code font, syntax highlighting (SQL, Rust, or a custom `Syntax`), a highlight callback, ruler and format bar, shared undo, completion, on_change and on_selection with Python string indices; `TextStyle`, `Syntax.highlight` |
| commands | bound | commands by name: `menu_command`, `toolbar_command`, `perform`, `can_perform`, `on_command` on views, windows and the app, `focused_value`, `focused_value_in`, `perform_in`, `can_perform_in` |
| chrome | partial | menu items (title fixed or computed, shortcuts with modifiers, checked, disabled), separators, submenus, dynamic submenus, toolbar buttons, groups, pickers, search, spaces, `optional`/`disabled`; split (position, trailing, stacked, remember, collapsible panes), `format_menu`, `customize_toolbar_item` |
| dialogs | partial | alert (buttons, destructive, warning), open_panel (extensions, multiple, folders, starting folder, message, prompt), save_panel, sheet (a Window or a function building one; SheetHandle), and their async forms for `spawn_local` tasks: `alert_async`, `open_panel_async`, `save_panel_async`, `sheet_async` with a `Reply` |
| appearance | partial | `set_appearance`, `is_dark`. Py6: `system_colors`, appearance events |
| frame | planned Py2 | |
| store | partial | `stored` (bool, int, float, str, typed by the default), `remove_stored`, `read_stored`, `write_stored` |
| undo | bound | `undoable`, `set_undoable`, `undoable_in` (per document window) |
| resource | bound | `Resource(source, fetch)`: get, peek, loading, error, refetch; `Cancel` for long loads. `Load`'s states are `get`, `loading` and `error` |
| task | bound | `spawn_local(coro)` runs asyncio coroutines on the main thread inside the run loop (returns an `asyncio.Task`: cancel, done). `background`, `sleep` and `on_runtime` are asyncio's own: `asyncio.to_thread`, `asyncio.sleep`, any asyncio library |
| documents | bound | `DocumentType` (read, write, write_returning, related files, toolbar, size, window style), `App.documents`, new/open/choose/save/save-as/revert, `Document` (content signal, path, title, edited), Open Recent (`recent_documents`, `set_recent_documents`), folder access (`remember_access`, `regain_access`), the welcome window, restoration. Exit app: `examples/notes.py` |
| collection | bound | `collection`: title, subtitle, symbol, file thumbnail or colour swatch, key, item size, selection (one or many), on_activate |
| syntax | bound | `Syntax()`, `Syntax.sql()`, `Syntax.rust()`: keywords, case, strings, escapes, doubled quotes, quoted identifiers, line and block comments, numbers |
| style | planned Py6 | |
| surface | planned Py6 | |
| material | planned Py6 | |
| widgets | planned Py6 | |
| media | planned Py6 | |
| browser | planned Py6 | |
| crash | planned Py7 | |
| updates | planned Py7 | |
| failure | bound | through `App(on_error=...)`, with Python's own failures |
| filter | bound | `Filter` (rules as (key, op, value) tuples and groups, all/any/none; matches, to_sql, rules, combine), `filter_field` (text, number, choices), `filter_editor`; `show` applies one to a frame with pyarrow.compute |
| form | bound | form (grouped or columns), section (footer), form_row (help), form_content, group_box, disclosure |
| quicklook | partial | `quick_look`, `close_quick_look`, `is_quick_look_open`, `thumbnail`. Not planned yet: `PreviewExtension` (needs an appex target) |
| services | partial | `open_url`, `move_to_trash`. Py6: the rest |
| status | planned Py6 | |
| motion | planned Py6 | |
| popover | planned Py6 | |
| canvas | planned Py6 | |
| native | planned Py6 | through PyObjC views |
| related | bound | `related_files` (paths, close, context manager) |
| value | bound | every view argument takes a value or a function of signals, as `IntoValue` does |
| transfer | partial | `Clipboard` (general, private; text, PNG, files, clear); tables' row drag, file drops and paste. Py6: `DragItem` and promised files (with canvas) |
| l10n | planned Py7 | |
| charts | bound | bar, pie (donut), line, area, scatter, histogram (bins), sparkline, heatmap, stacked and grouped bars; formats, colours, rules, selection, x selection, zoomable ranges, legend, min size, export |
| window_ref | bound | `WindowRef`: title (get and set), size, set_size, is_open, is_key, close, bring_to_front, full screen; equality and hashing |
| Module intents | not planned | App Intents need Swift and a compiled app; revisit with users asking |
| Module updates | planned Py7 | |
| Module spotlight | planned Py7 | |
| Module testing | partial | check, skip, finish, wait_until; controls by VoiceOver name (toolbar ones too): edit (fields and text editors), text_of, press (toolbar items too), is_enabled, exists, labels, frame, focus, focused, tab, selection; shortcut, press_sheet_button, sheet_window, ax_elements, ax_audit, dark_views, light_views; tables: table_rows, table_columns, table_row, table_selection, table_select, table_sort, table_key, table_edit, table_menu; outlines: outline_select, outline_selected; failures, timings, footprint, snapshot, scroll bench. Py6: canvas probes; Py7: notifications |
| Module input | planned Py4 | real clicks and keys through the event queue (`input::ready`); the checks so far drive AppKit's own entry points instead |
| Module soak | planned Py7 | |
| Module probes | not planned | Ferrokit's own internals checks |
