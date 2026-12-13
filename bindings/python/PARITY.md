# Python parity with the Rust API

One row per module of `crates/ferrokit/API.md`. `parity.py --check`
(run by `check.sh`) fails if a module is missing here or listed here but
gone from `API.md`.

Statuses:
- **bound**: everything Python needs is bound.
- **partial**: some of it is bound; the notes say what.
- **not yet**: nothing bound yet; the notes say what it would take.
- **not planned**: not useful from Python; the notes say why.

| Module | Status | Notes |
| --- | --- | --- |
| App and windows (lib) | partial | `App` (window, settings, menu, about, dock_menu, on_command, on_error, run), `Window` (size, view, sidebar and inspector with `hidden`, toolbar with style and customising, title bar options, background, panel, no_full_screen, remember_frame, tabbing, on_command, on_drop_files), `windows`, `focused_window`, `open_window`, `open_settings`, Dock badge, `later`, `quit`, `spawn`, `spawn_with_progress` (a `Reporter`), `stream` (cancellable), `open_tab`. menu-bar extras (`menu_bar_extra`, `menu_bar_only`), documents and the welcome window (see documents), `on_open_url` (`url-schemes` in `[tool.ferrokit]`), `crash_reports`, `translations` (tables or a folder; `languages` in `[tool.ferrokit]`), `on_appearance_change` (the `AppearanceChanged` event), `right_to_left`. Not yet: `embed` (Ferrokit views inside a window the app made itself; Python apps make their windows with `Window`) |
| signal | bound | `Signal` (get, set, update, `peek`), `Memo` (`computed`, `peek`), `batch`, `untrack`. Effects stay internal: views are the readers. Rust's `set_if_changed`, `try_get`, `is_alive` and `after_batch` have no use in Python (signals compare with `==`, and Python keeps them alive) |
| view | bound | stacks with spacing and alignment, zstack, grid (column alignment), spacer, dynamic, for_each (keyed), watch; modifiers: padding (and x/y), width, height, frame, min sizes, fill, font, color, background, corner_radius, border, opacity, disabled, hidden, tooltip, accessibility label and value, on_click, on_hover, context_menu, on_command (with `enabled`), shadow, material, glass, transition, matched_geometry, hover_highlight, popover (with `edge`). `focused_value` is under commands |
| appkit_views | bound | text (font, colour, wrap, truncate), button (default, cancel, destructive, symbol, style, size, disabled), divider, help_button, menu_button, scroll |
| controls | bound | text, secure and search fields (placeholder, on_submit, on_commit, `on_arrows` for ↑ and ↓), combo_box (fixed or computed suggestions), checkbox, toggle, slider (ticks, snap, vertical, circular, size), stepper, picker, segmented (fixed or computed options, values compared with `==`), date_picker (time, calendar, range), time_picker, color_well, progress (spinner, size), image (symbol, file or bytes; size, weight, colour, hierarchical, palette, multicolor, fill, corner radius, symbol effects while true or on a change), gauge, rating |
| models | bound | `Table` options through `table`: selection, on_select, on_activate, on_sort (and sorting elsewhere), on_edit, on_toggle, row_menu, Delete and Space keys, row_drag, reorderable, files dropped, on_paste, group_by, alternating_rows, column_lines, cell_spacing, on_columns_changed, `sort_in_place`. `TextEditor` through `text_editor`: bound to a `Signal[str]`, on_change, on_selection, editable (fixed or computed), code, syntax, highlight, rich text, ruler, format bar, shared undo, completion, font. Also cell_focus, on_icon_click, on_urls_dropped, on_composition. Not planned: `animated` (it animates rows inserted one at a time; a Python table gets a whole new frame). Beyond the engine (Ferrokit 0.17 has none): header menus, custom number formats |
| table | bound | `table` from Arrow (a frame, a Signal holding one, or a function returning one) and `column`: kind (text, number, check, progress, date), title, width, min_width, decimals, grouped, fit, editable, sortable, dates with or without time, none_text, per-row style and icon, `icon_action` (the icon as a button, reported to the table's `on_icon_click`). `grouped` digits (Rust's `Column::grouped`; on for floats by default). Beyond the engine (Ferrokit has none): header menus, custom number formats |
| outline | bound | `outline` (items and `node`s, key, selection, title, icon, icon colour, badge, extra and number columns, expanded, on_activate, lazy children, transparent) and `sidebar` (sections) |
| text | bound | `text_editor`: plain or rich text (RTF bytes), editable, code font, syntax highlighting (SQL, Rust, or a custom `Syntax`), a highlight callback, ruler and format bar, shared undo, completion, on_change and on_selection with Python string indices; `TextStyle`, `Syntax.highlight` |
| commands | bound | commands by name: `menu_command`, `toolbar_command`, `perform`, `can_perform`, `on_command` on views, windows and the app, `focused_value`; `window=` on `perform`, `can_perform` and `focused_value` aims them at a window |
| chrome | bound | menu items (title fixed or computed, shortcuts with modifiers, checked, disabled), separators, submenus, dynamic submenus, toolbar buttons, groups, pickers, search, spaces, `optional`/`disabled`; split (position, trailing, stacked, remember, collapsible panes), `format_menu`, `customize_toolbar_item` |
| dialogs | bound | alert (buttons, destructive, warning), open_panel (extensions, multiple, folders, starting folder, message, prompt), save_panel, sheet (a Window or a function building one; SheetHandle), and their async forms for `spawn_local` tasks: `alert_async`, `open_panel_async`, `save_panel_async`, `sheet_async` with a `Reply` |
| appearance | bound | `set_appearance`, `is_dark`, `system_colors`, `App.on_appearance_change` |
| frame | not yet | `on_frame` (a call per display frame); `fk.later` and `spawn` cover what apps have needed so far |
| store | bound | `stored` (bool, int, float, str, typed by the default), `remove_stored`, `read_stored`, `write_stored`. The same four types as Rust's `Stored`; other types are the app's to encode (JSON in a str) |
| undo | bound | `undoable` (`window=` for a document window's history), `set_undoable` |
| resource | bound | `Resource(source, fetch)`: get, peek, loading, error, refetch; `Cancel` for long loads. `Load`'s states are `get`, `loading` and `error` |
| task | bound | `spawn_local(coro)` runs asyncio coroutines on the main thread inside the run loop (returns an `asyncio.Task`: cancel, done). `background`, `sleep` and `on_runtime` are asyncio's own: `asyncio.to_thread`, `asyncio.sleep`, any asyncio library |
| documents | bound | `DocumentType` (read, write, write_returning, related files, toolbar, size, window style), `App.documents`, new/open/choose/save/save-as/revert, `Document` (content signal, path, title, edited), Open Recent (`recent_documents`, `set_recent_documents`), folder access (`remember_access`, `regain_access`), the welcome window, restoration. Exit app: `ferrokit.examples.notes` |
| collection | bound | `collection`: title, subtitle, symbol, file thumbnail or colour swatch, key, item size, selection (one or many), on_activate |
| syntax | bound | `Syntax()`, `Syntax.sql()`, `Syntax.rust()`: keywords, case, strings, escapes, doubled quotes, quoted identifiers, line and block comments, numbers |
| style | bound | fonts as strings (text styles, a size, weights, bold, italic, monospaced, digits) or by name, `("Georgia", 15, "bold")` |
| surface | bound | `Shadow`, and "soft" and "floating" by name (`View.shadow`) |
| material | bound | `View.material` (every `Material` by name), `View.glass` (regular, clear, tinted), `has_liquid_glass` |
| widgets | bound | `gauge`, `rating`, `link`, `path_control`, `radio_group`, `tabs` (bordered, segmented), `token_field` |
| media | bound | `pdf_view` (path or bytes; page, page count, highlight, layout), `video_player` (file or URL; playing, time, duration, muted, loops, controls), `WebPage` and `web_view` |
| browser | bound | `column_browser` (items with children; title, key, icon, selection, on_activate, column width) |
| crash | bound | `App.crash_reports`, `CrashReport` (path, text, when, mark_sent), `testing.crash_reports`; Python's own crashes too: uncaught exceptions on any thread, and native crashes through `faulthandler` |
| updates | bound | `ferrokit.updates`: Found, UpToDate, ReadyOnQuit, Failed (dataclasses) |
| failure | bound | through `App(on_error=...)`, with Python's own failures |
| filter | bound | `Filter` (rules as (key, op, value) tuples and groups, all/any/none; matches, to_sql, rules, combine), `filter_field` (text, number, choices), `filter_editor`; `show` applies one to a frame with pyarrow.compute |
| form | bound | form (grouped or columns), section (footer), form_row (help), form_content, group_box, disclosure |
| quicklook | partial | `quick_look`, `close_quick_look`, `is_quick_look_open`, `thumbnail`. Not planned yet: `PreviewExtension` (needs an appex target) |
| services | bound | `open_url`, `move_to_trash`, `notify` (subtitle, body, sound, id, daily_at, on_click), `cancel_notification`, `notifications_supported`, `print_view`, `pdf_data`, `save_pdf`, `reveal_in_finder`, `file_dates`, `has_full_disk_access`, `asks_before_reading`, `share_button` |
| status | bound | `MenuBarExtra` (symbol, title, accessibility label, menu or panel), `App.menu_bar_extra`, `App.menu_bar_only` |
| motion | bound | `Animation` (eases, springs, progress, duration), `Keyframes`, `animate`, `keyframes`, `stop_animation`, `animated`, `prefers_reduced_motion`; `View.transition`, `View.matched_geometry` |
| popover | bound | `View.popover` (shown signal, content, edge), `toolbar_popover` |
| canvas | bound | `canvas` with a `Painter` (valid while drawing: shapes, arcs, lines, polygons, text, measure, opacity); hover, click, double-click, drag, scroll and magnify; description, `draggable` (`DragItem`: text, PNG, a file, a promised file), `exportable`, min size |
| native | bound | `native(make, update=, measure=, flexible=, on_remove=)`: a PyObjC `NSView`, or any `NSView`'s address as an int (ctypes, another binding) |
| related | bound | `related_files` (paths, close, context manager) |
| value | bound | every view argument takes a value or a function of signals, as `IntoValue` does |
| transfer | bound | `Clipboard` (general, private; text, PNG, files, clear); tables' row drag, file drops and paste. `DragItem` and promised files (a canvas's `draggable`, `Clipboard.set`) |
| l10n | bound | `t` (placeholders as keyword arguments), `t_plural`, `language`, `set_language`, `plural_category`, `parse_strings`, `format_number` (and `format_number_for` as `locale=`), `format_date`, `local_day`, `local_day_start`, `today`, `weekday` |
| charts | bound | bar, pie (donut), line, area, scatter, histogram (bins), sparkline, heatmap, stacked and grouped bars; formats, colours, rules, selection, x selection, zoomable ranges, legend, min size, export |
| window_ref | bound | `WindowRef`: title (get and set), size, set_size, is_open, is_key, close, bring_to_front, full screen; equality and hashing |
| Module intents | not planned | App Intents need Swift and a compiled app; revisit with users asking |
| Module updates | bound | `ferrokit.updates`: available, check, check_in_background, can_check, automatic checks and downloads (get and set), last_check, on_event; `ferrokit bundle` puts Sparkle in from `[tool.ferrokit.updates]` |
| Module spotlight | not yet | Spotlight items (`SearchItem`: title, text, keywords, thumbnail; `on_open`). Bindable as is; left until an app asks, as the Rust side added it for Rowboat |
| Module testing | partial | check, skip, finish, wait_until; controls by VoiceOver name (toolbar ones too): edit (fields and text editors), text_of, press (toolbar items too), is_enabled, exists, labels, frame, focus, focused, tab, selection; shortcut, open_urls, crash_reports, click_sheet_button, sheet_window, sheet_buttons (given the sheet or its window), ax_elements, ax_audit, dark_views, light_views; tables: table_rows, table_columns, table_row, table_selection, table_select, table_sort, table_key, table_edit, table_menu; outlines: outline_select, outline_selected; failures, timings, footprint, snapshot, scroll_bench (any table, by `index` and `window`); canvases (canvases, canvas_info, canvas_click, canvas_scroll, canvas_magnify, canvas_png), click_view, hover_view, visible_labels, outline_icon_color, set_time; tabs, level indicators, tokens, path control, links, tooltips, radio state; notifications held and clicked; menu-bar extras and their panels; pdf_text, table_icon_click, table_drop_urls, table_focused_column, compose. Not yet: Rust's screen captures and memory probes (capture_window, peak_footprint_mb, live_signals), hover, canvas drags, and the Spotlight and intents helpers |
| Module input | not yet | real clicks and keys through the event queue (`input::ready`); the checks so far drive AppKit's own entry points instead |
| Module soak | bound | random user actions over minutes; `SOAK=<minutes>` in `examples/habits.py` |
| Module probes | not planned | Ferrokit's own internals checks |
