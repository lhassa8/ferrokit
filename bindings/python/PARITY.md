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
| App and windows (lib) | partial | `App` (window, settings, menu, about, dock_menu, on_command, on_error, run), `Window` (size, view, sidebar and inspector with `hidden`, toolbar with style and customising, title bar options, background, panel, no_full_screen, remember_frame, tabbing, on_command, on_drop_files), `windows`, `focused_window`, `open_window`, `open_settings`, Dock badge, `later`, `quit`, `spawn`. Py4: `spawn_with_progress`, `open_tab`, `embed`; Py5: documents, welcome; Py6: menu-bar extras, URL schemes; Py7: crash reports, translations |
| signal | partial | `Signal`, `Memo` (`computed`), `batch`. Effects stay internal: views are the readers |
| view | partial | stacks with spacing and alignment, zstack, grid (column alignment), spacer, dynamic, for_each (keyed), watch; modifiers: padding (and x/y), width, height, frame, min sizes, fill, font, color, background, corner_radius, border, opacity, disabled, hidden, tooltip, accessibility label and value, on_click, on_hover, context_menu, on_command. Py6: shadow, material, glass, transitions, hover_highlight, popovers; Py5: focused_value |
| appkit_views | bound | text (font, colour, wrap, truncate), button (default, cancel, destructive, symbol, style, size, disabled), divider, help_button, menu_button, scroll |
| controls | partial | text, secure and search fields (placeholder, on_submit, on_commit), combo_box (fixed or computed suggestions), checkbox, toggle, slider (ticks, snap, vertical, circular, size), stepper, picker, segmented (values compared with `==`), date_picker (time, calendar, range), time_picker, color_well, progress (spinner, size), image (symbol or file, size, weight, colour, multicolor, fill, corner radius). Py6: symbol effects, hierarchical and palette symbols, `image_data`; Py3: `on_arrows`, `segmented_with` |
| models | planned Py3 | `Table` model options; `TextEditor` in Py5 |
| table | partial | `table` from Arrow (sort, selection, on_activate). Py3: formats, editing, context menus, drag |
| outline | planned Py3 | |
| text | planned Py5 | |
| commands | bound | commands by name: `menu_command`, `toolbar_command`, `perform`, `can_perform`, `on_command` on views, windows and the app. Py5: `focused_value`, `perform_in` |
| chrome | partial | menu items (title fixed or computed, shortcuts with modifiers, checked, disabled), separators, submenus, dynamic submenus, toolbar buttons, groups, pickers, search, spaces, `optional`/`disabled`; split (position, trailing, stacked, remember, collapsible panes). Py5: format menu, customize-toolbar item |
| dialogs | partial | alert (buttons, destructive, warning), open_panel (extensions, multiple, folders, starting folder, message, prompt), save_panel, sheet (a Window or a function building one; SheetHandle). Py4: the async forms (with asyncio) |
| appearance | partial | `set_appearance`, `is_dark`. Py6: `system_colors`, appearance events |
| frame | planned Py2 | |
| store | partial | `stored` (bool, int, float, str, typed by the default), `remove_stored`. Py3: `read_stored`/`write_stored` |
| undo | partial | `undoable`, `set_undoable`. Py5: `undoable_in` (per document window) |
| resource | planned Py4 | |
| task | planned Py4 | asyncio in the run loop |
| documents | planned Py5 | |
| collection | planned Py3 | |
| syntax | planned Py5 | |
| style | planned Py6 | |
| surface | planned Py6 | |
| material | planned Py6 | |
| widgets | planned Py6 | |
| media | planned Py6 | |
| browser | planned Py6 | |
| crash | planned Py7 | |
| updates | planned Py7 | |
| failure | bound | through `App(on_error=...)`, with Python's own failures |
| filter | planned Py3 | |
| form | bound | form (grouped or columns), section (footer), form_row (help), form_content, group_box, disclosure |
| quicklook | planned Py5 | |
| services | partial | `open_url`, `move_to_trash`. Py6: the rest |
| status | planned Py6 | |
| motion | planned Py6 | |
| popover | planned Py6 | |
| canvas | planned Py6 | |
| native | planned Py6 | through PyObjC views |
| related | planned Py5 | |
| value | planned Py3 | |
| transfer | planned Py3 | clipboard and drag |
| l10n | planned Py7 | |
| charts | partial | `bar_chart`. Py3: the rest |
| window_ref | bound | `WindowRef`: title (get and set), size, set_size, is_open, is_key, close, bring_to_front, full screen; equality and hashing |
| Module intents | not planned | App Intents need Swift and a compiled app; revisit with users asking |
| Module updates | planned Py7 | |
| Module spotlight | planned Py7 | |
| Module testing | partial | check, skip, finish, wait_until; controls by VoiceOver name: edit, text_of, press, is_enabled, exists, labels, frame, focus, focused, tab, selection; shortcut, press_sheet_button, ax_elements, ax_audit, dark_views; failures, timings, footprint, snapshot (creates its folder), scroll bench. Py3: canvas and table probes, notifications |
| Module input | planned Py3 | real clicks and keys through the event queue (`input::ready`); Py2's checks drive AppKit's own entry points instead |
| Module soak | planned Py7 | |
| Module probes | not planned | Ferrokit's own internals checks |
