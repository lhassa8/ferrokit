"""Ferrokit for Python (spike): native Mac apps made of real AppKit controls.

Python describes the interface and handles events; Ferrokit's Rust engine
builds and updates the AppKit views. Not published.
"""

from ._ferrokit import (  # noqa: F401
    alert,
    App,
    bar_chart,
    batch,
    button,
    can_perform,
    checkbox,
    color_well,
    combo_box,
    Computed,
    computed,
    date_picker,
    disclosure,
    divider,
    dock_badge,
    dynamic,
    dynamic_submenu,
    focused_window,
    for_each,
    form,
    form_content,
    form_row,
    FormRow,
    grid,
    group_box,
    help_button,
    hstack,
    image,
    is_dark,
    later,
    menu_button,
    menu_command,
    menu_item,
    menu_separator,
    MenuItem,
    move_to_trash,
    open_panel,
    open_settings,
    open_url,
    open_window,
    perform,
    picker,
    progress,
    quit,
    remove_stored,
    save_panel,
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
    Signal,
    slider,
    spacer,
    spawn,
    split,
    stepper,
    stored,
    stream,
    submenu,
    table,
    text,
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
    undoable,
    View,
    vstack,
    watch,
    Window,
    WindowRef,
    windows,
    zstack,
)


def show(data, title="Data"):
    """Shows a data frame (anything with __arrow_c_stream__: Polars, pandas,
    pyarrow) in a native window: every row, sortable by any column, with a
    toolbar filter over the text columns. Returns when the app quits."""
    import pyarrow as pa
    import pyarrow.compute as pc

    tbl = data if isinstance(data, pa.Table) else pa.table(data)
    texts = [f.name for f in tbl.schema
             if pa.types.is_string(f.type) or pa.types.is_large_string(f.type) or pa.types.is_string_view(f.type)]
    query = Signal("")

    @computed
    def rows():
        q = query.get().strip()
        if not q or not texts:
            return tbl
        mask = None
        for name in texts:
            m = pc.match_substring(tbl[name], q, ignore_case=True)
            mask = m if mask is None else pc.or_(mask, m)
        return tbl.filter(mask)

    view = vstack(
        table(rows),
        text(lambda: f"{rows().num_rows:,} of {tbl.num_rows:,} rows", font="caption", color="secondary").padding(6),
        spacing=0,
    )
    app = App(title)
    app.window(Window(title, size=(1100, 700), view=view).toolbar_search(query))
    app.run()
