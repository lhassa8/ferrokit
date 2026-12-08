"""`python -m ferrokit._show <file.arrow> <title>`: the window of
`ferrokit.show(df, process=True)` (as a Jupyter notebook uses it). Reads the
Arrow file `show` wrote, removes it, and shows the table."""
import os
import sys

import pyarrow as pa

import ferrokit as fk
from ferrokit import testing


def main() -> None:
    path, title = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else "Data"
    with pa.memory_map(path) as source:
        table = pa.ipc.open_file(source).read_all()
    os.remove(path)
    if os.environ.get("FERROKIT_SHOW_CHECK"):  # tests: report what arrived, then quit
        def check() -> None:
            print(f"SHOWN {table.num_rows} {testing.table_rows()}", flush=True)
            fk.quit()
        app = fk.App(title)
        app.window(fk.Window(title, view=fk.table(table)))
        app.run(on_launch=check)
        return
    fk.show(table, title, process=False)


if __name__ == "__main__":
    main()
