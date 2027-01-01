# Ferrokit for Python

Native Mac apps from Python, made of real AppKit controls: every view is an
actual `NSTableView`, `NSTextView`, `NSOutlineView` or `NSSplitView`, built
once and updated in place by signals. The engine is
[Ferrokit](https://github.com/lhassa8/ferrokit), written in Rust and
compiled into this package; apps are plain Python, and you never need Rust.
The same package [ships them](#ship-it-signed-notarised-or-in-the-mac-app-store):
it bundles a `.app`, signs and notarises it, adds Sparkle updates, and
builds for the Mac App Store.

**An alpha.** It works and is tested on every change, but nobody has
shipped an app with it yet, and the API may still change between alphas
([what stays put](https://github.com/lhassa8/ferrokit/blob/main/bindings/python/STABILITY.md)).
macOS 15 or later, Python 3.11 or later (the free-threaded 3.14t too).

```bash
pip install --pre ferrokit
```

[![fk.show(df) on a million-row Polars frame: a search for Lisbon leaves 99,910 rows, and the selected row is in the inspector](https://raw.githubusercontent.com/lhassa8/ferrokit/main/assets/python-show.png)](https://github.com/lhassa8/ferrokit/tree/main/bindings/python#readme)

`fk.show(df)` on a million Polars rows, searched and sorted; [the
23-second clip](https://github.com/lhassa8/ferrokit/tree/main/bindings/python#readme)
shows it moving.

```python
import polars as pl
import ferrokit as fk

fk.show(pl.read_parquet("trips.parquet"))   # any Polars, pandas or pyarrow frame
```

`fk.show` needs pyarrow (`pip install pyarrow`), whichever frame you give it.

A window of your own:

```python
import ferrokit as fk

count = fk.Signal(0)
view = fk.vstack(
    fk.text(lambda: f"Clicked {count.get()} times"),
    fk.button("Click", lambda: count.update(lambda n: n + 1)),
    spacing=8,
).padding(20)

app = fk.App("Counter")
app.window(fk.Window("Counter", size=(300, 120), view=view))
app.run()
```

## Ship it: signed, notarised, or in the Mac App Store

The package's `ferrokit` command takes an app from an empty folder to a
`.app` you can give to other people. Bundling needs `pip install briefcase`;
Ferrokit configures it for you.

```bash
ferrokit new "My App" && cd my-app
ferrokit run                  # from the sources
ferrokit bundle               # dist/My App.app, Python included
ferrokit bundle --notarize    # signed with your Developer ID, checked, notarised by Apple
ferrokit appcast              # adds the release to your Sparkle update feed
ferrokit doctor --app-store   # what the Mac App Store still needs, and how to get it
ferrokit bundle --app-store   # a sandboxed, signed .pkg to upload with Transporter
```

- **Outside the App Store:** set `sign` and `notary-profile` in the app's
  `pyproject.toml`; `--notarize` then signs with the hardened runtime,
  runs the app's self-checks inside the bundle, and only then sends it to
  Apple and staples the ticket. A notarised test app has updated itself
  through Sparkle from a GitHub release.
- **The Mac App Store:** the package is universal and in the App Sandbox,
  with your provisioning profile. `--dry-run` builds it without
  certificates, to test in the sandbox first. No app made with this package
  has passed App Review yet.
- **You need** an Apple Developer Program membership to notarise or to use
  the App Store, not to build and run apps on your own Mac.

[Testing and shipping](https://github.com/lhassa8/ferrokit/blob/main/bindings/python/python/ferrokit/guide/10-testing-and-shipping.md)
in the guide has the settings and each step.

## What's in it

- **Tables of millions of rows** from Polars, pandas or pyarrow: cells are
  read from Arrow memory in Rust, so scrolling never calls Python per cell.
  `fk.show(frame)` opens one from a script or a notebook.
- **A Mac app's parts:** documents with Open Recent, Save and Revert;
  sidebars, inspectors and toolbars; Settings; menus and menu-bar extras;
  outlines, text editors, charts, canvases, web views, PDF and video; Quick
  Look, Share, notifications, Dark Mode, translations, VoiceOver, spell
  check and input methods.
- **asyncio and threads:** coroutines run in the app's run loop; work on
  background threads hands results back to the main thread.
- **Self-checks:** `ferrokit.testing` drives the real windows, in your
  tests and inside the bundled app.
- **Shipping:** a signed, notarised `.app`, Sparkle updates and a Mac App
  Store package, from [the `ferrokit` command](#ship-it-signed-notarised-or-in-the-mac-app-store).

## Limits

- **macOS only**, macOS 15 or later (Apple silicon and Intel).
- **Python 3.11 or later**, the free-threaded 3.14t too.
- **No output inside a notebook.** In Jupyter, `fk.show(df)` opens a
  native window beside the notebook (in its own process, so the kernel
  stays free); nothing renders in a cell.
- **One app per process.** `App.run()` takes the main thread until the app
  quits; background work goes through `fk.spawn` or asyncio.
- **Tables:** no header menus and no custom number formats yet (the Rust
  engine has neither).
- **Not bound yet:** per-frame callbacks (`on_frame`), Spotlight items,
  real-input testing (`ferrokit.testing` drives AppKit's own entry points
  instead); App Intents aren't planned. [PARITY.md](https://github.com/lhassa8/ferrokit/blob/main/bindings/python/PARITY.md)
  lists every module and what's missing.
- **Bundles are big:** the template app is 58 MB (18 MB zipped), as it
  carries Python.
- **An alpha:** nobody has shipped an app with it yet, and names may still
  change; old names warn for one release first
  ([STABILITY.md](https://github.com/lhassa8/ferrokit/blob/main/bindings/python/STABILITY.md)).

## Learn more

- [The guide](https://github.com/lhassa8/ferrokit/tree/main/bindings/python/python/ferrokit/guide):
  eleven chapters from a first window to the App Store. It's in the package
  too, with the example apps: `python -m ferrokit.examples.sql_browser`.
- [API.md](https://github.com/lhassa8/ferrokit/blob/main/bindings/python/python/ferrokit/API.md):
  every public item on one page.
- New apps come with an `AGENTS.md` for coding agents.
- [Issues](https://github.com/lhassa8/ferrokit/issues): bugs, questions, and
  what you're building.

MIT OR Apache-2.0.
