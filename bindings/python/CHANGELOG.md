# Changelog: Ferrokit for Python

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
