"""Does pure-Python work on a background thread slow the window down?

Main thread: 2,000 signal -> Python lambda -> native label updates, timed
one by one. Background: none, or 1 thread busy in a pure-Python loop.
With the GIL the two take turns; free-threaded Python runs them at once.
"""
import sys
import threading
import time

import ferrokit as fk

ticks = fk.Signal(0)
stop = threading.Event()
work = [0]


def busy():
    n = 0
    while not stop.is_set():
        for i in range(1000):
            n += i * i % 7
        work[0] += 1


def run(label):
    gaps = []
    t0 = time.perf_counter()
    for i in range(2000):
        s = time.perf_counter()
        ticks.set(i)
        gaps.append((time.perf_counter() - s) * 1e3)
    total = time.perf_counter() - t0
    gaps.sort()
    print(f"  {label:22} {total * 1e3:8.1f} ms total, median {gaps[1000] * 1e3:6.1f} µs, worst {gaps[-1]:6.2f} ms")


def measure():
    gil = "GIL" if getattr(sys, "_is_gil_enabled", lambda: True)() else "no GIL"
    print(f"Python {sys.version.split()[0]} ({gil})")
    run("idle background")
    t = threading.Thread(target=busy, daemon=True)
    t.start()
    time.sleep(0.2)
    before = work[0]
    s = time.perf_counter()
    run("busy Python thread")
    rate = (work[0] - before) / (time.perf_counter() - s)
    stop.set()
    t.join()
    print(f"  background work meanwhile: {rate:,.0f} chunks/s")
    fk.quit()


app = fk.App("Contention")
app.window(fk.Window("Contention", size=(300, 100), view=fk.text(lambda: f"tick {ticks.get()}").padding(20)))
app.run(on_launch=lambda: fk.later(measure))
