from harness import run_app


def test_an_exception_in_a_callback_is_reported_and_the_app_goes_on():
    r = run_app('''
bad = fk.Signal(False)
view = fk.text(lambda: str(1 / 0) if bad.get() else "fine")
''', '''
bad.set(True)
fk.later(lambda: (1 / 0))
fk.later(lambda: fk.later(lambda: done(hooked=hooked)))
''', on_error=True)
    places = [p for p, _ in r["failures"]]
    assert places == ["a text's value", "later"]
    assert all("ZeroDivisionError" in m and "Traceback" in m for _, m in r["failures"])
    assert r["hooked"] == places, "App(on_error=...) hears of each"
    assert "the app goes on" in r["stderr"]


def test_background_failures_are_reported_too():
    r = run_app('''
view = fk.text("x")
def work():
    raise ValueError("no data")
def items():
    yield 1
    raise KeyError("lost")
got = []
''', '''
fk.spawn(work, lambda v: None)
fk.stream(items(), got.append)
def wait():
    if len(testing.failures()) < 2:
        return fk.later(wait)
    done(got=got)
fk.later(wait)
''')
    places = sorted(p for p, _ in r["failures"])
    assert places == ["spawn's work", "stream's iterable"]
    assert r["got"] == [1]


def test_bad_table_data_raises_where_it_was_given():
    r = run_app('''
view = fk.text("x")
''', '''
try:
    fk.table(lambda: 1 / 0)
    done(raised=None)
except ZeroDivisionError as e:
    done(raised=type(e).__name__)
''')
    assert r["raised"] == "ZeroDivisionError"
    assert r["failures"] == []


def test_unknown_style_names_are_value_errors():
    r = run_app('''
view = fk.text("x")
''', '''
try:
    fk.text("y", font="huge")
    done(raised=None)
except ValueError as e:
    done(raised=str(e))
''')
    assert r["raised"] == 'no font style "huge"'
