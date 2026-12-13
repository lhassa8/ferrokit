# State

## Signals

A `Signal` holds a value. `get()` reads it and, inside a view's function,
subscribes that view; `set()` and `update()` change it, and every view that
read it updates in place.

```python
import ferrokit as fk

name = fk.Signal("World")
view = fk.vstack(
    fk.text_field(name, "Name"),
    fk.text(lambda: f"Hello, {name.get()}!"),
).padding(16)
```

Controls bind to signals both ways: typing in the field sets `name`, and
setting `name` changes the field.

A signal holds any Python value. Set a new list or object rather than
changing the old one in place: a list mutated in place is still the same
object, and nothing updates.

```python
import ferrokit as fk

items = fk.Signal(["milk", "eggs"])
items.set([*items.get(), "bread"])     # views reading items update
assert items.peek() == ["milk", "eggs", "bread"]
```

`peek()` reads without subscribing, for a function that needs a value but
shouldn't re-run when it changes.

## Computed values

`fk.computed` derives a value from signals. It's computed once per change,
however many views read it, and a computed value is called like a function,
so it goes wherever a function does.

```python
import ferrokit as fk

prices = fk.Signal([4.0, 2.5, 7.25])

@fk.computed
def total() -> float:
    return sum(prices.get())

view = fk.vstack(
    fk.text(lambda: f"{len(prices.get())} items"),
    fk.text(lambda: f"Total {total():.2f}"),
)
```

## Several changes at once

`fk.batch` groups changes so the views update once, at the end. Without it
each `set` updates the views that read that signal straight away.

```python
import ferrokit as fk

first, last = fk.Signal("Ada"), fk.Signal("Lovelace")
view = fk.text(lambda: f"{first.get()} {last.get()}")


def rename() -> None:
    first.set("Grace")
    last.set("Hopper")


fk.batch(rename)
```

## Effects and saved settings

`fk.watch(f)` runs `f` now and whenever the signals it reads change. It sits
in the view tree (it shows nothing) and lives as long as its window, so it's
the place to save data or keep something outside Ferrokit in step.

`fk.stored(key, default)` is a signal kept in the user's defaults: it
survives a relaunch.

```python
import ferrokit as fk

font_size = fk.stored("guide.font-size", 13.0)
saved: list[float] = []

view = fk.vstack(
    fk.slider(font_size, 9, 24),
    fk.text(lambda: f"{font_size.get():.0f} pt"),
    fk.watch(lambda: saved.append(font_size.get())),
)
```

## Work off the main thread

`fk.spawn(work, on_done)` runs `work()` on a background thread and
`on_done(result)` back on the main thread, where it can set signals.

```python
import hashlib
import ferrokit as fk

digest = fk.Signal("working…")

def work() -> str:
    return hashlib.sha256(b"x" * 50_000_000).hexdigest()[:16]

view = fk.text(digest.get)
fk.spawn(work, digest.set)
```

`fk.stream(iterable, on_item, on_done)` pulls from a generator on a
background thread and hands each item to the main thread: a model's tokens,
lines of a log, rows of a query. Its `cancel()` stops it.

```python
import time
import ferrokit as fk

reply = fk.Signal("")

def tokens():
    for word in "Native views, updated in place.".split():
        time.sleep(0.02)
        yield word + " "

view = fk.text(reply.get, wrap=True)
handle = fk.stream(tokens(), lambda t: reply.update(lambda r: r + t))
```

`fk.Resource(source, fetch)` loads a value for whatever `source()` returns,
again whenever the signals `source` reads change. Only the newest result
shows, and `fetch` can ask its `Cancel` whether it's still wanted.

```python
import ferrokit as fk

query = fk.Signal("ferro")

def search(q: str, cancel: fk.Cancel) -> list[str]:
    words = ["ferrokit", "ferrous", "ferry", "fern"]
    return [w for w in words if w.startswith(q) and not cancel.is_cancelled()]

results = fk.Resource(query.get, search)
view = fk.vstack(
    fk.search_field(query, "Search"),
    fk.text(lambda: "searching…" if results.is_loading() else ", ".join(results.get() or [])),
)
```

`fk.spawn_with_progress` reports a long job's progress into a signal a
progress bar can show.

```python
import ferrokit as fk

done_so_far: fk.Signal[float | None] = fk.Signal(None)
result = fk.Signal(0)

def count(reporter: fk.Reporter) -> int:
    total = 0
    for i in range(1_000_000):
        total += i
        if i % 100_000 == 0:
            reporter.report(i / 1_000_000)
    return total

view = fk.vstack(fk.progress(done_so_far.get), fk.text(lambda: f"{result.get():,}"))
fk.spawn_with_progress(done_so_far, count, result.set)
```

## asyncio

asyncio runs inside the app, not around it: `fk.spawn_local(coro)` runs a
coroutine on the main thread in the app's run loop. Between its awaits it
can set signals, and `asyncio.sleep`, `asyncio.to_thread`, sockets, aiohttp
and httpx work. Don't call `asyncio.run`: `app.run()` owns the main thread.

```python
import asyncio
import ferrokit as fk

status = fk.Signal("starting")

async def countdown() -> None:
    for n in (3, 2, 1):
        status.set(f"{n}…")
        await asyncio.sleep(0.05)
    total = await asyncio.to_thread(sum, range(1_000_000))
    status.set(f"done: {total}")

app = fk.App("Countdown")
app.window(fk.Window("Countdown", size=(300, 100), view=fk.text(status.get).padding(16)))
app.run(on_launch=lambda: fk.spawn_local(countdown()))
```

Dialogs have awaitable twins: `await fk.alert_async(...)`,
`await fk.open_panel_async(...)`, `await fk.sheet_async(...)`. [The app
shell](06-app-shell.md) has them.
