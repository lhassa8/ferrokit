"""A SQLite browser in Python: a reduced port of Ferrokit's `sql_browser`.

    python -m ferrokit.examples.sql_browser [file.sqlite]  # the app (a sample database by default)
    CHECK=all python -m ferrokit.examples.sql_browser      # its self-checks, then quits

It needs pyarrow (`pip install pyarrow`), which holds the results.

The sidebar lists the database's tables, views and indexes; picking one
shows its rows. Type SQL in the editor and press Run (the toolbar, or ⌘R):
results show in a native table sorted by the database (click a header), a
two-column result also as a bar chart, and the selected row in the
inspector. A table's rows can be filtered with the filter editor (applied as
SQL). Queries run on a background thread; a newer one interrupts the last.
"""
from __future__ import annotations

import os
import sqlite3
import sys
import tempfile
import time
from contextlib import closing

try:
    import pyarrow as pa
except ModuleNotFoundError as e:
    if e.name != "pyarrow":
        raise
    raise SystemExit("This example needs pyarrow: `pip install pyarrow`") from None

import ferrokit as fk
from ferrokit import testing as t

ORDERS = 1_000_000
ICONS = {"table": "tablecells", "view": "eye", "index": "arrow.up.arrow.down"}
SECTIONS = {"table": "Tables", "view": "Views", "index": "Indexes"}


# ---- the sample database ----

def make_sample(path: str) -> None:
    """10,000 customers, 200 products and a million orders, deterministic."""
    first = ["Ada", "Ben", "Chloé", "Dev", "Emma", "Farah", "Goro", "Hana", "Ivan", "Jun", "Kofi", "Lena"]
    last = ["Okafor", "Lindqvist", "Tanaka", "García", "Novak", "Reyes", "Haddad", "Schmidt", "Kim", "Moreau"]
    cities = ["Lisbon", "Osaka", "Toronto", "Nairobi", "Berlin", "Austin", "Lyon", "Seoul"]
    categories = ["Books", "Garden", "Kitchen", "Music", "Tools"]
    tmp = path + ".part"
    if os.path.exists(tmp):
        os.remove(tmp)
    db = sqlite3.connect(tmp)
    db.executescript("""
        PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF;
        CREATE TABLE customers (id INTEGER PRIMARY KEY, name TEXT NOT NULL, city TEXT NOT NULL, since TEXT NOT NULL);
        CREATE TABLE products (id INTEGER PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL, price REAL NOT NULL);
        CREATE TABLE orders (id INTEGER PRIMARY KEY, customer_id INTEGER NOT NULL REFERENCES customers,
            product_id INTEGER NOT NULL REFERENCES products, quantity INTEGER NOT NULL, total REAL NOT NULL,
            ordered_at TEXT NOT NULL);
    """)
    db.executemany("INSERT INTO customers VALUES (?, ?, ?, ?)", (
        (i, f"{first[i * 7 % 12]} {last[i * 13 % 10]}", cities[i * 5 % 8], f"20{15 + i % 11:02}-{1 + i % 12:02}-{1 + i % 28:02}")
        for i in range(1, 10_001)))
    db.executemany("INSERT INTO products VALUES (?, ?, ?, ?)", (
        (i, f"{categories[i % 5]} item {i}", categories[i % 5], round(1.99 + i * 7919 % 19_800 / 100, 2))
        for i in range(1, 201)))
    db.execute(f"""
        INSERT INTO orders
        WITH RECURSIVE n(id) AS (SELECT 1 UNION ALL SELECT id + 1 FROM n WHERE id < {ORDERS})
        SELECT id, 1 + id * 7919 % 10000, 1 + id * 37 % 200, 1 + id / 5 % 9,
               round((SELECT price FROM products WHERE products.id = 1 + n.id * 37 % 200) * (1 + id / 5 % 9), 2),
               printf('202%d-%02d-%02d %02d:%02d', id / 97 % 6, 1 + id % 12, 1 + id / 12 % 28, id * 7 % 24, id * 13 % 60)
        FROM n
    """)
    db.executescript("""
        CREATE INDEX orders_by_customer ON orders (customer_id);
        CREATE VIEW big_orders AS SELECT * FROM orders WHERE total > 1000;
    """)
    db.commit()
    db.close()
    os.replace(tmp, path)


