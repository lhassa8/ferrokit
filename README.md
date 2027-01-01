<p align="center"><img src="assets/logo.png" width="280" alt="Ferrokit"></p>

# Ferrokit

**Mac apps in Rust or Python that are actually Mac apps.**

Ferrokit is a native macOS GUI framework for Rust and Python. Every view is a real AppKit control, built once and updated in place by fine-grained signals. The Python package has Ferrokit's Rust engine compiled into the wheel, so a Python app installs with pip and never needs a Rust toolchain.

```bash
pip install --pre ferrokit          # Python (an alpha, so --pre)
```

```bash
cargo install cargo-ferrokit        # Rust
```

- **Your code, a real Mac app on top.** In Rust, the UI calls your crates directly, in one `cargo` build: no Swift layer, no FFI bridge to generate, no Xcode project. In Python, it's plain Python: tables read your Polars, pandas or pyarrow frames, millions of rows, and `fk.show(df)` opens one in a window.
- **The real controls, without the ceremony.** Tables are `NSTableView`, text is `NSTextView`, splits are `NSSplitView`: not a web view, and not a GPU renderer doing an impression of AppKit. So the details Mac users notice are Apple's own (scrolling, keyboard navigation, spell check, Dark Mode, VoiceOver), and you declare views and signals instead of writing data sources and delegates.
- **Apps that check themselves.** A Ferrokit app can run its own checks through its real controls, unattended, and every project ships an `AGENTS.md`, so you or your AI assistant can build a change and know it works without clicking through it.

