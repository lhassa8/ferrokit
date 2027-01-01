"""Ferrokit for Python: native Mac apps made of real AppKit controls.

Python describes the interface and handles events; Ferrokit's Rust engine
builds and updates the AppKit views. An alpha: the API may still change
(STABILITY.md).
"""
from importlib.metadata import PackageNotFoundError as _NotFound
from importlib.metadata import version as _version

try:
    __version__ = _version("ferrokit")
except _NotFound:  # run from a source tree that isn't installed
    __version__ = "0+unknown"

from ._ferrokit import (  # noqa: F401
    prefers_reduced_motion,
    is_right_to_left,
    Animation,
    Keyframes,
    Painter,
    Shadow,
    WebPage,
    MenuBarExtra,
    animate,
    animated,
    keyframes,
    stop_animation,
    has_liquid_glass,
    system_colors,
    toolbar_popover,
    canvas,
    native,
    gauge,
    rating,
    link,
    path_control,
    radio_group,
    tabs,
    token_field,
    pdf_view,
    video_player,
    web_view,
    column_browser,
    notify,
    cancel_notification,
    notifications_supported,
    print_view,
    pdf_data,
    save_pdf,
    reveal_in_finder,
    file_dates,
    has_full_disk_access,
    asks_before_reading,
    share_button,
    FULL_DISK_ACCESS_SETTINGS,
    alert,
    App,
    CrashReport,
    area_chart,
    bar_chart,
    batch,
    untrack,
    button,
    Cancel,
    checkbox,
    Clipboard,
    collection,
    color_well,
    Column,
    column,
    Computed,
    computed,
    date_picker,
    disclosure,
    divider,
    dock_badge,
    dynamic,
    dynamic_submenu,
    Filter,
    filter_editor,
    filter_field,
    FilterField,
    focused_window,
    for_each,
    form,
    form_content,
    form_row,
    FormRow,
    grid,
    group_box,
    heatmap,
    help_button,
    histogram,
    hstack,
    image,
    is_dark,
    t,
    t_plural,
    language,
    set_language,
    plural_category,
    parse_strings,
    format_number,
    format_date,
    local_day,
    local_day_start,
    today,
    weekday,
    later,
    line_chart,
    menu_button,
    menu_command,
    menu_item,
    menu_separator,
    MenuItem,
    move_to_trash,
    Node,
    node,
    open_panel,
    open_settings,
    open_url,
    open_window,
    open_tab,
    outline,
    picker,
    pie_chart,
    progress,
    quit,
    read_stored,
    remove_stored,
    write_stored,
    save_panel,
    scatter_chart,
    scroll,
    search_field,
    Section,
    section,
    secure_field,
    segmented,
    set_appearance,
    set_dock_badge,
    set_undoable,
    sheet,
    SheetHandle,
    sidebar,
    Signal,
    slider,
    spacer,
    sparkline,
    split,
    stepper,
    stored,
    stream,
    Stream,
    submenu,
    text_editor,
    text_field,
    time_picker,
    toggle,
    toolbar_button,
    toolbar_command,
    toolbar_fixed_space,
    toolbar_group,
    toolbar_picker,
    toolbar_search,
    toolbar_space,
    ToolbarItem,
    Reporter,
    Resource,
    undoable,
    View,
    vstack,
    watch,
    Window,
    WindowRef,
    windows,
    zstack,
    # documents and text (Py5)
    choose_documents,
    close_quick_look,
    customize_toolbar_item,
    Document,
    document_edited,
    DocumentType,
    focused_value,
    format_menu,
    is_quick_look_open,
    new_document,
    open_document,
    quick_look,
    recent_documents,
    regain_access,
    related_files,
    RelatedFiles,
    remember_access,
    revert_document,
    save_document,
    save_document_as,
    set_recent_documents,
    show_welcome,
    Syntax,
    TextStyle,
    thumbnail,
    welcome_window,
)
# Signatures reshaped in the API review, and the names they replaced (each
# warns for one release; see _compat.py).
from ._compat import (  # noqa: F401
    can_perform,
    combo_box,
    perform,
    spawn,
    spawn_with_progress,
    stacked_bar_chart,
    table,
    text,
    reduce_motion,
    right_to_left,
    perform_in,
    can_perform_in,
    focused_value_in,
    undoable_in,
)
from ._aio import (  # noqa: F401
    alert_async,
    open_panel_async,
    Reply,
    save_panel_async,
    sheet_async,
    spawn_local,
)