def sample_path() -> str:
    folder = os.path.expanduser("~/Library/Caches/ferrokit-python")
    os.makedirs(folder, exist_ok=True)
    return os.path.join(folder, "sample.sqlite")


# ---- state ----

db_path = fk.Signal("")
schema: fk.Signal[list[tuple[str, str]]] = fk.Signal([])  # (name, type)
picked: fk.Signal[str | None] = fk.Signal(None)  # the sidebar's selection
sql = fk.Signal("")
result: fk.Signal[pa.Table] = fk.Signal(pa.table({}))
selection: fk.Signal[list[int]] = fk.Signal([])
status = fk.Signal("")
busy = fk.Signal(False)
source: fk.Signal[str | None] = fk.Signal(None)  # the table the result shows, unfiltered or filtered
row_filter = fk.Signal(fk.Filter())
class Ran:
    """The last query run: what the user (or the sidebar) asked for, and the
    column the database sorted it by."""
    query = ""
    order: tuple[str, bool] | None = None


ran = Ran()
generation = [0]
active: list[sqlite3.Connection | None] = [None]


def quoted(name: str) -> str:
    """A name in SQL: a double quote in it is doubled."""
    return '"' + name.replace('"', '""') + '"'


def load_schema() -> None:
    if not db_path.get():
        return
    with closing(sqlite3.connect(db_path.get())) as db:
        rows = db.execute("SELECT name, type FROM sqlite_master WHERE type IN ('table', 'view', 'index') "
                          "AND name NOT LIKE 'sqlite_%' ORDER BY name").fetchall()
    schema.set(rows)


def open_database(path: str) -> None:
    def reset() -> None:
        db_path.set(path)
        result.set(pa.table({}))
        source.set(None)
        status.set("")
        picked.set(None)
    fk.batch(reset)
    load_schema()


def columns_of(table: str) -> list[tuple[str, str]]:
    with closing(sqlite3.connect(db_path.get())) as db:
        return [(r[1], r[2].upper()) for r in db.execute(f'PRAGMA table_info({quoted(table)})')]


# ---- running queries ----

def to_arrow(cursor: sqlite3.Cursor) -> pa.Table:
    names, seen = [], set()
    for d in cursor.description:
        name, n = d[0], 1
        while name in seen:  # a join's two `id`s
            n += 1
            name = f"{d[0]} ({n})"
        seen.add(name)
        names.append(name)
    rows = cursor.fetchall()
    columns = list(zip(*rows)) if rows else [() for _ in names]
    arrays = []
    for c in columns:
        try:
            arrays.append(pa.array(c))
        except (pa.ArrowInvalid, pa.ArrowTypeError):  # mixed types in one column (SQLite allows it)
            arrays.append(pa.array([None if v is None else str(v) for v in c]))
    return pa.table(arrays, names=names)


def returns_rows(query: str) -> bool:
    return sqlite3.complete_statement(query + ";") and query.lstrip().split(None, 1)[0].upper() in (
        "SELECT", "WITH", "VALUES", "PRAGMA", "EXPLAIN") and ";" not in query.rstrip().rstrip(";")


def run(query: str, *, order: tuple[str, bool] | None = None, table: str | None = None) -> None:
    """Runs `query` on a background thread; a newer run interrupts it."""
    query = query.strip().rstrip(";").strip()
    if not query or not db_path.get():
        return
    generation[0] += 1
    gen = generation[0]
    if active[0] is not None:
        active[0].interrupt()
    db = sqlite3.connect(db_path.get(), check_same_thread=False)
    active[0] = db
    ran.query, ran.order = query, order
    busy.set(True)
    status.set("Running…")
    t0 = time.perf_counter()

    def work() -> tuple:
        try:
            if returns_rows(query):
                q = query if order is None else \
                    f'SELECT * FROM ({query}) ORDER BY {quoted(order[0])} {"ASC" if order[1] else "DESC"}'
                t1 = time.perf_counter()
                before = db.total_changes
                cur = db.execute(q)
                if cur.description is None:  # WITH … INSERT, or a PRAGMA that only sets
                    db.commit()
                    return "changed", db.total_changes - before, 0.0
                rows = to_arrow(cur)
                return "rows", rows, (time.perf_counter() - t1) * 1e3
            before = db.total_changes
            db.executescript(query + ";")
            return "changed", db.total_changes - before, 0.0
        except sqlite3.Error as e:
            return "error", str(e), 0.0
        finally:
            db.close()

    def done(outcome: tuple) -> None:
        if gen != generation[0]:
            return  # a newer query is running (this one was interrupted, or finished first)
        active[0] = None
        busy.set(False)
        kind, value, query_ms = outcome
        if kind == "rows":
            t2 = time.perf_counter()

            def show() -> None:
                source.set(table)
                selection.set([])
                result.set(value)
            fk.batch(show)
            n = value.num_rows
            status.set(f"{n:,} row{'s' if n != 1 else ''} · query {query_ms:.0f} ms · "
                       f"table {(time.perf_counter() - t2) * 1e3:.0f} ms")
        elif kind == "changed":
            status.set(f"{value:,} row{'s' if value != 1 else ''} changed")
            load_schema()
        else:
            status.set(f"Error: {value}")  # the last result stays
        timings.append((query, (time.perf_counter() - t0) * 1e3))

    fk.spawn(work, done)


