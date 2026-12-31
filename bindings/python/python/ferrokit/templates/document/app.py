"""{{display}}: a native Mac document app made with Ferrokit. Each window is
a file: New, Open…, Open Recent, Save, Save As…, Revert to Saved, the edited
dot, and a save prompt on close and quit come from the framework.

`ferrokit run` runs it; `ferrokit check` runs its self-checks (below, under
`CHECK=all`); `ferrokit bundle` makes `dist/{{display}}.app`, registered for
the document types in pyproject.toml's `[[tool.ferrokit.documents]]`.
"""
import os

import ferrokit as fk


def read(path: str) -> str:
    # An exception here (not UTF-8, say) refuses the file: no window opens.
    # newline="": the file keeps its own line endings (Windows ones too).
    with open(path, encoding="utf-8", newline="") as f:
        return f.read()


def write(text: str, path: str) -> None:
    with open(path, "w", encoding="utf-8", newline="") as f:
        f.write(text)


def view(doc: fk.Document) -> fk.View:
    # The document's content is a signal: the editor edits it, and the
    # framework marks the window edited and saves it with `write`.
    text: fk.Signal[str] = doc.content
    return fk.vstack(
        fk.text_editor(text).accessibility_label("Text"),
        fk.text(lambda: f"{len(text.get().split())} words").padding(6),
        spacing=0,
    )


# The extensions here and in pyproject.toml's [[tool.ferrokit.documents]]
# go together: these are what Open… offers, those what the Finder knows.
text_document = fk.DocumentType(["txt", "md"], lambda: "", view, read=read, write=write, size=(640, 480))


def main() -> None:
    app = fk.App("{{display}}").documents(text_document)
    app.run(on_launch=self_checks if os.environ.get("CHECK") == "all" else None)


# ---- self-checks: `ferrokit check` runs these (CHECK=all) ----

def self_checks() -> None:
    import tempfile

    from ferrokit import testing

    path = os.path.join(tempfile.gettempdir(), f"{{module}}-check-{os.getpid()}.txt")
    opened: list[fk.WindowRef] = []

    # Views update after the callback that changed something returns: act
    # in one step, look in the next.
    def first() -> None:
        window = fk.windows()[0]
        testing.check("untitled-window", window.title == "Untitled", window.title)
        problems = testing.ax_audit(window=window)
        testing.check("accessibility", not problems, str(problems))
        write("hello world", path)
        opened.append(fk.open_document(path))
        fk.later(shown)

    def shown() -> None:
        window = opened[0]
        testing.check("open-file", window.title == os.path.basename(path), window.title)
        testing.check("content-shown", testing.text_of("Text", window=window) == "hello world"
                      and testing.exists("2 words", window=window), testing.text_of("Text", window=window))
        testing.edit("Text", "hello brave new world", window=window)
        fk.later(edited)

    def edited() -> None:
        window = opened[0]
        testing.check("edited", fk.document_edited(window) and testing.edited_dot(window=window)
                      and testing.exists("4 words", window=window), f"edited {fk.document_edited(window)}")
        fk.save_document(window)
        fk.later(saved)

    def saved() -> None:
        window = opened[0]
        testing.check("saved", read(path) == "hello brave new world" and not fk.document_edited(window), read(path))
        os.remove(path)
        testing.finish()

    fk.later(first)
