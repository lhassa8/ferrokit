from harness import run_app


def test_stream_delivers_every_item_in_order_then_done():
    r = run_app('''
import time
view = fk.text("x")
got = []
def items():
    for i in range(200):
        if i % 50 == 0:
            time.sleep(0.01)
        yield i
''', '''
fk.stream(items(), got.append, lambda: done(got=got))
''')
    assert r["got"] == list(range(200))


def test_spawn_hands_the_result_to_the_main_thread():
    r = run_app('''
import threading
view = fk.text("x")
''', '''
main = threading.get_ident()
fk.spawn(lambda: threading.get_ident(), lambda worker: done(other=worker != main, here=threading.get_ident() == main))
''')
    assert r == {**r, "other": True, "here": True}


def test_spawn_with_progress_reports_fractions_then_none():
    r = run_app('''
import time
progress = fk.Signal(None)
seen = []
view = fk.vstack(fk.watch(lambda: seen.append(progress.get())), fk.progress(lambda: progress.get()))
kept = []
def work(reporter):
    kept.append(reporter)
    for i in range(1, 5):
        reporter.report(i / 4)
        time.sleep(0.03)
    return "ok"
''', '''
def then(result):
    kept[0].report(0.5)  # after the work: ignored
    fk.later(lambda: done(result=result, seen=seen, now=progress.get()))
fk.spawn_with_progress(progress, work, then)
''')
    assert r["result"] == "ok" and r["now"] is None
    assert r["seen"][0] is None and r["seen"][1] == 0.0 and r["seen"][-1] is None
    middle = r["seen"][2:-1]
    assert middle and middle == sorted(middle) and all(0 < x <= 1 for x in middle)
    assert r["failures"] == []


def test_a_cancelled_stream_stops_and_closes_its_generator():
    r = run_app('''
import time
view = fk.text("x")
got, closed, ended = [], [], []
def tokens():
    try:
        for i in range(1000):
            time.sleep(0.005)
            yield i
    finally:
        closed.append(True)
''', '''
def on_item(i):
    got.append(i)
    if i == 3:
        s.cancel()
        fk.later(lambda: testing.wait_until(2, lambda: s.is_finished, lambda ok: done(
            got=got, closed=closed, ended=ended, finished=ok, cancelled=s.is_cancelled)))
s = fk.stream(tokens(), on_item, lambda: ended.append(True))
''')
    assert r["got"] == [0, 1, 2, 3]
    assert r["closed"] == [True] and r["ended"] == [] and r["finished"] and r["cancelled"]


def test_a_resource_shows_only_the_newest_load():
    r = run_app('''
import threading, time
q = fk.Signal("a")
cancelled = []
# "a" can't finish before "b" is asked for, however slow the launch.
asked_b = threading.Event()
def fetch(text, cancel):
    if text == "a":
        asked_b.wait(30)
    else:
        time.sleep(0.02)
    cancelled.append((text, cancel.is_cancelled()))
    if text == "bad":
        raise ValueError("no rows for 'bad'")
    return text.upper()
res = fk.Resource(lambda: q.get(), fetch)
shown = []
view = fk.vstack(fk.watch(lambda: shown.append(res.get())), fk.text(lambda: res.get() or "…"))
''', '''
q.set("b")  # while "a" loads: "a" is cancelled and never shown
asked_b.set()
def bad(ok):
    q.set("bad")
    testing.wait_until(10, lambda: res.error() is not None, lambda ok2: done(
        shown=shown, cancelled=cancelled, error=res.error(), kept=res.peek(), loading=res.is_loading(), ok=ok and ok2))
testing.wait_until(10, lambda: res.peek() == "B" and not res.is_loading() and len(cancelled) == 2, bad)
''')
    assert r["ok"]
    assert "A" not in r["shown"] and r["shown"][-1] == "B"
    assert ["a", True] in r["cancelled"] and ["b", False] in r["cancelled"]
    assert r["error"] == "no rows for 'bad'" and r["kept"] == "B" and r["loading"] is False
    assert r["failures"] == []