timings: list[tuple[str, float]] = []


def run_editor() -> None:
    """Run (⌘R): the editor's SQL, as typed."""
    if picked.get() is not None:
        picked.set(None)  # a query of one's own isn't the sidebar's table
    run(sql.get())


def show_table(name: str | None) -> None:
    if name is None or name in SECTIONS.values():
        return
    kind = dict(schema.peek()).get(name)
    if kind == "index":
        sql.set("SELECT sql FROM sqlite_master WHERE name = '" + name.replace("'", "''") + "';")
        run(sql.get())
        return
    sql.set(f'SELECT * FROM {quoted(name)};')
    row_filter.set(fk.Filter())
    run(sql.get(), table=name)


def on_pick() -> None:
    """The sidebar's pick (the only signal this watch follows) shows that table."""
    name = picked.get()
    fk.untrack(lambda: show_table(name))


def sort(column: str, ascending: bool) -> None:
    run(ran.query, order=(column, ascending), table=source.get())


def apply_filter() -> None:
    table = source.get()
    if table is None:
        return
    f = row_filter.get()
    sql.set(f'SELECT * FROM {quoted(table)}' + ("" if f.is_empty else f" WHERE {f.to_sql()}") + ";")
    run(sql.get(), table=table)


# ---- views ----

def sections() -> list[fk.Node]:
    by_kind: dict[str, list[str]] = {}
    for name, kind in schema.get():
        by_kind.setdefault(kind, []).append(name)
    return [fk.node(title, by_kind[k]) for k, title in SECTIONS.items() if k in by_kind]


def icon(name: str) -> str | None:
    return ICONS.get(dict(schema.get()).get(name, ""))


def filter_bar() -> fk.View:
    table = source.get()
    if table is None:
        return fk.vstack()
    numeric = ("INT", "REAL", "FLOA", "DOUB", "NUM", "DEC")
    fields = [fk.filter_field(name, name, "number" if any(n in kind for n in numeric) else "text")
              for name, kind in columns_of(table)]
    return fk.vstack(
        fk.filter_editor(row_filter, fields),
        fk.hstack(fk.text(f"Filter {table}"), fk.spacer(), fk.button("Apply Filter", apply_filter)),
    )


def chartable() -> bool:
    """A label and a number per row, not too many rows: a bar chart too."""
    r = result.get()
    return r.num_columns == 2 and 0 < r.num_rows <= 500 and (
        pa.types.is_floating(r.schema.field(1).type) or pa.types.is_integer(r.schema.field(1).type))


show_chart = fk.computed(chartable)


def inspector() -> fk.View:
    r, rows = result.get(), selection.get()
    if not rows or rows[0] >= r.num_rows:
        return fk.text("No row selected").padding(12)
    values = r.slice(rows[0], 1).to_pylist()[0]
    return fk.vstack(
        fk.text(f"Row {rows[0] + 1:,} of {r.num_rows:,}"),
        fk.grid([[fk.text(k), fk.text("NULL" if v is None else str(v))] for k, v in values.items()], align={1: "end"}),
        fk.spacer(),
    ).padding(12)


