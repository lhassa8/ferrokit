"""The examples' own self-checks, as tests."""
import os
import re
import subprocess
import sys

from harness import run_example


def test_million():
    out = run_example("examples/million.py", {"MEASURE": "1"})
    worst = float(re.search(r"worst ([\d.]+) ms \(budget", out).group(1))
    assert worst < 16.7 or os.environ.get("CI")
    assert "filter runs                  4" in out


def test_chat():
    out = run_example("python/ferrokit/examples/chat.py", {"MEASURE": "1"})
    rate = float(re.search(r"= ([\d.]+)/s", out).group(1))
    assert rate > 50, out


def test_chat_checks():
    # The stand-in model: CI has no MLX model (`MODEL=<folder>` for a real one).
    out = run_example("python/ferrokit/examples/chat.py", {"CHECK": "all", "MODEL": "stand-in"})
    assert "done, 0 failed" in out
    assert out.count(" PASS ") == 8, out


def test_notes():
    out = run_example("python/ferrokit/examples/notes.py", {"CHECK": "all"})
    assert "done, 0 failed" in out
    assert out.count(" PASS ") == 21, out


def test_sources():
    out = run_example("examples/sources.py", {"SNAP": "target/snap"})
    assert out.count("table()") == 3


def test_settings():
    out = run_example("python/ferrokit/examples/settings.py", {"CHECK": "all"})
    assert "done, 0 failed" in out
    assert out.count(" PASS ") == 9, out


def test_native_csv():
    out = run_example("python/ferrokit/examples/native_csv.py", {"CHECK": "all"})
    assert "done, 0 failed" in out
    assert out.count(" PASS ") == 11, out


def test_sql_browser():
    out = run_example("python/ferrokit/examples/sql_browser.py", {"CHECK": "all"})
    assert "done, 0 failed" in out
    assert out.count(" PASS ") == 16, out


def test_habits():
    out = run_example("python/ferrokit/examples/habits.py", {"CHECK": "all"})
    assert "done, 0 failed" in out
    assert out.count(" PASS ") == 23, out


def test_components():
    out = run_example("python/ferrokit/examples/components.py", {"CHECK": "all"})
    assert "done, 0 failed" in out
    assert out.count(" PASS ") == 28, out


def test_an_example_without_pyarrow_says_what_to_install():
    for name in ("sql_browser", "native_csv"):
        code = ("import runpy, sys; sys.modules.pop('pyarrow', None)\n"
                "class Missing:\n"
                "    def find_spec(self, name, path=None, target=None):\n"
                "        if name == 'pyarrow':\n"
                "            raise ModuleNotFoundError(\"No module named 'pyarrow'\", name='pyarrow')\n"
                "sys.meta_path.insert(0, Missing())\n"
                f"runpy.run_module('ferrokit.examples.{name}', run_name='__main__')")
        out = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=60)
        assert out.returncode == 1, out.stdout + out.stderr
        assert out.stderr.strip() == "This example needs pyarrow: `pip install pyarrow`"


def _skip_if_never_in_front(log: str) -> None:
    """The soak pauses while another app is in front (someone using the Mac,
    a system prompt): a run that never got the front tested nothing."""
    import pytest

    if "[soak] done 0 actions" in log:
        pytest.skip("the soak never had the front (another app was in front)")


def test_habits_soak():
    """15 seconds of random use: every action runs without an exception, and
    the driver reports its samples and totals (the long soaks run by hand)."""
    proc = subprocess.run([sys.executable, "python/ferrokit/examples/habits.py"], capture_output=True, text=True,
                          timeout=180, env={**os.environ, "SOAK": "0.25", "SOAK_SEED": "7", "SOAK_MS": "60"},
                          cwd=os.path.dirname(os.path.dirname(__file__)))
    log = proc.stderr
    _skip_if_never_in_front(log)
    assert proc.returncode == 0, f"exit {proc.returncode}\n{log[-3000:]}"
    assert "[soak] start seed 7" in log and "[soak] done" in log, log[-3000:]
    assert "[soak] exception" not in log, log[-3000:]


def test_a_soak_action_that_raises_is_reported_and_the_run_goes_on():
    code = '''
import ferrokit as fk
import ferrokit.testing as t
calls = []
def boom(r):
    calls.append(r.random())
    if len(calls) == 1:
        raise ValueError("on purpose")
app = fk.App("Soak")
app.window(fk.Window("Soak", size=(300, 200), view=fk.text("hi")))
app.run(on_launch=lambda: t.soak({"boom": (1, boom)}, minutes=0.05, interval=0.05, seed=3))
'''
    proc = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=120)
    log = proc.stderr
    _skip_if_never_in_front(log)
    assert proc.returncode == 0, log[-3000:]
    assert log.count("[soak] exception in boom") == 1 and "ValueError: on purpose" in log, log[-3000:]
    assert "[soak] done" in log, log[-3000:]
