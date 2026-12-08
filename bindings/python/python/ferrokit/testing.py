"""Helpers for checking a Ferrokit app from Python: what failed, how long
things took, window images. Used by the pytest harness (`tests/`)."""
from ._ferrokit import _failures, _footprint_mb, _scroll_bench, _snapshot, _timings


def failures() -> list[tuple[str, str]]:
    """Every failure reported so far (the last 100), oldest first: where it
    happened ("a button's action") and what (the traceback)."""
    return _failures()


def timings() -> list[tuple[str, float]]:
    """Timings Ferrokit recorded (milliseconds): data handover, launch..."""
    return _timings()


def footprint_mb() -> float:
    """The process's memory footprint, in MB (as Activity Monitor shows)."""
    return _footprint_mb()


def snapshot(directory: str) -> None:
    """Saves each window's image as `<directory>/<title>.png` (AppKit's own
    drawing; no screen-recording permission needed)."""
    _snapshot(directory)


def scroll_bench(rows: int, jumps: int) -> tuple[float, float]:
    """Scrolls the first window's table through `rows` rows in `jumps` jumps,
    drawing each: (total ms, worst ms)."""
    return _scroll_bench(rows, jumps)