def _show_in_process(tbl, title):
    """`show` in a child process: the table goes over as an Arrow file in the
    temporary folder, which the child removes once it has read it."""
    import os
    import subprocess
    import sys
    import tempfile

    import pyarrow as pa

    if not sys.executable:  # empty in an app made with `ferrokit bundle`, which has no interpreter to start
        raise RuntimeError("fk.show(..., process=True) needs a Python interpreter to start, and a bundled app has none: "
                           "call fk.show(data) without it, which opens the window in this app")
    fd, path = tempfile.mkstemp(prefix="ferrokit-show-", suffix=".arrow")
    with os.fdopen(fd, "wb") as f, pa.ipc.new_file(f, tbl.schema) as writer:
        writer.write_table(tbl)
    return subprocess.Popen([sys.executable, "-m", "ferrokit._show", path, title])


def _filter_mask(tbl, f):
    """The rows of the pyarrow table `tbl` that the Filter `f` lets
    through, as a boolean array (pyarrow.compute, no per-row Python)."""
    import pyarrow as pa
    import pyarrow.compute as pc

    texts = {"contains": pc.match_substring, "begins_with": pc.starts_with, "ends_with": pc.ends_with}
    numbers = {"==": pc.equal, "!=": pc.not_equal, "<": pc.less, ">": pc.greater, "<=": pc.less_equal,
               ">=": pc.greater_equal}
    parts = []
    for rule in f.rules:
        if isinstance(rule, Filter):
            parts.append(_filter_mask(tbl, rule))
            continue
        key, op, value = rule
        if key not in tbl.column_names:
            continue
        col = tbl[key]
        if op in texts:
            m = texts[op](pc.cast(col, pa.string()), str(value), ignore_case=True)
        elif op in ("is", "is_not"):
            m = pc.equal(pc.cast(col, pa.string()), str(value))
            if op == "is_not":
                parts.append(pc.fill_null(pc.invert(m), True))  # a missing value "is not" anything
                continue
        elif op in numbers:
            if value != value:  # a number not filled in yet: left out
                continue
            m = numbers[op](col, value)
        else:
            continue
        parts.append(pc.fill_null(m, False))  # a missing value fails every other test
    every = pa.array([True] * tbl.num_rows) if tbl.num_rows else pa.array([], pa.bool_())
    if not parts:
        return every
    combined = parts[0]
    for m in parts[1:]:
        combined = pc.and_(combined, m) if f.combine == "all" else pc.or_(combined, m)
    return pc.invert(combined) if f.combine == "none" else combined


def _searchable(tbl):
    """`tbl` with its string_view columns (how Polars hands text over) as
    large_string, which pyarrow's substring search reads; it can't read
    string_view yet."""
    import pyarrow as pa

    if not any(pa.types.is_string_view(f.type) for f in tbl.schema):
        return tbl
    return tbl.cast(pa.schema([pa.field(f.name, pa.large_string(), f.nullable) if pa.types.is_string_view(f.type) else f
                               for f in tbl.schema]))


def _search_mask(tbl, columns, q):
    """The rows of `tbl` with `q` in any of `columns`, ignoring case."""
    import pyarrow.compute as pc

    mask = None
    for name in columns:
        m = pc.fill_null(pc.match_substring(tbl[name], q, ignore_case=True), False)
        mask = m if mask is None else pc.or_(mask, m)
    return mask


