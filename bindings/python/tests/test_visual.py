"""The visual layer (Py6): canvases, motion, modifiers, the standard
controls."""
import platform
import subprocess

from harness import run_app

# An Intel Mac virtual machine (GitHub's macos-15-intel) has no GPU that
# symbol effects can draw with: Metal stops the app at the first frame
# ("Target device architecture is nil"). Real Intel Macs have one.
INTEL_VM = platform.machine() == "x86_64" and subprocess.run(
    ["sysctl", "-n", "kern.hv_vmm_present"], capture_output=True, text=True).stdout.strip() == "1"


def test_a_canvas_draws_takes_clicks_and_its_painter_ends_with_the_draw():
    r = run_app('''
clicks = []
kept = []
def draw(p):
    kept.append(p)
    p.fill_rect(10, 10, 40, 20, "blue", radius=4)
    p.stroke_arc(100, 60, 30, 0, 90, "green", 3)
    p.text(10, 80, "Hello", size=11)
view = fk.canvas(draw, on_click=lambda x, y: clicks.append((x, y)), description="Sketch", min_size=(200, 120))
''', '''
def look():
    (label, ops), = testing.canvases("Sketch")
    clicked = testing.canvas_click("Sketch", 20, 15)
    try:
        kept[0].fill_rect(0, 0, 1, 1, "red")
        late = None
    except RuntimeError as e:
        late = str(e)
    done(label=label, ops=ops, clicked=clicked, clicks=clicks, late=late)
fk.later(look)
''')
    assert r["label"] == "Sketch"
    assert any(o.startswith("fill rect 10,10 40x20") and o.endswith("Blue") for o in r["ops"]), r["ops"]
    assert any(o.startswith("stroke arc") and o.endswith("Green") for o in r["ops"]), r["ops"]
    assert any(o.startswith('text "Hello" 11pt') for o in r["ops"]), r["ops"]
    assert r["clicked"] and r["clicks"] == [[20, 15]]
    assert r["late"], "a painter kept past its draw refuses to draw"
    assert r["failures"] == []


def test_animate_and_keyframes_reach_their_end():
    r = run_app('''
x = fk.Signal(0.0)
y = fk.Signal(0.0)
view = fk.text(lambda: f"{x.get():.0f}")
''', '''
fk.animate(x, 100.0, fk.Animation.ease_out(0.2))
frames = fk.Keyframes().to(10, 0.1).linear(20, 0.1)
fk.keyframes(y, frames)
def look(_):
    done(x=x.peek(), y=y.peek(), reduce=fk.prefers_reduced_motion(), length=frames.duration,
         halfway=fk.Animation.linear(2).progress(1))
testing.wait_until(3, lambda: x.peek() == 100.0 and y.peek() == 20.0, look)
''')
    assert (r["x"], r["y"]) == (100.0, 20.0)
    assert isinstance(r["reduce"], bool)
    assert abs(r["length"] - 0.2) < 1e-9 and abs(r["halfway"] - 0.5) < 1e-9
    assert r["failures"] == []


def test_a_label_after_on_click_names_the_clickable_view():
    r = run_app('''
hits = []
view = fk.text("Go").padding(6).on_click(lambda: hits.append(1)).accessibility_label("Start").shadow("soft").material("popover")
''', '''
clicked = testing.click_view("Start")
done(clicked=clicked, hits=len(hits))
''')
    assert r["clicked"] and r["hits"] == 1, "one modifier chain: the label lands on the clickable view"
    assert r["failures"] == []


def test_bad_visual_names_say_what_they_take():
    r = run_app('''
view = fk.text("x")
''', '''
said = []
for f in (lambda: fk.text("a").material("velvet"), lambda: fk.text("a").shadow("huge"),
          lambda: fk.text("a").transition("spin")):
    try:
        f()
        said.append(None)
    except ValueError as e:
        said.append(str(e))
done(said=said, colors=sorted(fk.system_colors())[:3])
''')
    assert all(r["said"]), r["said"]
    assert "slide" in r["said"][2]
    assert r["colors"], "system colours come back as a dict"


def test_standard_controls_bind_both_ways():
    r = run_app('''
stars = fk.Signal(3.0)
tags = fk.Signal(["One"])
tab = fk.Signal("a")
view = fk.vstack(
    fk.rating(stars).accessibility_label("Stars"),
    fk.gauge(lambda: 40, 100, warning=60, critical=80).accessibility_label("Disk"),
    fk.token_field(tags, suggestions=["Two", "Three"]),
    fk.link("Home", "https://example.com"),
    fk.tabs(tab, [("A", "a", fk.text("first")), ("B", "b", fk.text("second"))]),
)
''', '''
levels = testing.level_indicators()
shown = testing.tokens()
testing.set_level("rating", 5)
testing.set_tokens(["One", "Two"])
testing.select_tab(1)
def look():
    done(levels=levels, shown=shown, stars=stars.peek(), tags=tags.peek(), tab=tab.peek(),
         link=testing.link_info("Home"), offered=testing.token_completions("t"))
fk.later(look)
''', size=(480, 420))
    styles = {l["style"]: l for l in r["levels"]}
    assert styles["rating"]["value"] == 3.0 and styles["rating"]["editable"]
    assert styles["continuous"]["value"] == 40 and styles["continuous"]["critical"] == 80
    assert r["shown"] == ["One"] and r["tags"] == ["One", "Two"]
    assert r["stars"] == 5.0 and r["tab"] == "b"
    assert r["link"] == ["https://example.com", "AXLink", True]
    assert r["offered"] == ["Two", "Three"]
    assert r["failures"] == []


