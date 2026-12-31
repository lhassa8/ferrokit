# The app shell

## Menus and commands

Menus run functions, or perform **commands**: named actions that whatever
has the focus handles. Name a command, put it in a menu with a shortcut, and
handle it with `.on_command` on a view (active while the focus is inside),
on a `Window` or on the `App`. `fk.perform(name)` runs it from code.

```python
import ferrokit as fk

NEW_NOTE = "new-note"
notes = fk.Signal(["First"])

def add() -> None:
    notes.set([*notes.get(), f"Note {len(notes.get()) + 1}"])

app = fk.App("Notes")
app.menu("Note", [
    fk.menu_command("New Note", NEW_NOTE, key="n", modifiers=["option"]),
    fk.menu_separator(),
    fk.menu_item("Clear", lambda: notes.set([]), disabled=lambda: not notes.get()),
])
app.window(fk.Window("Notes", size=(320, 240), view=fk.vstack(
    fk.for_each(notes.get, fk.text),
    align="start",
).padding(16)).on_command(NEW_NOTE, add))
app.run(on_launch=lambda: fk.perform(NEW_NOTE))
```

`key` is a letter (`"n"` for ⌘N, `"N"` for ⇧⌘N) or a key's character
(`"\r"` for ⌘↩, `"\x08"` for ⌘⌫); `modifiers` add Option, Shift or
Control. `checked` puts a tick by an item, and `dynamic_submenu` builds a
submenu each time it opens. Views take a right-click menu with
`.context_menu([...])`.

## Toolbars, sidebars and inspectors

```python
import ferrokit as fk

query = fk.Signal("")
show_inspector = fk.Signal(False)
place = fk.Signal("Home")

window = (fk.Window("Places", size=(720, 420))
          .sidebar(fk.sidebar(lambda: [fk.node("Places", ["Home", "Work", "Gym"])], selection=place))
          .view(fk.text(lambda: f"{place.get()}: {query.get() or 'everything'}").padding(16))
          .inspector(fk.text("Details").padding(16), hidden=fk.Signal(False))
          .toolbar([
              fk.toolbar_button("add", "Add", "plus", lambda: None),
              fk.toolbar_space(),
              fk.toolbar_search("search", query),
          ]))
app = fk.App("Places")
app.window(window)
app.run()
```

Toolbar items can be groups, pickers of SF Symbols, popovers, and
commands; `customizable="id"` lets the user rearrange them.

## Dialogs and sheets

`alert`, `open_panel` and `save_panel` show as sheets on the window and call
back with the answer. `sheet` shows any window's views as a sheet.

```python
import ferrokit as fk

answer = fk.Signal("")

def ask() -> None:
    fk.alert("Delete the draft?", "You can't undo this.", ["Delete", "Cancel"],
             lambda i: answer.set("deleted" if i == 0 else "kept"), destructive=0)

app = fk.App("Drafts")
app.window(fk.Window("Drafts", size=(320, 120), view=fk.vstack(
    fk.button("Delete Draft…", ask), fk.text(answer.get)).padding(16)))
app.run()
```

With asyncio, each has an awaitable twin, which keeps a conversation in one
function. `sheet_async` waits for what the sheet's buttons send:

```python
import ferrokit as fk

name = fk.Signal("")

def rename_sheet(reply: fk.Reply) -> fk.Window:
    draft = fk.Signal(name.get())
    return fk.Window("Rename", size=(300, 110), view=fk.vstack(
        fk.text_field(draft, "Name"),
        fk.hstack(fk.spacer(),
                  fk.button("Cancel", reply.cancel, cancel=True),
                  fk.button("Rename", lambda: reply.send(draft.get()), default=True)),
    ).padding(16))

async def rename() -> None:
    new = await fk.sheet_async(rename_sheet)
    if new:
        name.set(new)

app = fk.App("Rename")
app.window(fk.Window("Rename", size=(320, 120), view=fk.vstack(
    fk.text(lambda: name.get() or "Unnamed"),
    fk.button("Rename…", lambda: fk.spawn_local(rename())),
).padding(16)))
app.run()
```

## Settings, About and the Dock

`app.settings(window)` gives the app a Settings window on ⌘,.
`app.about(credits)` fills About; `fk.set_dock_badge` badges the Dock icon.

```python
import ferrokit as fk

refresh = fk.stored("guide.refresh-minutes", 15.0)
app = fk.App("Feeds")
app.settings(fk.Window("Settings", size=(360, 120), view=fk.form([
    fk.section("General", [fk.form_row("Refresh every:", fk.stepper(refresh, 5, 60, 5))]),
])))
app.about("Made with Ferrokit.", link=("ferrokit", "https://github.com/lhassa8/ferrokit"))
app.window(fk.Window("Feeds", size=(320, 100), view=fk.text(lambda: f"Every {refresh.get():.0f} min").padding(16)))
app.run(on_launch=lambda: fk.set_dock_badge("3"))
```

## Undo

`fk.undoable(title, apply, revert)` runs `apply` and records `revert` in the
window's undo history: Edit ▸ Undo {title} and ⌘Z. `set_undoable` does
that for setting a signal.

```python
import ferrokit as fk

colour = fk.Signal("blue")
view = fk.vstack(
    fk.text(lambda: f"The colour is {colour.get()}"),
    fk.button("Make it red", lambda: fk.set_undoable("Colour Change", colour, "red")),
).padding(16)
```

## Documents

A document app gives each file a window, and New, Open…, Open Recent, Save,
Save As…, Revert, the edited dot, and a save prompt on close and quit come
from the framework. A `DocumentType` says which files, how to read and
write them, and the view for one; the document's content is a signal.

