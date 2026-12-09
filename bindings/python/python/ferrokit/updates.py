"""Updates through Sparkle 2: `from ferrokit import updates`.

When the app's bundle holds Sparkle.framework and names a feed (`ferrokit
bundle` puts both in from `[tool.ferrokit.updates]`), the app starts
Sparkle's updater at launch and gets **Check for Updates…** in its app
menu. Sparkle checks the feed on its schedule (it asks the user first),
shows what's new, downloads, checks the update's signature, installs and
relaunches. Run from source, or bundled without updates, there's no Sparkle
and these do nothing (`available()` is False).
"""
from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass
from datetime import datetime, timezone

from ._ferrokit import (_updates_automatic_checks, _updates_automatic_downloads, _updates_available,
                        _updates_can_check, _updates_check, _updates_check_in_background, _updates_last_check,
                        _updates_on_event, _updates_set_automatic_checks, _updates_set_automatic_downloads)

# ---- events ----


@dataclass(frozen=True)
class Found:
    """The feed has a newer version than this one."""
    version: str


@dataclass(frozen=True)
class UpToDate:
    """The check found nothing newer."""


@dataclass(frozen=True)
class ReadyOnQuit:
    """The update is downloaded and checked, and installs when the app quits
    (Sparkle's automatic updates, or the user chose Install on Quit)."""
    version: str


@dataclass(frozen=True)
class Failed:
    """A check or an update failed: the feed couldn't be read, the download
    or its signature was bad, the install failed."""
    message: str


UpdateEvent = Found | UpToDate | ReadyOnQuit | Failed

# ---- the updater ----


def available() -> bool:
    """Whether the app has Sparkle (it was bundled with updates)."""
    return _updates_available()


def check() -> None:
    """Checks for updates as **Check for Updates…** does: Sparkle shows its
    progress and what it finds."""
    _updates_check()


def check_in_background() -> None:
    """Checks without showing anything unless there's an update (as Sparkle's
    scheduled checks do). With automatic checks and downloads both on, an
    update is downloaded and installed when the app quits."""
    _updates_check_in_background()


def can_check() -> bool:
    """Whether a check can start now (there's Sparkle and none is running)."""
    return _updates_can_check()


def automatic_checks() -> bool:
    """Whether Sparkle checks on its schedule (daily by default). Sparkle asks
    the user at the second launch; this is their answer, or what the app set."""
    return _updates_automatic_checks()


def set_automatic_checks(on: bool) -> None:
    """Turns scheduled checks on or off (a setting in the app's Settings)."""
    _updates_set_automatic_checks(on)


def automatic_downloads() -> bool:
    """Whether updates found by scheduled checks download on their own and
    install when the app quits (only while automatic checks are on too)."""
    return _updates_automatic_downloads()


def set_automatic_downloads(on: bool) -> None:
    """Turns automatic downloads on or off."""
    _updates_set_automatic_downloads(on)


def last_check() -> datetime | None:
    """When Sparkle last checked, if it has."""
    seconds = _updates_last_check()
    return None if seconds is None else datetime.fromtimestamp(seconds, timezone.utc)


def on_event(f: Callable[[UpdateEvent], object]) -> None:
    """Calls `f` with what the updater does: `Found(version)`, `UpToDate()`,
    `ReadyOnQuit(version)`, `Failed(message)`. Sparkle shows its own windows
    for checks the user starts; this is for the app's own status (a line in
    Settings) and for checks. If the bundle is set up for updates but Sparkle
    couldn't start, `f` hears that first, as `Failed`."""
    def handle(kind: str, text: str) -> None:
        event: UpdateEvent
        if kind == "found":
            event = Found(text)
        elif kind == "up_to_date":
            event = UpToDate()
        elif kind == "ready_on_quit":
            event = ReadyOnQuit(text)
        else:
            event = Failed(text)
        f(event)
    _updates_on_event(handle)