def show(data, title="Data", *, process=None):
    """Shows a data frame (anything with __arrow_c_stream__: Polars, pandas,
    pyarrow) in a native window: every row, sortable by any column, a
    toolbar search over the text columns, a filter editor over every column
    (the toolbar's Filter), and the selected row in an inspector.

    Returns when the app quits; called while an app is running, it opens a
    window and returns at once. With `process=True` (the default in a
    Jupyter notebook, whose kernel can't run an app) the window opens in a
    separate Python process, which gets a copy of the data, and `show`
    returns the process (a `subprocess.Popen`). An app made with `ferrokit
    bundle` has no interpreter to start, so there it's a RuntimeError."""
    import sys

    try:
        import pyarrow as pa
        import pyarrow.compute as pc
    except ModuleNotFoundError as e:
        if e.name != "pyarrow":
            raise
        raise ModuleNotFoundError("fk.show needs pyarrow: `pip install pyarrow`", name="pyarrow") from None

    tbl = data if isinstance(data, pa.Table) else pa.table(data)
    if process is None:
        process = "ipykernel" in sys.modules and not windows()
    if process:
        return _show_in_process(tbl, title)
    tbl = _searchable(tbl)
    text_columns = [f.name for f in tbl.schema
                    if pa.types.is_string(f.type) or pa.types.is_large_string(f.type) or pa.types.is_string_view(f.type)]
    numeric = [f.name for f in tbl.schema if pa.types.is_integer(f.type) or pa.types.is_floating(f.type)]
    query = Signal("")
    rule = Signal(Filter())
    filtering = Signal(False)
    inspector_hidden = Signal(True)
    selection = Signal([])

    @computed
    def rows():
        shown = tbl
        f = rule.get()
        if not f.is_empty:
            shown = shown.filter(_filter_mask(shown, f))
        q = query.get().strip()
        if q and text_columns:
            shown = shown.filter(_search_mask(shown, text_columns, q))
        return shown

    def details():
        r, sel = rows(), selection.get()
        if not sel or sel[0] >= r.num_rows:
            return text("No row selected", color="secondary").padding(12)
        values = r.slice(sel[0], 1).to_pylist()[0]
        return vstack(
            grid([[text(k, color="secondary"), text("—" if v is None else str(v))] for k, v in values.items()]),
            spacer(),
        ).padding(12)

    def status():
        n, picked = rows().num_rows, len(selection.get())
        out = f"{n:,} of {tbl.num_rows:,} rows"
        return out + (f" · {picked:,} selected" if picked else "")

    fields = [filter_field(f.name, f.name, "number" if f.name in numeric else "text") for f in tbl.schema]
    view = vstack(
        filter_editor(rule, fields).hidden(lambda: not filtering.get()),
        table(rows, selection),
        text(status, font="caption", color="secondary").padding(6),
        spacing=0,
    )
    window = (Window(title, size=(1100, 700), view=view)
              .inspector(dynamic(details), hidden=inspector_hidden)
              .toolbar([
                  toolbar_button("filter", "Filter", "line.3.horizontal.decrease.circle",
                                 lambda: filtering.set(not filtering.get())),
                  toolbar_space(),
                  toolbar_search("search", query),
              ]))
    if windows():
        open_window(window)
        return
    app = App(title)
    app.window(window)
    app.run()


