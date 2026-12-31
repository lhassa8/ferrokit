"""Habits, a habit tracker built to sit next to Apple's apps: a sidebar in
the system material, today's habits as cards with a progress ring, each
habit's streaks and a calendar of its history, insights charts, a sheet for
new habits, daily reminders, a menu-bar panel and a printable report.
Everything is stored in the app's user defaults. The port of the Rust
`habits` example (its demo mode isn't ported).

    python -m ferrokit.examples.habits             # the app
    CHECK=all python -m ferrokit.examples.habits   # self-checks (on a fresh sample), then quits
    SOAK=30 python -m ferrokit.examples.habits     # 30 minutes of random use (a soak test), then quits
"""
from __future__ import annotations

import datetime as dt
import os
import time
from collections.abc import Callable
from dataclasses import dataclass, replace

import ferrokit as fk
from ferrokit import testing as t

PALETTE = ["green", "orange", "blue", "purple", "indigo", "pink", "teal", "red"]
SYMBOLS = ["figure.walk", "book.fill", "drop.fill", "brain.head.profile", "bed.double.fill",
           "dumbbell.fill", "leaf.fill", "pencil", "music.note", "sun.max.fill"]
# What VoiceOver reads for each of SYMBOLS.
SYMBOL_NAMES = ["Walking", "Book", "Water", "Mind", "Bed", "Weights", "Leaf", "Pencil", "Music", "Sun"]

NEW_HABIT = "new-habit"
PRINT_REPORT = "print-report"
EXPORT_REPORT = "export-report"
WEEKS = 26
EPOCH = dt.date(1970, 1, 1)


@dataclass(frozen=True)
class Habit:
    id: int
    name: str
    symbol: str
    color: int  # index into PALETTE
    reminder: tuple[int, int] | None = None  # a daily reminder, (hour, minute)

    @property
    def tint(self) -> str:
        return PALETTE[self.color % len(PALETTE)]


# ---- days: local days since 1970 ----

def today_number() -> int:
    return (dt.date.today() - EPOCH).days


def date_of(day: int) -> dt.date:
    return EPOCH + dt.timedelta(days=day)


def weekday(day: int) -> int:
    """0 for Monday."""
    return date_of(day).weekday()


def first_shown(today: int) -> int:
    """The first day (a Monday) the history calendar shows."""
    return today - weekday(today) - (WEEKS - 1) * 7


def days(n: int) -> str:
    return f"{n} day" if n == 1 else f"{n} days"


def streak_line(n: int) -> str:
    """A card's streak line: "12 days", or an invitation with none going."""
    return "Start a streak today" if n == 0 else days(n)


def percent(x: float) -> str:
    return f"{round(x * 100)}%"


def long_date(d: dt.date) -> str:
    return f"{d:%A}, {d:%B} {d.day}"


# ---- the state: habits and the days each was done ----

class Tracker:
    def __init__(self, habits: list[Habit], done: frozenset[tuple[int, int]]) -> None:
        self.habits: fk.Signal[list[Habit]] = fk.Signal(habits)
        # (habit, day) for every day a habit was done.
        self.done: fk.Signal[frozenset[tuple[int, int]]] = fk.Signal(done)
        # "today", "insights" or "habit:<id>".
        self.page: fk.Signal[str] = fk.Signal("today")
        self.today: fk.Signal[int] = fk.Signal(today_number())

    def habit(self, id: int) -> Habit | None:
        return next((h for h in self.habits.get() if h.id == id), None)

    def is_done(self, id: int, day: int) -> bool:
        return (id, day) in self.done.get()

    def toggle(self, id: int, day: int) -> None:
        self.done.update(lambda d: d - {(id, day)} if (id, day) in d else d | {(id, day)})

    def done_today(self) -> int:
        today = self.today.get()
        return sum(1 for h in self.habits.get() if self.is_done(h.id, today))

    def streak(self, id: int) -> int:
        """Days in a row up to today (or yesterday, while today is still open)."""
        today = self.today.get()
        day = today if self.is_done(id, today) else today - 1
        n = 0
        while self.is_done(id, day):
            n, day = n + 1, day - 1
        return n

    def best_streak(self, id: int) -> int:
        best = run = 0
        last = None
        for day in sorted(d for h, d in self.done.get() if h == id):
            run = run + 1 if last is not None and day == last + 1 else 1
            best, last = max(best, run), day
        return best

    def rate(self, id: int, n: int) -> float:
        """The share of the last `n` days (today included) it was done."""
        today = self.today.get()
        return sum(1 for d in range(today - n + 1, today + 1) if self.is_done(id, d)) / n

    def add(self, name: str, symbol: str, color: int) -> int:
        id = max((h.id for h in self.habits.peek()), default=0) + 1
        self.habits.update(lambda hs: [*hs, Habit(id, name.strip(), symbol, color)])
        return id

    def delete(self, id: int) -> None:
        self.habits.update(lambda hs: [h for h in hs if h.id != id])
        self.done.update(lambda d: frozenset(x for x in d if x[0] != id))
        fk.cancel_notification(f"habit-{id}")
        if self.page.peek() == f"habit:{id}":
            self.page.set("today")

    def set_reminder(self, id: int, at: tuple[int, int] | None) -> None:
        """Turns a habit's daily reminder on or off (and posts or cancels it)."""
        self.habits.update(lambda hs: [replace(h, reminder=at) if h.id == id else h for h in hs])
        h = self.habit(id)
        if h is None:
            return
        if at is None:
            fk.cancel_notification(f"habit-{id}")
        else:
            fk.notify(h.name, body="Time for today's habit.", sound=True, id=f"habit-{id}", daily_at=at,
                      on_click=lambda: self.page.set(f"habit:{id}"))


# ---- storage: one line per habit and per day done ----

