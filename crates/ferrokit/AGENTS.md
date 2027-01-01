# Ferrokit for AI coding agents

Read this before writing code with `ferrokit` 0.18. Ferrokit builds native Mac apps in Rust: every view is a real AppKit view (`NSTableView`, `NSTextView`…), built once and updated in place by signals. macOS 15 or later; everything runs on the main thread.

- **A new app:** `cargo install cargo-ferrokit`, then `cargo ferrokit new <name>` (`--document` for a document app). It comes with this file as its `AGENTS.md`, a working example and self-checks.
- **An existing project** (a CLI or a library): `cargo install cargo-ferrokit`, then `cargo ferrokit agents` writes this file into it as `AGENTS.md`. Add `ferrokit` as *A GUI for an existing Rust project* (below) says: an optional dependency behind a `gui` feature, for a second binary, so the CLI's build doesn't change. The self-checks in a new app's `src/main.rs` (`cargo ferrokit new`) are the pattern to copy.

## Commands

- `cargo ferrokit run`: build, bundle and run the app (with its name and icon).
- `cargo ferrokit preview`: the same, then rebuild and restart on every save, with plain signals keeping their values (for the developer at their screen; an agent checks with `cargo ferrokit check`).
- `cargo ferrokit check`: clippy (warnings are errors), tests, a bundle, then the app's self-checks (`CHECK=all`). Run it after every change.
- `cargo ferrokit bundle` / `notarize`: a signed `.app`; settings in `[package.metadata.ferrokit]` in `Cargo.toml`.

## A GUI for an existing Rust project

When the project already has a library or a CLI, the app goes beside it:

- **Where:** a second binary in the same package, behind a feature, so the CLI's build and `cargo install` don't change. In `Cargo.toml`: `ferrokit = { version = "0.18", optional = true }`, `[features] gui = ["dep:ferrokit"]`, and `[[bin]] name = "<name>-gui"`, `path = "src/bin/<name>-gui.rs"`, `required-features = ["gui"]` (list the CLI's own `[[bin]]` too). Then `bin = "<name>-gui"` under `[package.metadata.ferrokit]`: `cargo ferrokit run`, `check` and `bundle` build that binary with its features, and lint and test with them. In a workspace, a new member package that depends on the library works too; run `cargo ferrokit` in its folder.
- **`main` belongs to Ferrokit.** The app's `main` is a plain `fn main` ending in `App::new(..).run()`, which runs AppKit on the main thread until the app quits. Don't put `#[tokio::main]` on it. To call the library's async functions, keep a tokio runtime in a `static OnceLock<tokio::runtime::Runtime>` (`Runtime::new()` needs tokio's `rt-multi-thread` feature; with only `rt`, build it with `Builder::new_current_thread().enable_all()`), and run them with `runtime().block_on(..)` inside `spawn` or `background` (or `runtime().spawn(..)` and `.await` the handle in `spawn_local`). Loading the data once before `App::new` with `block_on` is fine.
- **Reuse the library, don't copy it:** call its types and functions from the app, and save through its own save function, so the CLI and the app write the same format.
- **A data file the CLI changes while the app is open:** re-read it in a `spawn_local` loop started in `App::on_launch`, so it runs as long as the app (`sleep(Duration::from_secs(1)).await`, compare the file's modification time, `background` for the read), and set the signal only when the contents differ: `set_rows` clears a table's selection, so an unchanged reload shouldn't reach it.
- **Self-checks** stay in the release build: they run only under `CHECK=all`. Point them at a temporary data file (an environment variable the library already reads, or a path the app takes), never the user's.

## Where the docs are

Read before guessing; names are regular, but behaviour has rules.
- **The guide:** <https://docs.rs/ferrokit/latest/ferrokit/guide/>, 15 chapters with compiled examples. Also in the crate's source: `~/.cargo/registry/src/*/ferrokit-0.18.*/guide/`.
- **Every public item on one page:** `API.md` in the same folder. Search it for what a type can do before reading source.
- **Complete apps:** `examples/` in the same folder. `native_csv.rs` (sidebar, table, search, sheet, notes), `habits.rs` (cards, sheets, charts, a menu-bar panel), `notes.rs` (a document app), `sql_browser.rs` (the flagship).
- `TableModel`, `Column` and `TextModel` are documented in `ferrokit-core` (re-exported by `ferrokit`): `~/.cargo/registry/src/*/ferrokit-core-0.18.*/src/table.rs` and `text.rs`.

## How a Ferrokit app is written

- **State is signals.** `Signal::new(v)` is `Copy`: closures take it with `move`, never clone it. `get()` tracks (the view or effect re-runs when it changes), `get_untracked()` doesn't, `with(|v| …)` reads without cloning, `set`/`update` write. A signal is freed with the window, row or sheet that made it.
- **Views are built once.** A view shows a value or a closure over signals (`text(move || format!(…))`); when the signals change, that one native view updates. Don't rebuild views to change them, and don't create native models per update.
- **Deep widgets have models.** Create a `TableModel` (or `TextModel`, `TreeNode`s) once, wrapped in `Rc`, and push data into it from a `watch(move || model.set_rows(rows.get()))` placed in the view tree.
- **Row indices are model indices** (positions in what you passed to `set_rows`), whatever the sort. Text offsets are UTF-8 bytes.
- **Menus and shortcuts are commands.** Declare `const ADD: Command = Command::new("add");`, put `menu_command("Add", ADD).key("n")` in `App::menu`, and handle it with `.on_command(ADD, …)` on a view (acts when the focus is in or under it) or `Window::on_command` (anywhere in the window). `on_command_when` greys the menu item out.
- **Background work:** `spawn(work, |result| …)` runs `work` on another thread and hands the result back on the main thread; `Resource` for loading that a newer load replaces (`Resource::new_async` when the load is async: a newer load drops the old future).
- **Async code:** `spawn_local(async move { … })` runs a future on the main thread (it can set signals between awaits); inside it, `background(|| …).await` for blocking work and `sleep(d).await`. A task started while building a window's views stops when that window closes (`Task::detach` to keep it); one started in `App::on_launch` belongs to no window and runs until it finishes. Await a sheet's answer instead of passing a callback: `alert_async(&window, alert).await` (`Option<usize>`), `open_panel_async`, `save_panel_async`, and `sheet_async(&window, |reply| Window::new(..))` for your own sheet (`reply.send(v)` / `reply.cancel()`); a cancelled task closes the sheet. For reqwest, sqlx and other tokio libraries, keep a tokio runtime in the app and, with Ferrokit's `tokio` feature, `on_runtime(&handle, async { … }).await` (aborted with the task, no `JoinError`); Ferrokit has no runtime of its own. Never block inside a task.
- **Settings:** `stored("key", default)` is a signal saved in user defaults (bool, numbers, String). App data belongs in a file: `std::fs` and `serde` in `~/Library/Application Support/<bundle id>/` (the `habits` example keeps its small data in `stored` strings; a file scales better).
- **Errors and crashes:** `App::on_error(|failure| …)` hears about panics and exceptions Ferrokit caught (the app goes on); `App::crash_reports(|report| …)` writes a report for a panic that ends the app and hands it over at the next launch (show it or send it, then `report.mark_sent()`).
- **Updates:** Sparkle 2, set up in `Cargo.toml` (`[package.metadata.ferrokit.updates]`), not in code: the bundled app gets Check for Updates…; `updates::on_event`, `updates::check` and `updates::set_automatic_checks` are there if the app wants more. `cargo ferrokit appcast` writes the feed for a release.
- **A view Ferrokit doesn't have** (a map, a view you draw): `native(|mtm| MyView::new(mtm))` wraps any `NSView` (with the `objc2` crates in `Cargo.toml`, below). `.update(move |v| …)` changes it in place as an effect, like any view; `.measure(|v| Size { w, h })` and `.flexible(false, false)` size it; `.keep(delegate)` keeps a delegate (AppKit's are weak); `.on_remove(|v| …)` cleans up. The guide's *Custom native views* chapter has a delegate and a drawn view.
- **A SwiftUI-only view** (Swift Charts, `Gauge`'s styles, MapKit's SwiftUI `Map`): write it in Swift under `swift/`, compile it with `ferrokit_build::swift("swift").compile()` in `build.rs` (`ferrokit-build` in `[build-dependencies]`), export `@_cdecl` functions that return a retained `NSHostingView` and set its values, and wrap it with `native(..)`. The guide's *Custom native views* chapter, "SwiftUI views", has the whole recipe.
- **Undo:** `undoable("Delete", apply, revert)` runs `apply` now and puts `revert` on the window's undo history; ⌘Z and ⇧⌘Z work per window.
- Prefer Ferrokit's own API over raw `objc2` calls. Reach for `objc2-app-kit` only for something Ferrokit doesn't cover, and say so in a comment.

## Recipes

