# Changelog: Ferrokit for Python

## Unreleased

- `fk.show` says that it needs pyarrow when it isn't installed.
- The SQL browser and CSV examples say that they need pyarrow (`pip install
  pyarrow`) when it isn't installed; before, they ended with a traceback.

## 0.1.0a11 (2027-01-01): a full review of the code

Fixes for data:

- A document saved through a link, opened by two paths, changed meanwhile by
  another app, or holding half an emoji is saved right, or asked about
  (Ferrokit's own fixes, in Rust).
- `fk.set_undoable` and then `fk.save_document` in one action saves what was
  set; before, the file got the content from before the action.
- The document template and the Notes example keep a file's line endings;
  before, saving a file with Windows line endings changed them all. (In an
  app of yours made from the template: add `newline=""` to both `open`s.)
- Whole numbers past 2^53 (ids, often) show exactly in tables; before, they
  were rounded.

Fixes for hangs, crashes and memory:

- A control bound to a signal that holds NaN no longer hangs the app.
- Work in `spawn`, `stream` or `spawn_with_progress` that touches a signal
  on its thread (it can't) is reported as failed. Before, it ended without a
  word, and a stream called `on_done` as if it had finished.
- A table fed by a function, a linked signal and an editor's text are freed
  with their window; before, they were kept until the app quit.
- An iterable that fails part-way (`for_each`, outlines, collections, the
  share button) is reported, and what came before it is shown.
- A task that raises `SystemExit` no longer stalls the other asyncio tasks.
- A crash report is written whatever the exception's message holds.

Smaller fixes:

- `fk.date_picker` with only `min` or only `max` limits that side.
- Filters compare `Decimal` and NumPy whole numbers as numbers.
- A table's function runs once when the table is made, not twice.
- `ferrokit new Calendar` works: the module is `calendar_app`, as `calendar`
  hid Python's own (so for every standard module's name, and keywords).
  Names with quotes or line breaks are refused.
- `ferrokit check` no longer hangs on output that isn't UTF-8.
- `ferrokit bundle`: `keep-stdlib` works on an app bundled before; a wheel in
  a folder with a space in its name is found; settings of the wrong kind
  (`extensions = "txt"`, `sandbox = "false"`) are named and refused.
- The SQL browser example finishes statements that return no rows (`WITH …
  INSERT`, `PRAGMA …`); the Habits example's date moves on at midnight.

## 0.1.0a10 (2026-12-30): bundled apps and separate processes

- Fixed: `fk.show(..., process=True)` in an app made with `ferrokit bundle`
  says that a bundled app can't start a second Python process, and what to
  do instead. Before, it raised `PermissionError: [Errno 13] Permission
  denied: ''` and left the data in the temporary folder.
- The guide says that `multiprocessing` doesn't work in a bundled app (a
  `Process` ends at once, without an error), and what to use.

## 0.1.0a9 (2026-12-27): typing that isn't lost

- Fixed: text still being typed in a table's cell, or in a field with
  `on_commit`, is part of the document when it's saved, closed or the app
  quits. Before, a document with no other changes closed without asking,
  and Save left the text out of the file (Ferrokit 0.17.4, in Rust).
- Fixed: an action that sets a document's content and then saves it
  (`fk.save_document`) saves what it set. Before, the file got the content
  from before the action, and the document stayed marked as edited.
- Fixed: a right-click menu (`View.context_menu`) reaches views built
  later, and shows on a view that also has a click action (Ferrokit 0.17.4).
- Added: `testing.table_edit(…, finish=False)` leaves a cell being typed
  in, to check what your app does when it's saved or closed then.

## 0.1.0a8 (2026-12-22): tabs that resize

