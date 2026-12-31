"""Crash reports from Python, in the framework's form and folder.

`App.crash_reports` calls `install`: from then on an exception nothing
caught (on the main thread outside Ferrokit's callbacks, or on a background
thread) writes a report, and a hard crash in native code (a bad memory
access in a C extension) is caught by `faulthandler` and becomes a report at
the next launch. The framework's own panics write theirs, and at launch it
hands the app every report not yet marked sent.
"""

from __future__ import annotations

import faulthandler
import os
import sys
import threading
import time
import traceback
from pathlib import Path
from types import TracebackType
from typing import IO, Any

_fault_file: IO[str] | None = None


def folder(name: str) -> Path:
    """Where an app called `name` keeps its reports: `FERROKIT_CRASH_DIR` if
    set, else `~/Library/Logs/<name>/Crashes` (inside the container when
    sandboxed), as the framework does."""
    if os.environ.get("FERROKIT_CRASH_DIR"):
        return Path(os.environ["FERROKIT_CRASH_DIR"])
    return Path(os.environ.get("HOME", "/tmp")) / "Library" / "Logs" / name / "Crashes"


def _write(dir: Path, header: str, when: int, pid: int, body: str) -> None:
    dir.mkdir(parents=True, exist_ok=True)
    path, n = dir / f"{when}-{pid}.crash.txt", 1
    while path.exists():
        path, n = dir / f"{when}-{pid}-{n}.crash.txt", n + 1
    # (A message can hold half a surrogate pair, which UTF-8 can't.)
    path.write_text(f"{header}Crashed at: {when} (seconds since 1970)\n{body}", encoding="utf-8",
                    errors="backslashreplace")


def _exception(dir: Path, header: str, thread: str, kind: type[BaseException], value: BaseException | None,
               tb: TracebackType | None) -> None:
    try:
        trace = "".join(traceback.format_exception(kind, value, tb))
        _write(dir, header, int(time.time()), os.getpid(),
               f"Thread: {thread}\nException: {kind.__name__}: {value}\n\nTraceback:\n{trace}")
    except Exception as e:  # a full disk: the exception itself is still printed
        print(f"[ferrokit] the crash report couldn't be written: {e}", file=sys.stderr)


def _alive(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


def _collect_faults(dir: Path, header: str) -> None:
    """Turns the fault logs of earlier runs into reports: a run that ended
    normally removed its own, an empty one was ended from outside, and a
    run whose panic already wrote a report needs no second."""
    for log in dir.glob("*.fault.log"):
        try:
            start, pid = (int(p) for p in log.name.removesuffix(".fault.log").split("-")[:2])
        except ValueError:
            continue
        if pid == os.getpid() or _alive(pid):
            continue
        text = log.read_text(errors="replace").strip()
        reported = any(dir.glob(f"*-{pid}.crash.txt")) or any(dir.glob(f"*-{pid}-*.crash.txt"))
        if text and not reported:
            when = int(log.stat().st_mtime) or start
            _write(dir, header, when, pid, f"Thread: (see below)\nFatal error: a crash in native code\n\n{text}\n")
        log.unlink(missing_ok=True)


def install(name: str, header: str) -> None:
    """Writes reports for what ends or breaks the app from now on."""
    global _fault_file
    dir = folder(name)
    dir.mkdir(parents=True, exist_ok=True)
    _collect_faults(dir, header)

    previous = sys.excepthook

    def excepthook(kind: type[BaseException], value: BaseException, tb: TracebackType | None) -> None:
        if not issubclass(kind, KeyboardInterrupt):
            _exception(dir, header, "the main thread", kind, value, tb)
        previous(kind, value, tb)

    sys.excepthook = excepthook

    previous_thread = threading.excepthook

    def thread_hook(args: Any) -> None:
        if not issubclass(args.exc_type, SystemExit):
            thread = f"thread {args.thread.name}" if args.thread is not None else "a background thread"
            _exception(dir, header, thread, args.exc_type, args.exc_value, args.exc_traceback)
        previous_thread(args)

    threading.excepthook = thread_hook

    if _fault_file is None:
        log = dir / f"{int(time.time())}-{os.getpid()}.fault.log"
        _fault_file = open(log, "w")  # noqa: SIM115 (open while the app runs)
        faulthandler.enable(_fault_file, all_threads=True)
        # Removed at a normal exit, also through AppKit's terminate (C's
        # `exit`, which Python's `atexit` doesn't see).
        from ._ferrokit import _remove_at_exit

        _remove_at_exit(str(log))
