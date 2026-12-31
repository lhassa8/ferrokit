"""A plain-text document app: New, Open…, Open Recent, Save, Save As… and
Revert to Saved; the edited dot; a save prompt when closing or quitting with
changes; the documents open at quit come back at the next launch. Each
window is one file. The port of the Rust `notes` example.

    python -m ferrokit.examples.notes             # the app
    CHECK=all python -m ferrokit.examples.notes   # self-checks, then quits
"""
from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
import time
from collections.abc import Callable

import ferrokit as fk
from ferrokit import testing as t


def read(path: str) -> str:
    # newline="": the file keeps its own line endings (Windows ones too).
    with open(path, encoding="utf-8", newline="") as f:  # not UTF-8: refused, no window
        return f.read()


def write(text: str, path: str) -> None:
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(text)


def view(doc: fk.Document) -> fk.View:
    text: fk.Signal[str] = doc.content
    return fk.vstack(
        fk.text_editor(text).accessibility_label("Text"),
        fk.text(lambda: f"{len(text.get().split())} words").padding(6),
        spacing=0,
    )


notes = fk.DocumentType(["txt", "md"], lambda: "", view, read=read, write=write, size=(600, 420))


# ---- self-checks ----

DIR = os.path.join(tempfile.gettempdir(), f"ferrokit-notes-py-{os.getpid()}")


def then(f: Callable[[], object]) -> None:
    """Runs `f` once the run loop has handled pending work (model events,
    teardown, sheet completions)."""
    fk.spawn(lambda: time.sleep(0.15), lambda _: f())


def titles() -> list[str]:
    return [w.title for w in fk.windows()]


def find(title: str) -> fk.WindowRef | None:
    return next((w for w in fk.windows() if w.title == title), None)


def contents(path: str) -> str:
    try:
        return read(path)
    except (OSError, ValueError):
        return ""


def checks() -> None:
    os.makedirs(DIR, exist_ok=True)
    w1 = fk.windows()[0]
    t.check("untitled-at-launch", titles() == ["Untitled"] and not fk.document_edited(w1),
            f"windows {titles()}; edited {fk.document_edited(w1)}")
    menu = t.menu_titles("File")
    # AppKit adds Close All (the ⌥ alternate) after Close.
    t.check("file-menu", menu == ["New", "Open…", "Open Recent", "", "Close", "Close All", "Save", "Save As…", "Revert to Saved"],
            f"{menu}")
    fired = t.shortcut("n", window=w1)
    t.check("new-document", fired and titles() == ["Untitled", "Untitled 2"], f"⌘N → {titles()}")
    problems = t.ax_audit(window=w1)
    t.check("accessibility-audit", not problems, f"{problems}")

    t.type_text("Hello there", window=w1)

    def typed() -> None:
        edited = fk.document_edited(w1) and t.edited_dot(window=w1)
        t.undo(window=w1)

        def undone() -> None:
            back = not fk.document_edited(w1) and not t.edited_dot(window=w1) and t.text_of("Text", window=w1) == ""
            t.check("edited-and-undo", edited and back,
                    f"typing marks it edited (and the dot): {edited}; undoing back to the saved text clears both: {back}")
            save_checks(w1)
        then(undone)
    then(typed)


def save_checks(w1: fk.WindowRef) -> None:
    a = os.path.join(DIR, "a.txt")
    t.type_text("First draft", window=w1)

    def save_as() -> None:
        fk.save_document_as(w1, a)

        def saved() -> None:
            url = t.represented_path(window=w1) or ""
            t.check("save-as", contents(a) == "First draft" and w1.title == "a.txt" and not fk.document_edited(w1)
                    and url.endswith("a.txt"),
                    f"file {contents(a)!r}; title {w1.title!r}; edited {fk.document_edited(w1)}; proxy icon for a.txt: {bool(url)}")
            t.type_text(", revised", window=w1)

            def save() -> None:
                edited = fk.document_edited(w1)
                fk.save_document(w1)
                t.check("save", edited and contents(a) == "First draft, revised" and not fk.document_edited(w1),
                        f"edited {edited} → saved: file {contents(a)!r}")
                t.type_text(" THROW AWAY", window=w1)

                def revert() -> None:
                    fk.revert_document(w1)

                    def reverted() -> None:
                        text = t.text_of("Text", window=w1)
                        t.check("revert", text == "First draft, revised" and not fk.document_edited(w1),
                                f"after revert the editor shows {text!r}; edited {fk.document_edited(w1)}")
                        open_checks(w1, a)
                    then(reverted)
                then(revert)
            then(save)
        then(saved)
    then(save_as)


