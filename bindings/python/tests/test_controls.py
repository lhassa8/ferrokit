"""Controls bound to signals, menus and commands, dialogs, windows (Py2)."""
from harness import run_app


def test_fields_checkboxes_and_sliders_bind_both_ways():
    r = run_app('''
name = fk.Signal("Ada")
on = fk.Signal(False)
level = fk.Signal(1)   # an int: read as a float by the slider
view = fk.vstack(fk.text_field(name, "Name"), fk.checkbox("On", on), fk.slider(level, 0, 10).accessibility_label("Level"))
''', '''
testing.edit("Name", "Grace")
typed = name.get()
name.set("Hopper")
shown = testing.text_of("Name")
on.set(True)
level.set(7.5)
def look():
    tree = {e["name"]: e["value"] for e in testing.ax_elements()}
    done(typed=typed, shown=shown, checkbox=tree.get("On"), slider=tree.get("Level"), level=level.get())
fk.later(look)
''')
    assert r["typed"] == "Grace", "typing reaches the signal"
    assert r["shown"] == "Hopper", "setting the signal reaches the field"
    assert r["checkbox"] == "1"
    assert r["slider"].startswith("7.5")
    assert r["failures"] == []


def test_a_control_says_which_signal_type_it_needs():
    r = run_app('''
view = fk.text("x")
''', '''
try:
    fk.checkbox("On", fk.Signal("yes"))
    message = None
except TypeError as e:
    message = str(e)
done(message=message)
''')
    assert r["message"] and "needs a Signal holding a bool" in r["message"]


def test_picker_follows_its_signal_by_value():
    r = run_app('''
theme = fk.Signal("light")
view = fk.picker(theme, {"System": "system", "Light": "light", "Dark": "dark"}).accessibility_label("Theme")
''', '''
first = {e["name"]: e["value"] for e in testing.ax_elements()}.get("Theme")
theme.set("dark")
def look():
    done(first=first, then={e["name"]: e["value"] for e in testing.ax_elements()}.get("Theme"))
fk.later(look)
''')
    assert (r["first"], r["then"]) == ("Light", "Dark")
    assert r["failures"] == []


def test_menu_items_commands_and_shortcuts():
    r = run_app('''
ran = []
view = fk.text("x")
''', '''
took = testing.shortcut("k")
done(took=took, ran=ran, greet=fk.perform("greet"), unknown=fk.can_perform("nothing"))
''', app_setup='''
app.menu("Tools", [fk.menu_item("Knock", lambda: ran.append("knock"), key="k"), fk.menu_separator(),
                   fk.submenu("More", [fk.menu_command("Greet", "greet")])])
app.on_command("greet", lambda: ran.append("greet"))
''')
    assert r["took"] is True
    assert r["greet"] is True and r["unknown"] is False
    assert r["ran"] == ["knock", "greet"]


def test_alert_answers_with_the_button_pressed():
    r = run_app('''
answers = []
view = fk.text("x")
''', '''
fk.alert("Delete it?", "It can't be undone.", ["Delete", "Cancel"], answers.append, destructive=0, warning=True)
def press():
    pressed = testing.click_sheet_button("Delete")
    fk.later(lambda: done(pressed=pressed, answers=answers))
fk.later(press)
''')
    assert r["pressed"] is True
    assert r["answers"] == [0]


def test_sheet_helpers_given_the_sheet_ask_its_parent():
    # With no window named the focused window can be the sheet itself.
    r = run_app('''
answers = []
view = fk.text("x")
''', '''
main = fk.windows()[0]
fk.alert("Delete it?", "", ["Delete", "Cancel"], answers.append)
def ready(up):
    sheet = testing.sheet_window(window=main)
    if not up or sheet is None:
        return done(up=False)
    found = testing.sheet_window(window=sheet)
    buttons = testing.sheet_buttons(window=sheet)
    def press():
        if testing.click_sheet_button("Delete", window=sheet):
            fk.later(lambda: done(up=True, same=found is not None and found.title == sheet.title,
                                  buttons=buttons, answers=answers))
        else:
            fk.later(press)
    press()
testing.wait_until(5, lambda: "Delete" in testing.sheet_buttons(window=main), ready)
''')
    assert r["up"] is True
    assert r["same"] is True
    assert r["buttons"] == ["Cancel", "Delete"]
    assert r["answers"] == [0]


def test_a_sheet_on_an_alert_closes_with_it():
    # With an alert up the focused window is the alert, so a sheet may go on
    # it. Ending the alert must end the sheet too: AppKit drops it silently
    # otherwise, keeping its views (the habits soak leak, 2026-12-15).
    r = run_app('''
answers = []
closed = []
view = fk.text("x")
''', '''
main = fk.windows()[0]
fk.alert("Delete it?", "", ["Delete", "Cancel"], answers.append)
def ready(up):
    if not up:
        return done(up=False)
    on = testing.sheet_window(window=main)
    fk.sheet(lambda: fk.Window("Inner", size=(220, 90), view=fk.text("On the alert")), parent=on, on_close=lambda: closed.append(1))
    def press():
        if testing.click_sheet_button("Cancel", window=main):
            fk.later(lambda: done(up=True, parent=on.title if on else None, answers=answers, closed=closed,
                                  left=testing.sheet_window(window=main) is not None))
        else:
            fk.later(press)
    fk.later(press)
testing.wait_until(5, lambda: "Cancel" in testing.sheet_buttons(window=main), ready)
''')
    assert r["up"] is True
    assert r["parent"] == ""  # the alert's window (untitled)
    assert r["answers"] == [1]
    assert r["closed"] == [1]
    assert r["left"] is False


