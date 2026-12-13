"""The names and calling styles the API review replaced (0.1.0a5): each still
works for one release, with a DeprecationWarning naming its replacement."""
from harness import run_app


def test_old_names_and_styles_warn_and_still_work():
    r = run_app('''
import datetime
import warnings
from ferrokit import testing

warnings.simplefilter("always", DeprecationWarning)
said = []
def old(f):
    """f()'s result, and what it warned (the first message's start)."""
    with warnings.catch_warnings(record=True) as w:
        warnings.simplefilter("always", DeprecationWarning)
        value = f()
    said.append([str(x.message).split(" is deprecated")[0] for x in w if x.category is DeprecationWarning])
    return value

activated = []
import pyarrow as pa
frame = pa.table({"n": [1, 2]})
view = fk.vstack(
    old(lambda: fk.text("Title", "headline", "secondary")),
    old(lambda: fk.table(lambda: frame, None, lambda i: activated.append(i), file_types=["csv"])),
    old(lambda: fk.combo_box(fk.Signal(""), ["a"], "Pick")),
    old(lambda: fk.stacked_bar_chart(lambda: {"a": [1.0, 2.0]}, grouped=True)),
    fk.token_field(fk.Signal(["x"]), "Tags"),
)
new_style_warned = []
with warnings.catch_warnings(record=True) as w:
    warnings.simplefilter("always", DeprecationWarning)
    fk.text("x", font="headline")
    fk.table(lambda: frame, None, on_activate=lambda i: None, extensions=["csv"])
    fk.format_date(datetime.datetime(2026, 12, 13, 12, 0), "yMMMd")
    new_style_warned = [str(x.message) for x in w]
''', '''
w = fk.windows()[0]
motion = old(lambda: fk.reduce_motion()) == fk.prefers_reduced_motion()
rtl = old(lambda: fk.right_to_left()) is False
perf = old(lambda: fk.perform_in(w, "nothing-handles-this")) is False
can = old(lambda: fk.can_perform_in(w, "nothing-handles-this")) is False
fv = old(lambda: fk.focused_value_in(w, "none")) is None
log = []
old(lambda: fk.undoable_in(w, "Add", lambda: log.append("apply"), lambda: log.append("revert")))
kw = old(lambda: fk.perform(name="nothing-handles-this")) is False
s = fk.stream(iter([1]), lambda x: None)
props = (s.is_cancelled, old(lambda: s.cancelled), old(lambda: s.finished) in (True, False))
res = fk.Resource(lambda: 1, lambda v, c: v)
loading = old(lambda: res.loading()) == res.is_loading()
win = old(lambda: fk.Window("x", (100, 100), fk.spacer()).on_drop_files(["csv"], lambda p: None)) is not None
clicked = old(lambda: testing.click_view("No such view", prefix=True)) is False
sheet = old(lambda: testing.click_sheet_button("No") or testing.press_sheet_button("No")) is False
day = fk.local_day(datetime.datetime(2026, 12, 13, 12, 0)) == fk.local_day(datetime.datetime(2026, 12, 13, 12, 0).timestamp())
when = fk.format_date(datetime.datetime(2026, 12, 13, 12, 0), "yMMMd") == fk.format_date(
    datetime.datetime(2026, 12, 13, 12, 0).timestamp(), "yMMMd")
def waited(ok, how):
    def look():
        done(said=said, new=new_style_warned, motion=motion, rtl=rtl, perf=perf, can=can, fv=fv, log=log,
             kw=kw, props=props, loading=loading, win=win, clicked=clicked, sheet=sheet, day=day, when=when,
             waited=[how, ok])
    fk.later(look)
old(lambda: testing.wait_until(100, lambda: True, then=lambda ok: waited(ok, "ms")))
''')
    assert r["failures"] == []
    said = r["said"]
    # Old positional styles and keywords, in the order they ran.
    assert said[0] == ["passing font, color to text() by position"]
    assert said[1] == ["passing on_activate to table() by position", "table(file_types=)"]
    assert said[2] == ["passing placeholder to combo_box() by position"]
    assert said[3] == ["stacked_bar_chart(grouped=)"]
    # Old names, in the order the check ran them.
    assert said[4:] == [
        ["reduce_motion()"], ["right_to_left()"], ["perform_in(window, command)"],
        ["can_perform_in(window, command)"], ["focused_value_in(window, name)"], ["undoable_in(window, ...)"],
        ["perform(name=)"], ["Stream.cancelled"], ["Stream.finished"], ["Resource.loading()"],
        ["Window.on_drop_files"], ["click_view(prefix=)"], ["press_sheet_button()"],
        ["wait_until(then=)", "wait_until(100, ...) in milliseconds"],
    ]
    assert r["new"] == []  # the new style is quiet
    assert all(r[k] for k in ("motion", "rtl", "perf", "can", "fv", "kw", "loading", "win", "clicked", "sheet",
                              "day", "when"))
    assert r["log"] == ["apply"]
    assert r["props"][0] is False and r["props"][1] is False
    assert r["waited"] == ["ms", True]
