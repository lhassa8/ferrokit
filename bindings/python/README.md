# Ferrokit for Python (alpha)

Native Mac apps from Python, made of real AppKit controls. Ferrokit's Rust
engine is compiled into the wheel: people using the package install it
with pip and never need Rust.

```bash
pip install --pre ferrokit
```

Two of the example apps that come with the package, Habits and a trip
budget, in light and dark mode, then a million rows (57 seconds, no
sound). Every control is AppKit's own; the progress ring is drawn in
Python. Run them with `python -m ferrokit.examples.habits` and
`python -m ferrokit.examples.components`. Two more, `sql_browser` and
`native_csv`, need pyarrow: `pip install pyarrow`.

https://github.com/user-attachments/assets/53375410-0442-4c16-b04f-7429cd9f02bf

```python
import polars as pl
import ferrokit as fk

fk.show(pl.read_parquet("trips.parquet"))   # any Polars, pandas or pyarrow frame
```

`fk.show` needs pyarrow (`pip install pyarrow`), whichever frame you give it.

`fk.show(df)` on a million-row Polars frame: scrolling, a sort, a search
and the inspector, all real AppKit controls; then `ferrokit bundle` makes
a Mac app of it (29 seconds, no sound):

https://github.com/user-attachments/assets/127714ad-d9a7-4d50-8c60-c361f1d37ecf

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

## The guide

[`python/ferrokit/guide`](python/ferrokit/guide/README.md), in the
package too: eleven chapters from a first window to the App Store. Every
example runs as a test (`tests/test_guide.py`) and passes mypy.

## Making an app

The `ferrokit` command makes, runs, checks and ships an app. Its settings
are `[tool.ferrokit]` in the app's `pyproject.toml`; bundling goes through
Briefcase (`pip install briefcase`), which apps don't configure themselves.

```bash
ferrokit new "Shopping List"    # a to-do app with self-checks, in shopping-list/
ferrokit new Notes --document   # or a document app: each window a text file
ferrokit run                    # from the sources
ferrokit check                  # its self-checks (CHECK=all)
ferrokit bundle                 # dist/Shopping List.app, signed ad hoc
ferrokit check --bundled        # the self-checks, in the bundled app
ferrokit notarize               # with `sign` and `notary-profile` set
ferrokit bundle --notarize      # all of it: bundle, check the bundle, notarise
ferrokit appcast                # add the bundled release to the Sparkle feed in updates/
ferrokit doctor --app-store     # what the Mac App Store needs that isn't set up yet, and how
ferrokit bundle --app-store     # universal, sandboxed, in a .pkg for App Store Connect
```

`bundle --app-store` needs `sandbox = true`, a `category`, and the App
Store's identities and profile (`app-store-sign`, `installer-sign`,
`provisioning-profile`); `--dry-run` signs ad hoc and leaves the package
unsigned, and `ferrokit check --bundled` then runs the self-checks in the
sandbox. It needs a universal2 ferrokit wheel.

`bundle --notarize` sends the app to Apple only if the bundled self-checks
pass. A document app's file types are `[[tool.ferrokit.documents]]` (name,
extensions, and optionally role, uti, conforms-to, related, as in
`cargo ferrokit`); the bundle registers them with the Finder.

Updates go through Sparkle 2: with `[tool.ferrokit.updates]` (`feed`,
`public-key`, `sparkle`), the bundle carries Sparkle and the app gets
**Check for Updates…**; `ferrokit.updates` gives the app its status.
`tests/test_updates.py` installs 1.0.0, serves 1.1.0 from this Mac, and
checks that a wrongly signed update is refused and the right one installs
(it needs `FERROKIT_WHEEL` and `FERROKIT_SPARKLE`).

`bundle` puts the ferrokit the command runs from into the app: its release
from PyPI, or the wheel file it was installed from; from a source checkout,
name the wheel (`ferrokit-wheel` in `[tool.ferrokit]`, `--wheel`, or
`FERROKIT_WHEEL`). The bundle leaves out
Python's tests, IDLE, Tk and ensurepip, and is thinned to the Mac's
architecture unless `universal = true`, which installs each dependency for
both architectures and merges them (a ferrokit wheel file must be
universal2). The template app comes to 58 MB
(18 MB zipped).

## Working on it

You need Rust (both Mac targets for universal wheels), and a venv with
`maturin mypy pytest polars pyarrow pandas numpy`.

```bash
bindings/python/check.sh                                   # every check, the active venv
PYTHON=/path/to/3.14t-venv/bin/python bindings/python/check.sh
```

`check.sh` runs:
- clippy;
- `maturin develop`;
- `stubtest` (the `.pyi` against the real module);
- mypy over the package and examples;
- the pytest suite.

Each test runs a real window in its own process (`tests/harness.py`): AppKit
runs one app per process.

| Path | What |
| --- | --- |
| `src/` | The native module, one file per area: `signal`, `views`, `table` (Arrow), `tasks`, `app`, `measure` (self-check hooks), `util` (failure reporting). |
| `python/ferrokit/` | The package: re-exports, `show(df)`, `testing`, type stubs (`_ferrokit.pyi`, `py.typed`), the `ferrokit` command (`_cli.py`) and its template (`templates/`, with the `AGENTS.md` new apps get), and `API.md` (every public item on one page, written by `api_md.py`; rerun it after changing the stubs, check.sh fails if it's stale). |
| `python/ferrokit/examples/` | The example apps, shipped in the wheel (`python -m ferrokit.examples.<name>`), each with `CHECK=all` self-checks: `notes` (a document app with Open Recent, save, revert and restoration), `sql_browser` (a million-row SQLite browser), `native_csv` (a CSV browser), `habits` (cards and progress rings on canvases, a calendar, charts, reminders, a menu-bar panel, a printable report), `components` (the standard controls and every chart, in a trip budget), `chat` (a local MLX model or a stand-in: history, streaming, Stop), `settings` (a settings form). Most are ports of the Rust examples. |
| `examples/` | Benchmarks that need the repository's data: `million.py` (a million rows), `sources.py` (Polars, pandas, pyarrow), `contention.py` (GIL vs free-threaded). `MEASURE=1` and `SNAP=<dir>` are their self-checks. `PARITY.md` lists every module of the Rust API with its Python status. |
| `apps/sales/` | The million-row viewer as a Briefcase app. `FK_SNAP=<dir>` self-checks the built app. |
| `tests/` | The pytest suite. |

Wheels: `maturin build --release --target universal2-apple-darwin` with a
3.11+ interpreter (abi3), and again with 3.14t (free-threaded). Releasing
to PyPI: [RELEASING.md](RELEASING.md). Users read [PYPI.md](PYPI.md) (the
PyPI page), [STABILITY.md](STABILITY.md) and [CHANGELOG.md](CHANGELOG.md).
