# Ferrokit, PyObjC, Toga, PySide, Tkinter: which for a Mac app in Python?

<!-- description: Which Python GUI toolkit to use for a Mac app: Ferrokit (real AppKit controls, Mac only), PyObjC (the Cocoa APIs themselves), Toga (native widgets on every platform), PySide (Qt) and Tkinter (in the standard library), with what each does better and how each ships. -->

It depends mostly on one question: does the app have to run anywhere else?

- **Also Windows, Linux or phones:** use Toga, PySide or Tkinter. Ferrokit is Mac only.
- **Mac only, and it should be a Mac app through and through** (the system's tables, text, menus, documents, accessibility), especially over a lot of data: that's what Ferrokit is for. PyObjC is the other way to AppKit from Python, with nothing between you and the API.

Ferrokit is written by the same person as this page, so read it with that in mind. Facts about the other projects come from their own docs and their PyPI pages, linked below, checked **2026-12-22**. If something here is wrong or out of date, please [open an issue](https://github.com/lhassa8/ferrokit/issues).

## At a glance

| | How it draws on the Mac | Platforms | Latest release (2026-12-22) | Licence |
| --- | --- | --- | --- | --- |
| **Ferrokit** | AppKit's own controls (`NSTableView`, `NSTextView`…), with layout, signals and an app shell | macOS 15+ | 0.1.0a11, an alpha; started Dec 2026; one maintainer; no outside users yet | MIT or Apache-2.0 |
| **[PyObjC](https://pyobjc.readthedocs.io/en/latest/)** | Whatever Cocoa you call yourself: "bindings to most Objective-C frameworks on macOS" | macOS 10.9+ | [13.1](https://pypi.org/project/pyobjc/) (Nov 2026) | MIT |
| **[Toga](https://toga.beeware.org/en/stable/)** (BeeWare) | The platform's widgets through one API; on macOS its Cocoa backend (`toga-cocoa`) | macOS, Windows, Linux (GTK or Qt), Android, iOS, web, console | [0.6.0](https://pypi.org/project/toga/) (Dec 2026), "Beta" on PyPI | BSD-3-Clause |
| **[PySide6](https://doc.qt.io/qtforpython-6/)** (Qt for Python) | Qt's own widgets; Qt's macOS style gives them a native look "by integrating to the platform theme" ([Qt](https://doc.qt.io/qt-6/gallery.html)) | macOS (wheels for 14+), Windows, Linux; deploy tools for Android and iOS | [6.12.1](https://pypi.org/project/PySide6/) (Dec 2026) | LGPLv3, GPL or commercial |
| **[Tkinter](https://docs.python.org/3/library/tkinter.html)** | Tk's widgets; Tk uses Cocoa on macOS, and the `ttk` widgets "adapt their appearance to the platform's native theme" ([ttk](https://docs.python.org/3/library/tkinter.ttk.html)) | Everywhere Python runs | Part of Python's standard library | Python's |

## Tables, state and shipping

| | A big table | Updating the UI | Packaging for the Mac |
| --- | --- | --- | --- |
| **Ferrokit** | `fk.table` over a Polars, pandas or pyarrow frame: an `NSTableView` whose cells are read from Arrow in Rust ([a million rows](python-dataframe-window.md)) | Views read signals and update themselves | `ferrokit bundle` (through Briefcase), `--notarize`, Sparkle updates, `--app-store` (a sandboxed `.pkg`) |
| **PyObjC** | `NSTableView`, with a data source and delegate you write | You set the controls' values, or use Cocoa bindings | The docs cover code signing and notarising; packaging is up to you |
| **Toga** | [`Table`](https://toga.beeware.org/en/stable/reference/api/widgets/table.html), fed from a `ListSource` or your own data source | Widget values and setters | [Briefcase](https://briefcase.beeware.org/), including the [Mac App Store through Xcode](https://briefcase.beeware.org/en/latest/how-to/publishing/macOS/) |
| **PySide6** | `QTableView` with a model | Properties, signals and slots | [`pyside6-deploy`](https://doc.qt.io/qtforpython-6/deployment/index.html), the recommended tool; PyInstaller, py2app, Briefcase and others also listed |
| **Tkinter** | `ttk.Treeview` | `StringVar` and friends, or `configure` | Not in the toolkit (third-party tools) |

[Coming from Tkinter, PyQt or Toga](python/guide/11-coming-from-tkinter-pyqt-toga.md) has the same counter written in each, and what changes when you move to signals.

## What each does better

**Pick Toga** when the app should run on the Mac, Windows, Linux and phones from one codebase, with each platform's own widgets. It's part of BeeWare, a long-running project with a community and its own packaging tool (Briefcase, which Ferrokit also uses to bundle).

**Pick PySide6** for a mature, cross-platform toolkit with a very large ecosystem, many years of use, and a commercial licence if you need one. Its widgets are Qt's, styled to look at home on the Mac rather than being AppKit's. Check that its licence (LGPL, GPL or commercial) suits how you ship.

**Pick Tkinter** for small tools and scripts: it comes with Python, needs no install from PyPI, and runs everywhere.

**Use PyObjC** for complete access to the Mac's frameworks from Python, or to add one Cocoa feature to an app built with something else. Ferrokit works alongside it: any `NSView` you make with PyObjC can go inside a Ferrokit app.

**Pick Ferrokit** when the app is Mac only and should behave exactly like a Mac app (tables, outlines, text editors, documents with Open Recent, sidebars and inspectors, menu-bar extras, VoiceOver, Dark Mode) without you writing the AppKit plumbing, and especially when it shows a lot of data: Polars, pandas and pyarrow frames go straight into the table. It also tests itself through its real controls (`ferrokit check`) and ships with one command. Go in knowing what it is today: an alpha (`pip install --pre ferrokit`), started in December 2026, with one maintainer and no outside users yet, whose API may still change between alphas ([stability](https://github.com/lhassa8/ferrokit/blob/main/bindings/python/STABILITY.md)).

## And web UIs?

Toolkits that draw the UI in a web view or a browser suit many internal tools and dashboards, and run wherever a browser does. Ferrokit's case is a desktop app that behaves like a Mac app, with the system's own controls.