A sheet that closes itself: keep its handle where its buttons can reach it, and **read the sheet's signals before closing it** (they're freed on close).

```rust
use std::cell::RefCell;
use ferrokit::*;

thread_local! {
    static SHEET: RefCell<Option<SheetHandle>> = const { RefCell::new(None) };
}

fn ask_name(parent: &WindowRef, done: impl Fn(String) + Copy + 'static) {
    let close = || {
        if let Some(h) = SHEET.with_borrow_mut(Option::take) {
            h.close();
        }
    };
    let handle = sheet_with(parent, move || {
        let name = Signal::new(String::new());
        Window::new("Name").size(320.0, 120.0).view(
            vstack((
                text_field(&name).accessibility_label("Name"),
                hstack((
                    spacer(),
                    button("Cancel", close).cancel_action(), // Escape
                    button("Add", move || {
                        let value = name.get_untracked(); // before closing
                        close();
                        done(value);
                    })
                    .default_action(), // Return
                )),
            ))
            .padding(16.0),
        )
    }, || {});
    SHEET.with_borrow_mut(|s| *s = Some(handle));
}

/// A day from `local_day` or `today` (days since 1970-01-01) as
/// `2026-11-03`, for text (a table column takes `Column::date` instead).
fn iso_date(days: i64) -> String {
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// In a check: runs each step as its own undo step. AppKit ends an
/// event's undo group only when the app handles an event, so in an
/// unattended run the groups stay open across turns and one ⌘Z would undo
/// several steps. Then undo with `testing::shortcut` (⌘Z) or
/// `window.ns().undoManager()`.
fn as_undo_steps(window: &WindowRef, steps: &[&dyn Fn()]) {
    let Some(undo) = window.ns().undoManager() else { return };
    while undo.groupingLevel() > 0 {
        undo.endUndoGrouping();
    }
    undo.setGroupsByEvent(false);
    for step in steps {
        undo.beginUndoGrouping();
        step();
        undo.endUndoGrouping();
    }
}
```

