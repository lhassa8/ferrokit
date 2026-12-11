# Working on {{display}}

{{display}} is a native Mac app written in Python with Ferrokit (`import ferrokit as fk`). Every view is a real AppKit view (`NSTableView`, `NSTextView`…). Views are built once and updated in place by signals. Ferrokit's engine is Rust, compiled into the `ferrokit` wheel; the app is plain Python. macOS 15 or later; the UI runs on the main thread.

## Commands

Run these in the app's folder, with the venv that has `ferrokit` installed:
- `ferrokit run`: runs the app from `src/` (`python -m {{module}}`).
- `ferrokit check`: runs the app's self-checks (`CHECK=all`, see below) and fails unless they report `[check] done, 0 failed`. Run it after every change.
- `ferrokit bundle`: makes `dist/{{display}}.app` through Briefcase (`pip install briefcase`; you never edit Briefcase settings). Settings are `[tool.ferrokit]` in `pyproject.toml`. `ferrokit check --bundled` runs the self-checks in the bundled app.
- `ferrokit notarize`: notarises and staples a Developer ID-signed bundle (`sign` and `notary-profile` set). `ferrokit bundle --notarize` does it all: bundles, runs the bundled self-checks, and notarises only if they pass. Either sends the app to Apple: the developer's call.
- **Updates through Sparkle:** `[tool.ferrokit.updates]` (`feed`, `public-key`, `sparkle`) puts Sparkle into the bundle; the app gets **Check for Updates…** by itself. `from ferrokit import updates` for the app's own status (`updates.on_event`, `updates.check()`). For each release, raise `version` in `[project]`, bundle, then `ferrokit appcast` adds it to the feed in `updates/`, to upload. Run from source there's no Sparkle (`updates.available()` is False).
- **The App Sandbox and the Mac App Store:** `sandbox = true` (and `network = true` for outgoing connections) in `[tool.ferrokit]`. In the sandbox the app reads only files the user chose (Open panel, drops, documents) and its own container. `ferrokit bundle --app-store` makes a universal app with its provisioning profile in a `.pkg` for App Store Connect (`category`, `app-store-sign`, `installer-sign`, `provisioning-profile`); `--dry-run` signs ad hoc, so `ferrokit check --bundled` runs the self-checks in the sandbox. It's universal, so the ferrokit wheel given as a file must be universal2. Uploading is the developer's call.
- **Printing in the bundled app:** Briefcase sends Python's `print` to the system log (Console.app), not the terminal; the self-checks' `[check]` lines still come through.
- **Document apps** (`fk.DocumentType`, `App.documents`): the file types the Finder should offer the app for are `[[tool.ferrokit.documents]]` in `pyproject.toml` (`name`, `extensions` without dots; optionally `role = "viewer"`, `uti`, `conforms-to`, `related`). Keep them in step with the extensions the `DocumentType` takes.