# Everything above, for type checkers' strict mode (which reads only names
# listed here as the package's own). tests/test_types.py keeps it complete.
__all__ = [
    "__version__",
    "alert",
    "alert_async",
    "animate",
    "animated",
    "Animation",
    "App",
    "area_chart",
    "asks_before_reading",
    "bar_chart",
    "batch",
    "button",
    "can_perform",
    "can_perform_in",
    "Cancel",
    "cancel_notification",
    "canvas",
    "checkbox",
    "choose_documents",
    "Clipboard",
    "close_quick_look",
    "collection",
    "color_well",
    "Column",
    "column",
    "column_browser",
    "combo_box",
    "Computed",
    "computed",
    "CrashReport",
    "customize_toolbar_item",
    "date_picker",
    "disclosure",
    "divider",
    "dock_badge",
    "Document",
    "document_edited",
    "DocumentType",
    "dynamic",
    "dynamic_submenu",
    "file_dates",
    "Filter",
    "filter_editor",
    "filter_field",
    "FilterField",
    "focused_value",
    "focused_value_in",
    "focused_window",
    "for_each",
    "form",
    "form_content",
    "form_row",
    "format_date",
    "format_menu",
    "format_number",
    "FormRow",
    "FULL_DISK_ACCESS_SETTINGS",
    "gauge",
    "grid",
    "group_box",
    "has_full_disk_access",
    "has_liquid_glass",
    "heatmap",
    "help_button",
    "histogram",
    "hstack",
    "image",
    "is_dark",
    "is_quick_look_open",
    "is_right_to_left",
    "keyframes",
    "Keyframes",
    "language",
    "later",
    "line_chart",
    "link",
    "local_day",
    "local_day_start",
    "menu_button",
    "menu_command",
    "menu_item",
    "menu_separator",
    "MenuBarExtra",
    "MenuItem",
    "move_to_trash",
    "native",
    "new_document",
    "Node",
    "node",
    "notifications_supported",
    "notify",
    "open_document",
    "open_panel",
    "open_panel_async",
    "open_settings",
    "open_tab",
    "open_url",
    "open_window",
    "outline",
    "Painter",
    "parse_strings",
    "path_control",
    "pdf_data",
    "pdf_view",
    "perform",
    "perform_in",
    "picker",
    "pie_chart",
    "plural_category",
    "prefers_reduced_motion",
    "print_view",
    "progress",
    "quick_look",
    "quit",
    "radio_group",
    "rating",
    "read_stored",
    "recent_documents",
    "reduce_motion",
    "regain_access",
    "related_files",
    "RelatedFiles",
    "remember_access",
    "remove_stored",
    "Reply",
    "Reporter",
    "Resource",
    "reveal_in_finder",
    "revert_document",
    "right_to_left",
    "save_document",
    "save_document_as",
    "save_panel",
    "save_panel_async",
    "save_pdf",
    "scatter_chart",
    "scroll",
    "search_field",
    "section",
    "Section",
    "secure_field",
    "segmented",
    "set_appearance",
    "set_dock_badge",
    "set_language",
    "set_recent_documents",
    "set_undoable",
    "Shadow",
    "share_button",
    "sheet",
    "sheet_async",
    "SheetHandle",
    "show",
    "show_welcome",
    "sidebar",
    "Signal",
    "slider",
    "spacer",
    "sparkline",
    "spawn",
    "spawn_local",
    "spawn_with_progress",
    "split",
    "stacked_bar_chart",
    "stepper",
    "stop_animation",
    "stored",
    "Stream",
    "stream",
    "submenu",
    "Syntax",
    "system_colors",
    "t",
    "t_plural",
    "table",
    "tabs",
    "text",
    "text_editor",
    "text_field",
    "TextStyle",
    "thumbnail",
    "time_picker",
    "today",
    "toggle",
    "token_field",
    "toolbar_button",
    "toolbar_command",
    "toolbar_fixed_space",
    "toolbar_group",
    "toolbar_picker",
    "toolbar_popover",
    "toolbar_search",
    "toolbar_space",
    "ToolbarItem",
    "undoable",
    "undoable_in",
    "untrack",
    "video_player",
    "View",
    "vstack",
    "watch",
    "web_view",
    "WebPage",
    "weekday",
    "welcome_window",
    "Window",
    "WindowRef",
    "windows",
    "write_stored",
    "zstack",
]
