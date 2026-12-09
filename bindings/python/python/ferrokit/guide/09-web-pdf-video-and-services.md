# Web, PDF, video and services

## Web pages

`web_view(page)` shows a `WebPage` (a `WKWebView`) that Python steers:
load a URL, HTML or a local file, go back and forward, run JavaScript.

```python
import ferrokit as fk

page = fk.WebPage()
page.load_html("<h1>Hello</h1><p>From a <b>WKWebView</b>.</p>")
result = fk.Signal("")

def measure() -> None:
    page.evaluate("document.body.innerText.length", lambda value, error: result.set(f"{value} characters"))

view = fk.vstack(fk.web_view(page).fill_height(), fk.button("Count", measure), fk.text(result.get))
```

## PDFs and printing

`pdf_view` shows a PDF from a path or bytes, its page bound to a signal.
`pdf_data(view)` lays any Ferrokit view out on pages, so a report is a view;
`print_view` prints one from a window, and `save_pdf` writes it.

```python
import ferrokit as fk

report = fk.vstack(
    fk.text("Monthly report", font="title"),
    fk.bar_chart(lambda: {"Jan": 3, "Feb": 5, "Mar": 4}).frame(400, 200),
    align="start",
).padding(24)
pdf = fk.pdf_data(report)
page = fk.Signal(0)
view = fk.pdf_view(lambda: pdf, page=page)
```

## Video and sound

```python
import ferrokit as fk

playing = fk.Signal(False)
movie: fk.Signal[str | None] = fk.Signal(None)   # a path, once the user picks one
view = fk.vstack(
    fk.video_player(movie.get, playing=playing, controls="inline").fill_height(),
    fk.button("Choose a Movie…", lambda: fk.open_panel(
        lambda paths: movie.set(paths[0]) if paths else None, extensions=["mov", "mp4"])),
)
```

## Share, Finder and Quick Look

```python
import ferrokit as fk

notes = fk.Signal("Bring snacks.")
view = fk.hstack(
    fk.text_field(notes).accessibility_label("Notes"),
    fk.share_button(lambda: [notes.get()]),
).padding(16)
```

`reveal_in_finder(paths)`, `quick_look(paths)`, `thumbnail(path)` (as the
Finder draws it), `move_to_trash(path)` and `open_url(url)` cover the rest.

## Notifications

Notifications need the app to be a bundle (`ferrokit bundle`): run from
source, `notifications_supported()` is False.

```python
import ferrokit as fk

def remind() -> None:
    if fk.notifications_supported():
        fk.notify("Stretch", body="You've been sitting for an hour.", id="stretch", daily_at=(15, 0))

view = fk.button("Remind Me Daily", remind).padding(16)
```

## Menu-bar extras

`MenuBarExtra` puts an item on the right of the menu bar, with a menu or a
panel of views; `app.menu_bar_only()` makes an app that is only that.

```python
import ferrokit as fk

focus = fk.Signal(25)
app = fk.App("Focus").menu_bar_only()
app.menu_bar_extra(fk.MenuBarExtra(
    "timer",
    title=lambda: f"{focus.get()} min",
    accessibility_label="Focus timer",
    panel=fk.vstack(
        fk.text("Focus", font="headline"),
        fk.button("Start", lambda: focus.set(focus.get() - 1)),
    ).padding(12),
))
app.run()
```

## Any NSView

`fk.native(make, update=...)` wraps an AppKit view Ferrokit doesn't have:
`make()` returns a PyObjC view, built once; `update(view)` runs again
whenever a signal it read changes. MapKit, AVKit, SceneKit, your own
`NSView` subclass: anything PyObjC reaches. (Without PyObjC, `make` can
return a live view's address as an int.)

```python needs-pyobjc
import AppKit
import ferrokit as fk

level = fk.Signal(0.3)

def make() -> AppKit.NSLevelIndicator:
    meter = AppKit.NSLevelIndicator.alloc().init()
    meter.setLevelIndicatorStyle_(AppKit.NSLevelIndicatorStyleContinuousCapacity)
    meter.setMaxValue_(1.0)
    return meter

view = fk.vstack(
    fk.native(make, update=lambda m: m.setDoubleValue_(level.get()),
              measure=lambda m: (200, 18), flexible=(False, False)).accessibility_label("Level"),
    fk.slider(level, 0, 1).accessibility_label("Set level"),
).padding(16)
```
