"""A chat app around a local model: conversations in a sidebar, replies
streamed token by token, and Stop (⌘.) that ends a reply at once.

    python -m ferrokit.examples.chat                    # the app (an MLX model if one is installed)
    MODEL=stand-in python -m ferrokit.examples.chat     # a stand-in model, 60 tokens a second
    MODEL=<folder> python -m ferrokit.examples.chat     # an MLX model folder
    CHECK=all python -m ferrokit.examples.chat          # self-checks, then quits
    MEASURE=1 python -m ferrokit.examples.chat          # one scripted reply, timings, quits

With `mlx-lm` installed and an MLX model in the Hugging Face cache (any
`mlx-community` chat model), the app uses it; nothing is downloaded. The
model lives on its own thread (MLX's streams belong to the thread that
makes them): it loads once, then answers one reply at a time from a queue.
Each reply reaches the window through `fk.stream`; Stop cancels the stream,
which tells the model to stop at its next token.
"""
from __future__ import annotations

import glob
import os
import queue
import threading
import time
from collections.abc import Iterator

import ferrokit as fk
from ferrokit import testing as t

CHECK = os.environ.get("CHECK") == "all"
MEASURE = os.environ.get("MEASURE") == "1"
Message = dict[str, str]


# ---- models ----

class StandIn:
    """A stand-in for a model: about 60 tokens a second, mentioning the
    conversation's first message (so a follow-up can show it remembers)."""

    name = "Stand-in model"
    WORDS = ("Native Mac apps can be described in Python while Ferrokit's Rust engine "
             "builds real AppKit controls: tables, text, charts and toolbars that look "
             "and behave like the rest of the system, with VoiceOver, Dark Mode and "
             "the keyboard working as users expect.").split()

    def __init__(self) -> None:
        self.ready = threading.Event()
        self.ready.set()
        self.closed = threading.Event()  # the last reply's generator was closed
        self.failed: str | None = None

    def reply(self, history: list[Message], rate: float = 60.0) -> Iterator[str]:
        self.closed.clear()
        first = history[0]["content"]
        words = [f"(Earlier you said: “{first}”)"] if len(history) > 1 else []
        count = 500 if "count" in history[-1]["content"].lower() else 120
        words += [self.WORDS[i % len(self.WORDS)] for i in range(count)]
        start = time.perf_counter()
        try:
            for i, word in enumerate(words):
                # The model computing (outside the GIL, as MLX does), paced
                # to deadlines: macOS oversleeps each short sleep.
                time.sleep(max(0.0, start + (i + 1) / rate - time.perf_counter()))
                yield word + " "
        finally:
            self.closed.set()


class Mlx:
    """An MLX model on its own thread."""

    def __init__(self, folder: str) -> None:
        self.folder = folder
        parts = folder.rstrip("/").split("/")
        self.name = parts[-3].split("--")[-1] if len(parts) > 2 and parts[-2] == "snapshots" else parts[-1]
        self.ready = threading.Event()
        self.closed = threading.Event()  # the last reply is over
        self.failed: str | None = None
        self.jobs: queue.Queue[tuple[list[Message], queue.Queue[str | None], threading.Event]] = queue.Queue()
        threading.Thread(target=self._run, name="model", daemon=True).start()

    def _run(self) -> None:
        try:
            from mlx_lm import load, stream_generate
            model, tokenizer = load(self.folder)[:2]
        except Exception as e:  # shown in the status line
            self.failed = f"{type(e).__name__}: {e}"
            self.ready.set()
            return
        self.ready.set()
        while True:
            history, out, stop = self.jobs.get()
            self.closed.clear()
            try:
                prompt = tokenizer.apply_chat_template(history, add_generation_prompt=True, enable_thinking=False)
                for r in stream_generate(model, tokenizer, prompt, max_tokens=2048):
                    if stop.is_set():
                        break
                    out.put(r.text)
            except Exception as e:
                out.put(f"\n[the model failed: {type(e).__name__}: {e}]")
            finally:
                out.put(None)
                self.closed.set()

    def reply(self, history: list[Message]) -> Iterator[str]:
        out: queue.Queue[str | None] = queue.Queue()
        stop = threading.Event()
        self.jobs.put((history, out, stop))
        try:
            while (piece := out.get()) is not None:
                yield piece
        finally:
            stop.set()  # a cancelled stream closes this generator


def find_model() -> StandIn | Mlx:
    choice = os.environ.get("MODEL", "")
    if choice == "stand-in" or MEASURE:  # MEASURE times the stand-in only
        return StandIn()
    if choice:
        return Mlx(choice)
    try:
        import mlx_lm  # noqa: F401
    except ImportError:
        return StandIn()
    hub = os.path.expanduser(os.environ.get("HF_HUB_CACHE", "~/.cache/huggingface/hub"))
    folders = sorted(f for f in glob.glob(f"{hub}/models--mlx-community--*/snapshots/*")
                     if "whisper" not in f.lower() and os.path.exists(f"{f}/config.json")
                     and glob.glob(f"{f}/*.safetensors"))
    return Mlx(folders[0]) if folders else StandIn()