results = fk.table(result.get, selection, sort_in_place=False, on_sort=sort)
content = fk.split(
    fk.text_editor(sql, syntax="sql", font="monospaced 13").accessibility_label("Query"),
    fk.vstack(
        fk.dynamic(filter_bar),
        results,
        # The chart reads the result only while it's chartable: a new result
        # reaches it before the dynamic takes it away.
        fk.dynamic(lambda: fk.bar_chart(lambda: result.get() if chartable() else {}).height(220)
                   .accessibility_label("Chart") if show_chart.get() else fk.vstack()),
        fk.hstack(fk.text(status.get), fk.spacer(), fk.progress(lambda: None if busy.get() else 1.0).hidden(lambda: not busy.get())),
        spacing=6,
    ),
    stacked=True, position=160,
)
sidebar = fk.vstack(
    fk.sidebar(sections, selection=picked, icon=icon),
    fk.watch(on_pick),
)


def window() -> fk.Window:
    return (fk.Window("SQL Browser", size=(1100, 720), view=content.padding(8))
            .sidebar(sidebar)
            .inspector(fk.dynamic(inspector))
            .toolbar([fk.toolbar_button("run", "Run", "play.fill", run_editor)]))


# ---- self-checks (CHECK=all) ----

ci = bool(os.environ.get("CI"))


def when(condition, then, timeout: float = 30.0) -> None:
    t.wait_until(timeout, condition, lambda ok: fk.later(lambda: then(ok)))


def idle() -> bool:
    return not busy.get()


def checks() -> None:
    folder = tempfile.mkdtemp(prefix="ferrokit-sql-")
    path = os.path.join(folder, "sample.sqlite")
    t0 = time.perf_counter()

    def made(_) -> None:
        ms = (time.perf_counter() - t0) * 1e3
        with closing(sqlite3.connect(path)) as db:
            n = db.execute("SELECT count(*) FROM orders").fetchone()[0]
        t.check("sample-db", n == ORDERS, f"{n:,} orders written in {ms / 1e3:.1f} s ({os.path.getsize(path) / 1e6:.0f} MB)")
        open_database(path)
        names = [n for n, _ in schema.get()]
        want = ["big_orders", "customers", "orders", "orders_by_customer", "products"]
        t.check("schema-sidebar", names == want and t.outline_selected() is None, f"{names}")
        fk.windows()[0].bring_to_front()
        when(lambda: t.outline_select("orders"), first_table, 5)  # once the sidebar shows the schema
    fk.spawn(lambda: make_sample(path), made)


def first_table(picked_ok: bool) -> None:
    t0 = time.perf_counter()

    def shown(ok: bool) -> None:
        ms = (time.perf_counter() - t0) * 1e3
        rows, row0 = t.table_rows(), t.table_row(0)
        t.check("million-rows", ok and picked_ok and rows == ORDERS and t.text_of("Query") == 'SELECT * FROM "orders";'
                and (ms < 8000 or ci), f"orders: {rows:,} rows {ms:.0f} ms after picking it (budget 8000); "
                f"query {t.text_of('Query')!r}; first row {row0}")
        t.check("inspector-row", "No row selected" in t.labels(), "nothing selected yet")
        t.table_select([2])

        def selected() -> None:
            t.check("inspector-shows-row", "Row 3 of 1,000,000" in t.labels() and "customer_id" in t.labels(),
                    f"after selecting row 3: {[x for x in t.labels() if x.startswith('Row')]}")
            sort_million()
        fk.later(selected)
    when(lambda: idle() and result.get().num_rows > 0, shown)


def sort_million() -> None:
    t0 = time.perf_counter()
    t.table_sort("total", False)

    def sorted_(ok: bool) -> None:
        ms = (time.perf_counter() - t0) * 1e3
        cols = t.table_columns()
        i = cols.index("total")
        top, nxt = (float(t.table_row(r)[i].replace(",", "")) for r in (0, 1))
        with closing(sqlite3.connect(db_path.get())) as db:
            best = db.execute("SELECT max(total) FROM orders").fetchone()[0]
        t.check("sort-in-database", ok and top == best and top >= nxt and ran.order == ("total", False),
                f"1,000,000 rows by total, descending, in SQL: {ms:.0f} ms; top {top} (max {best}), next {nxt}")
        query_error()
    when(lambda: idle() and ran.order is not None, sorted_)


