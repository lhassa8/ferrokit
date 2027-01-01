# Changelog

## 0.18.0 (2027-01-01): a review of all the code, and a preview that keeps your place

Update with `ferrokit = "0.18"` (and `cargo install cargo-ferrokit`). Nothing in the API changes; worth doing for any app that saves files.

- **Added: `cargo ferrokit preview` keeps your place.** When a save restarts the app, signals made as it starts keep their values if they hold text, numbers or yes-or-no, also in an `Option` or a `Vec`: the text you typed, the tab you were on, the row you chose. A signal whose line you changed starts with its new value, and signals of your own types start afresh. Nothing to add to the app. `--fresh`, or quitting the app and saving, starts everything afresh. It needs this version of both Ferrokit and `cargo ferrokit`; a sandboxed app starts afresh as before.

The review's fixes. The faults that could lose data or end the app come first.

- **Fixed: text holding half an emoji read as empty.** An editor or field whose text had one half of a surrogate pair (a broken paste, an undo in the middle of an emoji) gave the app `""`, and a save would have written that. It's now read with a replacement character in its place.
- **Fixed: a callback that closes its own window or removes its own view.** The closure of a control, menu item, toolbar item, browser, grid, canvas or print could be freed while it still ran. It's kept until it returns.
- **Fixed: a file another app changed was overwritten without a word.** Save now asks first. The same file opened by two paths is one document, not two that save over each other, and a document opened through a symbolic link can be saved.
- **Fixed: a bound editor ignored text put back.** Setting the signal to what the editor last gave it, after another value, left the editor as it was.
- **Fixed: a grid's `on_activate` and a browser's open action may change their own items.** They panicked ("already borrowed").
- **Fixed: tables.** `set_column_state` with an id the app no longer has scrambled the columns after it; a drop just above a group's header was reported as the end of the table; a selection was reported with indices from before rows came or went.
- **Fixed: pickers whose value matches no option** show none, not the first. A `time_picker` works at an hour the clocks skip.
- **Fixed: web pages and PDFs keep their place.** A web view built again for the same page was blank, and a PDF loaded again went back to page 1.
- **Fixed: layout and motion.** Hidden views take no room in grids; a split view follows a spring; one failing animation doesn't stop the others; popovers open on the right side in right-to-left languages; an inner `context_menu` isn't replaced by an outer one.
- **Fixed: signals.** Thousands of readers of one signal take proportional time, not quadratic, and an old value that reads its own signal as it's dropped doesn't panic.
- **Fixed: outlines, filters and charts.** Rows with the same id are apart; a filter's "none of" keeps rows with missing values in SQL, as it does in memory; charts with tiny or infinite values draw.
- **Fixed: a failed Save Image… says so; a second crash in the same second doesn't replace the first report; the Share button and the revert error are translated.**
- **Fixed: `cargo ferrokit`.** Settings of the wrong shape, unknown document roles and stray arguments are errors (they were ignored); two extensions with one name don't replace each other; `preview` sees a file saved during its first build; `check` reads on past output that isn't UTF-8.
- **Examples:** the SQL browser shows whole numbers past 2^53 exactly (a number column holds an `f64`: use a text column for such ids), and says when an export fails.

## 0.17.4 (2026-12-26): typing that isn't lost

Three fixes, no API changes. Update with `cargo update -p ferrokit`; worth doing for any document app with editable tables, or fields with `on_commit`.

- **Fixed: text still being typed was lost when a document was closed or the app quit.** With a table cell (or a field with `on_commit`) being edited, a document with no other changes closed without asking, and Save left the text out of the file. Save, Save As, closing and quitting now end the edit first, so the text is saved or asked about. The keyboard stays in the field, or in the table after a cell's edit. The new `inventory` example, a small document app with a table, checks it.
- **Fixed: a right-click menu reaches what's built in later.** `.context_menu` gave its menu only to the views there when it was built. What a `dynamic` or a keyed list builds afterwards now gets it too, unless it has a menu of its own.
- **Fixed: a view with both `.on_click` and `.context_menu` shows its menu.** The layer that takes the view's clicks had none, so a right-click did nothing. The same goes for a clickable view inside a view with a menu.

## 0.17.3 (2026-12-22): tabs that resize, sheets that close

Two fixes, no API changes. Update with `cargo update -p ferrokit`.

- **Fixed: a tab's contents follow the window when it's resized.** The tab view resized its pane, but the views in it (a chart, a table) kept their old size until another tab was chosen. They are now laid out in the same turn of the run loop.
- **Fixed: a sheet on an alert or another sheet that ends first.** AppKit drops such a sheet without telling anyone, so its views and signals stayed in memory and its `on_close` never ran. Ending a sheet or an alert now ends the sheets on it first.

## 0.17.2 (2026-12-13): grouped digits in tables

- **Added: `Column::grouped`**, digits grouped as the user's region writes them in a number column: 1,234,567 in the US, 1.234.567 in Germany, 12,34,567 in India. Off by default (a column of years or ids would read 2,026). Sorting stays numeric; ⌘C copies what's shown.

## 0.17.1 (2026-12-12): the App Store doctor

