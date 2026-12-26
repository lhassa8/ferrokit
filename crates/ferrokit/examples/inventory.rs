//! A document app whose documents are edited in a table: a stock list, saved
//! as plain text (the owner, then a line for each item).
//! `cargo run --release -p ferrokit --example inventory`; `CHECK=all` runs
//! its self-checks: what's being typed in a cell or a field is part of the
//! document when it's saved, closed or the app quits.

use std::path::Path;
use std::rc::Rc;

use ferrokit::*;

#[derive(Clone, Default, PartialEq)]
struct Stock {
    owner: String,
    items: Vec<String>,
}

fn read(path: &Path) -> std::io::Result<Stock> {
    let text = std::fs::read_to_string(path)?;
    let mut lines = text.lines().map(String::from);
    Ok(Stock { owner: lines.next().unwrap_or_default(), items: lines.collect() })
}

fn write(stock: &Stock, path: &Path) -> std::io::Result<()> {
    let lines: Vec<&str> = std::iter::once(&*stock.owner).chain(stock.items.iter().map(|i| &**i)).collect();
    std::fs::write(path, lines.join("\n"))
}

fn inventory() -> DocumentType<Stock> {
    let empty = || Stock { owner: String::new(), items: vec!["New item".into()] };
    DocumentType::new(&["stock"], empty, |doc: &Document<Stock>| {
        let content = *doc.content();
        let model = Rc::new(TableModel::new(vec![Column::text("item", "Item", |i: &String| i.clone()).width(300.0).editable(true)]));
        let owner = Signal::new(String::new());
        self_checks::made(&model);
        let shown = model.clone();
        vstack((
            // The field is a draft: the document has it once it's left.
            text_field(&owner).placeholder("Owner").on_commit(move || {
                let stock = Stock { owner: owner.get_untracked(), ..content.get_untracked() };
                content.set_if_changed(stock);
            }),
            // Shows what the document has now: read, edited or reverted.
            watch(move || {
                let stock = content.get();
                owner.set_if_changed(stock.owner);
                // (New rows end an edit: only if they are new.)
                if *shown.rows() != stock.items {
                    shown.set_rows(stock.items);
                }
            }),
            table(&model).on_edit(move |row, _, text| content.update(|s| s.items[row] = text)).accessibility_label("Items"),
        ))
        .spacing(8.0)
        .padding(12.0)
    })
    .read(read)
    .write(write)
    .size(360.0, 300.0)
}

fn main() {
    let checks = std::env::var("CHECK").is_ok_and(|v| v == "all");
    App::new("Inventory")
        .documents(inventory())
        .on_launch(move || {
            if checks {
                self_checks::run();
            }
        })
        .run();
}

// ---- self-checks ----

mod self_checks {
    use std::cell::RefCell;
    use std::rc::Rc;