def query_error() -> None:
    rows = t.table_rows()
    t.edit("Query", "SELEC nothing")
    t.press("Run")

    def failed(ok: bool) -> None:
        kept = t.table_rows() == rows
        t.check("query-error", ok and "syntax error" in status.get() and kept and picked.get() is None,
                f"status {status.get()!r}; the last result stays: {kept}; sidebar deselected: {picked.get() is None}")
        aggregate()
    when(lambda: idle() and status.get().startswith("Error"), failed)


def aggregate() -> None:
    q = "SELECT substr(ordered_at, 1, 7) AS month, round(sum(total)) AS sales FROM orders GROUP BY month"
    t.edit("Query", q)
    t.press("Run")

    def done(ok: bool) -> None:
        with closing(sqlite3.connect(db_path.get())) as db:
            want = db.execute(q).fetchall()
        rows = t.table_rows()
        t.check("aggregate", ok and rows == len(want) == 72 and t.table_row(0)[0] == want[0][0],
                f"{rows} months; first {t.table_row(0)}")
        t.check("chart-bars", t.exists("Chart"), "a two-column result shows as a bar chart")
        cancel_stale()
    when(lambda: idle() and result.get().num_columns == 2, done)


def cancel_stale() -> None:
    t.edit("Query", "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c WHERE x < 500000000) SELECT count(*) FROM c")
    t.press("Run")
    t0 = time.perf_counter()

    def newer() -> None:
        t.edit("Query", "SELECT 42 AS answer")
        t.press("Run")

        def done(ok: bool) -> None:
            ms = (time.perf_counter() - t0) * 1e3
            t.check("cancel-stale", ok and t.table_row(0) == ["42"] and ms < 2000 and "Chart" not in t.labels(),
                    f"the newer query shows {t.table_row(0)} after {ms:.0f} ms (the slow one alone takes many seconds)")
            filter_rows()
        when(lambda: idle() and result.get().column_names == ["answer"], done, 5)
    fk.later(lambda: fk.later(newer))


def filter_rows() -> None:
    t.outline_select("customers")

    def picked_(ok: bool) -> None:
        row_filter.set(fk.Filter([("name", "begins_with", "D"), ("id", "<=", 500)]))
        t.press("Apply Filter")

        def done(ok2: bool) -> None:
            query = t.text_of("Query")
            rows = t.table_rows()
            names = all(t.table_row(r)[1].startswith("D") for r in range(min(rows, 30)))
            t.check("filter-rows", ok and ok2 and query == 'SELECT * FROM "customers" WHERE ("name" LIKE \'D%\' ESCAPE \'\\\' AND "id" <= 500);'
                    and 0 < rows < 500 and names and source.get() == "customers",
                    f"ran {query!r}: {rows} rows, names start with D: {names}")
            writes()
        when(lambda: idle() and "WHERE" in ran.query, done)
    when(lambda: idle() and source.get() == "customers", picked_)


def writes() -> None:
    t.edit("Query", "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT); "
                    "INSERT INTO notes (body) VALUES ('first'), ('second'), (NULL);")
    t.press("Run")

    def done(ok: bool) -> None:
        said = status.get()
        listed = t.outline_select("notes")
        t.check("write-refreshes-schema", ok and said == "3 rows changed" and listed,
                f"status {said!r}; notes in the sidebar: {listed}")
        when(lambda: idle() and source.get() == "notes", finish)
    when(lambda: idle() and "changed" in status.get(), done)


def finish(ok: bool) -> None:
    t.check("null-cells", ok and t.table_rows() == 3 and t.table_row(2)[1] == "", f"notes rows {[t.table_row(r) for r in range(t.table_rows())]}")
    problems = t.ax_audit()
    t.check("accessibility-audit", not problems, f"controls VoiceOver can't name: {problems}")
    mb = t.footprint_mb()
    t.check("memory", mb < 1500, f"footprint {mb:.0f} MB after a million-row result (budget 1500)")
    if snap := os.environ.get("SNAP"):
        t.snapshot(snap)
    failures = t.failures()
    t.check("no-failures", not failures, f"{failures}")
    t.finish()


def start() -> None:
    path = sys.argv[1] if len(sys.argv) > 1 else sample_path()
    if os.path.exists(path):
        open_database(path)
    else:
        status.set("Making the sample database…")
        fk.spawn(lambda: make_sample(path), lambda _: open_database(path))


app = fk.App("SQL Browser")
app.window(window())
app.run(on_launch=checks if os.environ.get("CHECK") == "all" else start)
