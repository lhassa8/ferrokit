"""asyncio in the app's run loop: `fk.spawn_local(coro)`.

The loop runs in "guest mode", as Trio's does inside other event loops:
- coroutines and callbacks run on the main thread, between the app's own
  events, so they can set signals and touch views between their awaits;
- the wait for sockets, pipes and timers (the selector's `select`) runs on
  a background thread through `fk.spawn`, so the window never waits for it.

Everything asyncio offers works inside: `asyncio.sleep`, `to_thread`,
streams and sockets, `wait_for`, task groups, libraries built on asyncio.
"""
from __future__ import annotations

import asyncio
import selectors
import threading
import traceback
from asyncio import events
from collections.abc import Callable, Coroutine, Sequence
from typing import Any, TypeVar

from . import _ferrokit as _fk

_T = TypeVar("_T")
_MAIN = threading.main_thread().ident
# Pending ready callbacks run in one pass, up to this many loop iterations;
# the rest wait for the next pass, so the window's events come between.
_STEPS = 64


class _Selector:
    """The loop's selector, as `_run_once` sees it: returns what the
    background wait found (or polls without waiting); everything else goes
    to the real selector."""

    def __init__(self, loop: _GuestLoop, real: selectors.BaseSelector):
        self._loop = loop
        self._real = real

    def select(self, timeout: float | None = None) -> list:
        found, self._loop._found = self._loop._found, None
        return found if found is not None else self._real.select(0)

    def __getattr__(self, name: str) -> Any:
        return getattr(self._real, name)


class _GuestLoop(asyncio.SelectorEventLoop):
    def __init__(self) -> None:
        real = selectors.DefaultSelector()
        super().__init__(real)
        self._real = real
        self._selector = _Selector(self, real)  # type: ignore[assignment]
        self._found: list | None = None
        self._waiting = False  # a background select is running
        self._passing = False  # a pass runs callbacks now
        self._queued = False   # a pass is queued with fk.later
        self.set_exception_handler(_exception_handler)

    # A callback scheduled from the main thread outside a pass (a button's
    # action starting a task, a Ferrokit callback setting a future's result)
    # wakes the loop. call_soon_threadsafe wakes it through the self-pipe.
    def call_soon(self, callback, *args, context=None):  # type: ignore[override]
        handle = super().call_soon(callback, *args, context=context)
        self._wake()
        return handle

    def call_at(self, when, callback, *args, context=None):  # type: ignore[override]
        handle = super().call_at(when, callback, *args, context=context)
        self._wake()
        return handle

    def _wake(self) -> None:
        if self._passing or threading.get_ident() != _MAIN:
            return
        if self._waiting:
            self._write_to_self()  # type: ignore[attr-defined]  # the background select returns at once
        elif not self._queued:
            self._queued = True
            _fk.later(lambda: self._pass(None))

    def _pass(self, found: list | None) -> None:
        """Runs what's ready, then waits again (in the background)."""
        self._queued = False
        self._waiting = False
        self._found = found
        previous = events._get_running_loop()
        events._set_running_loop(self)
        self._passing = True
        try:
            for _ in range(_STEPS):
                self._run_once()  # type: ignore[attr-defined]
                if not self._ready:  # type: ignore[attr-defined]
                    break
        finally:
            self._passing = False
            events._set_running_loop(previous)
            # Also when a callback raised SystemExit through the loop: the
            # other tasks go on.
            self._wait()

    def _wait(self) -> None:
        if self._waiting or self._queued:
            return
        if self._ready:  # type: ignore[attr-defined]
            self._queued = True
            _fk.later(lambda: self._pass(None))
            return
        timeout: float | None = None
        if self._scheduled:  # type: ignore[attr-defined]
            when = self._scheduled[0]._when  # type: ignore[attr-defined]
            timeout = min(max(0.0, when - self.time()), 86400.0)
        self._waiting = True
        real = self._real
        _fk.spawn(lambda: real.select(timeout), self._pass)


def _exception_handler(loop: asyncio.AbstractEventLoop, context: dict) -> None:
    exc = context.get("exception")
    message = context.get("message", "")
    if exc is not None:
        message = "".join(traceback.format_exception(type(exc), exc, exc.__traceback__)).rstrip()
    _fk._record_failure("an asyncio task", message)


