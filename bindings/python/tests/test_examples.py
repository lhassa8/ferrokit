"""The examples' own self-checks, as tests."""
import os
import re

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
    assert out.count(" PASS ") == 22, out


def test_components():
    out = run_example("python/ferrokit/examples/components.py", {"CHECK": "all"})
    assert "done, 0 failed" in out
    assert out.count(" PASS ") == 28, out
