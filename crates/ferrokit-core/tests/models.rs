//! The table and text models on the main thread (AppKit allows them nowhere
//! else, and Rust's test harness runs tests on others), without a window:
//! nothing shows on the screen.

use ferrokit_core::table::{CellImage, Column, ColumnState, TableEvent, TableModel};
use ferrokit_core::text::TextModel;
use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, msg_send};
use objc2_app_kit::{NSBackingStoreType, NSButton, NSTableCellView, NSTextAlignment, NSTextField, NSView, NSWindow, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRange, NSRect, NSSize, NSString};

fn main() {
    let tests: [(&str, fn()); 6] = [
        ("text_with_half_an_emoji", text_with_half_an_emoji),
        ("columns_restore_past_unknown_ids", columns_restore_past_unknown_ids),
        ("a_drop_above_a_group_header_ends_the_group_before", a_drop_above_a_group_header_ends_the_group_before),
        ("a_column_that_becomes_editable_is", a_column_that_becomes_editable_is),
        ("an_icon_that_becomes_a_button_is", an_icon_that_becomes_a_button_is),
        ("removing_the_last_selected_row", removing_the_last_selected_row),
    ];
    let only: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with('-')).collect();
    println!("\nrunning {} tests (main thread)", tests.len());
    for (name, test) in tests {
        if only.is_empty() || only.iter().any(|o| name.contains(o.as_str())) {
            objc2::rc::autoreleasepool(|_| test());
            println!("test {name} ... ok");
        }
    }
}

fn text_with_half_an_emoji() {
    let editor = TextModel::new("");
    let units = [0x61u16, 0xD83D, 0x62];
    // SAFETY: the units outlive the call, which copies them.
    let odd: Retained<NSString> = unsafe { msg_send![NSString::alloc(), initWithCharacters: units.as_ptr(), length: units.len()] };
    editor.text_view().setString(&odd);
    assert_eq!(editor.text(), "a\u{FFFD}b");
    editor.set_selection(4..5);
    assert_eq!(editor.text_view().selectedRange(), NSRange::new(2, 1), "offsets still match AppKit's");
}

fn columns(ids: &[&str]) -> Vec<Column<u32>> {
    ids.iter().map(|id| Column::text(id, id, |n: &u32| n.to_string())).collect()
}

fn columns_restore_past_unknown_ids() {
    let table = TableModel::new(columns(&["a", "b", "c"]));
    let state = |id: &str, width| ColumnState { id: id.into(), width };
    table.set_column_state(&[state("gone", 50.0), state("a", 91.0), state("b", 92.0), state("c", 93.0)]);
    let ids: Vec<_> = table.column_state().into_iter().map(|c| c.id).collect();
    assert_eq!(ids, ["a", "b", "c"]);
    table.set_column_state(&[state("c", 91.0), state("gone", 50.0), state("a", 92.0), state("b", 93.0)]);
    let ids: Vec<_> = table.column_state().into_iter().map(|c| c.id).collect();
    assert_eq!(ids, ["c", "a", "b"]);
}

fn a_drop_above_a_group_header_ends_the_group_before() {
    let table = TableModel::new(columns(&["n"]));
    table.set_rows(vec![10, 11, 20, 12, 21]);
    table.set_group_by(Some(Box::new(|n| (n / 10).to_string())));
    // Shown: header 1, rows 0 1 3, header 2, rows 2 4.
    let shown: Vec<_> = (0..table.shown_rows()).map(|v| table.row_at(v)).collect();
    assert_eq!(shown, [None, Some(0), Some(1), Some(3), None, Some(2), Some(4)]);
    let before: Vec<_> = (0..=table.shown_rows()).map(|v| table.drop_before(v)).collect();
    // Above header 2: after row 3, the end of group 1 (it said the end of
    // the whole table). Past the last row: the end.
    assert_eq!(before, [Some(0), Some(0), Some(1), Some(3), Some(4), Some(2), Some(4), None]);
}

/// `table` in a window that is never shown, with its rows laid out (AppKit
/// reuses cells only then).
fn in_a_window(table: &TableModel<u32>) -> Retained<NSWindow> {
    let mtm = MainThreadMarker::new().expect("the main thread");
    let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(300.0, 200.0));
    // SAFETY: a plain window, kept by the caller and not released on closing.
    let window = unsafe {
        let w = NSWindow::initWithContentRect_styleMask_backing_defer(NSWindow::alloc(mtm), frame, NSWindowStyleMask::Titled, NSBackingStoreType::Buffered, false);
        w.setReleasedWhenClosed(false);
        w
    };
    let scroll = table.scroll_view();
    scroll.setFrame(frame);
    window.setContentView(Some(&scroll));
    scroll.layoutSubtreeIfNeeded();
    window
}

fn cell(table: &TableModel<u32>, column: isize, row: isize) -> Retained<NSView> {
    table.scroll_view().layoutSubtreeIfNeeded();
    table.table_view().viewAtColumn_row_makeIfNecessary(column, row, true).expect("a cell")
}

fn a_column_that_becomes_editable_is() {
    let table = TableModel::new(columns(&["n"]));
    table.set_rows((0..5).collect());
    let _window = in_a_window(&table);
    let field = |t: &TableModel<u32>| cell(t, 0, 0).downcast::<NSTextField>().expect("a text cell");
    assert!(!field(&table).isEditable());
    table.set_columns(vec![Column::text("n", "n", |n: &u32| n.to_string()).editable(true)]);
    assert!(field(&table).isEditable(), "a cell from the reuse queue follows the new column");
    table.set_columns(columns(&["n"]));
    assert!(!field(&table).isEditable());
}

fn an_icon_that_becomes_a_button_is() {
    let icon = |number: bool| {
        let c = if number { Column::number("n", "n", |n: &u32| f64::from(*n)) } else { Column::text("n", "n", |n: &u32| n.to_string()) };
        c.icon(|_| Some(CellImage::Symbol("star".into())))
    };
    let buttons = |t: &TableModel<u32>| cell(t, 0, 0).subviews().iter().filter(|v| (*v).clone().downcast::<NSButton>().is_ok()).count();
    let table = TableModel::new(vec![icon(false)]);
    table.set_rows((0..5).collect());
    let _window = in_a_window(&table);
    assert_eq!(buttons(&table), 0);
    table.set_columns(vec![icon(true).icon_action("Open")]);
    assert_eq!(buttons(&table), 1);
    let c = cell(&table, 0, 0).downcast::<NSTableCellView>().expect("an icon cell");
    // SAFETY: the cell's own outlet.
    let text = unsafe { c.textField() }.expect("its text");
    assert_eq!(text.alignment(), NSTextAlignment::Right);
    table.set_columns(vec![icon(false)]);
    assert_eq!(buttons(&table), 0);
}

fn removing_the_last_selected_row() {
    let table = TableModel::new(columns(&["n"]));
    table.set_rows((0..5).collect());
    let _window = in_a_window(&table);
    table.select(&[4]);
    table.drain_events();
    table.remove(0);
    assert_eq!(table.selection(), [3], "the same row, one up");
    // Whatever AppKit reported on the way, it isn't acted on by its
    // indices: they may be from halfway (see `Table`'s drain).
    let events = table.drain_events();
    assert!(events.iter().all(|e| matches!(e, TableEvent::Selection(_))), "{events:?}");
    println!("  (cells made {}; AppKit reported {events:?})", table.cells_created());
    table.remove(3);
    assert_eq!(table.selection(), [0usize; 0]);
}