- **Added: `cargo ferrokit doctor --app-store`**, a check of everything the Mac App Store needs before `bundle --app-store`, with how to set up each missing piece: the settings (sandbox, category, a bundle id of your own, a version of one to three numbers, a 1024-pixel icon, the encryption question), the Apple Distribution and Mac Installer Distribution certificates in your keychain (found by the setting's name as codesign finds them, or suggested when unset; expired ones, the wrong kind and two teams named), the provisioning profile and each extension's (for macOS, an App Store one rather than a development or Developer ID one, for this bundle id, not expired, listing the signing certificate), the Rust targets and Transporter. It exits with an error until nothing is left to fix. `bundle --app-store`'s own errors point to it.

## 0.17.0 (2026-12-07): Shortcuts actions and Spotlight

- **Added: Shortcuts actions (App Intents) described in Rust.** In `build.rs`, `ferrokit_build::intents(vec![Intent::new("RowCount", "Row Count").param(Param::file(..)).summary(..).returns(Returns::Number)])` writes the actions' Swift and makes the metadata Shortcuts reads with Xcode's `appintentsmetadataprocessor` (Xcode needed; the Command Line Tools don't have it); `.app_intents()` does the same for App Intents written in Swift. Parameters are text, numbers, yes-or-no and files (optional or not); actions can return a value, bring the app to the front, or be App Shortcuts. In the app, `intents::on(name, |args, reply| ..)` does the work on the main thread; an action that arrives before its handler (the app launched for it) waits for it, and a handler that panics or drops its `Reply` fails the action instead of leaving Shortcuts waiting. `testing::perform_intent` runs one as Shortcuts does, for checks. The generated Swift reaches the app through an Objective-C class Ferrokit registers at launch, so nothing needs the other to link (a binary of the package without Ferrokit still builds). `cargo ferrokit bundle` puts the metadata in the app's Resources. From Rowboat's Open Database, Run Query and Row Count.
- **Added: `strings` in `[package.metadata.ferrokit]`** (`"src/app.{lang}.strings"`): each language's translations also go into the app as `<lang>.lproj/Localizable.strings`, where macOS reads the app's text itself (Shortcuts, for its actions' titles and parameters).
- **Changed: `ferrokit_build::Error` is `#[non_exhaustive]`**, for its new App Intents errors: a `match` on it needs a `_ =>` arm.
- **Added: Spotlight, behind the `spotlight` feature.** `spotlight::index(items, done)` puts the app's own things in its Spotlight index (`SearchItem::new(id, title)` with a description, keywords, a content type and a group); `spotlight::on_open(|id| ..)` gets the id when the user chooses one in Spotlight, at launch or later; `remove`, `remove_groups` (a document's items when it's gone) and `remove_all` take them out. `testing::open_spotlight_item(id)` chooses one as Spotlight does, for checks. From Rowboat, whose databases and tables are found from Spotlight.
- **Changed: `STABILITY.md`:** the Shortcuts actions (`intents`) are new and may still change in a minor release until more apps have used them.
- **Docs:** `testing::wait_until` says its `then` runs inside a batch, so work that needs its updates goes in a `later`.

## 0.16.0 (2026-12-03): wrapping text and Quick Look extensions

- **Added: `Outline::icon_image`**: an outline's or sidebar's rows show an app's own image (`CellImage::Image`, its bytes) or a file's icon (`CellImage::FileIcon`) at a sidebar icon's size, where an SF Symbol won't do.
- **Fixed: a split with no `position` started with its first pane at no width** where nothing else set it (an `embed`ded view, an extension's): the first pane now starts at its own ideal width, as far as the other panes leave room.
- **Fixed: `testing::input::double_click` wasn't a double-click to a table or outline** (their mouse tracking read the two posted clicks as two single ones). It now sends the view under the point AppKit's own `mouseDown:`, twice, so `on_activate` runs as for the user's; and `double_click_at(view, x, y)` double-clicks a row.
- **Added: Quick Look preview extensions, in Rust.** `PreviewExtension::new(|path| Ok(view)).run()` is the whole `main` of an extension that shows Ferrokit views when the user presses Space on a file in Finder; `prepare(path)` makes the preview in-process, as Quick Look does, for checks. No Swift: the binary hands its `main` to Foundation's `NSExtensionMain`. From Rowboat's preview of SQLite files.
- **Added: `[[package.metadata.ferrokit.extensions]]`** in `cargo ferrokit`: `kind = "quick-look-preview"`, the package's `bin` that runs it and the `content-types` it previews. `bundle` builds it (universal too) into the app's `Contents/PlugIns` as an `.appex`, sandboxed and signed inside the app; `--app-store` embeds the extension's own provisioning profile (`provisioning-profile` in its table).
- **Added: a document type's `uti` and `conforms-to`**: an imported type for extensions macOS gives no type of its own (SQLite's `.sqlite` and `.db` get only a dynamic one), which an extension's `content-types` can name.
- **Added: `embed(view)`**, Ferrokit views in an `NSView` of their own (`Embedded::ns_view`), laid out as the view resizes and torn down when dropped: for an extension's view controller, or a view in an AppKit program.
- **Added: `Outline::on_activate`**, called with an item's id when it's double-clicked (opening it, as in the Finder). From Rowboat's App Databases window.
- **Added: `OpenOptions::starting_in`, `message` and `prompt`**: an Open panel that shows a given folder first (a hidden one too, like `~/Library/...`), says what to choose and why, and titles its button ("Allow"), for asking the user for a folder the app needs.
- **Changed: forms' help and footers wrap** (`FormRow::help`, `Section::footer`) within the form's width, in both styles, instead of running on one line past its edge. Grids narrow a column holding truncating or wrapping text when there isn't room, as stacks already did.
- **Added: wrapping text**, `text(..).wrap()`: a paragraph wraps onto as many lines as it needs within the width it's given, in a column, a row, a scroll view or a popover, and grows taller as it narrows. Text stays on one line without it, as before (a long line used to run past the window's edge, cut off).

## 0.15.2 (2026-11-30): universal apps start on Intel Macs

- **Fixed: the Intel half of a universal app stopped at launch** ("Library not loaded: @rpath/libswiftCoreMedia.dylib") when the app used video or other AVFoundation views. `cargo ferrokit bundle` now builds for the app's `min-macos` (15.0 unless set) instead of Rust's default for Intel, macOS 10.12, for which the linker loads Swift's libraries by `@rpath`. Rebuild and resubmit apps you've shipped universal. Found by CI's first run on an Intel Mac: Rowboat 1.0 and 1.1 in the App Store had it.
- **Added: CI on an Intel Mac** (`macos-15-intel`), and a check that starts a universal app's Intel half (`scripts/check-universal.sh`, in check-all).
- **Added: the `menu_bar_timer` example**, an app that lives only in the menu bar.

## 0.15.1 (2026-11-27): a guide chapter for egui, Iced and Slint users

- **Added: guide chapter 15, "Coming from egui, Iced or Slint"**: the ideas side by side, one counter in all four, a to-do list in Ferrokit, and the habits to unlearn.
- **Fixed: `cargo ferrokit appcast` names the update without spaces** (`My-App-1.1.0.zip`, was `My App 1.1.0.zip`). GitHub Releases turns a space in a file's name into a dot, so the feed's link to the update was broken there. Found by the first update over HTTPS with a Developer ID app (a notarised 1.0.0, downloaded from a GitHub release, updated itself to 1.0.1).

## 0.15.0 (2026-11-24): the third step to 1.0's API

Windows get a Ferrokit type, so 1.0's everyday API names no AppKit types and objc2's yearly releases don't become Ferrokit major versions. [MIGRATING.md](MIGRATING.md) takes an app from 0.12 to here in one pass.

- **Changed: windows are `WindowRef`s.** `open`, `open_with`, `open_tab`, `open_settings`, `windows`, `focused_window`, `welcome_window`, `new_document`, `open_document`, `Document::window` and `SheetHandle::window` return a `WindowRef` instead of `Retained<NSWindow>`, and the functions that took `&NSWindow` take `&WindowRef`: the dialogs (`alert`, `open_panel`, `save_panel`, `sheet`, `sheet_with` and their `_async` forms), the document functions, `close_window`, `toggle_full_screen`, `is_full_screen`, `perform_in`, `can_perform_in`, `focused_value_in`, `undoable_in`, `on_frame`, `print`, and `testing`'s window functions (`press_sheet_button`, `view_labeled`, `ax_tree`, `ax_elements`, `ax_audit`, `shortcut`, `capture_window`, `input::ready`, `input::key`, `input::type_text`). Code that passes a window it got from Ferrokit along (`alert(&w, …)`) doesn't change. Write `WindowRef` where you wrote `Retained<NSWindow>`, and `&WindowRef` for `&NSWindow`.
- **Added: `WindowRef`'s own methods**: `title`, `set_title`, `size`, `set_size`, `close`, `is_open`, `is_key`, `bring_to_front`. It's `Clone`, `Eq` and `Hash` (two handles to the same window are equal) and `Debug`.
- **Escape hatch: `WindowRef::ns()`** gives the `NSWindow` for AppKit calls Ferrokit doesn't wrap (`w.ns().contentView()`), and `WindowRef::from_ns(&ns_window)` makes a handle from one.
- **Removed: the `NSWindow` re-export.** Code that names AppKit's type writes `objc2_app_kit::NSWindow` (with objc2-app-kit in its `Cargo.toml`). `Retained` is still re-exported, for the escape hatches.
- **Said plainly: items that name objc2 types follow objc2's versions** (README, Stability).
- **Fixed: `set_recent_documents` in the App Sandbox** keeps a bookmark to each file it lists, so the list still reaches them after a relaunch.

## 0.14.1 (2026-11-23): Open Recent and outlines on cards

- **Added: `set_recent_documents`**, to replace File ▸ Open Recent's list (an app leaving out files of its own, such as a capture run's scratch databases). Found in Rowboat, whose cleanup had cleared AppKit's list, which Ferrokit's menu doesn't read.
- **Added: `Outline::transparent_background`**: an outline on a card or a tinted panel, without the content background that shows as a lighter rectangle in Dark Mode.

## 0.14.0 (2026-11-23): the second step to 1.0's API

Hides what's internal, so 1.0 can promise the rest, and removes what 0.13 deprecated. Each change says what to write instead.

- **Moved: Ferrokit's own probes to `testing::probes`**, outside the stability promise: `symbol_effects`, `step_motion`, `motion_running`, `leaving_views`, `is_pressed`, `set_preview_mode`, `remember_open_documents`, `key_equiv`, `app_menu_titles`, and the diagnostics 0.13 moved to `testing` (`layout_times_us`, `layout_passes`, `layout_stats`, `effect_runs`, `collection_cells_made`). Write `testing::probes::effect_runs()`. Everything else in `testing` (the checks, waits, accessibility, input, captures, notifications, leak checks with `live_signals` and `live_nodes`) is what an app's checks use, and stays.
- **Changed: `testing::menu_key` takes `&[Modifier]`**: `menu_key("n", &[Modifier::Command, Modifier::Option])` instead of `NSEventModifierFlags`.
- **Changed: `ToolbarItem` is opaque.** It was an enum whose variants and fields were public; it's made by `toolbar_button`, `toolbar_group`, `toolbar_picker`, `toolbar_search`, `toolbar_space`, `toolbar_fixed_space`, `toolbar_command` and `toolbar_popover` as before, and can now gain options without breaking apps.
- **Hidden: the models' plumbing.** `TableModel::ensure_mounted`, `drain_events`, `focus_ring`, `cells_created` and the `set_*` switches the `Table` modifiers call (`set_row_drag`, `set_reorderable`, `set_file_drop`, `set_animates`, `set_url_drop`, `set_pastes`, `set_keys`, `set_cell_focus`), `TextModel::ensure_mounted` and `drain_events`, and the event types they return. They still exist for Ferrokit's own use; use the `Table` and `TextEditor` modifiers.
- **Hidden: how a view is built** (`View::build`, `Cx`, `Node`). Make views by composing Ferrokit's (a function returning `impl View`) or with `native(..)`; implementing `View` directly was never workable and now isn't documented.
- **Removed: what 0.13 deprecated**: `TableModel::with_id` and `TextModel::with_id` (write `new` without an id), `ViewId` from `ferrokit`, the diagnostics in the crate root (now in `testing` or `testing::probes`), and `input::Mod` (write `Modifier`).
- **Said plainly: `ferrokit-core`'s own API isn't covered by the stability promise**; apps use what `ferrokit` re-exports.

## 0.13.0 (2026-11-23): the first step to 1.0's API

The first of three releases that settle the API for 1.0: what should be removed goes, what will grow is marked so, and what's left over from the Iced embedding starts to go. Each change says what to write instead.

- **Changed: `TableModel::new(columns)` and `TextModel::new(text)` choose their own ids.** Before, every model took a `ViewId` the app picked, a leftover from the Iced embedding; apps reused small numbers, and nothing checked they were unique. Write `TableModel::new(vec![..])` instead of `TableModel::new(ViewId(1), vec![..])`. `with_id` keeps the old form, deprecated, for one release (check `model-ids-chosen`).
- **Removed: the names deprecated in 0.4**: `label(f)` and `Label` (write `text(f)`, `Text`), `Text::color_when` (`.color(f)`), `background_when` and `opacity_when` (`.background(f)`, `.opacity(f)`), and `MenuItem::enabled_when`, `checked_when`, `title_when` (`.disabled(move || !f())`, `.checked(f)`, `menu_item(f, ..)`).
- **Changed: these are now `#[non_exhaustive]`**, so a `match` on them needs a `_` arm and they can grow without breaking code: the enums `Color`, `ButtonStyle`, `ControlSize`, `SymbolEffect`, `DragItem`, `ItemImage`, `FilterTest`, `FieldKind`, `FormStyle` and `input::Key`; the structs `OpenOptions`, `CellStyle`, `Failure`, `CollectionItem`, `Series`, `Shadow`, `FilterField`, `SentNotification` and `testing::AxElement` (made through their constructors, read through their fields).
- **Added: `OpenOptions::new()` with `.extensions(&["csv"])`, `.multiple()` and `.directories()`**, since a struct literal no longer compiles outside Ferrokit. Write `OpenOptions::new().extensions(&["csv"])` instead of `OpenOptions { extensions: vec!["csv".into()], multiple: false, directories: false }`.
- **Added: `CellStyle::new()` with `.color(..)`, `.background(..)`, `.italic(on)` and `.strikethrough(on)`**, each taking the row's value: `CellStyle::new().strikethrough(o.done).color(o.done.then_some(Color::Secondary))`.
- **Changed: `.tooltip(..)` and `.accessibility_label(..)` take a value or a closure**, like the other modifiers, and follow the signals a closure reads, on a clickable view too (checks `tooltip-and-label-from-closures`, `tooltip-and-label-follow`, `clickable-label-follows`). A `&str` still works.
- **Changed: `progress`, `gauge`, `VideoPlayer::muted` and `MenuBarExtra::title` take a value or a closure** (they took only closures): `progress(Some(0.25))`, `gauge(3.0, 5.0)` (check `progress-and-gauge-fixed`). Closures still work.
- **Added: `popover_on` on every view** (it was only on modified views, so `text("x").popover_on(..)` didn't compile; check `popover-on-any-view`).
- **Changed: `Collection::on_activate` gets `&T`**, as `ColumnBrowser::on_activate` does (it got `T`).
- **Changed: one modifier-key type.** `Modifier` gains `Command` and is what `testing::input` takes; `input::Mod` is a deprecated alias for it. Write `Modifier::Command` instead of `Mod::Command`.
- **Moved: diagnostics to `testing`.** `layout_times_us`, `layout_passes`, `layout_stats`, `effect_runs`, `live_signals`, `live_nodes` and `collection_cells_made` are `testing::layout_times_us` and so on; the old names in the crate root are deprecated and go in 0.14.

## 0.12.0 (2026-11-23): the rest of async ([#2](https://github.com/lhassa8/ferrokit/issues/2))

- **Added: awaitable dialogs.** `alert_async`, `open_panel_async`, `save_panel_async` and `sheet_async` return an `Answer` future to await in a `spawn_local` task instead of taking a callback. `alert_async` gives `Option<usize>` (`None` when the alert ends without a button and has no Cancel button); `sheet_async(&window, |reply| Window::new(..))` shows your own sheet, whose buttons answer with `reply.send(value)` or `reply.cancel()`. If the task is cancelled while it waits (its window closed, `Task::cancel`), the sheet closes. Checks `async-alert`, `async-sheet`, `async-dialog-cancel`, `async-panels`.
- **Added: `Resource::new_async`**: a resource whose load is a future, run on the main thread (not `Send`); a newer load drops the older one's future at its `.await`, so there's no `Cancel` to check, and a `sleep` at its start debounces. A panic in a load is reported and makes it a failed load. Checks `async-resource-load`, `async-resource-error`, `async-resource-owner`.
- **Added: the `tokio` feature, with `on_runtime(&handle, future)`**: runs a future on the app's own tokio runtime (reqwest, sqlx) and awaits it from a `spawn_local` task. The runtime task is aborted when the awaiting task is cancelled, and a panic on the runtime is reported like one in the task, so there's no `JoinError` to unwrap. Ferrokit still has no runtime of its own; tokio is only a dependency with the feature on. Unit tests in `task`.

## 0.11.1 (2026-11-23): Icon Composer icons

- **Added: Icon Composer icons in `cargo ferrokit bundle`**: `icon = "AppIcon.icon"` (a document from Xcode's Icon Composer) is compiled with `actool` into `Assets.car` and `AppIcon.icns`, and `CFBundleIconName` set, so macOS 26 shows the icon's dark, tinted and clear looks and earlier systems the `.icns`. Needs Xcode 26 or later (the Xcode in /Applications is used when `xcode-select` points at the command line tools; an older Xcode gets a clear error). Unit test `icon_composer_document`.

## 0.11.0 (2026-11-22): what a showcase data grid needed

- **Added: `Table::cell_spacing(points)`**: the room between cells across a row (AppKit's 17 by default); a data grid with column lines fits more with about 8 (check `table-cell-spacing`).
- **Added: `Column::short_dates`**: a date column in the short style, numbers only and not relative ("9/23/22, 4:26 PM"; "23.09.22, 16:26"), for data grids where many dates must fit (check `date-short`).
- **Fixed: `ferrokit-core` built only beside `ferrokit`** (an accessibility call needed a feature only the workspace turned on); check-all now builds each library alone.
- **Added: `on_arrows` on text and search fields**: ↑ and ↓ while typing call it with -1 and +1 (the caret stays), for a field that filters a list, as Open Quickly and command palettes do (check `field-arrows`).
- **Fixed: `testing::footprint_mb` and `peak_footprint_mb` read 0 in a sandboxed app**: they ran `vmmap`, which the App Sandbox refuses. They now read the footprint in-process (`proc_pid_rusage`), anywhere (check `footprint-reads`).
- **Fixed: `Column::fit` over many rows was slow**: it formatted and sorted every value, seconds per column for a million rows, on every `set_rows`. Beyond 2,000 rows it now measures a sample spread through them (a million rows set and fitted in well under 150 ms, check `table-fit-many`).
- **Added: `CellImage::Image(bytes)`**, an image from its encoded bytes (PNG, JPEG, HEIC…) before a cell's text: a photo's thumbnail in a table of products. `CellImage` is now `#[non_exhaustive]`.
- **Added: `Column::icon_action(label)` and `Table::on_icon_click`**: a cell's icon as a button (the arrow beside a linked value that opens what it links to). A click reports the row and column (`TableEvent::IconClicked`) without selecting the row; VoiceOver reads `label`; a row without an icon has no button.
- **Fixed: a `canvas` laid out at exactly the size it was made at (its `min_size`) was never drawn** ([#8](https://github.com/lhassa8/ferrokit/issues/8)). AppKit doesn't resize a view to the size it already has, so the canvas never learned its size and never ran its drawing. Found when Rowboat's schema diagram, sized to fit its tables, came up blank for a seven-table schema.

## 0.10.1 (2026-11-21): what the second agent trial needed

From a second agent trial (an existing tokio CLI, with 0.10.0): what its self-checks and its window needed.

- **Added: `testing::wait_for(ms, condition)`.** Called in one of `steps`, it holds the next step until the condition is true, up to the timeout, instead of a fixed pause that fails on a busy machine; `testing::wait_until(ms, condition, then)` does the same outside `steps`.
- **Added: `testing::press_sheet_button(&window, "Delete")`** answers an alert or a sheet from a self-check.
- **Added: `AxElement::value`**, what VoiceOver reads as an element's value (a field's text, a slider's number, a switch's state). AGENTS.md said `ax_elements` gave it; it didn't, which cost the agent a compile error.
- **Changed: a table's last column fills the table's width**, and narrows (down to its `min_width`) when the window is narrower than the columns, as in Mail and Finder. Before, columns wider than the window pushed the last one out of sight.
- **Docs:** a task started in `App::on_launch` belongs to no window and runs until it finishes (`App::on_launch`, `spawn_local`, AGENTS.md).

## 0.10.0 (2026-11-19): a GUI beside an existing Rust CLI

From an agent trial: a fresh coding agent added a GUI to an existing Rust command-line tool with 0.9.0. These are the fixes for what it ran into.

- **Added: a GUI beside an existing CLI.** `bin = "<name>"` under `[package.metadata.ferrokit]` picks the app when the package has several binaries (no `--bin` each time), and `cargo ferrokit run`, `check` and `bundle` turn on that binary's `required-features`; `check` lints and tests with them too. Before, a feature-gated app couldn't be built by `cargo ferrokit` at all. AGENTS.md has a new section, *A GUI for an existing Rust project* (where the app goes, why `main` can't be `#[tokio::main]` and how to call async library code, a data file the CLI changes), and so does guide chapter 1.
- **Added: `combo_box_with(&value, move || …)`**, whose suggestions follow signals (`combo_box` takes a fixed `Vec<&str>`, so runtime suggestions needed leaked strings), and `.placeholder(..)` on combo boxes.
- **Added: `Column::none_text("Running")`**: what a date column shows for `None` (default nothing). It still sorts first.
- **Changed: stacks take up to 16 children in a tuple** (was 10). The `Views` docs say so, and how to go past it.

## 0.9.0 (2026-11-14): SwiftUI views inside Ferrokit apps

- **Added: `ferrokit-build`, a fourth crate, which compiles an app's Swift code.** In `build.rs`, `ferrokit_build::swift("swift").compile()` compiles every `.swift` file under `swift/` with `swiftc` and links it into the app.
  - The Swift runtime and the frameworks the Swift imports (SwiftUI, Charts…) come with macOS and are linked automatically.
  - It builds for the target's architecture, with the profile's optimisation and `MACOSX_DEPLOYMENT_TARGET`.
  - SwiftUI's macros (`@State`, `@Entry`, `#Preview`, macros since the macOS 27 SDK) need Xcode's plugin, which the Command Line Tools lack. With those tools selected (and `DEVELOPER_DIR` unset), it compiles with an Xcode from `/Applications` and warns that it did; with no Xcode installed, it stops and says to install one.
  - Its tests build fixture apps: plain Swift; SwiftUI with Charts and Swift Concurrency in Swift 6 mode; and, when that target is installed, an Intel build.
- **Added: guide chapter 14, "SwiftUI views":** a Swift Charts chart in a Ferrokit window, through `native(..)` and a few `@_cdecl` functions. Issue #7 is designing a bridge that needs less glue.
- **Fixed: `testing::ax_elements` and `ax_audit` see inside SwiftUI views.** SwiftUI makes a hosting view's accessibility elements only after an assistive app asks through the system accessibility API. So the walk found one empty group, and a SwiftUI control without a name went unreported. When a window holds a SwiftUI view, the walk now asks the system first, as VoiceOver does; that needs no Accessibility permission. Checked in the new `swiftui_window` suite (`swiftui-ax-elements`, `swiftui-ax-audit-named`, `swiftui-ax-audit-unnamed`; two of them fail without the fix).
- **Fixed: `cargo-ferrokit`'s package includes the licence texts** (`LICENSE-MIT`, `LICENSE-APACHE`). Every earlier version was published without them.

## 0.8.0 (2026-11-14): links into the app, and async tasks

- **Added: async tasks.** `spawn_local(future)` runs a future on the main thread, so it can read and set signals between its awaits (each poll is a batch). `background(|| …)` is `spawn` as a future, and `sleep(duration)` a timer on the main run loop. A task belongs to the owner it started in: closing its window drops it, unless `Task::detach` was called; `Task::cancel` stops it. Tasks keep running while a menu is open. A panic in a task or its background work is reported and ends only that task. Ferrokit brings no I/O runtime: await your own runtime's join handle (tokio for reqwest or sqlx). Guide chapter 2, "Async tasks" (checks `async-task`, `async-task-cancel`, `async-task-owner`, `async-task-panic`, `async-task-tracking`, `async-task-nested-wake`). The first part of issue #2.
- **Added: URL schemes.** An app declares its own links in `Cargo.toml` (`url-schemes = ["myapp"]`), `cargo ferrokit bundle` writes them into the app's `Info.plist` (`CFBundleURLTypes`) and macOS learns them when the app first runs, and `App::on_open_url(|url| …)` gets each `myapp://…` link, whether it launched the app or came while it ran. A misspelt scheme (`"myapp://"`, a space) stops the build with what's wrong. Guide chapter 6, "Links into the app" (checks `open-url`, and `url-scheme` in `cargo ferrokit`'s suite, which sends a real link through macOS to a bundled app). Issue #1.

## 0.7.1 (2026-11-12)

- **Fixed: work queued in the keystroke that opened the completion list waited until the list closed.** The list (`TextModel::set_completer`) was opened from a run-loop block, and AppKit runs the list's own event loop inside it, so `later` work and effects queued in the same turn waited for the list to close; on an idle Mac nothing closed it (found by CI). The list now opens from a timer, once for the keys typed in one turn, and that work runs while the list is open (check `text-completion`).

## 0.7.0 (2026-11-11): reviewed, and ready for AI coding agents

- **Added: `cargo ferrokit preview`**: runs the app, then rebuilds and restarts it every time a file in the package is saved. Under it (`FERROKIT_PREVIEW=1`) every window keeps its place and size across restarts, by its title, and the app comes to the front without taking the focus from the editor; a build that fails leaves the running app as it was. `testing::set_preview_mode` for checks (`preview-keeps-window-frames`, `preview-restarts`).
Fixes from a review of the whole framework (two independent reviews, 2026-11-09). Six behaviours changed (marked **Changed**).

- **Fixed: failures are caught wherever AppKit calls in, not only in actions and menus.** A panic or an Objective-C exception in a table's column closure, a text view's highlighter or completer, an outline, collection or browser's callbacks, a text field's change (and the effects it runs), a tab switch, an undo step, menu and toolbar validation, a web view's delegate, a video's time callback, a popover closing or a canvas drawing unwound into AppKit unreported. All of them (117 callbacks) now run under the guard that actions had: reported to `App::on_error`, and the app goes on (check `failures-caught-everywhere`).
- **Changed: a panic in `spawn`'s background work is reported** (as "a background task") and its `then` doesn't run; before, it was never heard of and `then` was kept for good. `spawn_with_progress`'s signal goes back to `None`, and a `Resource` whose load panics ends as a failed load (`error()` says so, `loading()` is false) where it stayed loading forever.
- **Fixed: state left wrong after a caught panic.** The current owner, the window a toolbar action runs in and the undo manager being built were put back only when the code returned normally: after one caught panic in a toolbar action every command acted in that window, and a window's signals were never freed. They're put back on unwind too (unit test `the_owner_is_put_back_after_a_panic`).
- **Fixed: a memo of a memo was out of date inside an action.** Setting a signal queued the first memo only, so reading the second in the same batch gave the old value. Every waiting memo now recomputes before a memo answers (`chained_memos_are_current_inside_a_batch`).
- **Fixed: an effect made outside a batch that set a signal it had read** ran inside itself and panicked; it now runs again after its first run. An effect whose owner had gone left itself as the current observer.
- **Fixed: signals made in a `for_each` row's closure belonged to the window,** not the row, and piled up as the list changed; they go with the row now, as the guide says (check `foreach-row-signals`).
- **Fixed: `.hidden` and `.disabled` follow the tree as it is now.** A view hidden inside an already hidden view showed when the outer one was shown; a hidden region kept every view a `dynamic` inside it had replaced until it was shown; `.disabled` missed a `dynamic`'s later branches, rows a `for_each` added later, and everything inside a `scroll`. Both are now state on the view, read from it and the views above it when anything changes, and a button's own `.disabled(..)` holds under an enabled parent (checks `hidden-nested`, `hidden-rebuild-frees`, `disabled-inherited`).
- **Fixed: `.font`, `.color`, `.opacity` and `.tooltip` missed views built later,** as `.disabled` did: a `dynamic`'s new branch or a row a `for_each` added inside the view they were set on came up in the default font, colour and opacity, with no tooltip. They now take what the views above them were given, and a colour or opacity that follows a signal reaches them too (check `modifiers-reach-new-branches`).
- **Fixed: closing a window from one of its own buttons** (`close_window` in the action, a sheet's Done button) freed the action while it was still running.
- **Fixed: Save and Revert acted on the wrong document** when a panel, a sheet or the Settings window was key: the last document opened, not the one in the main window.
- **Fixed: right to left, a view kept its place after the window was resized** when its rectangle hadn't changed left to right (check `right-to-left-resize`).
- **Changed: `TableModel::set_sorts_in_place(false)` now stops the table sorting.** It still sorted the rows itself, on top of the order the app's database gave them; the sort is kept for the header's arrow only (check `table-sorted-outside`).
- **Fixed: `update_row` in a grouped table** left the row under its old group (check `table-update-regroups`); **a sidebar re-opened sections the user had closed** whenever its tree was rebuilt; **a collection whose items read its selection** panicked on a click and lost track of its items; **a `picker` with two options of one title** dropped one and picked the wrong option (check `picker-same-titles`).
- **Changed: `image("name")` with an unknown SF Symbol** (one newer than the Mac's macOS, a typo) reports a failure and shows a placeholder; it panicked, which stopped the window from building (check `image-unknown-symbol`).
- **Fixed: `.menu(&t("File"), ..)` and `.menu(&t("Help"), ..)`** made a second File or Help menu in a translated app; the translated titles fill the standard menus too.
- **Fixed: `cargo ferrokit check` could pass a run that checked nothing.** An app that exited cleanly without a passing check, or after a caught panic or exception, was reported as passed; both fail now, skipped checks are counted, and a helper the app started that keeps its output open can't hold the run past its timeout.
- **Fixed: `cargo ferrokit preview`** didn't watch a folder named `updates` or `target` inside `src`, and restarted twice when a build rewrote `Cargo.lock`.
- **Fixed: a soak's seed** (`SOAK_SEED`) was read as a decimal number, so a run seeded from the clock couldn't be repeated from the seed it printed.
- **Changed: `DocumentType::write` saves safely.** The writer is given a new file in a temporary folder, which replaces the document's file once it has returned `Ok`; a write that fails or is cut short leaves the old file whole, where it used to be left half written. `write_returning` (databases, written in place by their engine) is as before.
- **Changed: `.links_open_in_browser()` sends out only what the user clicked, and only `http`, `https` and `mailto`.** Any scheme went to the system, also for windows a page opened by script; a link within the page (`#section`) went to the browser instead of scrolling.
- **Fixed: `asks_before_reading` knew the folders that ask by one spelling only.** The same folders under `/System/Volumes/Data`, under the startup disk's entry in `/Volumes`, in another case of the letters, or behind a symbolic link read as safe to walk into.
- **Fixed: layout ran outside a batch when a resize drove it,** so a signal set while views were being placed (a canvas told its size, a split view its panes') ran effects inside the pass; they now run after it.
- **Fixed: a truncating text's `min_width` didn't hold inside a padded or backgrounded box, and a row inside a row** could shrink below its fixed parts and overlap its neighbour: a container's floor is what its contents need (check `truncate-nested-floors`).
- **Fixed, charts:** a date axis with a very long span, or values that aren't seconds, counted through years one decade at a time and froze the app; a line chart could draw an earlier data set's lines after the data was replaced.
- **Fixed: two `radio_group`s in one window cleared each other.** AppKit takes radio buttons with one parent view and one action for a single group, and every Ferrokit view has the window's parent: a click in one group turned off the other's choice, which stayed blank though its signal hadn't changed. Each group has an action of its own now (check `radio-groups-apart`).
- **Fixed: `search_field(..).on_submit` ran on every keystroke.** The field sends its action as the user types, and that read as Return once the signal had the new text; Return is now what the field's delegate saw (checks `search-field`, and `search-submit` with real typing).
- **Fixed: a table whose rows changed under a cell edit lost the keyboard.** AppKit ends the edit when its row is reloaded and leaves the window with no first responder; the table takes it back. What was typed isn't written to any row, as before (check `table-edit-under-reload`).
- **Fixed: a bound editor edited twice in one turn lost the later edit.** With `text_editor(..).bind(&signal)`, the first edit set the signal, and the signal's value was then written back over what the editor had by then, clearing undo too: two `replace_selection`s in one action (a toolbar command that wraps a selection, then moves the caret) kept only the first. A value that came from the editor is no longer written back to it (check `editor-edits-in-one-turn`; found by an AI agent building an app in a trial).
- **Added: Edit ▸ Find in every app** (Find…, Find and Replace…, Find Next, Find Previous, Use Selection for Find, with the standard shortcuts), enabled while the focus is in a text editor. The docs said ⌘F showed the find bar; no menu item carried it. `App::menu("Edit", ..)` now adds its items to the standard Edit menu instead of making a second one.
- **Added: `TextModel::set_wraps(false)`** for lines that run on with a horizontal scroller (code, logs), and `wraps()`.
- **Added, `testing`: `check`, `skip`, `steps`, `finish` and `view_labeled`**: the `[check]` lines and the exit status, steps that each run in a turn of their own, and the view with an accessibility label. New apps' self-checks use them. `testing::shortcut` sends a standard menu item's action with the item as its sender, as the menu does.
- **Added, `cargo ferrokit`: `<command> --help`** prints that command's part of the help; it was an error.
- **Fixed, smaller:**
  - `stop_animation` called from inside an animation frame didn't stop it.
  - An alert sheet dismissed without a button answered as its first button; it answers as Cancel, or not at all.
  - An app with translations showed one of them, not English, to a user who had none of its languages.
  - `t_with` filled placeholders inside the values it had just put in.
  - Two `stored` signals with one key didn't follow each other, and one made in a window went with the window: there's one per key now, for the app's life.
  - `Window::on_drop_files` did nothing in a window with a sidebar or an inspector (document windows among them).
  - The welcome window kept its signals each time it was reopened.
  - A reminder scheduled in an earlier run showed no banner and ran no click until the app's first `notify`.
  - PDF highlights weren't made again for a new document.
  - A video stream's `duration` blocked the main thread while it loaded; Picture in Picture, promised in the docs, wasn't on.
  - Restoring a selection in a large collection took items × selected steps (⌘A in 100,000 items).
  - `TableModel::insert` past the end panicked; an outline could load the wrong item's children; overlapping text styles (a search match over a keyword) left stale colour behind.
- **Added, `cargo ferrokit`: `[package.metadata.ferrokit.entitlements]` and `[package.metadata.ferrokit.plist]`**, for entitlements and Info.plist keys the app needs beyond the built-in ones (printing from the sandbox, usage descriptions, export compliance).
- **Changed, `cargo ferrokit`: an unknown setting, or one of the wrong type, is an error** (`sandbox = "true"` shipped an app without the sandbox). An option can't take the next option as its value (`--sign --zip`). Extended attributes are stripped from the bundle before signing (a quarantine mark on a downloaded provisioning profile or icon).
- **Added, for AI coding agents: `AGENTS.md` ships in the `ferrokit` crate** (beside `API.md`, and named first in the README, the guide and `API.md`), and **`cargo ferrokit agents`** writes it into an app that wasn't made with `cargo ferrokit new`. Before, only new apps had it, so an agent told "use ferrokit" in an existing project found it late or not at all. From a trial with a fresh agent, the docs now say: a grid's rows are one type (wrap mixed cells in `AnyView`, or use `form`); a command on a view is enabled only while the focus is there, and what to do for a toolbar button; which strings are ⌘⌫, ⌘↩ and the arrows for `MenuItem::key`; why `testing::input::ready` stays false under a locked screen. `cargo ferrokit check`'s last line says the failed steps' output is above it.
- CI: each run's page lists the suites and marks the ones that failed, since the suites' steps are allowed to fail.

## 0.6.0 (2026-11-09): what a real app needed

Found by building Rowboat, a SQLite editor made with Ferrokit and now in Mac App Review, and by another app built on 0.5. Tables grew most: cell focus, styled cells, animated rows, URL drops, outline columns. No API was removed or renamed. Four behaviours changed (marked **Changed** below): a `min_width` on truncating text lets it shrink to that width, a number column shows NaN as nothing, `.menu("Help", …)` fills the standard Help menu, and an app's own ⌘W item moves Close to ⇧⌘W.

- **Added: cell focus in tables.** `Table::cell_focus(&column)` (`TableModel::set_cell_focus`, `focused_column`, `set_focused_column`, `TableEvent::FocusedColumn`): a focused column, as in a spreadsheet, moved by a click on a cell and by ← and →, outlined in the selected rows, held in a `Signal<Option<String>>` both ways. With the selection it names the cells an action applies to (Rowboat's Set to NULL on ⌥⌫). Checks `table-cell-focus-keys`, `-signal`, `-click`.
- **Added: `has_full_disk_access()`, `asks_before_reading(path, access)`, `open_url(url)` and `FULL_DISK_ACCESS_SETTINGS`**, so an app that walks the disk stays out of the folders macOS stops to ask about (a walk into them hung the Mac while Sift was being built): Desktop, Documents, Downloads, `~/Library` and other volumes without Full Disk Access, and the media libraries always.
- **Changed: a minimum width is a floor for truncating text.** `text(..).truncate().min_width(w)` shrinks to `w` and no further when its row is short of room, and the row's other truncating text gives up the rest; before, a minimum width stopped it from shrinking at all, and without one it could shrink to a couple of letters (check `truncate-min-width`).
- **Added: toolbar popovers.** `toolbar_popover(id, label, symbol, || content)` is a toolbar button whose popover points at the button (AppKit's `showRelativeToToolbarItem`); pressing it again, a click outside or Escape closes it.
- **Added: URLs dropped on a table.** `Table::on_urls_dropped(|urls, row| …)` (`TableModel::set_url_drop`, `TableEvent::UrlsDropped`) takes links and addresses dragged from a browser; files still go to `on_files_dropped`. `testing::urls_pasteboard` makes such a drag in checks.
- **Added: animated table rows.** `Table::animated()` (`TableModel::set_animates`): rows added with `insert`/`push` and taken away with `remove` fade and slide in and out, and the other rows keep their cells.
- **Added: outline columns and children loaded on demand.** `Outline::column` and `Outline::number_column` put columns beside the tree, with a header, as the Finder's list view; `Outline::lazy_children(has_children, load)` makes an item expandable before its children are read and calls `load` with its id when it's expanded. Rows the user expanded now stay expanded when the tree changes.
- **Added: `remember_access(path)` and `regain_access(path)`**: a folder or file the user chose, reachable again after a relaunch in the App Sandbox (a security-scoped bookmark), as documents already were.
- **Added: `spawn_with_progress(&signal, |reporter| …, then)`**: a background job reports how far it is (`Reporter::report`), the signal follows on the main thread (`Some(0.0)` … `None` when done), ready for a `progress(..)` bar.
- Table number columns with decimals use the region's decimal separator (78,4 in Germany); still no grouping, so years and ids read as before.
- **Fixed: a row a `for_each` adds inside a hidden view showed through,** as a `dynamic`'s rebuild did (fixed earlier in this release): both now start hidden and show with the view (checks `dynamic-hidden`, `foreach-hidden`). Reported from an app on 0.5.0.
- **Added: sidebar badges.** `Outline::badge(|item| Option<String>)` puts a count or short word at the end of an item's row, in secondary text with digits all one width, as Mail's unread counts are; the title stops short of it.
- **Added: plain tables.** `Table::alternating_rows(false)` leaves the rows on the content background (no stripes), and `Table::column_lines()` draws hairlines between the columns, as data browsers do.
- **Fixed: databases in the App Sandbox.** A sandboxed app gets the file the user opened, not the files beside it, so SQLite couldn't write its journal (every change failed with "unable to open database file") or read a WAL database at all. **Added:** `related_files(path, suffixes)` (`RelatedFiles`), which claims the files beside a document through a file presenter each (Apple's related items), and `DocumentType::related(&["-journal", "-wal", "-shm"])`, which holds them while the document is open, from before it's read and after Save As…; `cargo ferrokit` declares them with `related = [...]` in a document type (`NSIsRelatedItemType`).
- **Added: `Column::style(|row| CellStyle { .. })`**: a text or number cell's colour, background tint, italic or struck-through text, from its row (a changed value tinted, NULL in grey, a row to be deleted struck through). Reused cells take the plain look back.
- **Added: `DocumentType::write_returning`**: for documents whose content changes when saved (a database with staged changes: saving commits them and leaves none), the writer returns what the document holds afterwards, which becomes its saved state.
- **Fixed: a `Memo` read inside an action was out of date.** Effects run when the batch ends, and actions run in a batch, so reading a memo right after setting what it's made from gave the old value (a sheet's Create button used the name from before the last change). Now a memo whose inputs changed in the batch under way recomputes when it's read.
- **Added: `Canvas::on_drag(|CanvasDrag| ..)`**: drags inside a canvas (`Began`, `Moved`, `Ended`, in its coordinates), for moving what it draws, such as a diagram's cards; `testing::canvas_move` drives one.
- **Added: `TextField::on_commit`**: runs whenever editing ends (Return, Tab, or a click elsewhere), so an edit isn't lost by leaving the field.
- **Added: `segmented_with(&value, || options)`**: a segmented control whose segments come from signals, added, removed and retitled in place (a tab bar of queries or documents).
- **Added: `read_stored`, `write_stored`, `remove_stored`**: user-defaults values without a signal, for values kept per document or item (a database's tabs). A `stored` signal lives as long as the app, so one per document piled up.
- **Added: `TextModel::set_completer(|text, caret| Some(Completion { range, items }))`**: completion as you type in AppKit's own completion list (a word character or a dot opens it, typing on filters it, Return, Tab or a click puts the word in, Escape closes it; ⌥⎋ and `TextModel::complete()` open it). Without a completer the editor keeps AppKit's dictionary completion. `offered_completions()` for checks.
- **Added: `Outline::expanded()`**: every level open, and again whenever the tree changes (a query plan, a document's outline).
- **Fixed: an effect could run after its window closed.** A batch that changed a document and then closed its window (Save As… and close) ran the window's queued effects at its end, reading signals freed with the window. An effect whose owner has gone now stops instead.
- **Added: `role = "viewer"`** for a document type in `cargo ferrokit` (`CFBundleTypeRole` Viewer): files the app opens but doesn't save as themselves (a CSV opened as a table).
- **Fixed: a `dynamic` rebuilt inside a hidden view showed through.** Its new views were made visible while the view around them was hidden (Rowboat's filter bar drew over the table it hid above). They now start hidden and show with the view.
- **Changed: a number column shows `f64::NAN` as nothing** (a database's NULL), not "NaN".
- **Added: `App::about(credits, link)`**: About {app} shows the app's credits and a link under its name, icon and version (`testing::about_shown`).
- **Changed: an app's `.menu("Help", …)` fills the standard Help menu** (with AppKit's search field) instead of adding a second one.
- **Fixed: an empty editable table cell had no name for VoiceOver.** Its field now reads as its column's title, and `testing::ax_audit` reads an empty field inside a named cell by the cell's name (Rowboat's Edit Table sheet, `table-empty-cell-ax`).
- **Fixed: icon and progress cells spilled into the next column.** They were made with no size, so their text field (and bar) grew a whole column's width past the cell: a right-aligned number in an icon column showed in the column after it. They also sat 3 pt below the row's other text; an icon cell's image and text now keep to the top, on the row's baseline (`table-cell-kinds`).
- **Changed: an app item on ⌘W in the File menu** (Close Tab, as in Safari) makes the standard Close "Close Window" on ⇧⌘W.

## 0.5.0 (2026-11-06): custom views and shipping

What production apps need: any `NSView` as a Ferrokit view, updates through Sparkle, crash reports, Mac App Store packaging, and the gaps found by dogfooding a real app. Breaking only where noted (`testing::shortcut`).

- **Added: custom native views.** `native(|mtm| view)` wraps any `NSView` (AppKit's, another framework's such as `MKMapView`, or the app's own `define_class!` subclass) as a Ferrokit view, with `.update(..)` (an effect that changes it in place, then re-measures and redraws it), `.measure(..)`, `.flexible(..)`, `.keep(..)` (delegates) and `.on_remove(..)`. It takes part in layout, identity, focus (AppKit's key view loop), accessibility and teardown like Ferrokit's own views. A new guide chapter (*Custom native views*), the `native_views` example (MapKit's map following a picker, with a kept delegate, and a clock dial the app draws), and `native-*` checks in `ui_checklist` (layout, updates, Tab order with real keys, accessibility, teardown counting instances back to zero). (L3.)
- **Added: updates through Sparkle 2** (`ferrokit`, `cargo-ferrokit`). With `[package.metadata.ferrokit.updates]` (`feed`, `public-key`, `sparkle`: Sparkle's unpacked release), `cargo ferrokit bundle` embeds `Sparkle.framework`, signs its parts, and writes the feed and key to `Info.plist`. A sandboxed app also gets Sparkle's installer and downloader settings and entitlements. `bundle --app-store` leaves it out. The bundled app starts Sparkle at launch and gets **Check for Updates…** in its app menu, with nothing to call. The `updates` module (`check`, `check_in_background`, `set_automatic_checks`, `set_automatic_downloads`, `last_check`, `on_event` with `UpdateEvent`) is for apps that want more. `cargo ferrokit appcast` zips the app into `updates/` and writes the feed with Sparkle's `generate_appcast`. Tested end to end, plain and sandboxed: 1.0.0 updates to 1.1.0 from a local feed, and an update signed with the wrong key is refused. For checks: `testing::app_menu_titles`. A recipe in the guide's *Testing and shipping* chapter. (L5.)
- **Fixed (`ferrokit-core`): a redraw requested before the app ran blocked later ones.** `request_redraw` before the event sink existed (a table filled before `App::run`) left its once-per-frame flag set, so no later request was sent and queued table events (a drop, an edit) waited forever. Found when `set_rows` started requesting one (for the bound selection).
- **Added: `cargo ferrokit bundle --app-store`** (`cargo-ferrokit`): a universal, sandboxed app with its Mac App Store provisioning profile embedded and checked (bundle id, team, macOS), signed with `app-store-sign`, in a `.pkg` signed with `installer-sign` for Transporter; `--build` sets the build number, `--dry-run` runs without the identities. A guide section. (L5.)
- **Added: crash reports.** `App::crash_reports(|report| ..)`: a panic Ferrokit doesn't catch writes a report (app, version, macOS, thread, message, place, backtrace) to `~/Library/Logs/<app>/Crashes`, and the next launch hands each unsent report to the handler (`CrashReport`, `mark_sent`). Caught failures stay `on_error`'s. For checks: `testing::catching`, `testing::pending_crash_reports` and `FERROKIT_CRASH_DIR`. A recipe in the guide's *Testing and shipping* chapter. (L5.)
- **Added: `Column::date`** (and `.with_time()`): a table column of `Option<SystemTime>`, shown in the user's date format and language, relative where it can be ("Today"), sorted by date (no date first) and copied as shown. Not editable. (L4's known gap.)
- **Added: bare keys on tables.** `Table::on_key(TableKey::Delete, |rows| …)` (⌫ or ⌦) and `TableKey::Space` get the selected rows when the key is pressed without ⌘, ⌥ or ⌃; in `ferrokit-core`, `TableModel::set_keys` and `TableEvent::Key`. (L4's known gap.)
- **Added: `Table::selection(&Signal<Vec<usize>>)`** binds a table's selection (model indices) to a signal, both ways; `set_rows` clears it and the signal follows. (L4's known gap.)
- **Added: files in `services`.** `reveal_in_finder(&[path])` shows items selected in the Finder; `move_to_trash(path)` moves an item to the Trash and returns its new path (for undo); `file_dates(path)` reads the dates modified, created, added and last opened (`FileDates`). For checks: `testing::capture_reveals`, `testing::revealed` and `testing::set_last_opened`. Found by Sift, the L1 app.
- **Changed: `testing::shortcut` runs the app's own menu items and commands** (`menu_item`, `menu_command`) when they're enabled; it used to send their action along the responder chain, where nothing answered, and return false. It also no longer matches an item that needs ⌥ or ⌃ as well. Found by Sift, the L1 app.
- **Added: `Canvas::on_double_click`**: called with the position of a double click, after `on_click` runs for its second click, so a click can select a tile and a double click open it. Found by Sift, the L1 app.
- **Added: `.hidden(..)`** on any view: hides it while a value or closure is true, without rebuilding it (its native views and their state are kept), and it takes no room in its stack while hidden. A hidden view inside another hidden one waits for it. Found by Sift, the L1 app.
- **Added: `Signal::with_untracked`**, and `Memo::get_untracked` and `Memo::with_untracked`: read a large value without copying it and without subscribing the running effect. Found by Sift, the L1 app.
- **Fixed: menu commands disabled while Quick Look shows.** `quick_look` makes its panel the key window, and commands went to the key window, so while the panel was open every `menu_command` was disabled: ⌘Y couldn't close it, and the app's other shortcuts did nothing until the user clicked the window. Now a key window with nothing of the app's in it (the Quick Look panel, the font and colour panels) passes commands to the main window, as the Finder's menus act on its window while Quick Look shows; sheets keep them. Found by Sift, the L1 app.

## 0.4.2 (2026-11-03): the logo

Docs only, no code changes: Ferrokit's icon on the `ferrokit` and `cargo-ferrokit` crate pages and as the docs.rs logo and favicon, and the emblem at the top of the GitHub README.

## 0.4.1 (2026-11-03): docs for people and AI assistants

A patch release: one addition (`Button::cancel_action`), nothing changed or removed. Two AI agents, new to Ferrokit, each built an app from the published docs alone, twice; this release fixes what they ran into.

- **Fixed: table cell edits lost on a click elsewhere.** An edit in an `editable` column reached `on_edit` only when it ended with Return; ended by Tab or by the focus moving away, the cell showed the new text but the app never heard of it. Now any end of editing reports it, and an edit cancelled with Escape (or left unchanged) doesn't.
- **Fixed: pie chart colours and selection with an empty slice.** A zero value was dropped before colours were assigned, so every later slice took the next slice's colour (and `.selection` reported the wrong index). Slices now keep their index in the data.
- **Added: `Button::cancel_action()`.** Escape presses the button, as in a sheet's Cancel (a `sheet_with` sheet had no way to close on Escape).
- **`testing::ax_elements` and `ax_audit` see table, outline and column browser rows.** AppKit's row elements answer only the older accessibility attribute API, so the walk stopped at them; it now asks both ways, as VoiceOver does, and static text and list items are named by their text.
- **Fixed: icons in table icon columns and sidebars read as unnamed images** on macOS 15 and 26. They are now hidden from VoiceOver: the row's text names it (the deeper audit found this).
- **Fixed: window commands from a sidebar or inspector.** In a window with `Window::sidebar` or `Window::inspector`, the window's `on_command` handlers (and the content root's) were reached only while the focus was in the content: with the sidebar focused, as at launch, their menu items were disabled and `perform_in` did nothing. They now act wherever the focus is in the window.
- **`cargo ferrokit check`:** counts `[check]` lines whose names have spaces (before, only one-word names were counted, and a failing check with a longer name went unlisted). After a caught panic or exception, it stops once no check has arrived for 15 s and says what failed, instead of waiting out the timeout.
- **`cargo ferrokit new`** writes an `AGENTS.md` (and a `CLAUDE.md` that includes it) for AI coding assistants: where the docs are, how a Ferrokit app is written, a self-closing sheet, the self-check pattern and its pitfalls, and the current limits.
- **The guide is on docs.rs** (`ferrokit::guide`, 13 chapters), and the crate's front page covers everything (styling, materials, motion, charts, web, PDF and video were missing).
- **`API.md`** in the `ferrokit` crate: every public item, and the `ferrokit-core` types it re-exports, on one page with its signature and summary.
- **Docs fixed:** the guide's `ferrokit = "0.3"`; signals described as `Rc` handles to clone (they're `Copy`); commands that only work inside Ferrokit's repository (examples now run from a clone; document types are declared in `Cargo.toml`); a list of self-check pitfalls in the Testing chapter; `ferrokit-core`'s README still describing the retired Iced embedding.

## 0.4.0 (2026-11-02): one name, Ferrokit

The crates take the project's name and share one version number, released together:

| Was | Now |
| --- | --- |
| `appkit-ui` 0.3 | **`ferrokit`** 0.4: the framework, what most apps depend on |
| `iced-appkit` 0.2 | **`ferrokit-iced`** 0.4: real AppKit views in Iced windows |
| `appkit-host` 0.2 | **`ferrokit-core`** 0.4: the native layer the other two share |
| `cargo-ferrokit` 0.1 | `cargo-ferrokit` 0.4: same name, new version line |

Moving over: change the dependency (`ferrokit = "0.4"`, `ferrokit-iced = "0.4"`) and the paths (`use ferrokit::*`, `ferrokit_iced::…`, `ferrokit_core::…`). Nothing else in the API changed with the rename. `cargo ferrokit new` makes apps on `ferrokit` 0.4; its `--appkit-ui-path` option is now `--ferrokit-path`.

The old names get one last release (`appkit-ui` 0.4.0, `iced-appkit` 0.3.0, `appkit-host` 0.3.0) that only re-exports the new crate, so an old dependency still builds and its crates.io page says where the project went. Their earlier versions stay as they were.

Also renamed, for anyone who relied on them: the Objective-C class prefixes (`AppKitUi…` → `Ferrokit…`, `AppKitHost…` → `FerrokitCore…`) and a few identifiers the framework stores, such as its recent-documents defaults key and the Settings window's autosave name, so recent documents and the Settings window's position start fresh.

### Styling (Phase 3, V1)

- **Text styles:** `text(..)` and `label(..)` take `.font(..)` and `.color(..)` (`label` also `.color_when(..)`). `Font` has the system's text styles (`large_title`, `title`, `headline`, `body`, `caption`…), `system`, `monospaced` and `named` fonts, with `.weight(Weight::..)`, `.bold()`, `.size(..)`, `.italic()` and `.monospaced_digits()`.
- **Surfaces on any view:** `.background(..)`, `.corner_radius(..)`, `.border(..)`, `.shadow(Shadow::soft())` and `.opacity(..)`. Colours resolve again on appearance changes, so cards follow Dark Mode.
- **Pictures:** `image_file(..)` and `image_data(..)`, fitted or `.fill()`ed, with `.corner_radius(..)`. SF Symbols take `.symbol_size(..)`, `.symbol_weight(..)`, `.color(..)`, `.hierarchical(..)`, `.palette(..)` and `.multicolor()`.
- **`Color`** (was `TextColor`, and merges the colour well's `Color` struct): it adds `Quaternary`, the system fills (`Fill`, `SecondaryFill`, `TertiaryFill`, `QuaternaryFill`), `Accent`, `WindowBackground`, `ControlBackground`, `Clear`, `Rgba`, plus `Color::rgb`, `rgba`, `hex`, `.opacity(..)` and `.components()`.
- **Changed: modifiers apply in the order written,** as in SwiftUI. A modifier that has to go around what's already there (padding outside a frame or background, a second frame) adds a box: `.frame(18.0, 18.0).padding(7.0)` is an 18-point view with 7 points around it. Before, all of a view's modifiers applied together.
- **Changed: a stack's flexible children share its length equally.** A child whose own length is larger keeps it. So a row of cards that `fill_width()` come out the same width; before, each got its own width plus an equal share of the extra.
- A new guide chapter, Styling, and a new example, `styles`, with 12 self-checks, from fonts read back to colours, corners and shadows sampled from real window captures in light and dark.

### Materials and window chrome (Phase 3, V2)

- **Materials:** `.material(Material::Sidebar)` (and header, title bar, popover, menu, HUD, sheet, window and content backgrounds, selection, tooltip) puts the system's translucent material behind any view. It follows Dark Mode, Reduce Transparency and the window's active state; `.corner_radius(..)` rounds it.
- **Liquid Glass:** `.glass(Glass::Regular)` (or `Clear`, or `Tinted(color)`) on macOS 26 and later, with a translucent material in its place on macOS 15. `has_liquid_glass()` says which.
- **Layers:** `zstack(..)` puts views on top of one another (text or glass over a picture, a badge over an icon), with `.alignment(horizontal, vertical)`.
- **Window chrome:** `Window::full_size_content()`, `.transparent_title_bar()`, `.hide_title()`, `.toolbar_style(ToolbarStyle::UnifiedCompact)` (and `Unified`, `Expanded`, `Preference`) and `.background(color)`. With full-size content, backgrounds, materials and split panes reach the top of the window, so a sidebar runs up behind the window buttons, while the content starts below the title bar.
- A new guide chapter, Materials and windows, and a new example, `materials`, with 13 self-checks including captures in light and dark.

### Motion (Phase 3, V3)

- **Animated changes:** `animated(|| signal.set(..))` animates what the change causes: views moving or resizing, opacity and colours fading. `animated_with(Animation::ease_out(0.4), ..)` sets the timing.
- **State-driven looks:** `.opacity_when(..)` and `.background_when(..)` follow signals, and fade inside `animated`.
- **Transitions:** `.transition(Transition::Fade)` or `Transition::Slide(Edge::Leading)` for views that `dynamic` and `for_each` add and remove. A removed view stays until it has faded out.
- **Hover and click on any view:** `.on_hover(..)`, `.hover_highlight(Color::Quaternary)` and `.on_click(..)`. A clickable view dims while pressed, and VoiceOver reads it as a button named by its text.
- **Reduce Motion is respected:** nothing moves, slides become fades. `reduce_motion()` reads the setting.
- A new guide chapter, Motion, and a new example, `motion`, with 15 self-checks that read Core Animation's in-flight values.

### More controls and charts (Phase 3, V4)

- **Tabs:** `tabs(&page, pages)`, AppKit's tab view, or `.style(TabStyle::Segmented)` for a segmented control over borderless panes.
- **Controls:** `radio_group`, `link`, `gauge` (with warning and critical levels), `rating` (stars), `token_field` (with suggestions) and `path_control`, each bound two ways to a signal.
- **Tooltips:** `.tooltip(..)` on any view.
- **Charts:** `stacked_bar_chart` (or `.grouped()`), `area_chart`, `scatter_chart` and `pie_chart` (or `.donut()`) join `bar_chart` and `line_chart`. All of them have legends, colours per series (`.colors(..)`, `Series::color(..)`) and formats for values and the x axis: `Format::Currency("USD")`, `Percent`, `Decimals(n)`, `Date` and `DateTime`. Date axes tick on whole local days, weeks, months or years.
- **Changed:** `bar_chart` and `line_chart` return a `Chart` (with `min_size` and `exportable`, as before) instead of a `Canvas`.
- A new guide chapter, More controls and charts, and a new example, `components`, with 16 self-checks.

### Web, PDF, video and the system's services (Phase 3, V5)

- **Web pages:** `web_view(&page)` shows a `WebPage` in WebKit's own view. The page loads web addresses, HTML or local files, and reports its title, address, loading state and history as signals; `evaluate(..)` runs JavaScript. `.links_open_in_browser()` sends clicked links to the browser.
- **PDFs:** `pdf_view(|| path)` (or `pdf_view_data`) is Preview's view, with `.page(&signal)` both ways, `.page_count(..)`, `.highlight(|| query)` and single-page or two-up layouts.
- **Video and sound:** `video_player(|| path)` and `video_stream(|| url)` are AVKit's player, with `.playing(..)` and `.time(..)` both ways, `.duration(..)`, `.muted(..)`, `.loops()` and the system's control styles.
- **Sharing:** `share_button(|| items)` shows the system's Share menu for text, web addresses or files.
- **Printing:** `print(window, title, view)` prints any view laid out at the page's width over as many pages as it needs, with the Print sheet; `save_pdf(view, path)` and `pdf_data(view)` make the same pages with no panel. Backgrounds, borders, pictures and charts print, in the light appearance.
- **Notifications:** `notify(Notification::new(..).body(..).sound().on_click(..))` posts through Notification Center (from an app bundle), with banners while the app is in front and clicks routed to the app.
- **Menu bar:** `App::menu_bar_extra(MenuBarExtra::new(symbol).title(..).menu(..))`, or `.panel(view)` for a panel of the app's own views; `App::menu_bar_only()` for an app without a Dock icon.
- **Fixed: printed text.** AppKit's labels write their text into a printed PDF twice, a few points apart, so finding or copying text in the PDF went wrong. Ferrokit's `text` and `label` now print their text once.
- **Testing:** `testing::hold_notifications`, `sent_notifications`, `click_notification`, `shared_items` and `menu_bar_extras`.
- A new guide chapter, Web, PDF, video and services, and a new example, `media`, with 20 self-checks: the printed report's pages, text and card backgrounds, the web page's title and a script, PDF pages and search, playback of a sound made with `say`, sharing, notifications and their clicks, both kinds of menu-bar extra, and the Print sheet.

### The SQL browser, polished (Phase 3, S1)

The flagship example now uses the visual layer, and building it added to the framework:
- **`App::welcome(make)`:** a welcome window at launch instead of an untitled document, closed when a document opens, back with Window ▸ Welcome to … (⇧⌘1) or `show_welcome()`. `welcome_window()` returns it.
- **`DocumentType::window(|w| ..)`:** document windows take `Window`'s chrome (full-size content, toolbar styles).
- **`choose_documents()`:** the Open panel for the app's document types, from a button.
- **Under the title bar:** the columns of a top-level row with a material or background now reach up under the title bar, as split panes do. A stacked split's `.position(..)` counts from below the bar.
- **Fixed:**
  - a clickable view's `.accessibility_label` named every view inside it as well as its button, so VoiceOver read it twice; it now names the button only;
  - editors and mounted views dropped during exit could panic on torn-down thread-locals.

The app itself:
- **Welcome window:** the sample, Open…, a scratch database, and recent databases in a sidebar.
- **Main window:** the sidebar's material runs under the title bar.
- **Status line:** the row count as a headline and the timings in secondary text; an error in red with a symbol.
- **Inspector:** the table's name, "Row 2 of 3" and the fields in a grouped card (NULL in italic grey, numbers with even digits), with an empty state, fading between rows.
- **Chart:** up to four number columns as series (lines, or grouped bars), with a legend and number formats.
- **German:** translations for all of the new text.
- **Checks:** 5 new: the welcome window, its menu item, its recent list, the chart's legend, and the welcome window in German.

### Habits, a new showcase app (Phase 3, S2)

A habit tracker built to sit next to Apple's apps (`examples/habits.rs`), and what the framework gained on the way:
- **`Painter::stroke_arc`:** part of a circle with round ends, for progress rings and gauges.
- **Dates:**
  - `format_date(seconds, template)` writes dates as the user's locale does ("Saturday, 31 October");
  - `today()`, `local_day`, `local_day_start` and `weekday` count calendar days in the user's time zone, through daylight saving.
- **`.disabled(|| ..)` on any view:** before, only buttons could be disabled.
- **Daily notifications:** `Notification::daily_at(hour, minute)`, and `cancel_notification(id)`.
- **`testing::canvas_click`:** runs a canvas's click handler at a point.
- **Fixed:**
  - `.hover_highlight` hid a view's own background (a selected row lost its selection colour), and now draws only where that background is clear;
  - a canvas without a description was an unnamed image to VoiceOver, and is now skipped as decoration.

The app:
- **Window:** a sidebar in the system material.
- **Today:** a summary card with a progress ring, and a card per habit with its streak, the week's dots and a check; a click marks it done, animated.
- **Each habit:** stat cards, a six-month calendar you can click, a weekday chart, a daily reminder, Share and Delete.
- **Insights:** an area chart, weekly stacked bars by habit with a legend, and a donut.
- **Also:**
  - a New Habit sheet;
  - a menu-bar panel to check habits off;
  - a printed or PDF report;
  - storage in user defaults.
- **Checks:** 17 self-checks, and captures in light and dark.

### Side by side with Apple's rendering (Phase 3, S3)

Both showcase apps were compared with a SwiftUI reference of the same screens (`docs/S3_REVIEW.md`), and the framework now matches it:
- **Toolbars show symbols alone,** as Apple's apps do (the bar is 52 points, not 66). The Expanded and Preference styles keep labels.
- **Sidebars:**
  - rows follow the user's sidebar icon size, with icons and titles centred and long titles truncated;
  - section headings are small, bold and secondary;
  - `.icon_color(..)` gives each row's symbol its own colour.
- **`Color::Fill`, `SecondaryFill`, `TertiaryFill`, `QuaternaryFill`:** the system fills; `QuaternaryFill` is the grouped-card colour of `GroupBox` and grouped forms.
- **`.padding_xy(horizontal, vertical)`:** padding per axis.
- **The apps:**
  - Habits uses the real sidebar (arrow keys, type-select, the system's selection) and flat grouped cards;
  - the SQL browser's inspector is a grouped form: names on the left, values right-aligned in secondary text.

### Real-input testing (Phase 3, Q1)

- **`testing::input`:** clicks, double-clicks, typing and keys with modifiers, posted to the app's own event queue so AppKit dispatches them along the user's path (hit-testing, the first responder, the field editor, key equivalents). `ready(&window)` brings the app and window to the front first. Window-server input (`server_click`, `server_type`, through `CGEvent`s) runs when the process is trusted for Accessibility; `server_available()` says whether it is.
- **Fixed, found by real input:** a shortcut typed straight after text in an editor (⌘R after a query) ran on the old text, since the editor's changes reached its bound signal only on the next pass. Menu items, buttons and commands now deliver pending edits before they act.
- **Checks:**
  - a new `input` example: 10 checks, plus window-server input, skipped without trust;
  - real-input checks in `habits` (4) and `sql_browser` (2);
  - check-all reports skipped checks.

### Soak tests (Phase 3, Q2)

- **`testing::soak`:** an app's list of weighted user actions, run at random from a printed seed for `SOAK` minutes. A watchdog thread reports main-thread hangs over 2 s, and the footprint and live views, signals and windows are sampled every 30 s. Growth is reported per 1,000 actions, so time paused doesn't count. The run pauses while another app is in front.
- **`scripts/soak.sh <example> [minutes] [seed]`** runs a soak and summarises it: exit code, crash reports, exceptions and assertions in the log, hangs, and the footprint over time. `habits` and `sql_browser` have soaks.
- **Fixed: views that entered with a slide inside an animated change could stay unplaced.** After an animated switch to a page whose content lays out in a later pass (a scroll view's), its labels kept the frame they were made with: invisible, at the corner. The motion layer now knows which views layout has placed:
  - a view's first placement never animates;
  - slides only move views already placed.
- **Habits' demo:** `DEMO=1` runs a fast, scripted tour of everything, in a window sized to the screen.

### API review (Phase 3, Q3)

The review is in `docs/Q3_API_REVIEW.md`. Changes:
- **One name per modifier, taking a value or a closure** (`impl IntoValue<T>`; types `IntoValue` and `Value`):
  - `text(..)`, `.color(..)`, `.background(..)`, `.opacity(..)`, `.disabled(..)`;
  - `button(title, ..)`, `menu_item(title, ..)`, `menu_command(title, ..)`;
  - a menu item's `.disabled(..)` and `.checked(..)`, and a toolbar item's `.disabled(..)`.
- **Deprecated, still working for one release:** `label`, `background_when`, `opacity_when`, `color_when`, and a menu item's `enabled_when`, `title_when` and `checked_when`.
- **`.font(..)` and `.color(..)` on any view and after any modifier,** for the text and symbols inside.
- **One view alone as a stack's children:** `vstack(for_each(..))`.
- **`text(..).truncate()`:** a row short of room takes it from truncating text before overflowing.
- **`.min_width(..)`, `.min_height(..)`.**
- **`button(..).symbol(..)`:** a symbol on a button, from signals too.
- **`.accessibility_value(..)`:** what VoiceOver reads after a view's name; Habits' cards say whether they're done.
- **A new `values` suite** with 11 checks; the examples, guide and templates use the new names.

### Hardening (the R queue)

- **Fixed: an app could abort as it exited.** `std::process::exit` with document windows open (reopened at launch, say) could drop a window's signals after the signal store itself was gone, and the panic there aborted the process with a crash report. The second such fix, so now for all of them: Ferrokit's thread-local state has no destructors (`UiCell`), so it's never torn down at exit and always there for whatever is dropped then, an app's own thread-locals included; a test fails on any new thread-local that would be. check-all also fails a suite when any of its processes leaves a crash report (the `notes` restoration check's child had been crashing unseen).
- **Fixed: a PDF's find could leave the match out of sight.** PDFKit sometimes returns matches without a position (seen on macOS 27), and `pdf_view`'s `.highlight(..)` then stayed where it was; it now finds the match by its text on the page, or by its first character, or at least shows its page (PDFKit sometimes has no position for any of it, seen on macOS 26 and 27; then the page is all find can show).
- **`testing::virtual_machine()`:** whether checks run in a virtual machine (no GPU, no window-server input), so checks of those can skip there.
- **`sheet_with` and `open_with`:** a sheet's or window's builder makes its signals inside, and they're freed when it closes; signals made in an action outside any view live as long as the window or app (the habits soak found New Habit keeping three per sheet; it uses `sheet_with` now). `SOAK_ONLY=<action>` soaks one action alone.
- **Right-to-left layout:** in Arabic, Hebrew, Persian or Urdu the layout mirrors as AppKit's does (rows, padding, forms, slide transitions); `right_to_left()`, and `testing::set_right_to_left` for checks.
- **Restoration:** a document's window comes back where it was when its file reopens, and when the user keeps windows on quitting (System Settings), the documents open at quit reopen at the next launch.
- **The App Sandbox:** `sandbox = true` (and `network = true`) in `[package.metadata.ferrokit]` signs with the sandbox's entitlements; sandboxed document apps keep security-scoped bookmarks so Open Recent and restoration reach files after a relaunch. check-all runs `notes` sandboxed.
- **Debug-build runs:** `check-all.sh --debug` runs every suite as a debug build, where objc2 checks every message's types and every protocol's required methods; timing budgets are informational there. It found a test helper missing `NSDraggingInfo`'s required methods.
- **No silent failures:** an Objective-C exception or a Rust panic in code AppKit calls in for (actions, menu and toolbar items, canvas events, timers and animations, notifications, sheet and panel completions, `spawn` and `later` continuations) is caught there, printed with where it happened, passed to `App::on_error`, and listed by `testing::failures()`; the app goes on. Before, AppKit swallowed exceptions without a word and the rest of that work never ran. A failure part-way through a batch or an effect no longer leaves the signal system stuck.

### One product: the Iced embedding is retired

- **`ferrokit-iced` isn't released.** Ferrokit is one framework, `ferrokit`; native views inside Iced windows (`iced-appkit`, last published 0.2.1) aren't continued. `iced-appkit` 0.2.1 stays on crates.io; its code is kept, unbuilt, in the repository's `retired/`.

### New controls (the C queue, after the coverage review)

- **Button styles and sizes:** `.style(ButtonStyle::…)` (borderless, inline, recessed, circular, toolbar, Liquid Glass), `.control_size(ControlSize::…)` and `.destructive()`.
- **`menu_button`:** a pull-down button with a menu of actions, using the menu bar's `MenuItem`s; a title, a symbol or both.
- **`help_button`:** AppKit's round "?" button, named "Help" for VoiceOver.
- **Sliders:** `.ticks(n)`, `.snap_to_ticks()`, `.vertical()`, `.circular()` (a dial) and `.control_size(..)`.
- **Window tabs, full screen, the Dock:** `Window::tabbing(Tabbing::…, group)` and `open_tab`; `.no_full_screen()`, `toggle_full_screen`, `is_full_screen`; `set_dock_badge` and `App::dock_menu`.
- **Panels:** `Window::panel(PanelStyle::Floating | Utility | Hud)` opens an `NSPanel`: floating above the app's windows, hidden while the app is inactive, out of the Window menu, and key only when a field in it needs the keyboard.
- **SF Symbol effects:** `image(..).effect(SymbolEffect::Pulse, active)` runs one while a condition holds; `.effect_on(SymbolEffect::Bounce, trigger)` plays one each time a value changes (bounce, pulse, variable colour, scale, wiggle, rotate, breathe).
- **The window shell: a sidebar and an inspector:** `Window::sidebar(view)` and `Window::inspector(view)` build the window on AppKit's split view controller (a full-height sidebar item, the content, an inspector item, macOS 14's), with Toggle Sidebar and Toggle Inspector in the toolbar and the title beside the sidebar; `.sidebar_hidden(&signal)` and `.inspector_hidden(&signal)` bind them two ways. Each pane has its own tree. A closed shell window keeps about 1 KB, as a plain AppKit one does (the earlier attempt, hosting the controller inside Ferrokit's root view, kept 0.6 to 1.1 MB).
- **Springs, value animations, keyframes and matched geometry:** `Animation::spring(response, damping)` (with `bouncy`, `snappy`, `smooth`) moves layout with overshoot and settling, a frame at a time, interruptible; `animate(&signal, to, animation)` and `keyframes(&signal, Keyframes::new(..).to(..)…)` drive `f64` signals over time (`stop_animation`); `.matched_geometry("id")` starts a view where the one with its id that left was. All respect Reduce Motion. `testing::step_motion` moves the animation clock for checks.
- **Column browser:** `column_browser(roots, title)` shows a tree in columns, as Finder's column view (`NSBrowser`), with `.selection(&path)` bound two ways (the ids down to the selected item), `.on_activate`, `.icon` and type-select by title.
- **Rich text editing:** `text_editor(..).rich()` lets the user style the text (font panel, bold, colours, alignment, lists, pictures); `.format_bar()` and `.ruler()` show TextEdit's format bar and the ruler; `format_menu()` is the Format menu; `.bind_rtf(&signal)` binds it as RTF. `TextModel` gains `set_rich`, `rtf`, `set_rtf`, `html`, `set_html`, the format bar and the ruler (`ferrokit-core`). The new `journal` example is a rich text document app.
- **Fixed: quitting with a window open could abort** ("thread local panicked on drop"): the windows' views were dropped as the thread's storage was torn down at exit, and laying them out read storage already gone. Layout now does nothing then.
- **Filter builder:** `filter_editor(&filter, fields)` is AppKit's `NSPredicateEditor` bound two ways to a `Filter` (all, any or none of field rules, nested groups), with text, number and choice fields shown by title and every row's controls named for VoiceOver. `Filter::matches` tests rows and `Filter::to_sql` makes a quoted `WHERE` condition. The SQL browser's Filter… button filters the table shown.
- **Forms:** `form(sections)` lays out `form_row(label, control)` rows (and `form_content`) in `section`s with titles, `.help` lines and footers, grouped as System Settings does (`FormStyle::Grouped`) or in classic label columns (`FormStyle::Columns`); each row names its control for VoiceOver by its label. `group_box(title, content)` is a titled box; `disclosure(title, &open, content)` shows content under a disclosure triangle, built when opened. `toggle("", …)` is now the switch alone. The `settings` example is written with `form`.
- **Chart selection, zooming and scrolling:** `.selection(&signal)` selects a bar, slice, bin or heatmap cell by clicking (the rest dim); `.x_selection(&signal)` picks an x on line, area and scatter charts, marked with each series' value; `.zoomable()` and `.x_range(&signal)` zoom around the pointer by pinching or ⌘-scrolling and move along by scrolling sideways, the value axis fitting what's shown. `Canvas::on_scroll` and `on_magnify` (and `testing::canvas_scroll`, `canvas_magnify`) underneath. The SQL browser's line chart zooms into a million points.
- **Quick Look:** `quick_look(paths, index)` opens Finder's preview panel on files (arrow keys between them, Open With, Share); `close_quick_look`, `is_quick_look_open`. `thumbnail(path)` shows a file's Quick Look thumbnail (a PDF's page, a video's frame), its icon until the thumbnail is made off the main thread. The media example's report has both.
- **Toolbar groups, pickers and customisation:** `toolbar_group` (buttons in one capsule), `toolbar_picker` (a choice of one as segments, bound to a signal), `toolbar_fixed_space`; `Window::customizable_toolbar(name)` opens AppKit's customisation sheet from the toolbar's menu or `customize_toolbar_item()`, offers `.optional()` items, and remembers the user's layout. The SQL browser's toolbar is customisable, with Export and Copy offered.
- **Chart rules, histograms, heatmaps and sparklines:** `.rule(Rule::y(v))` and `Rule::x(x)` draw a labelled threshold, target or average across or down a chart (its range takes them in; VoiceOver reads them); `histogram(values)` counts values in round-number bins (`.bins(n)`); `heatmap(cells)` shades a grid of `(column, row, value)` with a scale above; `sparkline(values)` is a small line with its last value marked, at a fixed height.
- **`progress(..).spinner()`:** a spinner (spinning while the amount is unknown, a filling circle when known), with `.control_size(..)`.

### Fixed in the hands-on checks (Phase 3, Q4)

- **Typing in the middle of highlighted text moved the caret** to the end of the restyled span (in the SQL browser's query, typing after `SELECT ` jumped past the next word). An edit now styles only its own characters during the edit and the rest just after it.
- **Toolbar buttons with a `.disabled(..)` condition (all `toolbar_command`s) stayed disabled:** their state was computed once, before the window's content could answer. AppKit now validates them as events arrive, as for menu items.
- **Code editors kept the Mac's prose settings:** typing `"` in the SQL browser's query could give `“`, which SQL rejects. `.syntax(..)` editors, and the new `.code()`, now turn off smart quotes and dashes, text replacement, autocorrection and spell checking (`TextModel::set_code_input` in `ferrokit-core`).
- **The title starts beside the sidebar,** as in Mail and Notes: when a window's view is a side-by-side `split` and it has a toolbar, the toolbar starts with an empty navigational item as wide as the sidebar, which follows its divider and collapse. Before, the title began over the sidebar and ran across its edge. (Each window's toolbar has its own identifier now, so windows don't share items.)
- **A toolbar button acts in its own window,** not in whichever window is key (or in none, when the app is inactive, as when VoiceOver presses it).
- **A menu bar extra's panel fits what it shows now,** not what it showed at launch: it's measured again each time it opens (Habits' panel cut off habits added since).
- **New: `time_picker`,** a time of day (hour and minute) bound to a `Signal<(u32, u32)>`, an `NSDatePicker` showing only the time. Habits' reminder uses it, so a reminder can be at 7:45, not only on the hour (found in the hands-on checks: the time menu offered whole hours).
- **`testing::ax_audit` also flags controls read as an SF Symbol's name** (a button VoiceOver reads as "sun.max.fill"), not only images.

### ferrokit-core (was appkit-host)

- **Fixed: typing over a selection in a highlighted editor could crash the app.** Restyling set the editor's typing attributes in the middle of the edit, while the text view still held the old selection; AppKit read attributes past the end of the shorter text and threw, which left TextKit 2's layout behind the text, so the typed text didn't show and the next redraw aborted. Typing attributes are now left alone during an edit, and highlighting runs in `willProcessEditing` as part of the edit itself.

### ferrokit (was appkit-ui)

- **Fixed: an exported chart included the hover readout.** Copying, saving or dragging out a canvas while the pointer was over it captured the highlighted bar and its tooltip; images are now made as the canvas looks without the pointer over it, and the hover comes back on screen afterwards.
- **Fixed: a document app's untouched Untitled window stayed open when a file was opened from code or File › Open….** Only files opened from the Finder closed it; now every way of opening a file does, as in TextEdit (the SQL browser opened its sample next to an empty Untitled window).
- **Fixed: hiding a collapsible split pane could leave a line across the pane that took its room.** After the SQL browser's chart was shown and hidden, a 1-point line stayed across the results table where the chart's edge had been; the panes are now laid out again when one collapses or opens.
- **Fixed: canvas colours lost their own transparency.** Drawing replaced a colour's alpha with the painter's opacity instead of multiplying them, so partly transparent system colours such as `TextColor::Separator` drew solid (the SQL browser's `results.csv` chip was a black box).

## appkit-ui 0.3.0, appkit-host 0.2.2, cargo-ferrokit 0.1.0 (2026-10-30)

`appkit-ui` 0.3 makes signals `Copy`, adds async data, commands, styled text, popovers, inspectors, a canvas with charts, the clipboard and drag and drop, and localisation. Its flagship example is a SQLite browser. `cargo-ferrokit` is new: it makes, runs, checks, bundles and notarizes apps. `appkit-host` only gains API (a patch release). `iced-appkit` is unchanged and stays at 0.2.1, whose `appkit-host` requirement 0.2.2 satisfies.

### appkit-ui 0.3.0

Changed (breaking; `cargo semver-checks`: `Signal` and `Memo` now implement `Copy`):

- **`Copy` signals:** `Signal` and `Memo` are `Copy` handles into a per-thread arena, so closures capture them without `.clone()`. Existing code still compiles; clippy's `clone_on_copy` points out the clones left.
  - Each signal belongs to the owner current when it was made, and is freed with it: a window's view tree (including signals made by its buttons' actions), a `dynamic` branch, a `for_each` row, or a document. Signals made outside any owner (in `main`) live for the app.
  - Reading a signal after its owner is gone panics with a message saying so; setting it does nothing. New: `Signal::try_get`, `Signal::is_alive`, `live_signals()` for leak checks. `Signal` compares by identity.

Added:

- **Async data:** `Resource::new(source, fetch)` loads on a background thread from the signals `source` reads, and again when they change.
  - A new load cancels the running one (`Cancel::is_cancelled`), so stale results are never shown, and the last value stays while the next loads.
  - `get`, `get_untracked`, `loading`, `error`, `state` (`Load`), `refetch`. Closing its window cancels the load.
- **Commands and focus:** `Command::new(name)`, handled by views (`ViewExt::on_command`, `on_command_when`), windows (`Window::on_command`) and the app (`App::on_command`).
  - `menu_command` and `toolbar_command` run the handler nearest the focused view, and are enabled only while one answers.
  - `ViewExt::focused_value` / `focused_value::<T>()`; `perform`, `can_perform`, `perform_in`, `focused_window`; `MenuItem::title_when`.
- **Styled text and syntax highlighting:** `TextEditor::highlight(|text| runs)` (`TextStyle`: a `TextColor`, background, bold, italic, underline).
  - It's applied after every edit, before it's drawn, restyling only the span that changed, and again when signals it reads change.
  - `TextEditor::syntax(Syntax::sql() / Syntax::rust() / Syntax::new()…)`.
- **Window furniture:**
  - `Split::stacked()` and `Split::collapsible(index, &signal)` for sidebars and inspectors: they hide with a signal or a drag, keep their size, and reopen at it. `Split::trailing(points)`.
  - `ViewExt::popover(&shown, || content)` / `popover_on(Edge, …)`: a native popover; Escape or a click outside closes it, and its content is freed.
  - `DocumentType::toolbar`.
- **Drawing and charts:** `canvas(|p: &mut Painter| …)`, redrawn when the signals it reads change or it resizes; `on_click`, `on_hover`, a VoiceOver `description`.
  - `bar_chart` and `line_chart` (`Series`): round-number axes, values under the pointer, a VoiceOver summary, and decimation (a million points draw as a few thousand).
- **Clipboard, drag and drop:**
  - `Clipboard` (general or private): text, PNG, files.
  - `DragItem`: text, PNG, a file, or a promised file written where it's dropped. `Canvas::draggable`, `Canvas::exportable` (Copy Image, Save Image…, drag out a PNG).
  - `Window::on_drop_files(extensions, action)`; document apps open dropped files of their kinds.
- **Localisation:** `t` (English keys) and `App::translations(&[(lang, .strings)])`, in the user's first preferred language the app has.
  - `t_with` (named placeholders), `t_plural` (CLDR plural rules), `format_number`, `set_language`.
  - The framework's own strings in German, French and Japanese.
- **Test helpers:** `testing::canvas_drawing`, `canvas_png`, `canvas_drag`, `fulfil`, `drop_on_view`.
- **New example, `sql_browser`:** a SQLite document app.
  - Schema sidebar; a highlighted SQL editor over a million-row results table; queries that cancel stale ones.
  - Row inspector, query history, charts, CSV export (drag `results.csv` to the Finder), German.

Fixed:

- A collapsible pane no longer collapses itself at the first layout.
- Popovers reopen after an animated close in an app that isn't active.

Known issue (fixed in the repository, no crate change needed): the `sql_browser` example didn't link on macOS 15, whose system SQLite is too old for rusqlite 0.41. The example now compiles SQLite in.

### appkit-host 0.2.2 (additive; semver-checks: no update required)

- `TableModel::set_columns(columns)`: new columns in the same native table (the sort is cleared). Text cells set their alignment on reuse too.
- `TextModel::set_highlighter`, `restyle`, `style_at`, with `TextStyle` and `TextColor` (system colours that follow Dark Mode, including `Background` and `Separator`; `TextColor::ns()`). Styled runs over plain text are applied before an edit is drawn and kept out of undo.
- `testing::drop_on_view`.

### cargo-ferrokit 0.1.0 (new)

- `cargo ferrokit new <path> [--document]`: a working app (a to-do list, or a text document app) with self-checks, on `appkit-ui` 0.3 (or a local checkout: `--appkit-ui-path`).
- `run`; `check` (clippy with warnings as errors, tests, a bundle, the app's `CHECK=all` self-checks, the signature); `bundle` (signed `.app`, hardened runtime, icon from a PNG, document types, languages, `--universal`, `--zip`); `notarize` (Developer ID, notary service, stapling; `--dry-run`).
- Settings in `[package.metadata.ferrokit]`.

## appkit-host 0.2.1, iced-appkit 0.2.1, appkit-ui 0.2.0 (2026-10-29)

`appkit-host` and `iced-appkit` only gain API (patch releases); `iced-appkit` re-exports the new `CellImage`, so it needs `appkit-host` 0.2.1. `appkit-ui` moves to 0.2.0: besides new features, some behaviour changed (see below).

### appkit-host 0.2.1 (additive)

- Group rows: `TableModel::set_group_by(key)` puts a header before each group (full width, floating, not selectable; sorting sorts within groups); `groups()`, `shown_rows()`. `row_at` is `None` for a header; event indices stay model indices.
- `Column::progress` (a bar from 0 to 1), `Column::icon` (`CellImage::Symbol` or `FileIcon` before the text), `Column::fit` (width from the longest values).

### iced-appkit 0.2.1 (additive)

- Re-exports `CellImage` (for `Column::icon`); requires `appkit-host` 0.2.1.

### appkit-ui 0.2.0

Changed behaviour:

- `image(symbol)` is decorative (hidden from VoiceOver) unless given a `.description`; it used to read the symbol name.
- `quit()` starts on the next run-loop pass (it used to terminate inside the caller's batch).
- Windows closed by the close button or ⌘W are torn down (views, effects, undo history), like `close_window`; the Settings window is kept.
- `layout_times_us()` keeps the most recent 10,000–20,000 passes (it grew forever); `layout_passes()` gives the total.

Added:

- **Document apps:** `App::documents(DocumentType)`.
  - The File menu gets New, Open…, Open Recent, Save, Save As… and Revert to Saved.
  - Each window is a `Document<T>`: a content signal and a file. The title bar shows the edited dot and the file's proxy icon.
  - Closing or quitting with changes asks to save.
  - `new_document`, `open_document`, `save_document(_as)`, `revert_document`, `document_edited`, `recent_documents`.
- Document apps open files from the Finder (`application:openURLs:`): double-click, Open With, drops on the Dock icon; the untouched Untitled window from launch then closes. `package-app.sh --doc-type "Name:ext,ext"` declares the types.
- `dynamic_submenu(title, items)`: a submenu rebuilt each time it opens.
- `collection(items, describe)`: a grid of items (`NSCollectionView`), virtualised (cells reused), with a title, subtitle and an image (SF Symbol, file icon or colour) per item; two-way selection by id (single or multiple); double-click and Return activate; VoiceOver reads items by title. `collection_cells_made()` diagnostic.
- More controls, each bound two ways to a signal: `date_picker` (`SystemTime`; with time, calendar style, range), `color_well` (`Color`), `segmented`, `combo_box` (text plus suggestions), `search_field` (placeholder, submit, clear).
- `testing::ax_audit` also requires names on date pickers and colour wells, and skips the parts AppKit draws inside a named date picker.
- `quit()` now starts on the next run-loop pass, so prompts shown while quitting don't run inside the caller's batch.
- Fix: a scroll view re-fits its content whenever AppKit changes the visible width (classic scroll bars appearing while drawing).
- Fix: with classic (always-shown) scroll bars, as on a Mac with a mouse, a `scroll` view's content stayed wider than the view once the vertical bar appeared (a stray horizontal scroll bar, clipped content). The content now re-fits.
- `testing::heap_in_use_mb()`: live allocations, for leak checks (footprint lags while the allocator returns freed pages).
- `testing::capture_window` returns `None` for a capture without the window's content (no screen-recording permission).

## 0.2.0 (2026-10-29)

`appkit-host` 0.2.0 has breaking changes, and `iced-appkit` re-exports its types (`host`, `TableEvent`, `Column`…), so both move to 0.2.0. `appkit-ui` 0.1.0 is new.

### appkit-host 0.2.0 (breaking)

- `TableEvent` is now `#[non_exhaustive]` and has a new `Edit { row, column, value }` variant.
- `Column::editable(true)` makes a text or number column's cells editable. Finishing an edit emits `TableEvent::Edit`; apply it with `update_row`.
- `TableModel::scroll_view()` returns the table's scroll view, for hosts that place it themselves.
- `observe_appearance()` is public, for apps without an attached host window.
- `TextModel::scroll_view()`.
- `TableModel::append(rows)` adds rows for live data: when unsorted, its cost doesn't depend on the rows already there, and the selection is kept. `scroll_to_end()` and `is_at_end()` support following a tail.
- Tables copy: ⌘C copies the selected rows as tab-separated text (columns in their shown order). `TableModel::selected_text()`, `copy_to(&pasteboard)`.
- Opt-in table transfers, each reported as a new `TableEvent` that the app applies:
  - `set_row_drag(true)`: rows drag out as text.
  - `set_reorderable(true)`: `RowsMoved { rows, before }`; apply with the new `move_rows`. Refused while sorted.
  - `set_file_drop(Some(&["csv"]))`: `FilesDropped { paths, before }`.
  - `set_pastes(true)`: ⌘V gives `Paste(text)`; `paste_from(&pasteboard)`.
- `testing`: `drag_rows`, `drop_on_table`, `files_pasteboard`, and private-pasteboard helpers, for checking drags without a mouse or the clipboard.
- `TextModel::share_undo(Some(&manager))` records the editor's edits in another undo manager (a window's, shared with other views); `None` returns to a history of its own, still the default. `TextModel::undo_manager()` returns the one in use. `set_text` drops only this editor's steps from a shared history.
- Fix: `TextEvent::Changed` is now sent for undo and redo too. AppKit sends no `textDidChange:` for them, so the model also listens to its text storage; a queued `Changed` isn't repeated.

### iced-appkit 0.2.0

- `table(..).on_edit(..)` for editable columns.
- Depends on `appkit-host` 0.2 (its re-exported `TableEvent` gained variants and is now `#[non_exhaustive]`).

### appkit-ui 0.1.0 (new)

A native macOS UI framework on `appkit-host`: real AppKit views built once and updated in place by fine-grained signals.

- Signals, memos, effects, batching, background work (`spawn`), stored settings.
- Layout in Rust: stacks, grids, spacers, padding and sizes, keyed lists (`for_each`), `dynamic` subtrees, subtree-only relayout.
- Controls bound to signals: text and secure fields, toggles, checkboxes, pickers, sliders, steppers, progress, SF Symbols, buttons; `.accessibility_label`.
- Deep widgets: `table` (sorting, editing, copy, drag and drop), `outline` and `sidebar`, `text_editor`.
- App shell: menus with shortcuts and state, toolbars, split views, sheets, alerts, open and save panels, Settings, window and split restoration, per-window undo, `on_frame` for live data; windows torn down when closed.
- `testing`: self-check helpers, accessibility audits, window captures.
- A guide (`guide/`) whose examples compile as doc tests; example apps `settings`, `native_csv`, `log_viewer`, `hands_on`.

## 0.1.0 (2026-10-28)

First release of `iced-appkit` and `appkit-host`: real AppKit controls inside Iced 0.14 windows on macOS 15+.

- **Embedding core:**
  - `NativeSlot` places a native view in the Iced layout, clipped inside scrollables and snapped to the pixel grid.
  - `root()` keeps native views in step with Iced's frames, and swaps them for pictures of themselves while any Iced overlay (dropdown, tooltip, menu) covers them. `cover()` does the same for modal layers.
  - Native views join Iced's Tab order, wrapping at the ends. Clicks move focus across the boundary.
  - Edit shortcuts and an optional Edit menu go to the focused side.
  - `theme::system()` follows the system colours, accent colour and Dark Mode.
- **Table:** `TableModel<T>` + `table()`.
  - Lazy rows (1,000,000 rows at 60 fps with flat memory).
  - Text, number and checkbox columns; resizable and reorderable columns with saved state.
  - Natural-order sorting in Rust (100,000 rows in ~70 ms). The selection is kept across sorts, inserts and removes.
  - `on_select`, `on_activate` (double-click/Return), `on_sort`, `on_toggle`.
  - Type-select and full VoiceOver structure.
- **Text editor:** `TextModel` + `text_editor()`.
  - Plain text with IME composition events (`on_composition`), and `on_change` held back while composing.
  - Spell and grammar checking with suggestions, Look Up, Translate, find bar, fonts, insets, read-only mode.
  - Undo kept per editor. Tab inserts a tab; Ctrl-Tab moves on.
  - UTF-8 byte offsets in the API.
- **Examples:** `csv_browser` (demo) and `checklist` (regression suite, `CHECK=all`).

Known limits:
- One window per app.
- An overlay appears ~2 frames after opening, while the native picture is prepared.
- Native views are hidden from accessibility while an overlay covers them.
- Iced's own widgets aren't exposed to VoiceOver.
- No rich text or editable table cells yet.