def save(habits: list[Habit], done: frozenset[tuple[int, int]]) -> str:
    out = []
    for h in habits:
        at = f"{h.reminder[0]:02}:{h.reminder[1]:02}" if h.reminder else "-"
        name = h.name.replace("\t", " ").replace("\n", " ")
        out.append(f"h\t{h.id}\t{h.color}\t{h.symbol}\t{at}\t{name}\n")
    out += [f"d\t{id}\t{day}\n" for id, day in sorted(done)]
    return "".join(out)


def load(text: str) -> tuple[list[Habit], frozenset[tuple[int, int]]]:
    habits, done = [], set()
    for line in text.split("\n"):  # (splitlines would also end one at a name's U+2028)
        f = line.split("\t")
        try:
            if f[0] == "h" and len(f) == 6:
                at = tuple(int(x) for x in f[4].split(":")) if ":" in f[4] else None
                habits.append(Habit(int(f[1]), f[5], f[3], int(f[2]), at))  # type: ignore[arg-type]
            elif f[0] == "d" and len(f) == 3:
                done.add((int(f[1]), int(f[2])))
        except ValueError:
            pass
    return habits, frozenset(done)


def sample(today: int) -> tuple[list[Habit], frozenset[tuple[int, int]]]:
    """Five habits with four months of history, from a fixed seed: a first
    launch that looks lived in."""
    habits = [
        Habit(1, "Walk 8,000 steps", "figure.walk", 0),
        Habit(2, "Read 20 pages", "book.fill", 1, (21, 0)),
        Habit(3, "Drink water", "drop.fill", 2),
        Habit(4, "Meditate", "brain.head.profile", 3),
        Habit(5, "In bed by 23:00", "bed.double.fill", 4),
    ]
    odds = [85, 70, 90, 50, 60]
    seed = 0x9E3779B97F4A7C15
    mask = (1 << 64) - 1
    done = set()
    for day in range(today - 120, today):
        for h, p in zip(habits, odds):
            seed ^= (seed << 13) & mask
            seed ^= seed >> 7
            seed ^= (seed << 17) & mask
            if seed % 100 < p:
                done.add((h.id, day))
    # Current streaks: walking 12 days (today too), reading 5; walking and
    # water done today.
    done |= {(1, d) for d in range(today - 11, today)} | {(2, d) for d in range(today - 5, today)}
    done -= {(1, today - 12), (2, today - 6)}
    done |= {(1, today), (3, today)}
    return habits, frozenset(done)


# ---- small pieces ----

def badge(symbol: str, tint: str, size: float) -> fk.View:
    """A habit's symbol in a circle of its colour."""
    def draw(p: fk.Painter) -> None:
        p.fill_circle(p.width / 2, p.height / 2, min(p.width, p.height) / 2, (tint, 0.18))
    return fk.zstack(
        fk.canvas(draw, min_size=(size, size)),
        fk.image(symbol, size=size * 0.45, color=tint),
    ).frame(size, size)


def card(content: fk.View) -> fk.View:
    """A card as AppKit's grouped boxes draw them: the system's fill for
    grouped content, rounded, no border or shadow."""
    return content.padding(16).background("quaternary_fill").corner_radius(12)


def ring(done: Callable[[], float], tint: str, size: float) -> fk.View:
    """A ring `done()` full, in `tint`, with the percentage inside."""
    def draw(p: fk.Painter) -> None:
        cx, cy = p.width / 2, p.height / 2
        width = size * 0.11
        r = min(cx, cy) - width / 2 - 1
        f = max(0.0, min(1.0, done()))
        p.stroke_circle(cx, cy, r, (tint, 0.18), width)
        p.stroke_arc(cx, cy, r, 0, 360 * f, tint, width)
        p.text(cx, cy - size * 0.11, percent(f), size=size * 0.18, align="center", bold=True)
    return fk.canvas(draw, description=lambda: f"{percent(done())} done today", min_size=(size, size))


def week_dots(tr: Tracker, id: int, tint: str) -> fk.View:
    """The last seven days as dots under their weekday letters."""
    def draw(p: fk.Painter) -> None:
        today = tr.today.get()
        for i in range(7):
            day = today - 6 + i
            x = 9 + i * 20
            p.text(x, 0, f"{date_of(day):%a}"[0], size=10, color="primary" if day == today else "tertiary", align="center")
            if tr.is_done(id, day):
                p.fill_circle(x, 25, 6, tint)
            else:
                p.stroke_circle(x, 25, 5.5, "quaternary", 1.5)

    def described() -> str:
        today = tr.today.get()
        return f"Done {sum(1 for d in range(today - 6, today + 1) if tr.is_done(id, d))} of the last 7 days"
    return fk.canvas(draw, description=described, min_size=(140, 34)).frame(140, 34)


def check_mark(tr: Tracker, id: int, tint: str) -> fk.View:
    """A round check: filled with a tick when done."""
    def draw(p: fk.Painter) -> None:
        cx, cy = p.width / 2, p.height / 2
        if tr.is_done(id, tr.today.get()):
            p.fill_circle(cx, cy, 13, tint)
            p.polyline([(cx - 5.5, cy + 0.5), (cx - 1.5, cy + 4.5), (cx + 6, cy - 4.5)], (1.0, 1.0, 1.0), 2.5)
        else:
            p.stroke_circle(cx, cy, 12, "tertiary", 2)
    return fk.canvas(draw, description=lambda: "Done" if tr.is_done(id, tr.today.get()) else "Not done",
                     min_size=(30, 30)).frame(30, 30)


def flame(line: Callable[[], str], font: str = "caption") -> fk.View:
    return fk.hstack(fk.image("flame.fill", size=11 if font == "caption" else None, color="orange"),
                     fk.text(line, font=font, color="secondary" if font == "caption" else None), spacing=4)


# ---- today ----

