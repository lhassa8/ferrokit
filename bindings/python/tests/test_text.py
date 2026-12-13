"""Py5: the text editor in full, syntax, focused values, commands and undo
aimed at a window, and window handles freed on other threads."""
from harness import run_app


def test_highlight_completion_and_selection_use_python_indices():
    r = run_app('''
text = fk.Signal("café TODO déjà")
marked = fk.Signal("TODO")
calls = []
selections = []
def highlight(t):
    calls.append(t)
    word = marked.get()
    i = t.find(word)
    return [(i, i + len(word), fk.TextStyle("red", bold=True))] if word and i >= 0 else []
def complete(t, caret):
    start = caret
    while start > 0 and t[start - 1].isalpha():
        start -= 1
    stem = t[start:caret]
    return (start, [w for w in ["déjàvu", "déluge", "dent"] if w.startswith(stem)]) if stem else None
view = fk.text_editor(text, highlight=highlight, complete=complete,
                      on_selection=lambda a, b: selections.append((a, b))).accessibility_label("Notes")
''', '''
todo = testing.style_at(5, name="Notes")
plain = testing.style_at(0, name="Notes")
marked.set("café")   # a signal the highlighter reads: it runs again
def after():
    moved = testing.style_at(0, name="Notes")
    testing.select_text(10, 14, name="Notes")
    # Selection events reach on_selection on the next pass.
    fk.later(lambda: step2(moved))
def step2(moved):
    testing.select_text(14, 14, name="Notes")
    testing.type_text(" dé", name="Notes")
    offered = testing.complete(name="Notes")
    fk.later(lambda: done(todo=[todo.color, todo.bold], plain=[plain.color, plain.bold], moved=[moved.color, moved.bold],
         todo_after=testing.style_at(5, name="Notes").color, selections=selections, offered=offered,
         text=text.get(), calls=len(calls)))
fk.later(after)
''')
    red = r["todo"][0]  # the system red, as this appearance shows it
    assert r["todo"] == [red, True] and red.startswith("#") and r["plain"] == [None, False]
    assert r["moved"] == [red, True] and r["todo_after"] is None
    # Indices count characters: "déjà" is 10..14 though é and à take two bytes.
    assert r["selections"] == [[10, 14], [14, 14], [17, 17]]
    assert r["offered"] == ["déjàvu", "déluge"]
    assert r["text"] == "café TODO déjà dé" and r["calls"] >= 3
    assert r["failures"] == []


def test_syntax_objects_and_rich_text():
    r = run_app('''
sql = fk.Syntax.sql()
mine = (fk.Syntax().keywords(["let", "fn"], fk.TextStyle("purple", bold=True))
        .strings('"', fk.TextStyle("red")).escape("\\\\").line_comment("//", fk.TextStyle("gray", italic=True))
        .numbers(fk.TextStyle("blue")))
code = fk.Signal('let x = "a\\\\"b" // ok\\nfn 42')
rtf = fk.Signal(b"")
view = fk.vstack(fk.text_editor(code, syntax=mine).accessibility_label("Code"),
                 fk.text_editor(rtf=rtf, format_bar=True).accessibility_label("Rich"))
''', '''
runs = [(a, b, s.bold, s.italic) for a, b, s in mine.highlight(code.peek())]
shown = testing.style_at(0, name="Code")
sql_runs = [(a, b) for a, b, _ in sql.highlight("SELECT 'it''s' FROM t -- x")]
testing.type_text("Hello rich", name="Rich")
def after():
    done(runs=runs, shown_bold=shown.bold, sql=sql_runs, rtf=rtf.get()[:5].decode(),
         rich_text=testing.text_of("Rich"))
fk.later(after)
''', size=(500, 400))
    # let, the string with its escape, the comment, fn, 42
    assert r["runs"] == [[0, 3, True, False], [8, 14, False, False], [15, 20, False, True],
                         [21, 23, True, False], [24, 26, False, False]]
    assert r["shown_bold"] is True
    assert r["sql"] == [[0, 6], [7, 14], [15, 19], [22, 26]]  # 'it''s' is one string
    assert r["rtf"] == "{\\rtf"
    assert r["rich_text"] == "Hello rich" and r["failures"] == []