def open_checks(w1: fk.WindowRef, a: str) -> None:
    before = len(fk.windows())
    again = fk.open_document(a) == w1
    t.check("open-already-open", again and len(fk.windows()) == before,
            f"opening a.txt again brings its window: {again}; windows {before} → {len(fk.windows())}")
    b = os.path.join(DIR, "b.md")
    write("# Notes\nfrom elsewhere", b)
    wb = fk.open_document(b)
    shows = t.text_of("Text", window=wb)
    t.check("open-file", shows == "# Notes\nfrom elsewhere" and find("b.md") is not None,
            f"b.md opens in a window showing {shows!r}")
    bad = os.path.join(DIR, "binary.txt")
    with open(bad, "wb") as f:
        f.write(bytes([0xFF, 0xFE, 0x00, 0x80]))
    try:
        fk.open_document(bad)
        err = None
    except OSError as e:
        err = str(e)
    t.check("open-unreadable", err is not None and find("binary.txt") is None, f"not UTF-8 → {err!r}, no window")

    # Open Recent: rebuilt when the menu opens.
    recent = fk.recent_documents()
    items = t.menu_titles("File", "Open Recent")
    real = os.path.realpath
    t.check("open-recent", recent[:2] == [real(b), real(a)] and items[:2] == ["b.md", "a.txt"] and items[-1] == "Clear Menu",
            f"recents {[os.path.basename(p) for p in recent[:2]]}; menu {items}")
    # An app's own list: one file left out, the order kept, then put back.
    fk.set_recent_documents([a, os.path.join(DIR, "gone.txt")])
    listed = fk.recent_documents()
    fk.set_recent_documents(recent)
    back = fk.recent_documents()
    t.check("set-recent", listed == [real(a)] and back == recent,
            f"set to a.txt and a missing file → {[os.path.basename(p) for p in listed]}; put back: {back == recent}")
    # A folder the user chose, kept for later launches (sandboxed: a
    # security-scoped bookmark).
    fk.remember_access(DIR)
    kept = fk.regain_access(DIR)
    sandboxed = "APP_SANDBOX_CONTAINER_ID" in os.environ
    never = fk.regain_access(os.path.join(DIR, "never-chosen"))
    t.check("folder-access", kept and never != sandboxed,
            f"sandboxed {sandboxed}: kept folder reached {kept}; a folder never kept reached {never}")
    close_checks(w1, a, b)


def close_checks(w1: fk.WindowRef, a: str, b: str) -> None:
    wb = find("b.md")
    assert wb is not None
    t.type_text("\nmore", window=wb)

    def close() -> None:
        t.perform_close(window=wb)
        buttons = t.sheet_buttons(window=wb)
        cancelled = t.click_sheet_button("Cancel", window=wb)

        def kept() -> None:
            still = find("b.md") is not None and fk.document_edited(wb)
            t.check("close-asks-cancel", buttons == ["Cancel", "Don't Save", "Save"] and cancelled and still,
                    f"close with changes → a sheet with {buttons}; Cancel keeps it open and edited: {still}")
            t.perform_close(window=wb)
            pressed = t.click_sheet_button("Don't Save", window=wb)

            def dropped() -> None:
                gone = find("b.md") is None
                t.check("close-dont-save", pressed and gone and contents(b) == "# Notes\nfrom elsewhere",
                        f"Don't Save closes it: {gone}; the file is unchanged: {contents(b)!r}")
                t.type_text("!", window=w1)

                def close_saving() -> None:
                    t.perform_close(window=w1)
                    pressed = t.click_sheet_button("Save", window=w1)

                    def saved() -> None:
                        gone = find("a.txt") is None
                        t.check("close-save", pressed and gone and contents(a) == "First draft, revised!",
                                f"Save writes and closes: file {contents(a)!r}, closed {gone}")
                        quit_check()
                    then(saved)
                then(close_saving)
            then(dropped)
        then(kept)
    then(close)