Things that trip people up:
- **ferrokit is an alpha on PyPI:** `pip install --pre ferrokit` (plain `pip install ferrokit` finds no release). `ferrokit bundle` puts the ferrokit in the venv into the app: its release from PyPI, or the wheel file it was installed from. A source checkout (`maturin develop`) needs the wheel named: `ferrokit-wheel` in `[tool.ferrokit]`, `--wheel`, or `FERROKIT_WHEEL`.
- **Dependencies** go in `[project].dependencies` in `pyproject.toml`; install them in the venv too, for `run` and `check`. `ferrokit bundle` installs them into the app with pip (from pip's cache, else PyPI), so a bundle needs them reachable. Offline, or with a venv made by uv (whose packages pip's cache doesn't have): put the wheels in a folder and bundle with `PIP_NO_INDEX=1 PIP_FIND_LINKS=<folder>`, which Briefcase's pip follows. For tables, `pyarrow` alone is enough and makes the smallest bundle; Polars and pandas work too.
- **Bundling downloads** Briefcase's Python support package and app stub (about 30 MB) for the Python version running the command, the first time and again whenever a newer Briefcase wants a newer revision; there's no setting to use an older cached one.
- **Bundles are for the Mac's own architecture** unless `universal = true`. Universal installs each dependency for Apple silicon and Intel and merges them, so PyPI needs wheels for both (most packages have them) and the dependencies take about twice the space (pyarrow: 290 MB instead of 145). A ferrokit wheel given as a file must then be universal2.

## Where the docs are

Read before guessing: names are regular, but behaviour has rules. In the installed package (`python -c "import ferrokit, os; print(os.path.dirname(ferrokit.__file__))"`):
- `guide/`: the guide, chapter by chapter (state, layout, controls, tables, the app shell, charts, styling, services, testing and shipping), every example a working program. Read the chapter on what you're building.
- `examples/`: whole apps with their self-checks, to copy from: `notes` (documents), `sql_browser` (a million-row SQLite browser), `native_csv` (a CSV browser), `habits` (canvases, charts, a menu-bar panel), `components` (every control and chart), `chat` (streaming a model's reply), `settings`. Run one with `python -m ferrokit.examples.<name>`.
- `API.md`: every public function and class with its signature and docs, on one page. Search it for what you need before writing code.
- `_ferrokit.pyi`: the same as type stubs (editors and mypy read them).
- `testing.py`: the self-check helpers, and `testing.soak` for long runs of random actions (`SOAK=30` in the `habits` example shows how).

## How a Ferrokit app is written

- **State is signals.** `fk.Signal(value)`; `.get()` reads and *tracks* (a view or `watch` reading it re-runs when it changes), `.peek()` reads without tracking, `.set(v)` and `.update(f)` write. `@fk.computed` derives a value from signals (call it like a function). `fk.batch(f)` groups several writes into one update. A signal holds any Python value; set a new list rather than mutating the old one (`tasks.set([*tasks.get(), t])`), since a mutated list is the same object and nothing updates.
- **Views are built once.** Pass a lambda wherever a value can change: `fk.text(lambda: f"{n.get()} items")`, `.disabled(lambda: not name.get())`. When the signals it reads change, that one native view updates. Don't rebuild views to change them. `fk.for_each(items, row, key=...)` keeps one view per item (give a `key`); `fk.dynamic(build)` rebuilds a region and is the last resort.
- **Controls bind to signals both ways:** `fk.text_field(draft, "Placeholder")`, `fk.checkbox("Done", flag)`, `fk.slider(value, 0, 100)`, `fk.picker(choice, options)`. A control's write reaches its signal after the current callback returns, not inside it.
- **`fk.watch(f)`** is an effect placed in the view tree: it runs `f()` now and whenever the signals it reads change, and lives as long as its window. Use it to save data or sync something outside Ferrokit.
- **Tables take Arrow data:** a Polars or pandas DataFrame, a pyarrow Table, or a signal or lambda returning one (`fk.table(df)`, `fk.table(rows.get, selection=sel)`). Not a list of dicts: build a DataFrame. Millions of rows are fine. Row indices (`selection`, `on_activate`, `on_edit`) are positions in the data you passed, whatever the sort. Columns: `columns=[fk.column("price", "Price", decimals=2)]`. For a short list of interactive rows, `for_each` with controls is simpler.
- **Layout:** `fk.vstack(...)`, `fk.hstack(...)`, `fk.grid(...)`, `fk.split(a, b)`, `fk.spacer()`, `fk.scroll(view)`; modifiers chain (`.padding(12).fill_width()`). `fk.form([fk.section("Title", [fk.form_row("Name:", field)])])` lays out settings.
- **Menus and shortcuts are commands:** name one (`ADD = "add-task"`), put `fk.menu_command("Add Task", ADD, key="t")` in `app.menu("Task", [...])` (`key` is a letter, "T" for ⇧⌘T, or a key's character: "\r" ⌘↩, "\x08" ⌘⌫, "\x7f" ⌘⌦), and handle it with `.on_command(ADD, action)` on a view (active while the focus is inside) or on the `Window`/`App`. `fk.perform(ADD)` runs it from code.
- **Windows and the app:** `app = fk.App("Name")`, `app.window(fk.Window("Title", size=(w, h), view=...))`, `app.run(on_launch=...)`. `app.run` blocks until the app quits: it's the last line, and it owns the main thread. `Window` has `.sidebar(view)`, `.inspector(view)`, `.toolbar_search(signal)`, `.on_command(...)`.
- **Dialogs:** `fk.alert(title, message, ["OK", "Cancel"], on_response)`, `fk.open_panel(on_done, extensions=["csv"])`, `fk.save_panel(name, on_done)`, `fk.sheet(fk.Window(...))`. Each has an `_async` twin for tasks (below).
- **Never block the main thread.** Slow work (files, network, models) goes to `fk.spawn(work, then)`: `work()` runs on a thread, `then(result)` on the main thread, where it can set signals. `fk.stream(iterable, on_item, on_done)` for results that arrive piece by piece (a model's tokens); it returns a handle with `cancel()`. `fk.Resource` for loading that a newer load replaces.
- **asyncio works inside the app**, not around it: `fk.spawn_local(coro)` runs a coroutine on the main thread in the app's run loop (it can set signals between awaits; `asyncio.sleep`, `asyncio.to_thread`, aiohttp/httpx work). Don't call `asyncio.run`. Await dialogs with `await fk.alert_async(...)`, `await fk.open_panel_async(...)`, `await fk.sheet_async(lambda reply: fk.Window(...))` (the sheet's buttons call `reply.send(v)` or `reply.cancel()`).
- **Links into the app:** `url-schemes = ["myapp"]` in `[tool.ferrokit]` and `App.on_open_url(handler)`; macOS sends links only to the bundled app, and not to one in a temporary folder. Treat a link as untrusted input. Checks hand links over with `testing.open_urls([...])`.
- **Translations:** English keys through `fk.t("Notes")`, `fk.t("Open “{file}”", file=name)` and `fk.t_plural(n, "{n} note", "{n} notes")`; tables in `.strings` form via `App.translations({"de": text})` or a folder of `<language>.strings`; plural forms are keyed by the English plural (`"{n} notes#one"`, `"{n} notes"`). Name the languages in `[tool.ferrokit] languages` for the bundle. Checks pick one with `fk.set_language("de")` before building the views.
- **Dark Mode:** native views follow it; for what the app draws or picks, `App.on_appearance_change(action)` and `fk.is_dark()`.
- **Crash reports:** `App.crash_reports(handler)` writes a report for an uncaught exception (any thread, outside callbacks), a panic, or a native crash, and hands each to `handler` at the next launch (`report.text`, `report.mark_sent()`). Checks set `FERROKIT_CRASH_DIR` to a folder of their own.
- **Settings:** `fk.stored("key", default)` is a signal saved in user defaults (bool, int, float, str). App data belongs in a file under `~/Library/Application Support/<bundle id>/`.
- **Errors:** an exception in a callback is reported (printed, and to `App(on_error=...)`) and the app goes on.
- **Accessibility:** give every control VoiceOver can't name an `.accessibility_label("…")`; `testing.ax_audit()` lists the ones missing.

## Self-checks

`ferrokit check` runs the app with `CHECK=all`: the app drives its own UI, prints `[check] <name> PASS|FAIL <note>` lines (on stderr) and ends with `testing.finish()`, which prints `[check] done, <n> failed` and quits. See `self_checks` in `src/{{module}}/app.py`. Add a check for every behaviour you add.
- **The helpers** (`from ferrokit import testing`): `testing.check(name, ok, note)`, `testing.skip(name, why)` for what can't run here, `testing.finish()`.
- **Act in one step, look in the next.** Views, control writes and sheets settle after the callback that caused them returns: set a signal or press a button, then `fk.later(next_step)` and look there. Reading in the same callback sees the old state.
- **Waiting for slower work** (a `spawn`, a file, a sheet appearing): `testing.wait_until(5000, condition, then)` calls `then(True)` once `condition()` holds, or `then(False)` at the timeout; report what you saw either way. Not fixed sleeps.
- **Driving the UI:** `testing.press("Add")` (a button by title or label), `testing.edit("New task", "Milk")` (a field by its accessibility label), `testing.exists("Milk")`, `testing.text_of(name)`, `testing.labels()`, `testing.ax_elements()`, table helpers (`table_rows`, `table_row`, `table_select`, `table_sort`, `table_edit`, `scroll_bench`; `index=` picks a table when there are several, 0 first in layout order, and `window=` a window), `fk.perform(COMMAND)`.
- **Alerts and sheets:** `testing.sheet_window()`, `testing.sheet_buttons()` and `testing.press_sheet_button("Delete")` (false until the button is there: wait for it with `wait_until`) look at the focused window's sheet, or, when the focused window is the sheet, that one. Other helpers with no window named look in the focused window, which is the sheet while one is up; name `window=` when that matters.
- **Data that survives a relaunch:** a check can't quit and reopen the app. Keep loading and saving in functions that take a path, and check that what `save` wrote, `load` reads back (on a temporary file).
- **Dates in tables** show in the user's short format (`12/8/26`, a two-digit year); compare against what the table shows, or pass `short_dates=False` to the column (`Dec 8, 2026`). AppKit's calendar is Julian before 1582, so historical dates show days off from their ISO value: show such columns as ISO text instead.
- **Sorting:** empty cells sort last ascending and first descending.
- **Hidden views** (`.hidden(...)`) keep their size in `canvas_info` and the other helpers; check what they show (a chart's description) or look with `testing.snapshot(folder)`.
- **Checks see the real user defaults:** under `CHECK`, use other `stored` keys or a temporary data file, never the user's data. Run from source the app is "Python", so Open Recent lists every Ferrokit app's documents opened from source; a check that opens files should save `fk.recent_documents()` first and put it back with `fk.set_recent_documents(...)`.
- **Seeing everything:** `ferrokit check` prints the app's whole output; `CHECK=all python -m {{module}}` with `PYTHONPATH=src` does the same by hand.

## Known limits

Work around these instead of searching for them:
- Ferrokit for Python is an alpha; the API may still change between alphas (its STABILITY.md).
- `fk.table` needs Arrow-compatible data (Polars, pandas or pyarrow installed).
- A Python view type can't be subclassed into a new kind of view. Wrap an `NSView` (from PyObjC, or its address) with `fk.native(make, update=...)`; it's a leaf, Ferrokit views can't go inside it. Or draw with `fk.canvas(draw)`.
- Not bound yet: embedding Ferrokit views in your own NSView, Spotlight, a per-frame callback, table header menus and custom number formats (no thousands separators).