def habit_card(tr: Tracker, h: Habit) -> fk.View:
    id, tint = h.id, h.tint

    def name() -> str:
        habit = tr.habit(id)
        return habit.name if habit else ""
    return (
        fk.hstack(
            badge(h.symbol, tint, 44),
            fk.vstack(fk.text(name, font="headline"), flame(lambda: streak_line(tr.streak(id))), spacing=3, align="start"),
            fk.spacer(),
            week_dots(tr, id, tint),
            check_mark(tr, id, tint),
            spacing=14,
        )
        .padding(14)
        .background(lambda: (tint, 0.14) if tr.is_done(id, tr.today.get()) else "quaternary_fill")
        .corner_radius(12)
        .hover_highlight("quaternary")
        .on_click(lambda: fk.animated(lambda: tr.toggle(id, tr.today.peek())))
        # VoiceOver reads the card's text, then whether it's done.
        .accessibility_value(lambda: "Done" if tr.is_done(id, tr.today.get()) else "Not done")
        .transition("slide:below")
        .fill_width()
    )


def best_now(tr: Tracker) -> str:
    """"Longest going: Walk, 12 days"."""
    best = max(((tr.streak(h.id), h.name) for h in tr.habits.get()), default=(0, ""), key=lambda x: x[0])
    return f"Longest going: {best[1]}, {days(best[0])}" if best[0] > 0 else "No streaks yet"


def today_view(tr: Tracker) -> fk.View:
    total = lambda: len(tr.habits.get())  # noqa: E731

    def left() -> str:
        n = total() - tr.done_today()
        return "Everything done. See you tomorrow." if n <= 0 else f"{n} habit{'s' if n > 1 else ''} to go today"
    summary = card(fk.hstack(
        ring(lambda: tr.done_today() / total() if total() else 0.0, "green", 116).frame(116, 116),
        fk.vstack(
            fk.text(lambda: f"{tr.done_today()} of {total()} done", font="title2 bold"),
            fk.text(left, color="secondary"),
            flame(lambda: best_now(tr), font="callout"),
            spacing=6, align="start",
        ),
        fk.spacer(),
        spacing=24,
    )).fill_width()
    return fk.scroll(fk.vstack(
        fk.vstack(fk.text(lambda: long_date(date_of(tr.today.get())), font="large_title bold"),
                  fk.text("Today", font="title3", color="secondary"), spacing=2, align="start"),
        summary,
        fk.vstack(fk.for_each(lambda: tr.habits.get(), lambda h: habit_card(tr, h), key=lambda h: h.id), spacing=10).fill_width(),
        spacing=20, align="start",
    ).padding(28))


# ---- a habit ----

def stat(title: str, value: Callable[[], str], tint: str) -> fk.View:
    return card(fk.vstack(fk.text(title, font="caption", color="secondary"),
                          fk.text(value, font="title bold", color=tint), spacing=4, align="start")).fill_width()


CELL, GAP, LEFT, TOP = 15.0, 4.0, 30.0, 18.0