- **A table row's menu:** `table(&model).row_menu("Delete", move |row| …)`; each call adds an item. Number columns: `Column::number(…).decimals(2)`.
- **Column widths:** `.width(..)` sets a column's starting width; the last column then fills what the others leave and, in a window narrower than the columns, narrows down to its `.min_width(..)` (default 40). `.fit()` sizes a column to its contents.
- **A date column:** `Column::date("modified", "Date Modified", |r: &Row| Some(r.modified))` (a `SystemTime`): sorted by date, shown in the user's format ("Today", "12 Mar 2024"); `.with_time()` adds the time; `.none_text("Running")` is shown for `None` (default nothing).
- **Delete and Space on a table:** `table(&model).on_key(TableKey::Delete, |rows| …)` (⌫ or ⌦, no ⌘) and `TableKey::Space` (Quick Look); keep a menu item for the same action.
- **Acting on one cell (Set to NULL, Copy Value):** `table(&model).cell_focus(&column)` with a `Signal<Option<String>>`: a click or ← → focuses a column, and the action reads the selected rows and `column.get()`; put it in a menu with a shortcut (⌥⌫).
- **Walking the disk:** read `has_full_disk_access()` once, then skip every folder where `asks_before_reading(path, access)` is true (show it as not scanned): a read that waits for the user's consent can't be cancelled and can stall the Mac. `open_url(FULL_DISK_ACCESS_SETTINGS)` opens the pane where the user allows it.
- **A table's selection in a signal:** `table(&model).selection(&selected)` binds a `Signal<Vec<usize>>` of model indices both ways.
- **A filtered table that keeps its selection:** keep the selected item's id in a signal (set it from the bound selection), and in the `watch` that calls `set_rows`, find that id's new model index and set the bound signal to it (`set_rows` clears the selection).
- **Delete with ⌘⌫:** handle it with `.on_command(DELETE, …)` on the table, not the window: then it doesn't fire while the focus is in a text field or editor, where ⌘⌫ deletes text.
- **A grid's rows are one type:** rows with different controls need each cell wrapped, `(AnyView::new(text("Plan:")), AnyView::new(picker(..)))`; or use `form(vec![section("", vec![form_row("Plan:", picker(..))])])`, which takes any control per row.
- **A command is enabled where its handler has the focus.** `.on_command(DELETE, …)` on the table greys out Delete's menu item and its `toolbar_command` button while the focus is in the search field or the sidebar. For a toolbar button that works wherever the focus is, use `toolbar_button(id, label, symbol, action).disabled(move || selected.with(Vec::is_empty))`, or add `Window::on_command_when`.
- **Shortcut keys without a letter** are their characters: `.key("\u{8}")` is ⌘⌫, `"\u{7f}"` ⌘⌦, `"\r"` ⌘↩, `"\u{1b}"` ⌘⎋, `"\u{f700}"`–`"\u{f703}"` ⌘↑ ↓ ← →.
- **A day as a `Column::date` value:** `UNIX_EPOCH + Duration::from_secs_f64(local_day_start(day))`, with `day` from `today()` or `local_day(seconds)`.
- **A sidebar's roots are section headings** (shown in small capitals, not selectable): put the rows the user picks under one, `TreeNode::branch(heading, rows)`.
- **Find (⌘F) and the Edit menu:** every app has Edit ▸ Find (Find…, Find and Replace…, Find Next, Find Previous, Use Selection for Find), enabled while the focus is in a `text_editor`; don't add your own. `App::menu("Edit", items)` adds items to the standard Edit menu, `"File"` and `"Help"` fill theirs; any other title is a new menu.
- **More than 16 children in a stack:** a tuple takes up to 16 views; group some in a nested `vstack`/`hstack`, or pass a `Vec<AnyView>` (`vec![AnyView::new(a), AnyView::new(b)]`).
- **Suggestions computed at runtime:** `combo_box_with(&value, move || projects.get())` re-reads its list when the signals change (`combo_box(&value, vec!["a", "b"])` is a fixed list); `.placeholder("Project")` on either.
- **Lines that don't wrap** (code, logs): `TextModel::set_wraps(false)`.
- **A paragraph that wraps** (an explanation, a form's note): `text(..).wrap()`. Text stays on one line without it. A form's `help` and section `footer` wrap by themselves.
- **An app's own icons in a sidebar:** `.icon_image(|item| Some(CellImage::Image(bytes.clone())))` (a PNG's bytes, or `CellImage::FileIcon(path)`), where an SF Symbol won't do.
- **A document's toolbar and its view share commands, not signals.** `DocumentType::toolbar(|doc| …)` can't see signals made in the view closure: use `toolbar_command(id, label, symbol, CMD)` and handle `CMD` with `.on_command(CMD, …)` on the document's root view (it acts wherever the focus is inside that view).
- **Links into the app (`myapp://…`):** `url-schemes = ["myapp"]` under `[package.metadata.ferrokit]` in `Cargo.toml`, and `App::on_open_url(|url| …)` in code. Only a bundled app gets links (`cargo ferrokit run`, not `cargo run`); the link is percent-encoded and untrusted, so check it before acting.
- **A document app's file types are listed twice:** `DocumentType::new(&["md", "txt"], …)` in code (the first is what a new file gets) and `[[package.metadata.ferrokit.documents]]` in `Cargo.toml` (what the Finder offers). Keep them the same.
- **A live HTML preview:** load the page once with `load_html`, then change it with `page.evaluate("document.body.innerHTML = …")` once `is_loading()` is false; `load_html` on every keystroke reloads the page and loses the scroll position.
- **Counts in a sidebar:** the title is a closure, so `format!("{} ({n})", …)` shows a count.
- **Menu titles that change:** `menu_command(move || if read.get() { "Mark as Unread" } else { "Mark as Read" }.to_string(), TOGGLE)`.
- **The app's own things in Spotlight:** the `spotlight` feature (`ferrokit = { version = "0.18", features = ["spotlight"] }`); `spotlight::index(vec![SearchItem::new(id, title).description(..)], |r| ..)`, and `spotlight::on_open(|id| ..)` to show the item the user chose.
- **Shortcuts actions:** describe them in `build.rs` with `ferrokit_build::intents(vec![Intent::new("Name", "Title").param(..)])` (needs Xcode), and answer them in the app with `intents::on("Name", |args, reply| ..)`. New in 0.17; it may still change.

## Self-checks

