# Styling and motion

## Text styles and colours

Fonts are the system's text styles (`"large_title"` to `"caption2"`), a size
in points, or either with words after it: a weight, `"bold"`, `"italic"`,
`"monospaced"`, `"digits"`. A font by name is a tuple. Colours are the
system's names (which follow light and dark mode and the accent colour), hex
strings, RGB tuples, or (colour, opacity).

```python
import ferrokit as fk

view = fk.vstack(
    fk.text("Ferrokit", font="large_title"),
    fk.text("Native views for Python", font="title3", color="secondary"),
    fk.text("12:30", font="28 semibold digits"),
    fk.text("Serif, by name", font=("Georgia", 15, "italic")),
    fk.text("Accent", color="accent"),
    fk.text("Half-transparent red", color=("red", 0.5)),
    fk.text("A hex colour", color="#8e44ad"),
    align="start", spacing=6,
).padding(16)
```

Native views and the system's colours follow Dark Mode and the accent colour
by themselves. What the app picks or draws itself (a canvas, a colour chosen
in code, an image for each mode) can follow them with
`app.on_appearance_change(action)`, which runs when either changes, whether
from the user's setting or `fk.set_appearance(...)`:

```python
import ferrokit as fk

mode = fk.Signal("dark" if fk.is_dark() else "light")
app = fk.App("Moods").on_appearance_change(lambda: mode.set("dark" if fk.is_dark() else "light"))
app.window(fk.Window("Moods", view=fk.text(lambda: f"The app is {mode.get()} now").padding(20)))
app.run()
```

## Cards, shadows and symbols

```python
import ferrokit as fk

def card(symbol: str, title: str, detail: str, tint: str) -> fk.View:
    return fk.hstack(
        fk.image(symbol, size=24, color=tint, hierarchical=tint),
        fk.vstack(fk.text(title, font="headline"), fk.text(detail, color="secondary"), align="start"),
        fk.spacer(),
    ).padding(14).background("control_background").corner_radius(12).shadow("soft")

view = fk.vstack(
    card("flame.fill", "Streak", "12 days", "orange"),
    card("drop.fill", "Water", "6 of 8 glasses", "blue"),
    spacing=12,
).padding(20)
```

`image` shows an SF Symbol (with a weight, colours, `multicolor`, and an
effect such as `"bounce"` while a signal is true), or a picture from a file
or bytes.

## Materials and Liquid Glass

`.material(name)` puts a system material behind a view (`"sidebar"`,
`"hud"`, `"popover"`…). `.glass()` gives it Liquid Glass on macOS 26, and the
nearest material before. Windows can hide their title, make the title bar
transparent and put content under it.

```python
import ferrokit as fk

view = fk.zstack(
    fk.canvas(lambda p: p.fill_rect(0, 0, p.width, p.height, "#ff9500")),
    fk.vstack(fk.text("Now Playing", font="headline"), fk.text("Ferrokit FM", color="secondary"))
      .padding(16).glass(),
)
window = fk.Window("Glass", size=(360, 200), view=view).full_size_content().transparent_title_bar().hide_title()
app = fk.App("Glass")
app.window(window)
app.run(on_launch=lambda: print("Liquid Glass" if fk.has_liquid_glass() else "a material"))
```

## Motion

`fk.animated(f)` runs `f`, and the views its changes add, remove or move
animate. `.transition(...)` says how a view comes and goes. Animations
respect the user's Reduce Motion setting.

```python
import ferrokit as fk

shown = fk.Signal(False)
view = fk.vstack(
    fk.button("Toggle", lambda: fk.animated(lambda: shown.set(not shown.get()), fk.Animation.spring(0.4, 0.8))),
    fk.text("Hello!").padding(12).background("accent").corner_radius(8)
      .transition("slide").hidden(lambda: not shown.get()),
).padding(16)
```

`fk.animate(signal, to)` moves a float signal to a value frame by frame,
for anything a view reads (an opacity, a canvas's drawing), and `keyframes`
runs it through several values.

```python
import ferrokit as fk

glow = fk.Signal(0.2)
view = fk.text("Pulsing").padding(16).opacity(glow.get)
fk.keyframes(glow, fk.Keyframes(0.2).to(1.0, 0.4).to(0.2, 0.4).repeating())
```

`.hover_highlight(colour)` and `.on_click(...)` make a whole row feel
clickable, as in the `habits` example.