def test_asyncio_runs_in_the_app_and_keeps_it_responsive():
    r = run_app('''
import asyncio, threading, time
status = fk.Signal("idle")
view = fk.text(lambda: status.get())
main = threading.get_ident()
ticks = []
def tick():
    ticks.append(time.perf_counter())
    if len(ticks) < 400:
        fk.later(tick)

async def echo(reader, writer):
    writer.write((await reader.readline()).upper())
    await writer.drain()
    writer.close()

async def job():
    out = {}
    t = time.perf_counter()
    await asyncio.sleep(0.05)
    out["slept_ms"] = (time.perf_counter() - t) * 1e3
    out["on_main"] = threading.get_ident() == main
    status.set("summing")
    out["sum"] = await asyncio.to_thread(sum, range(1_000_000))
    server = await asyncio.start_server(echo, "127.0.0.1", 0)
    port = server.sockets[0].getsockname()[1]
    reader, writer = await asyncio.open_connection("127.0.0.1", port)
    writer.write(b"hello\\n")
    await writer.drain()
    out["echo"] = (await reader.readline()).decode().strip()
    writer.close()
    server.close()
    await server.wait_closed()
    async with asyncio.TaskGroup() as tg:
        a = tg.create_task(asyncio.sleep(0.02, "a"))
        b = tg.create_task(asyncio.sleep(0.01, "b"))
    out["group"] = [a.result(), b.result()]
    status.set("done")
    return out

async def forever():
    try:
        await asyncio.sleep(60)
    except asyncio.CancelledError:
        stopped.append(time.perf_counter())
        raise
stopped = []

async def broken():
    await asyncio.sleep(0)
    raise KeyError("boom")
''', '''
tick()
t = fk.spawn_local(job())
long = fk.spawn_local(forever())
fk.spawn_local(broken())
def finished(task):
    asked = time.perf_counter()
    long.cancel()
    def report(ok):
        gaps = [b - a for a, b in zip(ticks, ticks[1:])]
        done(**task.result(), status=status.get(), cancelled=long.cancelled(), ok=ok,
             stop_ms=(stopped[0] - asked) * 1e3 if stopped else None, worst_gap_ms=max(gaps) * 1e3,
             ticks=len(ticks))
    testing.wait_until(2, lambda: long.done(), report)
t.add_done_callback(finished)
''')
    assert r["on_main"] and 45 <= r["slept_ms"] < 500
    assert r["sum"] == 499999500000 and r["echo"] == "HELLO" and r["group"] == ["a", "b"]
    assert r["status"] == "done" and r["ok"] and r["cancelled"] and r["stop_ms"] < 100
    assert [p for p, _ in r["failures"]] == ["an asyncio task"] and "KeyError: 'boom'" in r["failures"][0][1]


def test_open_tab_adds_a_tab_beside_a_window():
    r = run_app('''
view = fk.text("first")
''', '''
first = fk.windows()[0]
tab = fk.open_tab(first, fk.Window("Second", view=fk.text("second")))
fk.later(lambda: done(titles=sorted(w.title for w in fk.windows()), tab=tab.title))
''')
    assert r["titles"] == ["Check", "Second"] and r["tab"] == "Second"


def test_dialogs_await_their_answers_in_a_task():
    r = run_app('''
import asyncio
view = fk.text("x")
got = {}

async def flow():
    got["alert"] = await fk.alert_async("Delete?", "It can't be undone.", ["Delete", "Cancel"], destructive=0)
    got["sheet"] = await fk.sheet_async(lambda reply: fk.Window("Pick", view=fk.vstack(
        fk.button("Forty-two", lambda: reply.send(42)), fk.button("Cancel", reply.cancel))))

async def abandoned():
    return await fk.sheet_async(lambda reply: fk.Window("Never", view=fk.button("Never answered", lambda: reply.send(1))))
''', '''
task = fk.spawn_local(flow())
# The main window, named: while a sheet is up the focused window can be
# the sheet, and checks that look for "the window's sheet" then miss it.
main = fk.windows()[0]
# Sheets come and go slowly on CI runners: generous waits, and a wait that
# runs out ends the test with what was reached instead of hanging it.
def step(name, condition, then):
    def go(ok):
        if not ok:
            done(got=got, stuck=name, buttons=testing.sheet_buttons(window=main))
        else:
            then()
    testing.wait_until(15, condition, go)
def answer_alert():
    step("the sheet", lambda: testing.sheet_window(window=main) is not None and testing.exists("Forty-two", window=testing.sheet_window(window=main)), answer_sheet)
def answer_sheet():
    testing.press("Forty-two", window=testing.sheet_window(window=main))
    step("the task", lambda: task.done(), start_abandoned)
def start_abandoned():
    other = fk.spawn_local(abandoned())
    def cancel():
        other.cancel()
        step("cancelling", lambda: testing.sheet_window(window=main) is None and other.done(), lambda: done(
            got=got, stuck=None, cancelled=other.cancelled()))
    step("the second sheet", lambda: testing.sheet_window(window=main) is not None, cancel)
# An alert's buttons can lag its sheet: press until the press lands.
step("the alert", lambda: testing.sheet_window(window=main) is not None and "Delete" in testing.sheet_buttons(window=main) and testing.click_sheet_button("Delete", window=main), answer_alert)
''')
    assert r["stuck"] is None, f"waited too long for {r['stuck']} (the sheet's buttons: {r.get('buttons')})"
    assert r["got"] == {"alert": 0, "sheet": 42}
    assert r["cancelled"] and r["failures"] == []


def test_a_stream_that_fails_by_touching_a_signal_says_so_and_isnt_done():
    r = run_app('''
s = fk.Signal(1)
got, ended = [], []
def items():
    yield 1
    s.set(2)      # a signal belongs to the main thread
    yield 3
view = fk.text("x")
''', '''
fk.stream(items(), got.append, on_done=lambda: ended.append(1))
testing.wait_until(5, testing.failures, lambda ok: done(got=got, ended=ended))
''')
    assert r["got"] == [1] and r["ended"] == []
    assert len(r["failures"]) == 1, r["failures"]
