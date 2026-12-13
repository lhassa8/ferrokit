# Coming from Tkinter, PyQt or Toga

| | Tkinter | PyQt / PySide | Toga | Ferrokit |
| --- | --- | --- | --- | --- |
| Widgets | Tk's own, drawn by Tk | Qt's own, styled like the Mac | the platform's, through a common API | AppKit's own, as deep as AppKit goes |
| State | `StringVar` and friends | properties, signals and slots | widget values | `Signal`s that views read |
| Updating the view | `configure`, or variables | setters, or models | setters | automatic: views read signals |
| Tables | `ttk.Treeview` (thousands of rows) | `QTableView` with a model | `Table` | `fk.table` over Arrow (millions) |
| Platforms | everywhere | everywhere | everywhere | the Mac (Windows later) |

The main shift: you don't update views. A view that shows something that
changes reads it from a signal, inside a function, and updates itself.

## A counter in each

Tkinter:

```python no-run
import tkinter as tk

root = tk.Tk()
count = tk.IntVar(value=0)
label = tk.Label(root, text="Clicked 0 times")
label.pack()

def click():
    count.set(count.get() + 1)
    label.config(text=f"Clicked {count.get()} times")

tk.Button(root, text="Click me", command=click).pack()
root.mainloop()
```

PySide:

```python no-run
from PySide6.QtWidgets import QApplication, QLabel, QPushButton, QVBoxLayout, QWidget

app = QApplication([])
window = QWidget()
layout = QVBoxLayout(window)
label = QLabel("Clicked 0 times")
button = QPushButton("Click me")
count = 0

def click():
    global count
    count += 1
    label.setText(f"Clicked {count} times")

button.clicked.connect(click)
layout.addWidget(label)
layout.addWidget(button)
window.show()
app.exec()
```

Toga:

```python no-run
import toga

def build(app):
    label = toga.Label("Clicked 0 times")
    count = [0]

    def click(widget):
        count[0] += 1
        label.text = f"Clicked {count[0]} times"

    return toga.Box(children=[label, toga.Button("Click me", on_press=click)])

toga.App("Counter", "org.example.counter", startup=build).main_loop()
```

Ferrokit:

```python
import ferrokit as fk

count = fk.Signal(0)
app = fk.App("Counter")
app.window(fk.Window("Counter", size=(320, 140), view=fk.vstack(
    fk.text(lambda: f"Clicked {count.get()} times"),
    fk.button("Click me", lambda: count.update(lambda n: n + 1)),
).padding(20)))
app.run()
```

The click handler only changes the count; the text, which reads it,
updates itself. With several views reading the same signal, each updates,
and none has to be told.

## What carries over

- **Callbacks** are plain Python functions, as in all three.
- **The main thread** rule is the same: Tkinter's `after`, Qt's signals
  across threads, Toga's `loop.call_soon_threadsafe` become `fk.spawn(work,
  on_done)`, `fk.stream` and `fk.spawn_local` for asyncio.
- **Layout** is stacks and grids, as Qt's box and grid layouts and Toga's
  boxes, without stretch factors: `spacer()` and `fill_width()` take the
  space.
- **Packaging** goes through Briefcase, as Toga's does; `ferrokit bundle`
  writes the Briefcase project for you.

## What's different

- Only the Mac, and as much of it as AppKit has: document apps, the
  sidebar, the inspector, toolbars, Liquid Glass, Quick Look, Sparkle, the
  App Sandbox.
- Data views are Arrow-backed: a Polars frame of ten million rows scrolls
  smoothly, because Python isn't called per cell.
- Apps test themselves through VoiceOver names (`ferrokit check`).