model = find_model()


# ---- state ----

class Chat:
    """A conversation: its messages are (role, text) with the text a Signal,
    so a streaming reply updates its bubble in place."""
    count = 0

    def __init__(self) -> None:
        Chat.count += 1
        self.id = Chat.count
        self.title = "New Chat"
        self.messages: fk.Signal[list[tuple[str, fk.Signal[str]]]] = fk.Signal([])

    def history(self) -> list[Message]:
        return [{"role": role, "content": text.peek()} for role, text in self.messages.peek()]


chats: fk.Signal[list[Chat]] = fk.Signal([Chat()])
selected = fk.Signal(1)  # the sidebar's selection: a chat's id


def current(track: bool = True) -> Chat:
    """The chat the sidebar has selected (the first if none is)."""
    id = selected.get() if track else selected.peek()
    return next((c for c in (chats.get() if track else chats.peek()) if c.id == id), chats.peek()[0])


draft = fk.Signal("")
busy = fk.Signal(False)
status = fk.Signal(model.name if model.ready.is_set() else "Loading the model…")
running: list[fk.Stream] = []
stats = {"tokens": 0, "started": 0.0, "first": 0.0}


def send(prompt: str | None = None) -> None:
    prompt = (prompt or draft.peek()).strip()
    if not prompt or busy.peek():
        return
    chat = current(False)
    answer = fk.Signal("")
    history = chat.history() + [{"role": "user", "content": prompt}]

    def add() -> None:
        if chat.title == "New Chat":
            chat.title = prompt if len(prompt) <= 32 else prompt[:31] + "…"
            chats.set(list(chats.peek()))  # the sidebar shows the new title
        chat.messages.set(chat.messages.peek() + [("user", fk.Signal(prompt)), ("assistant", answer)])
        draft.set("")
        busy.set(True)
        status.set("Thinking…" if model.ready.is_set() else "Loading the model…")

    fk.batch(add)
    stats.update(tokens=0, started=time.perf_counter(), first=0.0)

    def on_piece(piece: str) -> None:
        if stats["tokens"] == 0:
            stats["first"] = time.perf_counter() - stats["started"]
        stats["tokens"] += 1
        answer.set(answer.peek() + piece)

    def done() -> None:
        busy.set(False)
        took = time.perf_counter() - stats["started"]
        rate = f" · {stats['tokens'] / max(took - stats['first'], 1e-6):.0f} tokens/s" if stats["tokens"] >= 10 else ""
        status.set(f"{model.name} · {stats['tokens']} tokens · first after {stats['first']:.2f} s{rate}")

    running[:] = [fk.stream(model.reply(history), on_piece, done)]


def stop() -> None:
    if running and busy.peek():
        running[0].cancel()
        busy.set(False)
        status.set(f"{model.name} · stopped after {stats['tokens']} tokens")


def new_chat() -> None:
    chat = Chat()

    def add() -> None:
        chats.set([chat] + chats.peek())
        selected.set(chat.id)
    fk.batch(add)


# ---- the window ----

def bubble(role: str, text: fk.Signal[str]) -> fk.View:
    you = role == "user"
    return fk.vstack(
        fk.text("You" if you else model.name, font="caption", color="secondary"),
        fk.text(lambda: text.get() or "…", wrap=True),
        spacing=2,
    ).padding(10).background("control_background" if you else "window_background").corner_radius(8)


conversation = fk.scroll(fk.dynamic(lambda: fk.vstack(
    *[bubble(role, text) for role, text in current().messages.get()],
    spacing=8,
).padding(14)))

view = fk.vstack(
    conversation.fill_height(),
    fk.divider(),
    fk.hstack(
        fk.text_field(draft, placeholder="Message", on_submit=lambda *_: send()).fill_width(),
        fk.button(lambda: "Stop" if busy.get() else "Send", lambda: stop() if busy.peek() else send()),
        spacing=8,
    ).padding(12),
    fk.hstack(
        fk.progress(None, spinner=True, size="small").hidden(lambda: not status.get().startswith(("Loading", "Thinking"))),
        fk.text(lambda: status.get(), font="caption", color="secondary", truncate=True),
        spacing=6,
    ).padding((12, 0)).height(22),
    spacing=0,
)

sidebar = fk.sidebar(
    lambda: [fk.node("Chats", chats.get())],
    title=lambda c: c.title if isinstance(c, Chat) else str(c),
    key=lambda c: c.id if isinstance(c, Chat) else c,
    selection=selected,
    icon=lambda c: "bubble.left" if isinstance(c, Chat) else None,
)

window = (fk.Window("Chat", size=(760, 640), view=view)
          .sidebar(sidebar)
          .toolbar([fk.toolbar_button("new", "New Chat", "square.and.pencil", new_chat)]))


def loaded() -> None:
    # The model loads on its own thread; the status line follows.
    def ready(_: object) -> None:
        if model.failed:
            status.set(f"The model didn't load: {model.failed}")
        elif not busy.peek():
            status.set(model.name)
    fk.spawn(model.ready.wait, ready)


# ---- self-checks ----

def answer_of(chat: Chat) -> str:
    return chat.messages.peek()[-1][1].peek()


