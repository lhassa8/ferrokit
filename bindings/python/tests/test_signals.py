from harness import run_app


def test_text_follows_a_signal_and_computed_runs_once_per_change():
    r = run_app('''
n = fk.Signal(1)
runs = []
@fk.computed
def doubled():
    runs.append(1)
    return n.get() * 2
view = fk.vstack(fk.text(lambda: f"a {doubled()}"), fk.text(lambda: f"b {doubled()}"))
''', '''
before = len(runs)
n.set(5)
fk.later(lambda: done(value=doubled.get(), runs=len(runs) - before))
''')
    assert r["value"] == 10
    assert r["runs"] == 1, "two readers, one change: one computation"
    assert r["failures"] == []


def test_batch_and_update():
    r = run_app('''
a = fk.Signal(1)
b = fk.Signal(2)
seen = []
view = fk.text(lambda: seen.append((a.get(), b.get())) or "x")
''', '''
seen.clear()
fk.batch(lambda: (a.set(10), b.set(20)))
a.update(lambda v: v + 1)
fk.later(lambda: done(seen=seen, a=a.get()))
''')
    assert r["a"] == 11
    # The batch updates the text once, with both values; the update once more.
    assert r["seen"] == [[10, 20], [11, 20]]


def test_signal_types_can_be_written_at_runtime():
    # Annotations are evaluated at runtime before Python 3.14.
    r = run_app('''
n: fk.Signal[int] = fk.Signal[int](3)
c: fk.Computed[int] = fk.computed(lambda: n.get() + 1)
view = fk.text(lambda: str(c()))
''', '''
done(value=c.get(), alias=repr(fk.Signal[list[int]]))
''')
    assert r["value"] == 4
    assert "Signal[list[int]]" in r["alias"]