```python
import ferrokit as fk

def read(path: str) -> str:
    with open(path, encoding="utf-8", newline="") as f:
        return f.read()

def write(text: str, path: str) -> None:
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(text)

def view(doc: fk.Document) -> fk.View:
    text: fk.Signal[str] = doc.content
    return fk.vstack(
        fk.text_editor(text).accessibility_label("Text"),
        fk.text(lambda: f"{len(text.get().split())} words").padding(6),
        spacing=0,
    )

app = fk.App("Plain Text").documents(
    fk.DocumentType(["txt", "md"], lambda: "", view, read=read, write=write, size=(600, 420)))
app.run()
```

`ferrokit new --document` makes this app with self-checks, and
`[[tool.ferrokit.documents]]` registers the file types with the Finder when
it's bundled. `app.welcome(make)` shows a welcome window at launch instead
of an untitled document.

## Links into the app

An app can own a URL scheme, so a link such as `notes://open/42` on a web
page, in another app or from `open` in Terminal brings it up and hands it
the link. Declare the scheme in `pyproject.toml`:

```toml
[tool.ferrokit]
url-schemes = ["notes"]
```

and handle the links with `on_open_url`. It gets each link opened while
the app runs, or that launched it, once its windows are up:

```python
import ferrokit as fk

shown = fk.Signal("")

def opened(url: str) -> None:
    if url.startswith("notes://open/"):
        shown.set(url.removeprefix("notes://open/"))

app = fk.App("Notes").on_open_url(opened)
app.window(fk.Window("Notes", view=fk.text(lambda: f"Note {shown.get() or '(none)'}").padding(20)))
app.run()
```

macOS sends links only to the bundled app (`ferrokit bundle`), which it
learns about the first time that app runs, and not to an app inside a
temporary folder. The link comes as macOS gives it, scheme first and
percent-encoded (`urllib.parse` takes it apart); anyone can send one, so
treat it as untrusted input. A self-check can hand the app links as macOS
does with `testing.open_urls([...])`.

## Crash reports

`app.crash_reports(handler)` turns on crash reports. From then on, what
ends the app unexpectedly writes a report in `~/Library/Logs/<app>/Crashes`:

- an exception nothing caught, on the main thread outside Ferrokit's
  callbacks or on a background thread (an exception inside a callback goes
  to `on_error`, and the app carries on);
- a panic in Ferrokit's engine;
- a hard crash in native code, such as a bad memory access in a C
  extension, through Python's `faulthandler`.

At the next launch, once the windows are up, `handler` gets each report not
yet marked sent: show it, ask to send it, send it to a service, or keep it.

```python
import ferrokit as fk

def crashed(report: fk.CrashReport) -> None:
    fk.alert("Notes quit unexpectedly last time",
             "Send the report to the developer?", ["Send", "Don't Send"],
             lambda choice: report.mark_sent())

app = fk.App("Notes").crash_reports(crashed)
app.window(fk.Window("Notes", view=fk.text("Notes").padding(20)))
app.run()
```

A report's `text` names the app and its version, macOS, Ferrokit and Python,
when it crashed, the thread, and the exception and traceback (or the native
stack). `mark_sent()` moves it to the `Sent` folder beside it, so it isn't
handed over again. Self-checks point `FERROKIT_CRASH_DIR` at a folder of
their own and read it with `testing.crash_reports(folder)`.

## Translations

The app's strings are English keys, passed through `fk.t`: `fk.t("Notes")`
shows "Notizen" to a German user when the app has a German table, and
"Notes" otherwise. `App.translations` takes the tables, in Apple's `.strings`
form, as text or as a folder of `<language>.strings` files (`de.strings`,
`pt-BR.strings`) in the app's package. The language is the first of the
user's preferred languages the app has (System Settings ▸ General ▸
Language & Region, where each app can have its own).

```python
import ferrokit as fk

GERMAN = """
"Notes" = "Notizen";
"Open “{file}”" = "„{file}“ öffnen";
"{n} notes#one" = "{n} Notiz";
"{n} notes" = "{n} Notizen";
"""

app = fk.App("Notes").translations({"de": GERMAN})
count = fk.Signal(3)
app.window(fk.Window(fk.t("Notes"), view=fk.vstack(
    fk.text(fk.t("Open “{file}”", file="ideas.txt")),
    fk.text(lambda: fk.t_plural(count.get(), "{n} note", "{n} notes")),
).padding(20)))
app.run()
```

- `fk.t(key, **args)` fills `{name}` placeholders, which a translation can
  put in any order.
- `fk.t_plural(n, one, other)` picks the form for `n` by the language's
  plural rules. A table keys each form by the English plural:
  `"{n} notes#one"`, `"#few"` and `"#many"` where the language has them,
  and `"{n} notes"` for the rest. `{n}` is written as the user's region
  writes numbers.
- `fk.format_number(1234.5, 1)` and `fk.format_date(seconds, "EEEEdMMMM")`
  write numbers and dates the user's way.
- The menus, alerts and "Untitled" that Ferrokit makes come in German,
  French and Japanese already, and follow the app's language.
- `fk.set_language("de")` picks a language over the user's choice, for
  checks and in-app language pickers. Strings already on screen stay as
  they are; text that reads a signal updates when the signal does.

For the bundle, name the languages in `pyproject.toml`, so macOS lists the
app under its languages and AppKit's own panels speak the user's:

```toml
[tool.ferrokit]
languages = ["de", "fr"]
```
