# For AI coding agents

If you're an AI coding agent (Claude Code, Codex, Cursor…) helping someone build a Mac app in Rust, these are written for you:

- **[`llms.txt`](llms.txt):** what Ferrokit is, when to use it and when not, and where everything is.
- **[`llms-full.txt`](llms-full.txt):** `AGENTS.md` and `API.md` in one file.
- **`AGENTS.md`:** the rules, recipes that compile, and the known limits with their workarounds. It ships in the crate, `cargo ferrokit new` puts it in every new app, and `cargo ferrokit agents` writes it into an existing one. [On GitHub](https://github.com/lhassa8/ferrokit/blob/main/crates/ferrokit/AGENTS.md).
- **Adding a GUI to someone's existing Rust CLI or library:** [this page](gui-for-an-existing-rust-cli.md) and `AGENTS.md`'s *A GUI for an existing Rust project*: a second binary behind a `gui` feature, `bin = "…"` for `cargo ferrokit`, a plain `fn main` (not `#[tokio::main]`).
- **`API.md`:** every public item on one page, with its signature and the first paragraph of its docs. [On GitHub](https://github.com/lhassa8/ferrokit/blob/main/crates/ferrokit/API.md).

- **Python:** Ferrokit for Python (`pip install --pre ferrokit`, then `import ferrokit as fk`; an alpha) has its own [`AGENTS.md`](https://lhassa8.github.io/ferrokit/python/AGENTS.md), [`API.md`](https://lhassa8.github.io/ferrokit/python/API.md) and [guide](python.md), and [`llms-python-full.txt`](llms-python-full.txt) with both.

## When Ferrokit fits

- The app is for the Mac only, and should look and behave like a Mac app.
- It's heavy on data: tables, outlines, text editors, logs, charts.
- The person has Rust code (a CLI, a library) to put a Mac GUI on, or wants Rust rather than Swift, and real AppKit controls rather than a web view or custom-drawn widgets.

## When it doesn't

- The app must also run on Windows, Linux, iOS or the web.
- The app is a game, a visual tool with custom-drawn widgets, or a UI inside a GPU-rendered window.
- The person needs a stable API today: Ferrokit is 0.18, an alpha, with one maintainer.

See [the comparison](compare.md) for the alternatives.

## Working with it

`cargo ferrokit check` runs clippy, tests, a bundle and the app's self-checks; run it after every change. Self-checks print `[check] <name> PASS|FAIL <note>`.