    use ferrokit::testing::{check, input, menu_key, press_sheet_button, steps};
    use ferrokit::*;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSApplication, NSTableView, NSTextField, NSView};

    thread_local! {
        /// The last document's table (only while the checks run).
        static TABLE: RefCell<Option<Rc<TableModel<String>>>> = const { RefCell::new(None) };
    }

    pub fn made(model: &Rc<TableModel<String>>) {
        if std::env::var("CHECK").is_ok() {
            TABLE.set(Some(model.clone()));
        }
    }

    fn table() -> Retained<NSTableView> {
        TABLE.with_borrow(|t| t.as_ref().expect("a document is open").table_view())
    }

    fn owner(w: &WindowRef) -> Retained<NSTextField> {
        fn find(view: &NSView) -> Option<Retained<NSTextField>> {
            view.subviews().iter().find_map(|v| match v.downcast_ref::<NSTextField>().filter(|f| f.isEditable()) {
                Some(f) => Some(objc2::Message::retain(f)),
                None if v.downcast_ref::<NSTableView>().is_some() => None,
                None => find(&v),
            })
        }
        find(&w.ns().contentView().expect("a content view")).expect("the owner's field")
    }

    /// Begins typing `text` in the first item's cell or in the owner's field,
    /// without ending the edit.
    fn begin(w: &WindowRef, cell: bool, text: &str) {
        if cell {
            table().editColumn_row_withEvent_select(0, 0, None, true);
        } else {
            w.ns().makeFirstResponder(Some(&owner(w)));
        }
        input::type_text(w, text);
    }

    /// The text being typed, if a field is being edited.
    fn typing(w: &WindowRef) -> Option<String> {
        w.ns().firstResponder()?.downcast::<objc2_app_kit::NSText>().ok().map(|t| t.string().to_string())
    }

    /// Asks the app's delegate whether the app may quit, as ⌘Q does; whether
    /// it may at once.
    fn quits_at_once() -> bool {
        let app = NSApplication::sharedApplication(objc2::MainThreadMarker::new().unwrap());
        let delegate = app.delegate().expect("a delegate");
        // SAFETY: AppKit's own method, which ferrokit's delegate has.
        let reply: usize = unsafe { objc2::msg_send![&*delegate, applicationShouldTerminate: &*app] };
        reply == 1
    }

    /// The document's window: the only one open.
    fn w() -> WindowRef {
        windows().into_iter().next().expect("a window is open")
    }

    pub fn run() {
        let path = std::env::temp_dir().join(format!("ferrokit-inventory-{}.stock", std::process::id()));
        std::fs::write(&path, "Ada\nRope\nLamp").expect("a file to open");
        open_document(&path).expect("the document opens");
        let mut all: Vec<Box<dyn FnOnce()>> = Vec::new();
        macro_rules! then {
            (|$($v:ident),*| $body:block) => {{ $(let $v = $v.clone();)* all.push(Box::new(move || $body)); }};
        }
        // Nothing being typed, and nothing unsaved.
        macro_rules! clean {
            () => {
                then!(| | { w().ns().makeFirstResponder(None); });
                then!(| | { save_document(&w()).expect("saved"); });
            };
        }
        then!(| | { input::ready(&w()); });
        then!(| | { check("ready", input::ready(&w()), "the window is in front"); });
        for (name, cell) in [("cell", true), ("field", false)] {
            let file = { let path = path.clone(); move || std::fs::read_to_string(&path).unwrap_or_default().replace('\n', "|") };
            // ⌘S writes what's being typed, and typing goes on.
            clean!();
            then!(| | { begin(&w(), cell, "saved"); });
            then!(| | {
                check(&format!("{name}-typing"), typing(&w()).as_deref() == Some("saved"), format!("{:?}", typing(&w())));
                menu_key("s", &[Modifier::Command]);
            });
            then!(|file| {
                let (file, edited) = (file(), document_edited(&w()));
                check(&format!("{name}-save"), file.contains("saved") && !edited, format!("the file has {file:?}; edited {edited}"));
            });
            // The keyboard is where it was: in the field, after what was
            // typed, or in the table.
            then!(| | {
                let table = w().ns().firstResponder().is_some_and(|r| r.downcast::<NSTableView>().is_ok());
                if !cell {
                    input::type_text(&w(), "!");
                }
                check(&format!("{name}-keyboard"), table == cell, format!("in the table {table}"));
            });
            then!(| | {
                let text = typing(&w());
                check(&format!("{name}-goes-on"), text.as_deref() == (!cell).then_some("saved!"), format!("{text:?}"));
            });
            // Closing the window asks, as for any other change.
            clean!();
            then!(| | { begin(&w(), cell, "closed"); });
            then!(| | {
                // As a click on the close button.
                w().ns().performClose(None);
            });
            then!(| | {
                let open = !windows().is_empty();
                check(&format!("{name}-close"), open && document_edited(&w()) && press_sheet_button(&w(), "Cancel"), format!("still open {open}"));
            });
            // (Closed without a question, there's nothing to go on with.)
            then!(|path| {
                if windows().is_empty() {
                    open_document(&path).expect("the document opens again");
                }
            });
            // So does quitting.
            clean!();
            then!(| | { begin(&w(), cell, "quit"); });
            then!(| | {
                let (typed, clean) = (typing(&w()), !document_edited(&w()));
                // (As AppKit asks: outside the step's own batch.)
                later(move || {
                    let at_once = quits_at_once();
                    check(&format!("{name}-quit"), typed.as_deref() == Some("quit") && clean && !at_once, format!("typing {typed:?} in a saved document {clean}; quits without asking {at_once}"));
                });
            });
            then!(| | {
                let edited = document_edited(&w());
                let asked = press_sheet_button(&w(), "Cancel");
                check(&format!("{name}-quit-asks"), asked && edited, format!("asked {asked}, edited {edited}"));
            });
        }
        all.push(Box::new(move || {
            _ = std::fs::remove_file(&path);
            TABLE.set(None);
        }));
        steps(250, all);
    }
}
