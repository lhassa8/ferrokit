"""{{display}}: a native Mac app made with Ferrokit.

`ferrokit run` runs it; `ferrokit check` runs its self-checks (below, under
`CHECK=all`); `ferrokit bundle` makes `dist/{{display}}.app`.
"""
import os
from dataclasses import dataclass, field
from itertools import count

import ferrokit as fk

ADD = "add-task"
_ids = count(1)


@dataclass
class Task:
    title: str
    done: fk.Signal[bool] = field(default_factory=lambda: fk.Signal(False))
    id: int = field(default_factory=lambda: next(_ids))


tasks = fk.Signal([Task("Read the guide"), Task("Make something")])
draft = fk.Signal("")


def add() -> None:
    title = draft.get().strip()
    if title:
        tasks.set([*tasks.get(), Task(title)])
        draft.set("")


def summary() -> str:
    all_tasks = tasks.get()
    done = sum(t.done.get() for t in all_tasks)
    return f"{done} of {len(all_tasks)} done"


def content() -> fk.View:
    return fk.vstack(
        fk.hstack(
            fk.text_field(draft, "New task", on_submit=add).accessibility_label("New task"),
            fk.button("Add", add),
        ),
        fk.scroll(fk.for_each(tasks.get, lambda t: fk.checkbox(t.title, t.done), key=lambda t: t.id)).fill_height(),
        fk.text(summary),
    ).padding(12).on_command(ADD, add)


def main() -> None:
    app = fk.App("{{display}}")
    app.menu("Task", [fk.menu_command("Add Task", ADD, key="t")])
    app.window(fk.Window("{{display}}", size=(480, 360), view=content()))
    app.run(on_launch=self_checks if os.environ.get("CHECK") == "all" else None)


# ---- self-checks: `ferrokit check` runs these (CHECK=all) ----

def self_checks() -> None:
    from ferrokit import testing

    # Views update after the callback that changed a signal returns: act
    # in one step, look in the next.
    def act() -> None:
        problems = testing.ax_audit()
        testing.check("accessibility", not problems, str(problems))
        draft.set("Ship it")
        fk.perform(ADD)
        fk.later(look)

    def look() -> None:
        titles = [t.title for t in tasks.get()]
        testing.check("add-task", titles[-1] == "Ship it" and draft.get() == "", str(titles))
        testing.check("add-task-shown", testing.exists("Ship it"), "a checkbox shows the new task")
        tasks.get()[0].done.set(True)
        fk.later(counted)

    def counted() -> None:
        testing.check("summary", testing.exists("1 of 3 done"), summary())
        testing.finish()

    fk.later(act)
