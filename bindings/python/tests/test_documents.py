"""What's being typed is part of the document: a table's cell, or a field with
`on_commit`, still being edited when its document is saved, closed or the app
quits (before 0.1.0a9 the text was lost without a question)."""
import pytest

from harness import run_app

SETUP = '''
import json, os, tempfile
import pyarrow as pa
path = os.path.join(tempfile.mkdtemp(), "a.stock")
def read(p):
    with open(p) as f:
        return json.load(f)
def write(content, p):
    with open(p, "w") as f:
        json.dump(content, f)
write({{"owner": "Ada", "items": ["Rope", "Lamp"]}}, path)

def stock(doc):
    owner = fk.Signal("")
    def edited(row, column, text):
        items = list(doc.content.get()["items"])
        items[row] = text
        doc.content.set({{**doc.content.get(), "items": items}})
    def commit():
        # (Only a change: the table's rows are made again for new content.)
        if owner.get() != doc.content.get()["owner"]:
            doc.content.set({{**doc.content.get(), "owner": owner.get()}})
    return fk.vstack(
        fk.button("Add and save", lambda: (doc.content.update(lambda c: {{**c, "items": c["items"] + ["Tent"]}}), fk.save_document(doc.window))),
        fk.text_field(owner, on_commit=commit)
            .accessibility_label("Owner"),
        fk.watch(lambda: owner.set(doc.content.get()["owner"])),
        fk.table(lambda: pa.table({{"item": doc.content.get()["items"]}}),
                 columns=[fk.column("item", editable=True)], on_edit=edited))

kind = fk.DocumentType(["stock"], lambda: {{"owner": "", "items": ["New"]}}, stock, read=read, write=write, size=(360, 300))
view = fk.text("x")
CELL = {cell}

def begin(w, text):
    """Types `text` without finishing the edit."""
    if CELL:
        assert testing.table_edit(0, "item", text, finish=False, window=w)
    else:
        assert testing.focus("Owner", window=w)
        testing.type_text(text, window=w)   # into the field's editor

def steps(run):
    """Runs a generator, a quarter of a second for each step."""
    if next(run, "end") != "end":
        testing.wait_until(0.25, lambda: False, lambda _: steps(run))
'''


@pytest.mark.parametrize("cell", [True, False], ids=["a cell", "a field"])
def test_what_is_being_typed_is_saved_or_asked_about(cell):
    r = run_app(SETUP.format(cell=cell), '''
def run():
    w = fk.open_document(path)
    yield
    begin(w, "saved")
    yield
    clean = not fk.document_edited(w)          # the app hasn't heard of it yet
    testing.shortcut("s", window=w)
    yield
    on_file, edited = json.dumps(read(path)), fk.document_edited(w)
    fk.save_document(w)
    begin(w, "closed")
    yield
    testing.perform_close(window=w)
    yield
    if w.title not in [x.title for x in fk.windows()]:
        done(clean=clean, on_file=on_file, edited=edited, close="closed without asking", quit=None, kept=None)
        return
    close = testing.sheet_buttons(window=w)
    testing.click_sheet_button("Cancel", window=w)
    yield
    fk.save_document(w)
    begin(w, "quit")
    yield
    fk.quit()                                  # (lost, the app would end here)
    yield
    asked = testing.sheet_buttons(window=w)
    testing.click_sheet_button("Cancel", window=w)
    yield
    kept = fk.document_edited(w)
    fk.save_document(w)
    yield
    done(clean=clean, on_file=on_file, edited=edited, close=close, quit=asked, kept=kept, last=json.dumps(read(path)))
steps(run())
''', app_setup="app.documents(kind)")
    ask = ["Cancel", "Don't Save", "Save"]
    assert r["clean"]
    assert "saved" in r["on_file"] and r["edited"] is False
    assert r["close"] == ask
    assert r["quit"] == ask and r["kept"] and "quit" in r["last"]
    assert r["failures"] == []


def test_an_action_that_changes_the_content_and_saves_saves_the_change():
    """(The content reached Ferrokit only once the action had ended, so the
    file got the old one.)"""
    r = run_app(SETUP.format(cell=False), '''
def run():
    w = fk.open_document(path)
    yield
    testing.click_button("Add and save", window=w)
    yield
    done(on_file=read(path), edited=fk.document_edited(w))
steps(run())
''', app_setup="app.documents(kind)")
    assert r["on_file"]["items"] == ["Rope", "Lamp", "Tent"] and r["edited"] is False
    assert r["failures"] == []


def test_an_undoable_change_and_a_save_in_one_action_save_the_change():
    r = run_app(SETUP.format(cell=False).replace("def stock(doc):", '''def undoable(doc):
    c = doc.content.get()
    fk.set_undoable("Add Item", doc.content, {**c, "items": c["items"] + ["Tent"]})
    fk.save_document(doc.window)

def stock(doc):''').replace('    return fk.vstack(\n', '    return fk.vstack(\n        fk.button("Undoable", lambda: undoable(doc)),\n'), '''
def run():
    w = fk.open_document(path)
    yield
    testing.click_button("Undoable", window=w)
    yield
    done(on_file=read(path), edited=fk.document_edited(w))
steps(run())
''', app_setup="app.documents(kind)")
    assert r["on_file"]["items"] == ["Rope", "Lamp", "Tent"] and r["edited"] is False
    assert r["failures"] == []
