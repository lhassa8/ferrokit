"""Runs a small Ferrokit app in its own process (AppKit runs one app per
process) and returns what it reported.

The app's code is the body of a function run once the window is up; it
calls `done(**results)` to quit and hand back JSON-able results, or
`later(...)` first to let the run loop turn. `view` and `size` set the
window.
"""
import json
import os
import subprocess
import sys
import textwrap

PRELUDE = '''
import json, sys
import ferrokit as fk
import ferrokit.testing as testing

def done(**results):
    results["failures"] = testing.failures()
    print("RESULT " + json.dumps(results), flush=True)
    fk.quit()
'''


def run_app(setup: str, check: str, *, size=(480, 320), on_error=False, app_setup="", timeout=90) -> dict:
    """`setup` builds `view` (module level); `app_setup` adds to `app` (menus,
    commands); `check` runs after launch."""
    code = PRELUDE + textwrap.dedent(setup) + f'''
hooked = []
def check():
{textwrap.indent(textwrap.dedent(check), "    ")}
app = fk.App("Check"{", on_error=lambda place, message: hooked.append(place)" if on_error else ""})
app.window(fk.Window("Check", size={size!r}, view=view))
{textwrap.dedent(app_setup)}
app.run(on_launch=check)
'''
    try:
        proc = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, timeout=timeout,
                              cwd=os.path.dirname(__file__))
    except subprocess.TimeoutExpired as e:
        # The app reported but didn't quit (a sheet left up can hold it):
        # the report still counts, and the hang says so.
        out_text = e.stdout.decode() if isinstance(e.stdout, bytes) else (e.stdout or "")
        proc = subprocess.CompletedProcess(e.cmd, -9, out_text, f"(didn't quit within {timeout} s)")
    for line in proc.stdout.splitlines():
        if line.startswith("RESULT "):
            out = json.loads(line[7:])
            out["stderr"] = proc.stderr
            return out
    raise AssertionError(f"the app reported nothing (exit {proc.returncode}):\n{proc.stdout}\n{proc.stderr}")


def run_example(path: str, env: dict, timeout=300) -> str:
    """Runs an example with its self-check switches; returns its output."""
    proc = subprocess.run([sys.executable, path], capture_output=True, text=True, timeout=timeout,
                          env={**os.environ, **env}, cwd=os.path.dirname(os.path.dirname(__file__)))
    assert proc.returncode == 0, f"exit {proc.returncode}\n{proc.stdout}\n{proc.stderr}"
    return proc.stdout + proc.stderr