`cargo ferrokit check` runs the app with `CHECK=all`; the app drives its own UI, prints `[check] <name> PASS|FAIL <note>` lines and exits non-zero on a failure (see `self_checks` in `src/main.rs`). Add a check for every behaviour you add.
- **The helpers:** `testing::check(name, pass, note)` prints the line and counts failures; `testing::skip(name, why)` for what can't run here; `testing::steps(100, vec![Box::new(|| …), …])` runs each step in a turn of its own and ends the run after the last (`testing::finish()` ends it by hand).
- **Act in one step, look in the next.** Effects, table updates and sheets settle after the step that caused them returns, so a step that sets a signal and reads a view in the same breath sees the old view.
- **Waiting for slower work** (a save on another thread, a network call, a file the CLI writes): call `testing::wait_for(5_000, move || saved.get_untracked())` at the end of the step that starts it; the next step runs as soon as the condition is true (or after the timeout, and its check reports what it sees). Not fixed sleeps: they fail on a busy machine. Outside `steps`, `testing::wait_until(ms, condition, |came| …)`.
- **Answering an alert or a sheet:** in the step after the one that showed it, `testing::press_sheet_button(&window, "Delete")` presses that button as a click would (false if there's no sheet or no such button); look at the result in the step after.
- **Finding a view:** `testing::view_labeled(&window, "Preview")` returns the view with that `.accessibility_label(..)` (downcast it to `NSTextField`, `NSTableView`…); `testing::ax_elements(&window)` lists what VoiceOver sees: each element's `role`, `subrole`, `name` (what VoiceOver reads), `label` and `value` (a field's text, a slider's number, `1` for a switch that's on; a switch's role is `AXButton`). A `TextModel` or `TableModel` the checks need: keep its `Rc`/clone where they can reach it (a `thread_local`), there is no way from a window to its models.
- **Undo steps:** in an unattended run, AppKit's per-event undo groups don't close, so one ⌘Z can undo several steps. Use `as_undo_steps` (above).
- **Selecting from code is silent:** `TableModel::select` doesn't call `on_select`, and `set_rows` clears the selection. Run the selection's effect yourself in a check.
- **Checks see the real user defaults:** reset the `stored` keys and data files a check depends on at its start (or point the app at a temporary file under `CHECK`).
- **Commands:** `perform_in(Some(&window), ADD)` runs one as the menu would; `can_perform_in` says whether its menu item is enabled. `testing::menu_key` presses a menu shortcut; `testing::shortcut` performs a ⌘ or ⇧⌘ shortcut without the app being active: your own menu items and commands, and standard actions (Undo, Copy) along the window's responder chain.
- **AppKit types in checks** need the bindings in `Cargo.toml` (`ferrokit` re-exports only `Retained`; `WindowRef::ns()` gives a window's `NSWindow`); methods from a trait (`NSTextInputClient`, `NSStandardKeyBindingResponding`, `NSAnimatablePropertyContainer`) need it in scope (`use … as _;`):
  ```toml
  objc2 = "0.6"
  objc2-foundation = "0.3"
  objc2-app-kit = { version = "0.3", features = ["NSResponder", "NSView", "NSWindow", "NSControl", "NSTextField", "NSButton", "NSText", "NSTextView", "NSTableView", "NSOutlineView", "NSEvent", "NSMenu", "NSMenuItem", "NSApplication", "NSScrollView", "NSToolbar", "NSToolbarItem"] }
  ```
- **Real clicks and keys** (`testing::input`) need the app in front: `input::ready(&window)` stays false while the screen is locked or macOS keeps another app in front. Print `[check] <name> SKIP <why>` then, and drive the same behaviour another way (a command, `testing::shortcut`, `performClick`).
- **Seeing your own output:** `cargo ferrokit check` shows only the `[check]` lines. To see everything, run the bundled app yourself: `CHECK=all "target/debug/bundle/<App>.app/Contents/MacOS/<binary>"`.
- `testing::ax_audit(&window)` lists controls VoiceOver can't name: give each `.accessibility_label(…)`.
- A caught panic doesn't end the app; `check` stops 15 s after one if no more checks arrive. Look for `ferrokit: a panic in …` in the output.

## Known limits (0.18)

Work around these instead of searching for them:
- Table rows animate only through `TableModel::insert`, `push` and `remove` (with `Table::animated()`), not `set_rows` or in a grouped table.
- `View` can't be implemented outside Ferrokit (`Cx` and `Node` are opaque): wrap an `NSView` with `native(..)` instead (see Recipes). A wrapped view is a leaf: Ferrokit views can't go inside it. (The other way round works: `embed(view)` puts Ferrokit views in an `NSView` of their own, for an AppKit view or an app extension.)
- SwiftUI views take hand-written `@_cdecl` glue (see Recipes); a bridge is being designed in issue #7. Swift that uses SwiftUI's macros (`@State`, `@Entry`, `#Preview`) needs Xcode installed, not only the Command Line Tools; plain Swift and `ObservableObject` don't.
