# Roadmap

Where Ferrokit is going, roughly in order. It changes as people tell us what they need; the "What I'm building" issues weigh most.

## Now

Ferrokit is at 0.18.0, with the API proposed for 1.0 (settled in 0.15; later releases mostly add to it). What each release brought is in the [CHANGELOG](CHANGELOG.md). What's being worked on:

- **Released in 0.18.0:** a review of all the code, with fixes for text, files and callbacks that could lose data or end the app; and `cargo ferrokit preview` keeps your place across a save.
- **Released in 0.17.4:** three fixes: a cell or field still being typed in is saved, or asked about, when its document is saved, closed or the app quits; and right-click menus reach views built later and clickable views.
- **Released in 0.17.3:** two fixes: a tab's contents follow the window when it's resized, and a sheet on an alert or another sheet closes when that one ends first.
- **Released in 0.17.2:** `Column::grouped`, digits grouped as the user's region writes them (1,234,567) in number columns.
- **Released in 0.17.1:** `cargo ferrokit doctor --app-store`, which checks the Mac App Store setup and says how to fix each gap.
- **Released in 0.17.0:** Shortcuts actions described in Rust (App Intents) and Spotlight (the `spotlight` feature).
- **The SwiftUI bridge**, being designed in [#7](https://github.com/lhassa8/ferrokit/issues/7): a SwiftUI view needs one line naming it, instead of hand-written glue.
- **What agents found building apps in trials:** a toolbar button that shows an on/off state, a collapsed split pane that comes back at its old width.
- **Contributors:** starter issues are labelled `good first issue`; the guide has a chapter for people coming from egui, Iced or Slint ([chapter 15](https://lhassa8.github.io/ferrokit/guide/15-coming-from-egui-iced-slint.html)).

## Ferrokit for Python

The Python package is alpha (`pip install --pre ferrokit`, 0.1.0a11): `fk.show(df)` opens any Polars, pandas or pyarrow frame in a native table, and the same signals and views as Rust build whole apps; `ferrokit new`, `check` and `bundle` make a Mac app. Beta comes when its API is frozen, its docs and soak pass, and shipping is proven end to end; the [package's CHANGELOG](bindings/python/CHANGELOG.md) tracks it. Not yet bound: `on_frame`, Spotlight and real-input testing.

## Next

- **Preview that keeps more state:** `cargo ferrokit preview` keeps windows, `stored` values and, from the next release, signals that hold text, numbers or yes-or-no. An app's own types are next.
- More of AppKit wrapped as apps need it (tell us which), and fewer places where an app has to reach for `objc2` directly.

What people build decides the order: "What I'm building" issues weigh most.

## 1.0

1.0 comes once a few independent apps are built on Ferrokit, not on a date. What had to come first is done:

- the last API review (0.13 to 0.15): deprecated items removed, anything that might change made private;
- a migration guide from 0.x ([MIGRATING.md](MIGRATING.md));
- a support policy one person can keep ([STABILITY.md](STABILITY.md)): semver, the current macOS and the one before it at least, and how fast fixes for AppKit changes and security issues come;
- updates shipped for real: a Mac App Store update (Rowboat 1.1) and a Sparkle update over HTTPS with a notarised Developer ID app;
- every suite passing on an Intel Mac as well as Apple silicon ([#6](https://github.com/lhassa8/ferrokit/issues/6)).

What's left is evidence: independent apps.

## Not planned

- Windows, Linux, iOS. Ferrokit is Mac-only on purpose; maybe later, not now.
- macOS versions before 15.
