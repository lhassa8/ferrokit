# Testing and shipping

## Self-checks

A Ferrokit app tests itself: run with `CHECK=all`, it drives its own
interface, prints `[check] <name> PASS|FAIL <note>` lines and ends with
`testing.finish()`, which prints `[check] done, <n> failed` and quits.
`ferrokit check` runs them and fails unless every one passes.

Views update after the callback that changed something returns, so act in
one step and look in the next (`fk.later`). For slower work, wait with
`testing.wait_until(seconds, condition, on_done)` rather than sleeping.

```python checks
import os
import ferrokit as fk
from ferrokit import testing

ADD = "add"
items = fk.Signal(["Milk"])
draft = fk.Signal("")

def add() -> None:
    if draft.get().strip():
        items.set([*items.get(), draft.get().strip()])
        draft.set("")

view = fk.vstack(
    fk.hstack(fk.text_field(draft, "Item", on_submit=add).accessibility_label("New item"), fk.button("Add", add)),
    fk.for_each(items.get, fk.text),
    fk.text(lambda: f"{len(items.get())} items"),
).padding(12).on_command(ADD, add)

def checks() -> None:
    def act() -> None:
        testing.check("accessibility", not testing.ax_audit(), str(testing.ax_audit()))
        testing.edit("New item", "Eggs")
        fk.later(press)

    def press() -> None:
        testing.press("Add")
        fk.later(look)

    def look() -> None:
        testing.check("added", items.get() == ["Milk", "Eggs"] and draft.get() == "", str(items.get()))
        testing.check("count-shown", testing.exists("2 items"), "the count updates in place")
        testing.finish()

    fk.later(act)

app = fk.App("Shopping")
app.window(fk.Window("Shopping", size=(320, 240), view=view))
app.run(on_launch=checks if os.environ.get("CHECK") == "all" else None)
```

The helpers find controls the way VoiceOver does, by name: `press`,
`edit`, `text_of`, `exists`, `labels`, the table helpers (`table_rows`,
`table_select`, `table_sort`, `table_edit`), sheets (`sheet_buttons`,
`click_sheet_button`), menus (`menu_titles`, `shortcut`). `ax_audit` lists
what VoiceOver users would miss. While a sheet is up, name the main window
(`window=fk.windows()[0]`): the focused one can be the sheet.

## Soak tests

Self-checks prove each feature once. A soak test does what a user does,
at random, for a long time, and watches for what only shows up then:
memory that keeps growing, a main thread that stalls, an exception from a
rare order of actions. `testing.soak` takes your actions, each with a
weight (how often it's picked) and a function given a `random.Random`:

```python no-run
import random

import ferrokit as fk
from ferrokit import testing


def soak() -> None:
    def toggle(r: random.Random) -> None:
        testing.click_view(r.choice(["Walk", "Read"]), starts_with=True)

    def switch_page(r: random.Random) -> None:
        testing.shortcut(r.choice(["1", "2"]))

    testing.soak({"toggle": (5, toggle), "switch-page": (2, switch_page)})


app.run(on_launch=soak)
```

Run it with `SOAK=30` (minutes; `SOAK_MS` between actions, default 120,
and `SOAK_SEED` to repeat a run). Every 30 seconds it prints a `[soak]
sample` line (footprint in MB, live views and signals), `[soak] hang`
when the main thread doesn't answer for 2 seconds, and `[soak] exception
in <action>` when an action raises; the run goes on. At the end, `[soak]
growth` gives the growth per 1,000 actions over the second half, and the
process exits (status 1 if it saw a hang). The app takes the front at the
start and pauses while you use another app. `examples/habits.py` has a
whole one: `SOAK=30 python -m ferrokit.examples.habits`.

## The ferrokit command

```bash
ferrokit new "My App" [--document]   # an app with self-checks
ferrokit run                         # from the sources
ferrokit check                       # its self-checks
ferrokit bundle                      # dist/My App.app (Briefcase underneath)
ferrokit check --bundled             # the self-checks in the bundle
ferrokit bundle --notarize           # bundle, check the bundle, notarise
ferrokit appcast                     # add the release to the Sparkle feed
ferrokit bundle --app-store          # for the Mac App Store
```

Settings are `[tool.ferrokit]` in the app's `pyproject.toml`: its name, id,
module, minimum macOS, icon, `universal`, document types, signing, the App
Sandbox, updates. `bundle` writes a Briefcase project of its own, so apps
never configure Briefcase; it leaves out Python's tests, IDLE and Tk, and
thins the bundle to the Mac's architecture. The template app is 58 MB, 18
MB zipped.

In a bundled app, Python's `print` goes to the system log (Console.app),
not the terminal; the self-checks' lines still come through.

A bundled app can't start more Python processes: it has no interpreter of
its own to run (`sys.executable` is empty). A `multiprocessing.Process` ends
at once without doing its work or raising an error (its `exitcode` is 255),
and a `ProcessPoolExecutor` raises `BrokenProcessPool`. Both work under
`ferrokit run`, so try such code with `ferrokit check --bundled`. Use
`fk.spawn` for work in the background; Polars, NumPy and pyarrow use several
cores from a thread. `fk.show` opens its window in the app, and with
`process=True` raises an error.

## Distribution

With `sign = "Developer ID Application: …"` and `notary-profile` (made once
with `xcrun notarytool store-credentials`), `ferrokit bundle --notarize`
signs the app with the hardened runtime, runs its self-checks in the bundle,
and only then sends it to Apple's notary service and staples the ticket.

## Updates

With `[tool.ferrokit.updates]` (`feed`, `public-key`, `sparkle`), the bundle
carries Sparkle 2 and the app gets **Check for Updates…** by itself. For
each release, raise `version`, bundle, and `ferrokit appcast` adds it to the
feed in `updates/`, signed with your key. `ferrokit.updates` gives the app
its own status:

```python
import ferrokit as fk
from ferrokit import updates

status = fk.Signal("")

def heard(event: updates.UpdateEvent) -> None:
    match event:
        case updates.Found(version):
            status.set(f"Version {version} is available")
        case updates.UpToDate():
            status.set("Up to date")
        case updates.ReadyOnQuit(version):
            status.set(f"{version} installs when you quit")
        case updates.Failed(message):
            status.set(f"Couldn't check: {message}")

updates.on_event(heard)
view = fk.vstack(
    fk.button("Check for Updates", updates.check).disabled(lambda: not updates.can_check()),
    fk.text(lambda: status.get() or ("Updates are on" if updates.available() else "Run from source: no Sparkle")),
).padding(16)
```

## The Mac App Store

`sandbox = true` puts the app in the App Sandbox (`network = true` for
outgoing connections): it reads the files the user chooses and its own
container. `ferrokit bundle --app-store` makes a universal, sandboxed app
with its provisioning profile, signed with `app-store-sign`, in a `.pkg`
signed with `installer-sign`, for Transporter. `--dry-run` signs ad hoc, so
`ferrokit check --bundled` runs the self-checks in the sandbox first.
`ferrokit doctor --app-store` checks the setup before you build: the
settings, the two certificates in your keychain and the provisioning
profile, each missing piece with where to make it.