def checks() -> None:
    loaded()
    t.edit("Message", "What is Ferrokit? Answer in two sentences.")
    t.press("Send")
    chat = current(False)
    t.wait_until(180_000, lambda: not busy.peek(), lambda ok: replied(ok, chat))


def replied(ok: bool, chat: Chat) -> None:
    text = answer_of(chat)
    t.check("reply", ok and stats["tokens"] > 5 and len(text) > 20 and "tokens/s" in status.peek(),
            f"{stats['tokens']} tokens, first after {stats['first']:.2f} s: {text[:70]!r}…; {status.peek()!r}")
    send("Count from 1 to 500, one number per line, with no other text.")
    t.wait_until(60_000, lambda: stats["tokens"] >= 20, lambda ok: stopping(ok, chat))


def stopping(ok: bool, chat: Chat) -> None:
    pressed = t.press("Stop")
    at = len(answer_of(chat))
    asked = time.perf_counter()
    t.wait_until(2000, lambda: model.closed.is_set() and running[0].finished,
                 lambda over: stopped(ok and pressed and over, chat, at, asked))


def stopped(ok: bool, chat: Chat, at: int, asked: float) -> None:
    ms = (time.perf_counter() - asked) * 1e3

    def after() -> None:
        grew = len(answer_of(chat)) - at
        t.check("stop", ok and grew == 0 and not busy.peek() and t.exists("Send") and "stopped" in status.peek(),
                f"the model stopped {ms:.0f} ms after Stop; the reply grew {grew} chars after it; {status.peek()!r}")
        follow_up()
    fk.spawn(lambda: time.sleep(0.3), lambda _: after())


def follow_up() -> None:
    new_chat()
    chat = current(False)
    send("My name is Ada. Reply with one short sentence.")

    def second(ok: bool) -> None:
        send("What is my name? Answer with the name only.")
        t.wait_until(60_000, lambda: not busy.peek(), lambda ok2: remembered(ok and ok2, chat))
    t.wait_until(60_000, lambda: not busy.peek(), second)


def remembered(ok: bool, chat: Chat) -> None:
    text = answer_of(chat)
    t.check("follow-up", ok and "Ada" in text and len(chat.messages.peek()) == 4,
            f"{len(chat.messages.peek())} messages; the second answer {text[:60]!r}")
    first = chats.peek()[-1]
    picked = t.outline_select(first.title)

    def shown() -> None:
        # Full prompts: the sidebar shows them shortened.
        labels = t.labels()
        t.check("history", picked and current(False) is first and len(chats.peek()) == 2
                and "What is Ferrokit? Answer in two sentences." in labels
                and "My name is Ada. Reply with one short sentence." not in labels,
                f"sidebar {[c.title for c in chats.peek()]}; picked {first.title!r}: {picked}")
        if os.environ.get("SNAP"):
            t.snapshot(os.environ["SNAP"])
        t.shortcut("n")

        def fresh() -> None:
            t.check("new-chat", len(chats.peek()) == 3 and not current(False).messages.peek()
                    and t.outline_selected() == "New Chat",
                    f"⌘N: {len(chats.peek())} chats, selected {t.outline_selected()!r}")
            finish()
        fk.later(fresh)
    fk.later(shown)


def finish() -> None:
    problems = t.ax_audit()
    t.check("accessibility-audit", not problems, f"controls VoiceOver can't name: {problems}")
    mb = t.footprint_mb()
    budget = 300 if isinstance(model, StandIn) else 30_000
    t.check("memory", mb < budget, f"footprint {mb:.0f} MB (budget {budget}; {model.name})")
    failures = t.failures()
    t.check("no-failures", not failures, f"{failures}")
    t.finish()


# ---- MEASURE=1: one reply from the stand-in, timed ----

def measure() -> None:
    delays: list[float] = []
    started = time.perf_counter()
    answer = fk.Signal("")

    def timed() -> Iterator[tuple[str, float]]:
        for piece in StandIn().reply([{"role": "user", "content": "What is Ferrokit?"}]):
            yield piece, time.perf_counter()

    def on_item(item: tuple[str, float]) -> None:
        delays.append((time.perf_counter() - item[1]) * 1e3)
        answer.set(answer.peek() + item[0])

    def done() -> None:
        total = time.perf_counter() - started
        delays.sort()
        print(f"tokens {len(delays)} in {total:.2f} s = {len(delays) / total:.1f}/s (generator 60/s)")
        print(f"token to window: median {delays[len(delays) // 2]:.2f} ms, worst {delays[-1]:.2f} ms")
        print(f"reply {len(answer.peek())} chars; footprint {t.footprint_mb():.1f} MB")
        fk.quit()

    current(False).messages.set([("assistant", answer)])
    fk.stream(timed(), on_item, done)


app = fk.App("Chat")
app.menu("Chat", [
    fk.menu_item("New Chat", new_chat, key="n"),
    fk.menu_item("Stop", stop, key=".", disabled=lambda: not busy.get()),
])
app.window(window)
app.run(on_launch=checks if CHECK else measure if MEASURE else loaded)