**Built with it:** [Rowboat](https://apps.apple.com/us/app/rowboat-sqlite-editor/id6832358629), a SQLite editor [in the Mac App Store](https://apps.apple.com/us/app/rowboat-sqlite-editor/id6832358629) (free): about 17,000 lines of Rust, with a million rows on screen in a fifth of a second.

## From Python

[Ferrokit for Python](bindings/python) has the same native views. Two of the example apps that come with the package, Habits and a trip budget, then a million rows (57 seconds, no sound):

https://github.com/user-attachments/assets/53375410-0442-4c16-b04f-7429cd9f02bf

```python
import polars as pl
import ferrokit as fk

fk.show(pl.read_parquet("trips.parquet"))   # any Polars, pandas or pyarrow frame
```

`fk.show` needs pyarrow (`pip install pyarrow`), whichever frame you give it.

```bash
pip install --pre ferrokit && python -m ferrokit.examples.habits
```

The `ferrokit` command makes, runs, checks, bundles and notarises a Python app as a real `.app`, with Sparkle updates and a check of what the Mac App Store needs, and [the Python guide](https://lhassa8.github.io/ferrokit/python.html) has the rest. It's an alpha (0.1), heading for a beta.

## From Rust

It's built on [objc2](https://github.com/madsmtm/objc2) and `objc2-app-kit`, the Rust bindings generated from Apple's SDK headers, so when you need an AppKit class Ferrokit doesn't wrap, you can still reach it. SwiftUI-only views, such as Swift Charts and MapKit's `Map`, go in too: `ferrokit-build` compiles your Swift into the app. It's Mac only, and an alpha (0.18).

![The SQL browser example: a schema sidebar, a highlighted query, its results table, a bar chart of them and an inspector](assets/sql-browser.png)

https://github.com/user-attachments/assets/40fd1903-21ef-4d26-966c-8a7a9015fe5a

<p>
  <img src="assets/habits.png" width="49%" alt="The habits example: today's habits with streaks and a progress ring">
  <img src="assets/charts-dark.png" width="49%" alt="The components example in Dark Mode: a donut chart and stacked bars against a budget line">
</p>

### See it in one command

```bash
git clone https://github.com/lhassa8/ferrokit && cd ferrokit && cargo run --release -p ferrokit --example sql_browser
```

That's a SQLite browser over a generated sample of a million orders. Click `orders` and all million rows appear in about a fifth of a second. Then try these:

- **Fling the table:** scroll as fast as you can, then sort by `total`.
- **Run a query:** as you type it's highlighted, ⌘R runs it, and ⌥⌘K charts it.
- **Drag a result out:** drag the `results.csv` chip into Finder, and a real file lands there.
- **Switch to Dark Mode:** everything follows, mid-query.

## What you get without writing it

When a view is the real AppKit control, a long list of features comes with it:

- **Spell check:** right-click a misspelled word in any text view for suggestions, as in Mail.
- **Find:** ⌘F opens the system Find bar, and ⌘Z undoes per window.
- **Input methods:** Japanese, Chinese and Korean input and the emoji picker just work, because it's Apple's text system.
- **VoiceOver:** it reads AppKit's own accessibility tree, and `testing::ax_audit` finds controls you forgot to name.
- **Keyboard:** Tab order, arrow keys in tables and outlines, Return on default buttons.
- **The new look:** Dark Mode, accent colours, sidebar materials, and Liquid Glass on macOS 26.
- **The system's services:** the Share menu (AirDrop, Mail, Messages), Quick Look, Spotlight, Shortcuts actions, printing, notifications, and drag and drop with Finder.

## What the Rust code looks like

Views are built once. When a signal changes, only the views that read it update, in place: there's no virtual DOM and no diffing.

```rust,ignore
use ferrokit::*;

fn main() {
    let count = Signal::new(0);
    App::new("Counter")
        .window(Window::new("Counter").size(320.0, 140.0).view(
            vstack((
                text(move || format!("Clicked {} times", count.get())),
                button("Click me", move || count.update(|n| *n += 1)),
            ))
            .padding(20.0),
        ))
        .run();
}
```

A table is your rows and the columns that read them. Header clicks sort it, and only the rows on screen get views:

```rust,ignore
let model = Rc::new(TableModel::new(vec![
    Column::text("customer", "Customer", |o: &Order| o.customer.clone()),
    Column::number("total", "Total", |o: &Order| o.total),
    Column::check("paid", "Paid", |o: &Order| o.paid),
]));
model.set_rows(orders); // 200,000 rows load in about 5 ms
let view = table(&model).on_activate(|row| println!("opened row {row}"));
```

The [guide](crates/ferrokit/guide/README.md) has the rest in 15 chapters, and every example in it compiles as a test. Coming from egui, Iced or Slint? [Chapter 15](crates/ferrokit/guide/15-coming-from-egui-iced-slint.md) maps what you know onto Ferrokit.

## The example apps

Ferrokit comes with complete apps rather than toy demos. Each one also runs as a self-check suite (`CHECK=all`). Most are in the Python package too, as `python -m ferrokit.examples.<name>`: `sql_browser`, `habits`, `components`, `notes`, `native_csv`, `settings` and `chat`.

| Run it with `--example` | What it is | Look at |
| --- | --- | --- |
| `sql_browser` | A SQLite browser | A million-row table, a SQL editor with highlighting, charts, an inspector, and query history |
| `habits` | A habit tracker | Cards with a progress ring, streak calendars, Insights charts, reminders, and a menu-bar panel |
| `components` | A trip budget | Donut, stacked-bar, area, scatter, histogram and heat-map charts, plus gauges, ratings and token fields |
| `motion` | A packing list | Rows sliding in and out, a spring that opens a details panel, a shake when there's nothing to remove |
| `materials` | A travel journal | A transparent title bar, a sidebar behind the window buttons, Liquid Glass, a HUD panel |
| `media` | A trip briefing | A web view, a PDF with Find, a video player, the Share menu, Quick Look |
| `log_viewer` | A live log viewer | Following a growing file of a million lines at 60 Hz |
| `gallery` | A grid browser | 100,000 colour swatches, or your Applications folder with Finder icons |
| `journal` | A rich text journal | The format bar, the ruler and the Format menu, saving RTF as TextEdit does |

```bash
cargo run --release -p ferrokit --example habits
```

## From idea to notarised app

`cargo ferrokit` takes an app from an empty folder to a signed `.app` you can share:

```bash
cargo install cargo-ferrokit
```

```bash
cargo ferrokit new my-app && cd my-app && cargo ferrokit run
```

| Command | What it does |
| --- | --- |
| `run` | Builds a real `.app` bundle, with its name, icon and identity, and runs it |
| `preview` | Runs it, then rebuilds and restarts it every time you save, with its windows where you left them |
| `check` | Clippy, tests, a bundle, and your app's own self-checks |
| `agents` | Writes `AGENTS.md` into an existing app, for your AI coding assistant |
| `bundle` | A signed `.app` with the hardened runtime, universal on request |
| `notarize` | Developer ID signing, Apple's notary service and stapling, then a zip ready to send |
| `appcast` | Updates through Sparkle: the release zipped and the feed written; the app has Check for Updates… |
| `doctor --app-store` | Checks what the Mac App Store needs (settings, certificates, provisioning profile) and says how to set up what's missing |
| `bundle --app-store` | A universal, sandboxed app in a signed installer package for the Mac App Store |

## Bring your AI assistant

If Claude Code, Cursor or Codex writes most of your code, it can learn Ferrokit from what ships with it:

- **`AGENTS.md`:** where the docs are, how a Ferrokit app is written, recipes that compile, and the known limits with their workarounds. `cargo ferrokit new` puts it in every new app, and `cargo ferrokit agents` in an existing one.
- **`API.md`:** every public item on one page, in the crate beside `AGENTS.md`. The guide is [on docs.rs](https://docs.rs/ferrokit/latest/ferrokit/guide/).
- **Tested with agents:** fresh AI agents given only the published 0.6 docs each built a working app (an expense tracker and a Markdown editor) with one compile error between them. What tripped them up is fixed in 0.7.
  On 0.9, a fresh agent asked to add a GUI to an existing tokio command-line tool built a working app in about ten minutes with no compile errors; [how that's laid out](https://lhassa8.github.io/ferrokit/gui-for-an-existing-rust-cli.html).
- **On the web:** [`llms.txt`](https://lhassa8.github.io/ferrokit/llms.txt) lists every page, each also as Markdown, and the [FAQ](https://lhassa8.github.io/ferrokit/faq.html) has short answers.

## Is it for me?

**Yes, if:**
- you write Python and want a real Mac app, made of AppKit's own controls, for your data, scripts or models;
- you have Rust code (a CLI, a library, an engine) and want a Mac app on top of it without a Swift bridge;
- you want a Mac app that feels like it came from Apple;
- your app is heavy on data: tables, editors, outlines, logs, charts;
- you'd rather write Rust or Python than Swift.

**Not yet, if:**
- you need Windows or Linux. Ferrokit is Mac only for now; Windows is a possible second platform later, not planned yet. Cross-platform toolkits such as Tauri, egui, Iced, Slint and GPUI are the tools for that today; they draw their own widgets or use a web view.
- you need a stable API. It's an alpha (0.18), and the API will still change.
- you're happy in Swift and have no Rust or Python code to reuse, or you want iOS too. Then Swift with AppKit or SwiftUI is the better choice: Apple's own tools, documentation and sample code, and a stable API.

## Testing it like you mean it

Ferrokit tests itself with real apps. About 650 self-checks across 19 example apps and `cargo ferrokit`'s templates click real buttons, type into real text views and read back what AppKit did. They run in release and debug builds and in the App Sandbox, on macOS 15, 26 and the newest beta. Your app gets the same tools: `ferrokit::testing` and `cargo ferrokit check`.

## Built something?

Ferrokit is new, and you could be one of its first users. If you build anything with it, even a weekend toy, [open an issue](https://github.com/lhassa8/ferrokit/issues) and show it off. Bug reports and "how do I…" questions are just as welcome.

---

## Which crate do I want?

Use [`ferrokit`](crates/ferrokit), with [`cargo ferrokit`](crates/cargo-ferrokit) to make, check and bundle your app.

| Crate | What it is |
| --- | --- |
| [`ferrokit`](crates/ferrokit) | The framework: whole Mac apps where every view is a real AppKit view, updated in place by fine-grained signals. |
| [`cargo-ferrokit`](crates/cargo-ferrokit) | `cargo ferrokit new`, `run`, `preview`, `check`, `agents`, `bundle`, `notarize` and `appcast`. |
| [`ferrokit-build`](crates/ferrokit-build) | Compiles your app's Swift (and SwiftUI) code from `build.rs`, for views only SwiftUI has. |
| [`ferrokit-core`](crates/ferrokit-core) | The AppKit layer under `ferrokit`. You don't need to depend on it yourself. |

The crates share one version number and are released together, so use matching versions. The current version is **0.18.0**. It needs macOS 15 or later.

## Stability

Ferrokit is an alpha (0.18), and its API is the one proposed for 1.0 (settled in 0.15; later releases mostly add to it). [STABILITY.md](STABILITY.md) says what's promised:
- semver: from 1.0, breaking changes wait for 2.0;
- macOS 15 or later, always the current release and the one before;
- how fast fixes come: a reply to a security report within 3 days, and a patch within 2 weeks for what a new macOS breaks.

Upgrading from 0.12 or earlier: [MIGRATING.md](MIGRATING.md). Security issues: [SECURITY.md](SECURITY.md).

## Earlier names

Until 0.4 the crates were called `appkit-ui` (now `ferrokit`) and `appkit-host` (now `ferrokit-core`); the old names' last releases re-export the new crates. `iced-appkit`, real AppKit views inside Iced windows, stays at 0.2.1 and isn't continued: Ferrokit is one framework now.

## Working on Ferrokit

Contributions are very welcome, small ones included: see [CONTRIBUTING.md](CONTRIBUTING.md) for how to build and check it, issues labelled [`good first issue`](https://github.com/lhassa8/ferrokit/labels/good%20first%20issue) for a place to start, [Discussions](https://github.com/lhassa8/ferrokit/discussions) for questions, and [ROADMAP.md](ROADMAP.md) for where it's going. `scripts/check-all.sh` runs every check: build, clippy, tests, docs, and each example app's unattended self-checks.

**How it's made and maintained:** Ferrokit is developed by one person, Lars Tray, with a lot of help from an AI coding assistant. Every behaviour has a self-check that runs the real app, and CI runs them on two macOS versions. The full development history is in this repository. I build my own apps on it ([Rowboat](https://apps.apple.com/us/app/rowboat-sqlite-editor/id6832358629), a SQLite editor in the Mac App Store, is the first), so it gets fixed when AppKit changes. Being one person is a real limit, and more maintainers would make it a safer bet; if you'd like to help, say hello in Discussions.

## License

Dual-licensed under the [MIT License](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), at your option: you may use Ferrokit under either one. This is the usual licence for Rust crates.
