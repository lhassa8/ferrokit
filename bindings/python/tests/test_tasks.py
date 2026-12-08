from harness import run_app


def test_stream_delivers_every_item_in_order_then_done():
    r = run_app('''
import time
view = fk.text("x")
got = []
def items():
    for i in range(200):
        if i % 50 == 0:
            time.sleep(0.01)
        yield i
''', '''
fk.stream(items(), got.append, lambda: done(got=got))
''')
    assert r["got"] == list(range(200))


def test_spawn_hands_the_result_to_the_main_thread():
    r = run_app('''
import threading
view = fk.text("x")
''', '''
main = threading.get_ident()
fk.spawn(lambda: threading.get_ident(), lambda worker: done(other=worker != main, here=threading.get_ident() == main))
''')
    assert r == {**r, "other": True, "here": True}
