"""Links into the app (App.on_open_url) and crash reports (App.crash_reports)."""
import os
import subprocess
import sys
import textwrap

from harness import run_app


def test_links_reach_on_open_url_in_order():
    r = run_app('''
got = []
view = fk.text("x")
''', '''
links = ["checklist://open/item%203?from=check", "checklist:settings"]
sent = testing.open_urls(links)
testing.wait_until(5000, lambda: len(got) == 2, lambda _: done(sent=sent, got=got, links=links))
''', app_setup='''
app.on_open_url(got.append)
''')
    assert r["failures"] == []
    assert r["sent"] is True
    assert r["got"] == r["links"]


def test_a_failing_link_handler_is_reported_and_the_app_goes_on():
    r = run_app('''
view = fk.text("x")
def handle(url):
    raise ValueError("bad link " + url)
''', '''
testing.open_urls(["checklist://x"])
testing.wait_until(5000, lambda: testing.failures(), lambda _: done())
''', app_setup='''
app.on_open_url(handle)
''')
    assert [place for place, _ in r["failures"]] == ["a link's handler"]
    assert "bad link checklist://x" in r["failures"][0][1]


def _run(code: str, folder) -> subprocess.CompletedProcess:
    return subprocess.run([sys.executable, "-c", textwrap.dedent(code)], capture_output=True, text=True, timeout=60,
                          env={**os.environ, "FERROKIT_CRASH_DIR": str(folder)})


def test_crash_reports_from_python_reach_the_next_launch(tmp_path, monkeypatch):
    # An exception that ends the app on the main thread.
    main = _run('''
        import ferrokit as fk
        app = fk.App("Crashy").crash_reports(lambda r: None)
        raise ValueError("boom before the window")
    ''', tmp_path)
    assert main.returncode == 1 and "boom before the window" in main.stderr
    # One on a background thread (the app goes on).
    thread = _run('''
        import threading
        import ferrokit as fk
        app = fk.App("Crashy").crash_reports(lambda r: None)
        t = threading.Thread(target=lambda: 1 / 0, name="worker")
        t.start()
        t.join()
    ''', tmp_path)
    assert thread.returncode == 0
    reports = sorted(p.read_text() for p in tmp_path.glob("*.crash.txt"))
    assert len(reports) == 2, reports
    assert not list(tmp_path.glob("*.fault.log")), "a run that ended left its fault log"
    text = "\n".join(reports)
    for line in ["App: Crashy", "Thread: the main thread", "Exception: ValueError: boom before the window",
                 "Thread: thread worker", "Exception: ZeroDivisionError", "Python: 3.", "Traceback:"]:
        assert line in text, (line, text)
    # A hard crash in native code, without crashing anything (a real one
    # brings up macOS's "quit unexpectedly" dialog): a run ends at once, as
    # a crash would, leaving faulthandler's log; what faulthandler writes
    # then goes into it, and the next launch makes it a report.
    native = _run('''
        import faulthandler, os
        import ferrokit as fk
        app = fk.App("Crashy").crash_reports(lambda r: None)
        print(faulthandler.is_enabled(), flush=True)
        os._exit(0)
    ''', tmp_path)
    assert native.stdout.strip() == "True", native
    logs = list(tmp_path.glob("*.fault.log"))
    assert len(logs) == 1 and logs[0].stat().st_size == 0, logs
    logs[0].write_text("Fatal Python error: Segmentation fault\n\nCurrent thread 0x1 (most recent call first):\n"
                       "  File \"app.py\", line 3 in <module>\n")

    monkeypatch.setenv("FERROKIT_CRASH_DIR", str(tmp_path))
    r = run_app(f'''
got = []
def handle(report):
    got.append((report.text, report.when is not None, report.path.endswith(".crash.txt")))
    report.mark_sent()
view = fk.text("x")
''', f'''
testing.wait_until(5000, lambda: len(got) == 3, lambda _: done(got=got, left=len(testing.crash_reports({str(tmp_path)!r}))))
''', app_setup='''
app.crash_reports(handle)
''')
    assert r["failures"] == []
    assert len(r["got"]) == 3, r["got"]
    assert all(when and named for _, when, named in r["got"])
    texts = "\n".join(t for t, _, _ in r["got"])
    assert "Fatal error: a crash in native code" in texts and "Segmentation fault" in texts, texts
    assert r["left"] == 0
    assert len(list((tmp_path / "Sent").iterdir())) == 3
    assert not list(tmp_path.glob("*.fault.log"))