def quit_check() -> None:
    """Quitting with an edited document asks; Cancel keeps the app running."""
    w2 = find("Untitled 2")
    assert w2 is not None
    t.type_text("unsaved", window=w2)

    def quit() -> None:
        # quit() starts on the next pass; AppKit then waits for the review's
        # answers in a nested run loop, where this runs.
        fk.quit()

        def review() -> None:
            buttons = t.sheet_buttons(window=w2)
            cancelled = t.click_sheet_button("Cancel", window=w2)

            def alive() -> None:
                running = find("Untitled 2") is not None and fk.document_edited(w2)
                t.check("quit-review-cancel", buttons == ["Cancel", "Don't Save", "Save"] and cancelled and running,
                        f"quitting with changes → {buttons}; Cancel: still running with the document edited: {running}")
                restore_check()
                quit_under_sheet_check(w2)
            then(alive)
        then(review)
    then(quit)


def restore_check() -> None:
    """The documents open at quit come back at the next launch, each where
    its window was, when the user keeps windows (a launch argument here, for
    that run only); otherwise an untitled one starts."""
    c, d = os.path.join(DIR, "c.txt"), os.path.join(DIR, "d.txt")
    write("see", c)
    write("dee", d)
    wc = fk.open_document(c)
    fk.open_document(d)
    t.set_window_frame(137, 211, 520, 333, window=wc)  # somewhere it wouldn't open by itself
    t.remember_open_documents()

    def launch(keep: str) -> tuple[str, bool]:
        p = subprocess.run([sys.executable, __file__, "-NSQuitAlwaysKeepsWindows", keep], capture_output=True, text=True,
                           env={**os.environ, "CHECK": "opened"}, timeout=60)
        return p.stdout, p.returncode == 0

    kept, kept_ok = launch("YES")
    closed, closed_ok = launch("NO")

    def line(out: str, prefix: str) -> str:
        return next((x[len(prefix):] for x in out.splitlines() if x.startswith(prefix)), "")
    opened = line(kept, "[opened] ")
    frame = line(kept, "[frame] c.txt ")
    t.check("restore-documents",
            "'c.txt'" in opened and "'d.txt'" in opened and "Untitled" not in opened and frame == "137,211 520x333"
            and line(closed, "[opened] ") == "['Untitled']" and kept_ok and closed_ok,
            f"keeping windows, the next launch opens {opened} with c.txt at {frame!r}; "
            f"not keeping them, {line(closed, '[opened] ')}; both exited cleanly {kept_ok and closed_ok}")


def quit_under_sheet_check(w2: fk.WindowRef) -> None:
    """⌘Q while a document's "save the changes?" sheet is up (from ⌘W):
    nothing is asked twice; after Cancel, a quit asks as usual."""
    t.perform_close(window=w2)

    def quit() -> None:
        fk.quit()

        def cancel() -> None:
            cancelled = t.click_sheet_button("Cancel", window=w2)

            def again() -> None:
                asked_twice = t.sheet_window(window=w2) is not None
                if asked_twice:
                    t.click_sheet_button("Cancel", window=w2)
                fk.quit()

                def asks() -> None:
                    buttons = t.sheet_buttons(window=w2)
                    t.click_sheet_button("Cancel", window=w2)

                    def alive() -> None:
                        running = find("Untitled 2") is not None and fk.document_edited(w2)
                        t.check("quit-under-sheet",
                                cancelled and not asked_twice and buttons == ["Cancel", "Don't Save", "Save"] and running,
                                f"⌘W then quit, Cancel pressed {cancelled}: asked a second time {asked_twice}; "
                                f"a quit afterwards asks {buttons}; still running with the document edited: {running}")
                        shutil.rmtree(DIR, ignore_errors=True)
                        failures = t.failures()
                        t.check("no-failures", not failures, f"{failures}")
                        t.finish()
                    then(alive)
                then(asks)
            then(again)
        then(cancel)
    then(quit)


def opened() -> None:
    """Launched to see what reopens: report the windows, then leave without
    quitting (a quit would remember them again)."""
    def report(_: object) -> None:
        print(f"[opened] {sorted(titles())}")
        for w in fk.windows():
            x, y, width, height = t.window_frame(window=w)
            print(f"[frame] {w.title} {x:.0f},{y:.0f} {width:.0f}x{height:.0f}")
        sys.stdout.flush()
        os._exit(0)
    fk.spawn(lambda: time.sleep(1.5), report)


CHECK = os.environ.get("CHECK", "")
app = fk.App("Notes").documents(notes)
app.run(on_launch=checks if CHECK == "all" else opened if CHECK == "opened" else None)