def test_focused_values_commands_and_undo_in_a_window():
    r = run_app('''
note = fk.Signal("first")
other = fk.Signal("")
ran = []
log = []
view = fk.vstack(
    fk.text_field(note, placeholder="Note").focused_value("note", note).on_command("archive", lambda: ran.append(note.get())),
    fk.text_field(other, placeholder="Other"),
)
''', '''
w = fk.windows()[0]
testing.focus("Note")
seen = fk.focused_value("note")
in_w = fk.focused_value("note", window=w)
can = fk.can_perform("archive", window=w)
did = fk.perform("archive", window=w)
testing.focus("Other")
gone = fk.focused_value("note")
fk.undoable("Add", lambda: log.append("apply"), lambda: log.append("revert"), window=w)
done(seen=seen is note, in_w=in_w is note, can=can, did=did, ran=ran, gone=gone, log=log,
     format=len(fk.format_menu()) > 0)
''', size=(400, 200))
    assert r["seen"] and r["in_w"] and r["can"] and r["did"] and r["ran"] == ["first"]
    assert r["gone"] is None and r["log"] == ["apply"] and r["format"]
    assert r["failures"] == []


def test_a_window_handle_freed_on_another_thread_is_released_on_the_main_one():
    r = run_app('''
import gc
view = fk.text("x")
''', '''
gc.disable()
class Box: pass
b = Box(); b.me = b; b.w = fk.windows()[0]
del b
fk.spawn(lambda: gc.collect(), lambda n: fk.later(lambda: done(n=n)))
''')
    assert r["n"] >= 1 and "unsendable" not in r["stderr"], r["stderr"]


def test_welcome_and_the_rest_of_document_types():
    r = run_app('''
import os, tempfile
folder = tempfile.mkdtemp(prefix="ferrokit-docs-")
saved_as = []
def write_returning(text, path):
    with open(path, "w") as f:
        f.write(text.strip())
    saved_as.append(path)
    return text.strip()           # what the document holds once saved
def view(doc):
    return fk.text_editor(doc.content, shared_undo=True).accessibility_label("Body")
kind = fk.DocumentType(["note"], lambda: "  ", view, read=lambda p: open(p).read(), write_returning=write_returning,
                       related=["-lock"], toolbar=lambda doc: [fk.toolbar_button("share", "Share", "square.and.arrow.up", lambda: None)],
                       size=(420, 300), window=lambda w: w.hide_title())
view = fk.text("x")
''', '''
# The app has a window of its own: no welcome window, no untitled document.
at_launch = [fk.welcome_window() is None, sorted(x.title for x in fk.windows())]
shown = fk.show_welcome()
welcome = fk.welcome_window().title
w = fk.new_document()   # a document open: the welcome window closes
testing.type_text("hello  ", window=w)
def typed():
    path = os.path.join(folder, "a.note")
    fk.save_document_as(w, path)
    with fk.related_files(path, ["-lock"]) as rel:
        paths = rel.paths
    fk.undoable("Mark", lambda: marks.append("on"), lambda: marks.append("off"), window=w)
    # Undo in the window (the editor shares its history), once the run
    # loop has closed the change's undo group.
    fk.later(lambda: (testing.undo(window=w), fk.later(lambda: finish(w, path, paths))))
def finish(w, path, paths):
    done(at_launch=at_launch, shown=shown, welcome=welcome, closed=fk.welcome_window() is None,
        body=testing.text_of("Body", window=w), edited=fk.document_edited(w), saved=open(path).read(),
        related=[os.path.basename(p) for p in paths], share=testing.press("Share", window=w),
        marks=marks)
marks = []
fk.later(typed)
''', app_setup='''
app.documents(kind)
app.welcome(lambda: fk.Window("Welcome", view=fk.button("New Note", fk.new_document)))
''')
    assert r["at_launch"] == [True, ["Check"]] and r["shown"] and r["welcome"] == "Welcome" and r["closed"]
    assert r["saved"] == "hello" and r["body"] == "hello" and r["edited"] is False
    assert r["related"] == ["a.note-lock"] and r["share"]
    assert r["marks"] == ["on", "off"]
    assert r["failures"] == []