def test_windows_open_close_and_rename():
    r = run_app('''
view = fk.text("x")
''', '''
w = fk.windows()[0]
w.title = "Renamed"
extra = fk.open_window(lambda: fk.Window("Second", size=(200, 100), view=fk.text("2")))
titles = [x.title for x in fk.windows()]
extra.close()
def after():
    done(titles=titles, open=[x.title for x in fk.windows()], same=fk.windows()[0] == w, size=list(w.size))
fk.later(after)
''')
    assert r["titles"] == ["Renamed", "Second"]
    assert r["open"] == ["Renamed"]
    assert r["same"] is True
    assert r["size"] == [480, 320]


def test_undoable_changes_undo_with_command_z():
    r = run_app('''
count = fk.Signal(0)
order = []
view = fk.text(lambda: str(count.get()))
''', '''
fk.windows()[0].bring_to_front()
def add():
    order.append("apply")
    count.update(lambda n: n + 1)
def remove():
    order.append("revert")
    count.update(lambda n: n - 1)
fk.undoable("Add", add, remove)
fk.set_undoable("Set", count, 10)
after = count.get()
# AppKit groups the changes of one event into one undo; with no real events
# (an unattended run) both are in one group, undone newest first.
undone = testing.shortcut("z")
one = count.get()
redone = testing.shortcut("z", shift=True)
done(after=after, undone=undone, one=one, redone=redone, redo=count.get(), order=order)
''')
    assert (r["after"], r["one"], r["redo"]) == (10, 0, 10)
    assert r["undone"] and r["redone"]
    assert r["order"] == ["apply", "revert", "apply"]


def test_stored_keeps_its_value_across_launches():
    key = "ferrokit-py-tests.volume"
    first = run_app(f'''
v = fk.stored("{key}", 0.5)
view = fk.text("x")
''', '''
start = v.get()
v.set(0.8)
done(start=start)
''')
    second = run_app(f'''
v = fk.stored("{key}", 0.5)
view = fk.text("x")
''', f'''
seen = v.get()
fk.remove_stored("{key}")
done(seen=seen)
''')
    assert first["start"] == 0.5
    assert second["seen"] == 0.8


def test_every_control_builds_and_reports_bad_values():
    r = run_app('''
import datetime
when = fk.Signal(datetime.datetime(2026, 12, 7, 9, 30))
at = fk.Signal(datetime.time(9, 30))
colour = fk.Signal("#ff0000")
kind = fk.Signal("b")
words = fk.Signal("")
open_ = fk.Signal(False)
view = fk.scroll(fk.vstack(
    # Outside a form, controls without a title need a name for VoiceOver.
    fk.date_picker(when, with_time=True).accessibility_label("When"),
    fk.time_picker(at).accessibility_label("At"), fk.color_well(colour).accessibility_label("Colour"),
    fk.segmented(kind, ["a", "b", "c"]), fk.combo_box(words, ["one", "two"]).accessibility_label("Words"),
    fk.toggle("Switch", open_), fk.stepper(fk.Signal(3.0), 0, 10).accessibility_label("Count"),
    fk.progress(None, spinner=True),
    fk.image("star.fill", description="Star", color="yellow"), fk.help_button(lambda: None),
    fk.menu_button("Export", [fk.menu_item("CSV", lambda: None)]),
    fk.button("Go", lambda: None, symbol="play.fill", style="borderless", size="small"),
    fk.disclosure("More", open_, lambda: fk.text("inside")),
    fk.group_box("Box", fk.text("in a box")),
    fk.grid([[fk.text("a"), fk.text("1")], [fk.text("bb"), fk.text("2")]], align={0: "end"}),
    fk.zstack(fk.text("under"), fk.text("over"), align=("end", "start")),
    fk.text("styled", font="13 monospaced", color="#336699").background((1, 1, 0.8)).corner_radius(4).border("separator"),
))
''', '''
when.set(datetime.datetime(2027, 1, 1, 12, 0))
colour.set("not a colour")
done(audit=testing.ax_audit(), kind=kind.get())
''')
    assert r["kind"] == "b"
    assert r["audit"] == [], r["audit"]
    # The bad colour is reported, not raised into AppKit; the app goes on.
    assert any("colour" in m or "color" in m for _, m in r["failures"]), r["failures"]


def test_split_panes_collapse_with_a_signal():
    r = run_app('''
shut = fk.Signal(False)
view = fk.split(fk.text("left"), fk.text("right").accessibility_label("Right"), position=150, collapsible={0: shut})
''', '''
before = testing.frame("Right")[0]
shut.set(True)
def look():
    done(before=before, after=testing.frame("Right")[0])
testing.wait_until(2, lambda: testing.frame("Right")[0] < before, lambda ok: look())
''')
    assert r["before"] > 100
    assert r["after"] < 20, r


def test_read_and_write_stored_keep_values_per_item():
    r = run_app('view = fk.text("x")', '''
key = "ferrokit-test-per-item"
fk.remove_stored(key)
before = fk.read_stored(key, int)
fk.write_stored(key, 42)
now, as_str = fk.read_stored(key, int), fk.read_stored(key + "-missing", str)
fk.write_stored(key, True)
flag = fk.read_stored(key, bool)
fk.remove_stored(key)
done(before=before, now=now, as_str=as_str, flag=flag)
''')
    assert r["before"] is None and r["now"] == 42 and r["as_str"] is None and r["flag"] is True


def test_segmented_options_can_be_computed():
    r = run_app('''
modes = fk.Signal(["List", "Grid"])
mode = fk.Signal("Grid")
view = fk.segmented(mode, lambda: modes.get()).accessibility_label("Mode")
''', '''
modes.set(["List", "Grid", "Columns"])
fk.later(lambda: done(mode=mode.get(), exists=testing.exists("Mode")))
''')
    assert r["mode"] == "Grid" and r["exists"]
    assert r["failures"] == []
