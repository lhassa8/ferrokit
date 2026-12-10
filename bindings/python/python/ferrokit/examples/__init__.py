"""Example apps, each a whole app with its own self-checks.

Run one with `python -m ferrokit.examples.<name>`; `CHECK=all` runs its
self-checks and quits. Read them as the long form of the guide:

- `notes`: a document app (plain-text notes; Open Recent, save, revert,
  restoration).
- `sql_browser`: a SQLite browser over a million rows, sorting and
  filtering in the database.
- `native_csv`: a CSV browser (a 200,000-row sample).
- `habits`: cards and progress rings drawn on canvases, a calendar, charts,
  reminders, a menu-bar panel, a printable report.
- `components`: the standard controls and every chart, in a trip budget.
- `chat`: a chat with a local model or a stand-in: history, a reply
  streamed token by token, Stop.
- `settings`: a settings form.

They're in the installed package: copy one into your project to start
from it.
"""