- Fixed: a tab's contents follow the window when it's resized; before,
  the views in the shown pane kept their old size until another tab was
  chosen (Ferrokit's layout, in Rust).
- Fixed: the Habits example's sidebar headings read
  `Item(key='overview', …)` and not "Overview" and "Habits". A sidebar's
  headings show their own text (`str()` of them) since 0.1.0a3, and the
  example's headings are dataclasses; they now print as their titles. Its
  self-checks read the headings too.
- The PyPI page has a section on shipping: bundling, signing, notarising,
  Sparkle updates and the Mac App Store, with the commands and what's needed.

## 0.1.0a7 (2026-12-17): PNG icons bundled

- Fixed: `ferrokit bundle` uses a PNG `icon`. Before, Briefcase looked only
  for an `.icns` of the same name and quietly gave the app its own icon,
  although the template and `doctor --app-store` ask for a PNG. A PNG is now
  made into an `.icns` (with `sips` and `iconutil`), an `.icns` is taken as
  it is, and anything else, or a missing file, stops the bundle with a
  message. A changed icon now makes the app afresh, because Briefcase
  installs the icon only when it creates the app.

## 0.1.0a6 (2026-12-15): a sheet leak fixed

- Fixed: a sheet on an alert (or on another sheet) that ends first is
  closed with it. Before, AppKit dropped it silently: its views stayed
  alive and its `on_close` never ran. With no `parent=` named, a sheet
  goes on the focused window, which is the alert while one is up. Found by
  a soak of the Habits example (hangs and steady growth over an hour).
- The PyPI page and README start with `pip install --pre ferrokit` and
  `fk.show(df)`, and state the limits plainly (macOS 15 or later, no
  output in a notebook cell, one app per process, what isn't bound yet).

## 0.1.0a5 (2026-12-14): the API review

The API review before beta (one word per idea, `on_*` callbacks, questions
that read as questions). Every old name and calling style below still
works, with a `DeprecationWarning` naming its replacement; they go in
0.1.0b1. Type checkers already flag the old forms.

- `perform`, `can_perform`, `focused_value` and `undoable` take
  `window=`; `perform_in`, `can_perform_in`, `focused_value_in` and
  `undoable_in` are deprecated. `perform`'s argument is `command`, as in
  `on_command`.
- Completion callbacks are `on_done`: `spawn(work, on_done)`,
  `spawn_with_progress(.., on_done)`, `WebPage.evaluate(script, on_done)`,
  `testing.wait_until(.., on_done)` (was `then`).
- `prefers_reduced_motion()` (was `reduce_motion()`), `is_right_to_left()`
  (was `right_to_left()`), `Stream.is_cancelled` and `Stream.is_finished`
  (were `cancelled`, `finished`), `Resource.is_loading()` (was
  `loading()`).
- Dropped files: `table(extensions=)` (was `file_types=`) and
  `Window.on_files_dropped` (was `on_drop_files`), as `open_panel` and
  `DocumentType` name them.
- `format_date` and `local_day` take a `datetime` too (a naive one is local
  time), as the date pickers do; numbers still work.
- Keyword-only options: `text(content, *, font=, color=, wrap=,
  truncate=)`, `table(source, selection, *, on_activate=, ..)` and
  `combo_box(.., *, placeholder=)`. `token_field(value, placeholder)`
  takes its placeholder second, as `text_field` does.
- `stacked_bar_chart(side_by_side=)` (was `grouped=`, which a number
  column now uses for 1,234,567).
- `ferrokit.testing`: `wait_until(seconds, ..)` and `soak(interval=)` in
  seconds (a whole number of 100 or more is still read as milliseconds,
  with a warning); `click_view(starts_with=)` and `hover_view(starts_with=)`
  (were `prefix=`); `click_sheet_button` (was `press_sheet_button`).
- Types: `mypy --strict` accepts `fk.<name>`. The package lists its
  names in `__all__`; before, strict mode called every one "not
  explicitly exported". A column's `style` returns a `TypedDict` (color,
  background, italic, strikethrough), and a chart's `rules` are
  `TypedDict`s (y or x, label, color), so a misspelt key is caught.
  `column_browser`'s functions see the items' type. The app template
  passes `--strict`, and `check.sh` keeps it that way.
- STABILITY.md: what the beta promises (no breaking change without a
  deprecation lasting a release, over the whole public API including
  `ferrokit.testing`).

## 0.1.0a4 (2026-12-13)

- Number columns group their digits as the user's region does
  (1,234,567): floats by default, whole numbers only with
  `fk.column(grouped=True)` (ids and years would read 2,026);
  `grouped=False` turns it off. `fk.show(df)` shows a frame's amounts
  grouped.
- Tables: `fk.column(icon_action=...)` makes a cell's icon a button,
  reported to the table's new `on_icon_click(row, column)`; `cell_focus`
  focuses one column as a spreadsheet does (a `Signal` of the column's
  name, both ways; ← and → move it); `on_urls_dropped(urls, before)` takes
  links dragged from a browser.
- `fk.text_editor(on_composition=...)`: an input method's marked text
  while it composes, and `None` when it stops.
- `Clipboard.set(item)`: text, a PNG, a path or a promised file, as a drag
  carries them.
- `fk.right_to_left()`.
- `ferrokit.testing`: `table_icon_click`, `table_drop_urls`,
  `table_focused_column`, `compose`, and "left" and "right" for
  `table_key`.
- PARITY.md says what each module lacks and why: 44 of 52 modules are
  bound.

## 0.1.0a3 (2026-12-12)

- `ferrokit doctor --app-store`: checks everything the Mac App Store needs
  before `ferrokit bundle --app-store`, and says how to set up each missing
  piece: the settings, the two certificates in your keychain, the
  provisioning profile (its kind, bundle id, expiry and certificate) and
  Transporter. It fails until nothing is left to fix, as `cargo ferrokit
  doctor --app-store` does for Rust apps.
- `ferrokit new --path .` works in a folder that holds only a venv (or
  hidden files); another folder with files in it is refused with a reason.
- `ferrokit check` shows the app's output as it runs, and on a timeout
  names the last self-check that reported.
- A sidebar's headings no longer reach its `title`, `icon` and `badge`
  functions, which see only the items.

## 0.1.0a2 (2026-12-11)

- `fk.show`'s search works on Polars frames: Polars hands text over as
  Arrow `string_view`, which the search couldn't read (it raised
  `ArrowNotImplementedError`). pandas and pyarrow frames were fine.
- `testing.soak`: random user actions over minutes, with hangs, memory
  growth and exceptions reported; `SOAK=<minutes>` in `examples/habits.py`.

## 0.1.0a1 (2026-12-10)

The first release on PyPI, an alpha (see [STABILITY.md](STABILITY.md)).

- Signals, views and layout, the standard controls, forms, tables from
  Arrow data (Polars, pandas, pyarrow) of millions of rows, outlines, text
  editors, charts, canvases, web views, PDF and video.
- The app shell: windows, sheets, menus, toolbars, sidebars, inspectors,
  Settings, menu-bar extras, documents with Open Recent, links into the
  app, crash reports, translations and appearance changes.
- asyncio in the app's run loop, and background work with `spawn` and
  `stream`.
- `ferrokit.testing`: self-checks against the real windows, in tests and
  in the bundled app.
- The `ferrokit` command: `new`, `run`, `check`, `bundle` (through
  Briefcase; `--notarize`, `--app-store`), `notarize`, `appcast` (Sparkle
  updates). Without a wheel given, `bundle` puts the ferrokit it was
  installed with into the app.
- The guide (eleven chapters) and the example apps, in the package.
