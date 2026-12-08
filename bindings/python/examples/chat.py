"""A chat window streaming a model's reply, token by token, from Python.

    python examples/chat.py            # the app
    MEASURE=1 python examples/chat.py  # one scripted reply, timings, quits

`reply()` stands in for a local model (an MLX generate loop yields tokens
the same way): about 60 tokens a second. The generator runs on a background
thread; each token reaches the window on the main thread through fk.stream.
"""
import os
import time

import ferrokit as fk
from ferrokit import _ferrokit as raw

MEASURE = os.environ.get("MEASURE") == "1"
WORDS = ("Native Mac apps can be described in Python while Ferrokit's Rust engine "
         "builds real AppKit controls: tables, text, charts and toolbars that look "
         "and behave like the rest of the system, with VoiceOver, Dark Mode and "
         "the keyboard working as users expect. ").split()


def reply(prompt, tokens=120, rate=60.0):
    start = time.perf_counter()
    for i in range(tokens):
        # The model computing (releases the GIL, as MLX does), paced to
        # deadlines: macOS oversleeps each short sleep.
        time.sleep(max(0.0, start + (i + 1) / rate - time.perf_counter()))
        yield (WORDS[i % len(WORDS)] + " ", time.perf_counter())


messages: fk.Signal[list[tuple[str, fk.Signal[str]]]] = fk.Signal([])
draft = fk.Signal("")
busy = fk.Signal(False)
delays: list[float] = []
started = [0.0]


def bubble(who, body):
    you = who == "You"
    return fk.vstack(
        fk.text(who, font="caption", color="secondary"),
        fk.text(lambda: body.get(), wrap=True),
        spacing=2,
    ).padding(10)


def send(prompt=None):
    prompt = (prompt or draft.get()).strip()
    if not prompt or busy.get():
        return
    answer = fk.Signal("")
    fk.batch(lambda: (messages.update(lambda m: m + [("You", fk.Signal(prompt)), ("Model", answer)]),
                      draft.set(""), busy.set(True)))
    started[0] = time.perf_counter()

    def on_token(item):
        word, made = item
        delays.append((time.perf_counter() - made) * 1e3)
        answer.update(lambda s: s + word)

    def done():
        busy.set(False)
        if MEASURE:
            report(answer.get())

    fk.stream(reply(prompt), on_token, done)


def report(text):
    total = time.perf_counter() - started[0]
    delays.sort()
    print(f"tokens {len(delays)} in {total:.2f} s = {len(delays) / total:.1f}/s (generator 60/s)")
    print(f"token to window: median {delays[len(delays) // 2]:.2f} ms, worst {delays[-1]:.2f} ms")
    print(f"reply {len(text)} chars; footprint {raw._footprint_mb():.1f} MB")
    if os.environ.get("SNAP"):
        os.makedirs(os.environ["SNAP"], exist_ok=True)
        raw._snapshot(os.environ["SNAP"])
    fk.quit()


view = fk.vstack(
    # Rebuilt only when a message is added; each reply's text updates in place.
    fk.scroll(fk.dynamic(lambda: fk.vstack(*[bubble(w, b) for w, b in messages.get()], spacing=4).padding(12))),
    fk.hstack(
        fk.text_field(draft, placeholder="Ask something", on_submit=lambda *_: send()).fill_width(),
        fk.button(lambda: "Stop" if busy.get() else "Send", lambda: send()),
        spacing=8,
    ).padding(12),
    spacing=0,
)

app = fk.App("Chat")
app.window(fk.Window("Chat", size=(640, 720), view=view))
app.run(on_launch=(lambda: send("What is Ferrokit?")) if MEASURE else None)