OBJC = '''
import ctypes, ctypes.util
_objc = ctypes.cdll.LoadLibrary(ctypes.util.find_library("objc"))
ctypes.cdll.LoadLibrary("/System/Library/Frameworks/AppKit.framework/AppKit")
_objc.objc_getClass.restype = ctypes.c_void_p
_objc.objc_getClass.argtypes = [ctypes.c_char_p]
_objc.sel_registerName.restype = ctypes.c_void_p
_objc.sel_registerName.argtypes = [ctypes.c_char_p]
_addr = ctypes.cast(_objc.objc_msgSend, ctypes.c_void_p).value
_send = ctypes.CFUNCTYPE(ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p)(_addr)
_send_d = ctypes.CFUNCTYPE(None, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_double)(_addr)
_get_d = ctypes.CFUNCTYPE(ctypes.c_double, ctypes.c_void_p, ctypes.c_void_p)(_addr)
def sel(name): return _objc.sel_registerName(name.encode())
def new(cls): return _send(_send(_objc.objc_getClass(cls.encode()), sel("alloc")), sel("init"))
def set_double(obj, name, x): _send_d(obj, sel(name), x)
def get_double(obj, name): return _get_d(obj, sel(name))
'''


def test_native_wraps_any_nsview_by_its_address():
    r = run_app(OBJC + '''
level = fk.Signal(0.25)
made = []
def make():
    made.append(new("NSSlider"))
    return made[-1]
view = fk.vstack(
    fk.native(make, update=lambda v: set_double(v, "setDoubleValue:", level.get()),
              measure=lambda v: (180, 24), flexible=(False, False)).accessibility_label("Volume"),
    fk.native(lambda: new("NSObject")),
)
''', '''
first = get_double(made[0], "doubleValue")
level.set(0.75)
def look():
    done(first=first, then=get_double(made[0], "doubleValue"), made=len(made),
         frame=testing.frame("Volume"), failures_now=testing.failures())
fk.later(look)
''')
    assert r["made"] == 1, "make runs once"
    assert (r["first"], r["then"]) == (0.25, 0.75), "update runs again when the signal changes"
    assert r["frame"][2:] == [180, 24], "measured"
    assert any("isn't an NSView" in f[1] for f in r["failures_now"]), r["failures_now"]


def test_native_takes_a_pyobjc_view():
    import importlib.util

    import pytest
    if importlib.util.find_spec("AppKit") is None:
        pytest.skip("PyObjC isn't installed in this venv")
    r = run_app('''
import AppKit
name = fk.Signal("Ada")
field = []
def make():
    f = AppKit.NSTextField.labelWithString_("")
    field.append(f)
    return f
view = fk.native(make, update=lambda f: f.setStringValue_(name.get()), flexible=(False, False))
''', '''
first = str(field[0].stringValue())
name.set("Grace")
def look():
    done(first=first, then=str(field[0].stringValue()), labels=testing.labels())
fk.later(look)
''')
    assert (r["first"], r["then"]) == ("Ada", "Grace")
    assert "Grace" in r["labels"], "the PyObjC view is in the window"
    assert r["failures"] == []


def test_a_font_by_name():
    r = run_app('''
view = fk.vstack(
    fk.text("Wide words", font=("Courier New", 30)).accessibility_label("Courier"),
    fk.text("Wide words", font=("Georgia", 30, "bold")).accessibility_label("Georgia"),
    fk.text("Wide words", font=30).accessibility_label("System"),
)
''', '''
done(widths=[testing.frame(n)[2] for n in ("Courier", "Georgia", "System")])
''')
    courier, georgia, system = r["widths"]
    assert len({round(courier), round(georgia), round(system)}) == 3, r["widths"]
    assert 180 <= courier <= 188, "Courier New is monospaced: 0.6 em a letter (18 pt), plus the label's inset"
    assert r["failures"] == []


def test_images_from_bytes_and_symbol_colours_and_effects():
    r = run_app('''
import struct, zlib
def png(w, h):
    raw = b"".join(b"\\x00" + b"\\xff\\x00\\x00" * w for _ in range(h))
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    return b"\\x89PNG\\r\\n\\x1a\\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
count = fk.Signal(0)
asked = []
def trigger():
    asked.append(1)
    return count.get()
view = fk.vstack(
    fk.image(data=png(40, 20), description="Red block"),
    fk.image("cloud.sun.fill", hierarchical="blue", description="Weather"),
    fk.image("person.2.fill", palette=["red", "green"], description="People"),
    fk.image("wifi", effect="variable_color", effect_while=lambda: count.get() < 5, description="Wi-Fi")
    if EFFECTS else fk.image("wifi", description="Wi-Fi"),
    fk.image("bell", effect="bounce", effect_on=trigger, description="Bell")
    if EFFECTS else fk.image("bell", description="Bell"),
)
'''.replace("EFFECTS", str(not INTEL_VM)), '''
before = len(asked)
count.set(1)
said = []
for kw in ({"effect": "spin"}, {"effect_on": lambda: 1}, {"data": b"x", "file": "y"}):
    try:
        fk.image("bell", **kw)
        said.append(None)
    except ValueError as e:
        said.append(str(e))
def look():
    names = {e["name"] for e in testing.ax_elements()}
    done(frame=testing.frame("Red block"), names=sorted(names), before=before, after=len(asked), said=said)
fk.later(look)
''')
    assert r["frame"][2:] == [40, 20], "a PNG from bytes, at its size"
    assert {"Red block", "Weather", "People", "Wi-Fi", "Bell"} <= set(r["names"])
    if not INTEL_VM:
        assert r["after"] > r["before"] >= 1, "effect_on's trigger is read again when its signal changes"
    assert all(r["said"]), r["said"]
    assert r["failures"] == []
