"""Every example in the Python guide (`python/ferrokit/guide/*.md`) runs, as the Rust
guide's compile as doc tests (Py8).

Each ```python block is a program of its own, run in its own process (AppKit
runs one app per process):
- A block that runs an app (`app.run(...)`) runs with `fk.App` swapped for a
  stand-in that runs the real app, lets it settle, reports its windows and
  any failures (Python exceptions in callbacks), and quits.
- A block that doesn't (a fragment) runs at module level; if it leaves a
  `view`, the view goes in a window.
- ```python checks blocks run their own self-checks: they run with
  CHECK=all and must report `[check] done, 0 failed`.
- ```python needs-pyobjc blocks are skipped where PyObjC isn't installed.
- ```python no-run blocks (another framework's code) are only compiled.

Then mypy checks every block that runs, as the examples are checked.
"""
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

GUIDE = Path(__file__).resolve().parents[1] / "python" / "ferrokit" / "guide"
BLOCK = re.compile(r"^```python([^\n]*)\n(.*?)^```", re.M | re.S)

PRELUDE = '''
import json as _json, sys as _sys, time as _time
import ferrokit as _fk
import ferrokit.testing as _testing

_RealApp = _fk.App


def _report():
    windows = [w.title for w in _fk.windows()]
    print("GUIDE " + _json.dumps({"windows": windows, "failures": _testing.failures()}), flush=True)
    _fk.quit()


class _GuideApp:
    """The real App, whose run() reports and quits once the app settles."""

    def __init__(self, *args, **kwargs):
        object.__setattr__(self, "_app", _RealApp(*args, **kwargs))

    def __getattr__(self, name):
        attr = getattr(self._app, name)
        if not callable(attr):
            return attr

        def call(*args, **kwargs):
            result = attr(*args, **kwargs)
            return self if result is self._app else result
        return call

    def run(self, on_launch=None):
        def launch():
            if on_launch is not None:
                on_launch()
            # Background work, streams and animations get half a second.
            _fk.spawn(lambda: _time.sleep(0.5), lambda _: _fk.later(_report))
        self._app.run(on_launch=launch)


_fk.App = _GuideApp
'''

FRAGMENT_END = '''
import ferrokit as _fk2
_app = _fk2.App("Guide")
if "view" in globals() and isinstance(globals()["view"], _fk2.View):
    _app.window(_fk2.Window("Guide", size=(480, 320), view=view))
_app.run()
'''


def blocks() -> list[tuple[str, str, str]]:
    out = []
    for chapter in sorted(GUIDE.glob("*.md")):
        for n, m in enumerate(BLOCK.finditer(chapter.read_text()), 1):
            out.append((f"{chapter.stem}#{n}", m.group(1).strip(), m.group(2)))
    return out


ALL = blocks()
RUN = [(name, flags, code) for name, flags, code in ALL if "no-run" not in flags]


def test_the_guide_has_examples():
    assert len(RUN) >= 40, f"{len(RUN)} runnable examples"


@pytest.mark.parametrize("name,flags,code", ALL, ids=[b[0] for b in ALL])
def test_every_example_compiles(name, flags, code):
    compile(code, name, "exec")


@pytest.mark.parametrize("name,flags,code", RUN, ids=[b[0] for b in RUN])
def test_every_example_runs(name, flags, code, tmp_path):
    if "needs-pyobjc" in flags and importlib.util.find_spec("AppKit") is None:
        pytest.skip("PyObjC isn't installed")
    script = tmp_path / "example.py"
    if "checks" in flags:
        script.write_text(code)
        proc = subprocess.run([sys.executable, str(script)], capture_output=True, text=True, timeout=90,
                              cwd=tmp_path, env={**os.environ, "CHECK": "all",
                                                 "FERROKIT_CRASH_DIR": str(tmp_path / "Crashes")})
        assert "[check] done, 0 failed" in proc.stderr and proc.returncode == 0, f"{name}:\n{proc.stderr}"
        return
    program = PRELUDE + "\n" + code + ("" if re.search(r"\.run\(", code) else FRAGMENT_END)
    script.write_text(program)
    # Crash reports go to the test's folder, not the user's Library.
    proc = subprocess.run([sys.executable, str(script)], capture_output=True, text=True, timeout=90, cwd=tmp_path,
                          env={**os.environ, "FERROKIT_CRASH_DIR": str(tmp_path / "Crashes")})
    reports = [json.loads(line[6:]) for line in proc.stdout.splitlines() if line.startswith("GUIDE ")]
    assert proc.returncode == 0 and reports, f"{name}: exit {proc.returncode}\n{proc.stdout}\n{proc.stderr}"
    assert reports[-1]["failures"] == [], f"{name}: {reports[-1]['failures']}\n{proc.stderr}"
    assert "Traceback" not in proc.stderr, f"{name}:\n{proc.stderr}"


@pytest.mark.skipif(shutil.which("mypy") is None and not os.path.exists(Path(sys.executable).with_name("mypy")),
                    reason="mypy isn't installed")
def test_every_example_type_checks(tmp_path):
    for name, _, code in RUN:
        (tmp_path / (re.sub(r"\W", "_", name) + ".py")).write_text(code)
    proc = subprocess.run([sys.executable, "-m", "mypy", "--ignore-missing-imports", "--no-error-summary",
                           str(tmp_path)], capture_output=True, text=True)
    assert proc.returncode == 0, proc.stdout + proc.stderr