def calendar(tr: Tracker, id: int, tint: str) -> fk.View:
    """Six months of days, a column per week, in the habit's colour; a click
    changes a day."""
    def draw(p: fk.Painter) -> None:
        today = tr.today.get()
        first = first_shown(today)
        for row in (0, 2, 4):
            p.text(0, TOP + row * (CELL + GAP), f"{date_of(first + row):%a}", size=10, color="tertiary")
        last_month = ""
        for week in range(WEEKS):
            x = LEFT + week * (CELL + GAP)
            month = f"{date_of(first + week * 7):%b}"
            if month != last_month:
                p.text(x, 0, month, size=10, color="secondary")
                last_month = month
            for wd in range(7):
                day = first + week * 7 + wd
                if day > today:
                    continue
                y = TOP + wd * (CELL + GAP)
                p.fill_rect(x, y, CELL, CELL, tint if tr.is_done(id, day) else ("quaternary", 0.6), radius=4)
                if day == today:
                    p.stroke_rect(x - 1.5, y - 1.5, CELL + 3, CELL + 3, "primary", 1)

    def click(x: float, y: float) -> None:
        col, row = int((x - LEFT) // (CELL + GAP)), int((y - TOP) // (CELL + GAP))
        if not (0 <= col < WEEKS and 0 <= row < 7):
            return
        today = tr.today.peek()
        day = first_shown(today) + col * 7 + row
        if day <= today:
            tr.toggle(id, day)

    def described() -> str:
        h = tr.habit(id)
        return f"{h.name if h else ''}: done {percent(tr.rate(id, 30))} of the last 30 days"
    return fk.canvas(draw, on_click=click, description=described, min_size=(LEFT + WEEKS * (CELL + GAP), TOP + 7 * (CELL + GAP)))


def habit_view(tr: Tracker, id: int) -> fk.View:
    h = fk.untrack(lambda: tr.habit(id))
    if h is None:
        return fk.text("No habit").padding(28)
    tint = h.tint
    remind = fk.Signal(h.reminder is not None)
    hour, minute = h.reminder or (8, 0)
    at = fk.Signal(dt.time(hour, minute))

    def name() -> str:
        habit = tr.habit(id)
        return habit.name if habit else ""

    def subtitle() -> str:
        habit = tr.habit(id)
        if habit is None or habit.reminder is None:
            return "Every day"
        return f"Every day · reminder at {dt.time(*habit.reminder):%-I:%M %p}"

    def by_weekday() -> list[tuple[str, float]]:
        today = tr.today.get()
        out = []
        for wd in range(7):
            ds = [d for d in range(today - 83, today + 1) if weekday(d) == wd]
            out.append((f"{date_of(first_shown(today) + wd):%a}", sum(tr.is_done(id, d) for d in ds) / max(len(ds), 1)))
        return out

    def follow_reminder() -> None:
        # Changes to the reminder settings post or cancel it.
        want = (at.get().hour, at.get().minute) if remind.get() else None
        habit = fk.untrack(lambda: tr.habit(id))
        if habit is not None and habit.reminder != want:
            fk.untrack(lambda: tr.set_reminder(id, want))
    return fk.scroll(fk.vstack(
        fk.hstack(
            badge(h.symbol, tint, 64),
            fk.vstack(fk.text(name, font="large_title bold"), fk.text(subtitle, color="secondary"), spacing=2, align="start"),
            fk.spacer(),
            fk.share_button(lambda: [f"{days(tr.streak(id))} of “{name()}” in a row, in Habits."]).tooltip("Share this streak"),
            fk.button("Delete…", lambda: confirm_delete(tr, id, h.name)),
            spacing=16,
        ),
        fk.hstack(
            stat("Current streak", lambda: days(tr.streak(id)), tint),
            stat("Best streak", lambda: days(tr.best_streak(id)), "primary"),
            stat("Last 30 days", lambda: percent(tr.rate(id, 30)), "primary"),
            spacing=12,
        ).fill_width(),
        card(fk.vstack(
            fk.text("History", font="headline"),
            calendar(tr, id, tint),
            fk.text("Click a day to mark it done or not.", font="caption", color="tertiary"),
            spacing=10, align="start",
        )).fill_width(),
        card(fk.vstack(
            fk.text("By weekday, last 12 weeks", font="headline"),
            fk.bar_chart(by_weekday, value_format="percent", colors=[tint], min_size=(300, 160)),
            spacing=10, align="start",
        )).fill_width(),
        card(fk.hstack(
            fk.image("bell.fill", color="orange"),
            fk.checkbox("Remind me every day at", remind),
            fk.time_picker(at).accessibility_label("Reminder time").disabled(lambda: not remind.get()),
            fk.spacer(),
            spacing=8,
        )).fill_width(),
        fk.watch(follow_reminder),
        spacing=16, align="start",
    ).padding(28))


def confirm_delete(tr: Tracker, id: int, name: str) -> None:
    def answer(i: int) -> None:
        if i == 0:
            fk.animated(lambda: tr.delete(id))
    fk.alert(f"Delete “{name}”?", "Its history is deleted too.", ["Delete", "Cancel"], answer, destructive=0)


# ---- insights ----

def insights(tr: Tracker) -> fk.View:
    def per_day() -> list[tuple[str, list[tuple[float, float]], str]]:
        today = tr.today.get()
        noon = lambda d: (dt.datetime.combine(date_of(d), dt.time(12))).timestamp()  # noqa: E731
        points = [(noon(d), float(sum(tr.is_done(h.id, d) for h in tr.habits.get()))) for d in range(today - 89, today + 1)]
        return [("Done", points, "green")]

    def weekly() -> list[tuple[str, list[float]]]:
        today = tr.today.get()
        monday = today - weekday(today)
        out = []
        for w in range(7, -1, -1):
            start = monday - w * 7
            d = date_of(start)
            out.append((f"{d:%b} {d.day}", [float(sum(1 for x in range(start, start + 7) if x <= today and tr.is_done(h.id, x)))
                                             for h in tr.habits.get()]))
        return out

    def shares() -> list[tuple[str, float]]:
        today = tr.today.get()
        return [(h.name, float(sum(tr.is_done(h.id, d) for d in range(today - 29, today + 1)))) for h in tr.habits.get()]

    def this_week() -> str:
        today = tr.today.get()
        monday = today - weekday(today)
        return str(sum(tr.is_done(h.id, d) for h in tr.habits.get() for d in range(monday, today + 1)))

    def best_day() -> str:
        today = tr.today.get()
        rates = [(sum(sum(tr.is_done(h.id, d) for h in tr.habits.get()) for d in range(today - 83, today + 1) if weekday(d) == wd), wd)
                 for wd in range(7)]
        best = max(rates, key=lambda r: r[0])[1]
        return f"{date_of(first_shown(today) + best):%A}"

    def build() -> fk.View:
        # Rebuilt when habits come or go: the series' names and colours change.
        habits = tr.habits.get()
        names, colors = [h.name for h in habits], [h.tint for h in habits]
        return fk.scroll(fk.vstack(
            fk.text("Insights", font="large_title bold"),
            fk.hstack(
                stat("Done this week", this_week, "green"),
                stat("Best day", best_day, "primary"),
                stat("Longest going", lambda: (best_now(tr).split(": ") + ["–"])[1], "orange"),
                spacing=12,
            ).fill_width(),
            card(fk.vstack(fk.text("Done per day", font="headline"),
                           fk.area_chart(per_day, x_format="date", min_size=(400, 170)), spacing=10, align="start")).fill_width(),
            fk.hstack(
                card(fk.vstack(fk.text("By week", font="headline"),
                               fk.stacked_bar_chart(weekly, series_names=names, colors=colors, min_size=(320, 220)),
                               spacing=10, align="start")).fill_width(),
                card(fk.vstack(fk.text("Last 30 days", font="headline"),
                               fk.pie_chart(shares, donut=True, colors=colors, min_size=(260, 220)),
                               spacing=10, align="start")).fill_width(),
                spacing=12,
            ).fill_width(),
            spacing=16, align="start",
        ).padding(28))
    return fk.dynamic(build)


# ---- the sidebar ----

@dataclass(frozen=True)
class Item:
    """A sidebar item: a page, or a section heading."""
    key: str
    title: str
    symbol: str | None = None
    tint: str | None = None

    def __str__(self) -> str:
        # A sidebar's headings show their own text, not `title`'s.
        return self.title


def row(symbol: str, tint: str, title: str, action: Callable[[], object]) -> fk.View:
    """A clickable row with a symbol (New Habit…)."""
    return (fk.hstack(fk.image(symbol, size=14, color=tint).frame(20, 20), fk.text(title), fk.spacer(), spacing=8)
            .padding(7).corner_radius(7).hover_highlight("quaternary").on_click(action))


def sidebar_view(tr: Tracker) -> fk.View:
    """AppKit's own sidebar (arrow keys, type-select, the system's
    selection), with each habit's symbol in its colour."""
    selected: fk.Signal[str | None] = fk.Signal(fk.untrack(lambda: tr.page.get()))

    def sections() -> list[fk.Node]:
        habits = [Item(f"habit:{h.id}", h.name, h.symbol, h.tint) for h in tr.habits.get()]
        return [
            fk.node(Item("overview", "Overview"), [Item("today", "Today", "checkmark.circle.fill", "green"),
                                                   Item("insights", "Insights", "chart.bar.fill", "blue")]),
            fk.node(Item("habits", "Habits"), habits),
        ]

    # The selection and the page follow each other.
    def to_page() -> None:
        key = selected.get()
        if key and key not in ("overview", "habits") and fk.untrack(lambda: tr.page.get()) != key:
            fk.untrack(lambda: fk.animated(lambda: tr.page.set(key)))

    def to_selection() -> None:
        key = tr.page.get()
        if fk.untrack(lambda: selected.get()) != key:
            fk.untrack(lambda: selected.set(key))
    return fk.vstack(
        fk.sidebar(sections, lambda i: i.title, key=lambda i: i.key, selection=selected,
                   icon=lambda i: i.symbol, icon_color=lambda i: i.tint),
        row("plus.circle", "secondary", "New Habit…", lambda: new_habit(tr)).padding(8),
        fk.watch(to_page),
        fk.watch(to_selection),
        spacing=0,
    )


# ---- new habit ----

SHEET: list[fk.SheetHandle] = []


def new_habit(tr: Tracker) -> None:
    """The New Habit sheet: a name, a symbol and a colour."""
    w = fk.focused_window() or next((w for w in fk.windows() if w.title == "Habits"), None)
    if w is None:
        return

    def close() -> None:
        while SHEET:
            SHEET.pop().close()

    def build() -> fk.Window:
        # The sheet's signals are made in its builder: freed when it closes.
        name = fk.Signal("")
        symbol = fk.Signal(0)
        color = fk.Signal(0)

        def symbol_pick(i: int, s: str) -> fk.View:
            def draw(p: fk.Painter) -> None:
                c = (PALETTE[color.get()], 0.25) if symbol.get() == i else ("quaternary", 0.5)
                p.fill_circle(p.width / 2, p.height / 2, 17, c)
            return (fk.zstack(fk.canvas(draw, min_size=(36, 36)), fk.image(s, size=15, color="secondary"))
                    .frame(36, 36).on_click(lambda: symbol.set(i)).accessibility_label(SYMBOL_NAMES[i])
                    .accessibility_value(lambda: "Selected" if symbol.get() == i else ""))

        def color_pick(i: int, c: str) -> fk.View:
            def draw(p: fk.Painter) -> None:
                cx, cy = p.width / 2, p.height / 2
                p.fill_circle(cx, cy, 10, c)
                if color.get() == i:
                    p.stroke_circle(cx, cy, 13.5, c, 2)
            # A button to VoiceOver, like the symbols (a canvas's own click is an image's).
            return (fk.canvas(draw, min_size=(30, 30)).frame(30, 30).on_click(lambda: color.set(i))
                    .accessibility_label(c.capitalize()).accessibility_value(lambda: "Selected" if color.get() == i else ""))

        def add() -> None:
            id = tr.add(name.peek(), SYMBOLS[symbol.peek()], color.peek())
            fk.animated(lambda: tr.page.set(f"habit:{id}"))
            close()
        content = fk.vstack(
            fk.text("New Habit", font="title2 bold"),
            fk.text_field(name, "Name, like “Stretch for 10 minutes”").accessibility_label("Name"),
            fk.text("Symbol", font="caption", color="secondary"),
            fk.hstack([symbol_pick(i, s) for i, s in enumerate(SYMBOLS)], spacing=4),
            fk.text("Colour", font="caption", color="secondary"),
            fk.hstack([color_pick(i, c) for i, c in enumerate(PALETTE)], spacing=4),
            fk.hstack(fk.spacer(), fk.button("Cancel", close),
                      fk.button("Add", add, default=True, disabled=lambda: not name.get().strip()), spacing=8),
            spacing=10, align="start",
        ).padding(20)
        return fk.Window("New Habit", (440, 262), content)
    SHEET.append(fk.sheet(build, parent=w))


# ---- the report ----

def report(tr: Tracker) -> fk.View:
    """What Print and Export as PDF make: each habit's numbers and month."""
    today = fk.untrack(lambda: tr.today.get())

    def month(id: int, tint: str) -> fk.View:
        def draw(p: fk.Painter) -> None:
            for i in range(30):
                p.fill_rect(i * 15, 0, 12, 12, tint if tr.is_done(id, today - 29 + i) else "quaternary", radius=3)
        return fk.canvas(draw, min_size=(450, 12)).frame(450, 12)

    rows = []
    for h in fk.untrack(lambda: tr.habits.get()):
        line = fk.untrack(lambda: f"Streak {days(tr.streak(h.id))} · best {days(tr.best_streak(h.id))} · {percent(tr.rate(h.id, 30))} of 30 days")
        rows.append(card(fk.vstack(
            fk.hstack(fk.image(h.symbol, color=h.tint), fk.text(h.name, font="headline"), fk.spacer(),
                      fk.text(line, font="caption", color="secondary"), spacing=8),
            month(h.id, h.tint),
            spacing=8, align="start",
        )))
    d = dt.date.today()
    return fk.vstack(
        fk.text("Habits", font="large_title bold"),
        fk.text(f"The 30 days to {d:%B} {d.day}, {d.year}", color="secondary"),
        fk.vstack(rows, spacing=10),
        spacing=12, align="start",
    ).padding(8)


def print_report(tr: Tracker) -> None:
    w = fk.focused_window()
    if w is not None:
        fk.print_view(w, "Habits report", report(tr))


def export_report(tr: Tracker) -> None:
    w = fk.focused_window()
    if w is None:
        return

    def done(path: str | None) -> None:
        if path:
            try:
                fk.save_pdf(report(tr), path)
            except OSError as e:
                print(f"Couldn't save the report: {e}")
    fk.save_panel("Habits report.pdf", done, window=w)


# ---- the menu bar panel ----

def menu_panel(tr: Tracker) -> fk.View:
    def row(h: Habit) -> fk.View:
        id, tint = h.id, h.tint

        def name() -> str:
            habit = tr.habit(id)
            return habit.name if habit else ""
        return (fk.hstack(fk.image(h.symbol, color=tint).frame(20, 20), fk.text(name), fk.spacer(), check_mark(tr, id, tint), spacing=8)
                .padding(4).hover_highlight("quaternary").corner_radius(6)
                .on_click(lambda: tr.toggle(id, tr.today.peek())))
    return fk.vstack(
        fk.hstack(fk.text("Today", font="headline"), fk.spacer(),
                  fk.text(lambda: f"{tr.done_today()} of {len(tr.habits.get())}", color="secondary")),
        fk.vstack(fk.for_each(lambda: tr.habits.get(), row, key=lambda h: h.id), spacing=2),
        spacing=8,
    ).padding(14).width(280)


# ---- the app ----

def after(ms: int, f: Callable[[], object]) -> None:
    fk.spawn(lambda: time.sleep(ms / 1000), lambda _: f())


def watch_day(today: fk.Signal[int]) -> None:
    """Moves `today` on once a minute when the date changes."""
    def tick() -> None:
        if today.peek() != today_number():
            today.set(today_number())
        watch_day(today)
    after(60_000, tick)


CHECK = os.environ.get("CHECK", "") == "all"
SOAK = "SOAK" in os.environ
# The checks and soaks start from the sample, under their own keys.
data = fk.stored("habits.check" if CHECK else "habits.soak" if SOAK else "habits", "")
_text = data.peek()
tracker = Tracker(*(load(_text) if _text and not CHECK and not SOAK else sample(today_number())))
if CHECK or SOAK:
    t.hold_notifications()


def page_view() -> fk.View:
    page = tracker.page.get()
    if page == "insights":
        return insights(tracker).transition("fade")
    if page.startswith("habit:"):
        return habit_view(tracker, int(page.split(":")[1])).transition("fade")
    return today_view(tracker).transition("fade")


content = fk.split(
    sidebar_view(tracker).material("sidebar"),
    fk.dynamic(page_view),
    # Saved on every change.
    fk.watch(lambda: data.set(save(tracker.habits.get(), tracker.done.get()))),
    position=230,
)


def go(page: str) -> Callable[[], None]:
    return lambda: fk.animated(lambda: tracker.page.set(page))


app = (
    fk.App("Habits")
    .window(
        fk.Window("Habits", (1060, 760), content)
        .full_size_content()
        .toolbar([fk.toolbar_command("new", "New Habit", "plus", NEW_HABIT),
                  fk.toolbar_command("print", "Print", "printer", PRINT_REPORT)], style="unified")
        .on_command(NEW_HABIT, lambda: new_habit(tracker))
        .on_command(PRINT_REPORT, lambda: print_report(tracker))
        .on_command(EXPORT_REPORT, lambda: export_report(tracker))
        .remember_frame("habits")
    )
    .menu("File", [
        fk.menu_command("New Habit…", NEW_HABIT, key="n"),
        fk.menu_separator(),
        fk.menu_command("Export Report as PDF…", EXPORT_REPORT, key="E"),
        fk.menu_command("Print Report…", PRINT_REPORT, key="p"),
    ])
    .menu("View", [fk.menu_item("Today", go("today"), key="1"), fk.menu_item("Insights", go("insights"), key="2")])
    .menu_bar_extra(fk.MenuBarExtra(
        "checkmark.circle",
        title=lambda: f"{tracker.done_today()}/{len(tracker.habits.get())}",
        accessibility_label="Habits done today",
        panel=menu_panel(tracker),
    ))
)


# ---- self-checks ----

def snap(name: str) -> None:
    d = os.environ.get("SNAP")
    if d:
        t.snapshot(f"{d}/habits-{name}")


def arc(prefix: str) -> str | None:
    """The progress ring's arc, as drawn."""
    for _, ops in t.canvases(prefix):
        return next((o for o in ops if o.startswith("stroke arc")), None)
    return None


def checks() -> None:
    w = next(w for w in fk.windows() if w.title == "Habits")
    tr = tracker
    problems = t.ax_audit(window=w)
    t.check("accessibility", not problems, f"{problems}")
    shown = t.labels(window=w)
    date = long_date(dt.date.today())
    t.check("today-header", date in shown and "2 of 5 done" in shown, f"{date!r} and '2 of 5 done' in {shown[:12]}")
    names = [e["name"] for e in t.ax_elements(window=w)]
    t.check("sidebar-headings", "Overview" in names and "Habits" in names and not any("Item(" in n for n in names),
            f"{[n for n in names if 'Overview' in n or 'Item(' in n][:3]}")
    a = arc("40%")
    t.check("progress-ring", a is not None and " 0-144 " in a, f"{a!r} (0-144 degrees: 2 of 5)")
    walk, best, read = fk.untrack(lambda: (tr.streak(1), tr.best_streak(1), tr.streak(2)))
    t.check("streaks", "12 days" in shown and "5 days" in shown and walk == 12 and best >= 12, f"walk {walk} (best {best}), read {read}")
    snap("today")
    # Clicking a card marks it done: the summary, ring, card colour and storage follow.
    today = tr.today.peek()
    clicked = t.click_view("Read 20 pages", starts_with=True, window=w)

    def marked() -> None:
        shown = t.labels(window=w)
        a = arc("60%")
        saved = data.peek()
        done = fk.untrack(lambda: tr.is_done(2, today))
        t.check("mark-done", clicked and done and "3 of 5 done" in shown and a is not None and " 0-216 " in a
                and f"d\t2\t{today}\n" in saved, f"card clicked {clicked}; done {done}; ring {a!r}; saved {f'd	2	{today}' in saved}")
        habits, done_days = load(saved)
        t.check("storage-round-trip", habits == tr.habits.peek() and done_days == tr.done.peek(),
                f"{len(habits)} habits, {len(done_days)} days")
        # The menu bar title and panel.
        title = (t.menu_bar_titles() or [""])[0]
        t.menu_bar_click()

        def panel() -> None:
            inside = [s for s, _ in t.menu_bar_panel_labels()]
            t.check("menu-bar", title == " 3/5" and t.menu_bar_panel_shown() and "Meditate" in inside and "3 of 5" in inside,
                    f"title {title!r}; panel {inside}")
            t.menu_bar_close()
            habit_phase(w)
        after(400, panel)
    after(400, marked)


def habit_phase(w: fk.WindowRef) -> None:
    tr = tracker
    # The sidebar is AppKit's: select the row as a click (or arrow key) would.
    selected = t.outline_select("Walk 8,000 steps", window=w)
    tint = t.outline_icon_color("Walk 8,000 steps", window=w)
    t.check("sidebar", selected and tint == "Green", f"row selected {selected}; icon tint {tint!r}")

    def shown() -> None:
        page = tr.page.peek()
        labels = t.labels(window=w)
        stats = all(s in labels for s in ["Current streak", "Best streak", "Last 30 days", "12 days"])
        t.check("habit-page", page == "habit:1" and stats, f"page {page}; stats {stats}")
        snap("habit")
        today = tr.today.peek()
        first = first_shown(today)
        done_shown = sum(1 for d in range(first, today + 1) if fk.untrack(lambda: tr.is_done(1, d)))
        cal = t.canvases("Walk 8,000 steps: done", window=w)
        fills = sum(1 for o in (cal[0][1] if cal else []) if o.startswith("fill rect") and o.endswith("Green"))
        t.check("calendar", fills == done_shown and fills > 50, f"{fills} green days drawn, {done_shown} done since {first}")
        # A click on a day two weeks ago changes it.
        day = today - 14
        col, row = (day - first) // 7, (day - first) % 7
        was = fk.untrack(lambda: tr.is_done(1, day))
        hit = bool(cal) and t.canvas_click("Walk 8,000 steps: done", 30 + col * 19 + 7, 18 + row * 19 + 7, window=w)
        now = fk.untrack(lambda: tr.is_done(1, day))
        t.check("calendar-click", hit and now != was, f"clicked {hit}; {was} → {now}")
        # The reminder.
        t.press("Remind me every day at", window=w)

        def reminded() -> None:
            sent = t.sent_notifications()
            n = next((n for n in sent if n["id"] == "habit-1"), None)
            h = tr.habit(1)
            t.check("reminder", n is not None and n["daily"] == (8, 0) and n["title"] == "Walk 8,000 steps"
                    and h is not None and h.reminder == (8, 0), f"{sent}")
            # A time with minutes, picked as the user does: the reminder moves to it.
            picked = t.set_time(7, 45, window=w)

            def moved() -> None:
                n = next((n for n in t.sent_notifications() if n["id"] == "habit-1"), None)
                h = tr.habit(1)
                t.check("reminder-minutes", picked and n is not None and n["daily"] == (7, 45) and h is not None and h.reminder == (7, 45),
                        f"picker {picked}; notification {n}")
                fk.untrack(lambda: tr.set_reminder(1, None))
                left = [n for n in t.sent_notifications() if n["id"] == "habit-1"]
                t.check("reminder-off", not left, f"{t.sent_notifications()}")
                new_phase(w)
            after(150, moved)
        after(200, reminded)
    after(500, shown)


def new_phase(w: fk.WindowRef) -> None:
    tr = tracker
    fk.perform(NEW_HABIT, window=w)

    def opened() -> None:
        s = t.sheet_window(window=w)
        if s is not None:
            t.edit("Name", "Stretch", window=s)

        def typed() -> None:
            if s is not None:
                snap("new-habit")
            enabled = s is not None and t.is_enabled("Add", window=s)
            if s is not None:
                t.press("Add", window=s)

            def added() -> None:
                habits = tr.habits.peek()
                last = habits[-1] if habits else None
                page = tr.page.peek()
                t.check("new-habit", enabled and len(habits) == 6 and last is not None and last.name == "Stretch"
                        and page == "habit:6" and t.sheet_window(window=w) is None and "Stretch" in t.labels(window=w),
                        f"Add enabled {enabled}; {len(habits)} habits, last {last.name if last else None}; page {page}")
                # The menu bar's panel, built at launch with 5 rows, fits the 6th.
                t.menu_bar_click()

                def grown() -> None:
                    rows = dict(t.menu_bar_panel_labels())
                    t.check("menu-bar-grows", rows.get("Stretch") is True, f"{rows}")
                    t.menu_bar_close()
                    fk.untrack(lambda: tr.delete(6))

                    def deleted() -> None:
                        n = len(tr.habits.peek())
                        t.check("delete-habit", n == 5 and tr.page.peek() == "today", f"{n} habits, page {tr.page.peek()}")
                        insights_phase(w)
                    after(500, deleted)
                after(400, grown)
            after(700, added)
        after(400, typed)
    after(600, opened)


def insights_phase(w: fk.WindowRef) -> None:
    tr = tracker
    tr.page.set("insights")

    def shown() -> None:
        charts = [label for label, _ in t.canvases(window=w) if "chart" in label]
        drawn = [o for _, ops in t.canvases(window=w) for o in ops]
        legend = all(any(f'"{n}"' in o for o in drawn) for n in ["Walk 8,000 steps", "Meditate", "In bed by 23:00"])
        t.check("insights", len(charts) >= 3 and legend, f"charts {charts}; legend {legend}")
        snap("insights")
        # The report as a PDF.
        pdf = fk.pdf_data(report(tr))
        body = t.pdf_text(pdf)
        names = all(n in body for n in ["Walk 8,000 steps", "Read 20 pages", "Drink water", "Meditate", "In bed by 23:00"])
        t.check("report-pdf", pdf.startswith(b"%PDF") and names and "Habits" in body, f"{len(pdf)} bytes; names {names}")
        d = os.environ.get("SNAP")
        if d:
            with open(f"{d}/habits-report.pdf", "wb") as f:
                f.write(pdf)
        sheet_phase(w)
    after(600, shown)


def sheet_phase(w: fk.WindowRef) -> None:
    """The New Habit sheet for VoiceOver: every symbol and colour is a
    button it can name and press."""
    fk.perform(NEW_HABIT, window=w)

    def opened() -> None:
        s = t.sheet_window(window=w)
        buttons = 0 if s is None else sum(1 for e in t.ax_elements(window=s) if e["role"] == "AXButton")
        problems = ["no sheet"] if s is None else t.ax_audit(window=s)
        t.check("new-habit-sheet-ax", buttons == len(SYMBOLS) + len(PALETTE) + 2 and not problems, f"{buttons} buttons; {problems}")
        if s is not None:
            t.press("Cancel", window=s)
        after(400, lambda: transition_phase(w))
    after(600, opened)


def transition_phase(w: fk.WindowRef) -> None:
    """An animated page change back to Today shows every card's text."""
    tr = tracker
    tr.page.set("insights")

    def back() -> None:
        fk.animated(lambda: tr.page.set("today"))
        today = tr.today.peek()

        def tick() -> None:
            # Cards clicked while the page is still fading in.
            for id in (2, 3):
                fk.animated(lambda: tr.toggle(id, today))
        after(100, tick)

        def settled() -> None:
            names = [h.name for h in tr.habits.peek()]
            visible = t.visible_labels(window=w)
            missing = [n for n in names if n not in visible]
            t.check("animated-page-text", not missing, f"not fully shown: {missing}")
            dark_phase(w)
        after(1200, settled)
    after(500, back)


def dark_phase(w: fk.WindowRef) -> None:
    def finish() -> None:
        failures = t.failures()
        t.check("no-failures", not failures, f"{failures}")
        t.finish()
    if not os.environ.get("SNAP"):
        return finish()
    fk.set_appearance("dark")
    tracker.page.set("today")

    def pages(rest: list[str]) -> None:
        if not rest:
            fk.set_appearance("system")
            return finish()
        snap(f"{tracker.page.peek().split(':')[0]}-dark")
        tracker.page.set(rest[0])
        after(600, lambda: pages(rest[1:]))
    after(700, lambda: pages(["habit:1", "insights", "today"]))


# ---- the soak test: what a user does, at random, for a long time ----

def soak() -> None:
    import random

    w = next(w for w in fk.windows() if w.title == "Habits")
    tr = tracker

    def names() -> list[str]:
        return [h.name for h in tr.habits.peek()]

    def toggle_card(r: random.Random) -> None:
        if tr.page.peek() == "today" and names():
            t.click_view(r.choice(names()), prefix=True, window=w)

    def sidebar(r: random.Random) -> None:
        t.outline_select(r.choice(["Today", "Insights", *names()]), window=w)

    def page_shortcut(r: random.Random) -> None:
        t.shortcut(r.choice(["1", "2"]), window=w)

    def calendar_click(r: random.Random) -> None:
        page = tr.page.peek()
        if page.startswith("habit:"):
            h = tr.habit(int(page.split(":")[1]))
            if h is not None:
                t.canvas_click(f"{h.name}: done", 30 + r.randrange(380), 18 + r.randrange(133), window=w)

    def reminder(r: random.Random) -> None:
        if tr.page.peek().startswith("habit:"):
            t.press("Remind me every day at", window=w)

    def new_habit_(r: random.Random) -> None:
        if t.sheet_window(window=w) is not None or len(tr.habits.peek()) >= 9:
            return
        fk.perform(NEW_HABIT, window=w)
        add = r.random() < 0.7
        name = r.choice(["Stretch", "Piano", "Journal", "Run", "Floss"])

        def answer() -> None:
            s = t.sheet_window(window=w)
            if s is None:
                return
            if add:
                t.edit("Name", name, window=s)
            button = "Add" if add else "Cancel"
            # Pressed a turn later; another action may have closed the sheet by then.
            fk.later(lambda: t.exists(button, window=s) and t.press(button, window=s))
        after(300, answer)

    def delete_habit(r: random.Random) -> None:
        habits = tr.habits.peek()
        if len(habits) <= 5 or t.sheet_window(window=w) is not None:
            return
        tr.page.set(f"habit:{habits[-1].id}")

        def ask() -> None:
            # Another action may have left the habit's page in the meantime.
            if t.exists("Delete…", window=w) and t.press("Delete…", window=w):
                after(300, lambda: t.click_sheet_button(r.choice(["Delete", "Delete", "Cancel"]), window=w))
        after(400, ask)

    def resize(r: random.Random) -> None:
        x, y, _, _ = t.window_frame(window=w)
        t.set_window_frame(x, y, 760 + r.randrange(600), 560 + r.randrange(400), window=w)

    def appearance(r: random.Random) -> None:
        if r.random() < 0.3:
            fk.set_appearance(r.choice(["light", "dark", "system"]))

    def menu_bar_panel(r: random.Random) -> None:
        if t.menu_bar_click():
            after(200 + r.randrange(400), t.menu_bar_close)

    def report_pdf(r: random.Random) -> None:
        if r.random() < 0.2:
            assert fk.pdf_data(report(tr)).startswith(b"%PDF"), "the report didn't print"

    tr.page.set("today")
    t.soak({
        "toggle-card": (6, toggle_card),
        "sidebar-click": (4, sidebar),
        "page-shortcut": (2, page_shortcut),
        "calendar-click": (3, calendar_click),
        "reminder": (1, reminder),
        "new-habit": (1, new_habit_),
        "delete-habit": (1, delete_habit),
        "resize": (1, resize),
        "appearance": (1, appearance),
        "menu-bar-panel": (1, menu_bar_panel),
        "report-pdf": (1, report_pdf),
    })


def launched() -> None:
    watch_day(tracker.today)
    if CHECK:
        after(600, checks)
    elif SOAK:
        after(600, soak)


app.run(on_launch=launched)