_loop: _GuestLoop | None = None


def loop() -> asyncio.AbstractEventLoop:
    """The app's asyncio loop (made at first use), run by its run loop."""
    global _loop
    if _loop is None:
        _loop = _GuestLoop()
    return _loop


def _reported(task: asyncio.Task) -> None:
    if not task.cancelled() and task.exception() is not None:
        exc = task.exception()
        assert exc is not None
        _fk._record_failure("an asyncio task",
                            "".join(traceback.format_exception(type(exc), exc, exc.__traceback__)).rstrip())


def spawn_local(coro: Coroutine[Any, Any, _T]) -> asyncio.Task[_T]:
    """Runs the coroutine `coro` on the main thread, in the app's run loop:
    between its awaits it can set signals and touch views, and everything
    asyncio offers works inside it (`asyncio.sleep`, `asyncio.to_thread` for
    blocking work, sockets, task groups). Returns its `asyncio.Task`:
    `cancel()` stops it at the await it's waiting at. An exception it raises
    is reported, as a callback's is. Call from the main thread."""
    if threading.get_ident() != _MAIN:
        raise RuntimeError("spawn_local is called from the main thread")
    task = loop().create_task(coro)
    task.add_done_callback(_reported)
    return task


# ---- dialogs as awaitables, for spawn_local tasks ----

def _answer() -> asyncio.Future[Any]:
    return loop().create_future()


def _settle(fut: asyncio.Future[Any], value: object) -> None:
    if not fut.done():
        fut.set_result(value)


async def alert_async(title: str, message: str = "", buttons: Sequence[str] | None = None, *,
                      window: _fk.WindowRef | None = None, destructive: int | None = None,
                      warning: bool = False) -> int:
    """`alert` for a `spawn_local` task: the index of the button chosen."""
    fut = _answer()
    _fk.alert(title, message, buttons, lambda i: _settle(fut, i), window=window,
              destructive=destructive, warning=warning)
    return await fut


async def open_panel_async(*, window: _fk.WindowRef | None = None, extensions: Sequence[str] | None = None,
                           multiple: bool = False, directories: bool = False, folder: str | None = None,
                           message: str | None = None, prompt: str | None = None) -> list[str] | None:
    """`open_panel` for a `spawn_local` task: the chosen paths, or None."""
    fut = _answer()
    _fk.open_panel(lambda paths: _settle(fut, paths), window=window, extensions=extensions, multiple=multiple,
                   directories=directories, folder=folder, message=message, prompt=prompt)
    return await fut


async def save_panel_async(name: str, *, window: _fk.WindowRef | None = None,
                           directory: str | None = None) -> str | None:
    """`save_panel` for a `spawn_local` task: the chosen path, or None."""
    fut = _answer()
    _fk.save_panel(name, lambda path: _settle(fut, path), window=window, directory=directory)
    return await fut


class Reply:
    """How a sheet from `sheet_async` answers: `send(value)` or `cancel()`;
    either closes the sheet. For the sheet's buttons."""

    def __init__(self, fut: asyncio.Future[Any]) -> None:
        self._fut = fut
        self._handle: _fk.SheetHandle | None = None

    def send(self, value: object) -> None:
        """Answers with `value` and closes the sheet."""
        _settle(self._fut, value)
        self._close()

    def cancel(self) -> None:
        """Answers None and closes the sheet."""
        _settle(self._fut, None)
        self._close()

    def _close(self) -> None:
        if self._handle is not None:
            handle, self._handle = self._handle, None
            handle.close()


async def sheet_async(make: Callable[[Reply], _fk.Window], *, parent: _fk.WindowRef | None = None) -> Any:
    """Shows the window `make(reply)` builds as a sheet and waits for its
    answer: what its buttons `reply.send(...)`, or None if it was cancelled or
    closed another way. Cancelling the task closes the sheet. As with
    `sheet`, the signals `make` creates belong to the sheet."""
    fut = _answer()
    reply = Reply(fut)
    reply._handle = _fk.sheet(lambda: make(reply), parent=parent, on_close=lambda: _settle(fut, None))
    try:
        return await fut
    finally:
        reply._close()
