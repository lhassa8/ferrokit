# Ferrokit for Python: the guide

Ferrokit builds Mac apps from real AppKit views: an actual `NSTableView`,
`NSTextView`, `NSSplitView` and so on. You describe the views once in
Python, connect them to signals, and each native view updates in place when
the state it reads changes. There's no virtual DOM and no diffing. The
engine is Rust, compiled into the `ferrokit` wheel; your app is plain Python.

Every Python example in these chapters runs as a test in Ferrokit's own
repository (each one's window opens, settles and is checked for failures),
and mypy checks their types, so the guide can't drift from the API.

Coding agents: read `AGENTS.md` (which `ferrokit new` writes into an app)
first, then `API.md` in the installed package for every public item.

1. [Getting started](01-getting-started.md): an app, a window, a button.
2. [State](02-state.md): signals, computed values, background work, asyncio.
3. [Views and layout](03-views-and-layout.md): stacks, grids, splits,
   modifiers, lists and identity.
4. [Controls and forms](04-controls-and-forms.md): fields, toggles,
   pickers, sliders, forms, and naming controls for VoiceOver.
5. [Tables, outlines and editors](05-tables-outlines-editors.md): data
   frames in a native table, trees, sidebars, tiles, text and code.
6. [The app shell](06-app-shell.md): menus and commands, toolbars,
   sidebars and inspectors, dialogs and sheets, Settings, undo, documents.
7. [Charts and more controls](07-charts-and-more-controls.md): every chart,
   tabs, radio groups, tokens, gauges, and drawing your own.
8. [Styling and motion](08-styling-and-motion.md): text styles, colours,
   cards, symbols, materials, Liquid Glass, animation.
9. [Web, PDF, video and services](09-web-pdf-video-and-services.md): web
   pages, PDFs, video, Share, printing, notifications, menu-bar extras,
   and wrapping any `NSView`.
10. [Testing and shipping](10-testing-and-shipping.md): self-checks, the
    `ferrokit` command, bundles, notarisation, updates, the App Store.
11. [Coming from Tkinter, PyQt or Toga](11-coming-from-tkinter-pyqt-toga.md):
    how their ideas map to signals and native views.

The example apps in the package's `examples/` folder are the long form of
these chapters, each with its own self-checks: `notes` (a document app),
`sql_browser` (a million-row SQLite browser), `native_csv` (a CSV browser),
`habits` (cards, charts, a menu-bar panel), `chat` (streaming a model's
reply), `components` (every control and chart) and `settings`. Run one with
`python -m ferrokit.examples.notes`, or copy it into a project to start
from it.
