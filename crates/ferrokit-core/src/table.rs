//! A real `NSTableView` (in its `NSScrollView`) backed by a typed Rust model.
//!
//! AppKit pulls cell values lazily, during its own layout and scrolling, so
//! the data lives in the model rather than in the host's view code. The model
//! is a cheap handle (`Clone`, main thread only); the native view is created
//! once and updated in place, and removed when the last handle is dropped.
//!
//! User actions (selection, activation, sorting, checkbox toggles, column
//! moves and resizes, drops, pastes) are queued on the model and announced
//! with [`crate::request_redraw`]; the host's table widget drains them.
//!
//! ⌘C copies the selected rows as tab-separated text. Dragging rows out,
//! reordering by drag, file drops and pasting are opt-in
//! ([`TableModel::set_row_drag`], [`TableModel::set_reorderable`],
//! [`TableModel::set_file_drop`], [`TableModel::set_pastes`]).

use std::cell::{Cell, Ref, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSButton, NSControl, NSControlStateValueOff, NSControlStateValueOn, NSControlTextEditingDelegate, NSDragOperation,
    NSDraggingInfo, NSEvent, NSLineBreakMode, NSMenuItem, NSPasteboard, NSPasteboardItem, NSPasteboardTypeFileURL, NSPasteboardTypeURL,
    NSPasteboardTypeString, NSPasteboardTypeTabularText, NSPasteboardWriting, NSResponder, NSScrollView, NSTableColumn,
    NSTableColumnResizingOptions, NSTableView, NSTableViewDataSource, NSTableViewDelegate, NSTableViewDropOperation,
    NSTableViewStyle, NSTextAlignment, NSTextField, NSUserInterfaceItemIdentification, NSView, NSBezierPath, NSColor, NSTableRowView,
};
use objc2_foundation::{
    NSArray, NSIndexSet, NSInteger, NSMutableIndexSet, NSNotification, NSRect, NSSortDescriptor, NSString, NSURL,
};

use crate::ViewId;
use crate::host::mtm;
use crate::kept::{UiCell, UiLocal};

/// A cell's value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Text, shown as is and sorted in natural order.
    Text(String),
    /// A number, right-aligned and sorted numerically.
    Number(f64),
    /// A checkbox.
    Bool(bool),
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Text,
    /// `grouped`: digits grouped as the user's region does (1,234,567).
    Number { decimals: usize, grouped: bool },
    Check,
    /// A bar from 0 to 1 (the value is a number).
    Progress,
    /// A date (the value is seconds since 1970; not finite: none, shown
    /// as `none`'s text).
    Date { time: bool, none: Option<std::rc::Rc<str>>, short: bool },
}

/// A small image shown before a cell's text (see [`Column::icon`]).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum CellImage {
    /// An SF Symbol by name.
    Symbol(String),
    /// The Finder's icon for a file or folder.
    FileIcon(std::path::PathBuf),
    /// An image from its encoded bytes (PNG, JPEG, HEIC, PDF… anything
    /// `NSImage` reads), scaled to fit: a thumbnail of a photo a row holds.
    Image(std::sync::Arc<[u8]>),
}

type IconFn<T> = Box<dyn Fn(&T) -> Option<CellImage>>;
type StyleFn<T> = Box<dyn Fn(&T) -> CellStyle>;

/// How a cell's text looks (see [`Column::style`]): the default for each
/// field is the table's own look.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct CellStyle {
    /// The text's colour.
    pub color: Option<crate::text::Color>,
    /// A tint behind the cell (a changed value, say).
    pub background: Option<crate::text::Color>,
    /// Italic text (a placeholder such as NULL).
    pub italic: bool,
    /// Struck-through text (a row about to be deleted).
    pub strikethrough: bool,
}

impl CellStyle {
    /// The table's own look: change it with the other methods. Each takes a
    /// value computed for the row, so a style reads as one expression:
    /// `CellStyle::new().strikethrough(o.done).color(o.done.then_some(Color::Secondary))`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The text's colour (`None`: the table's own).
    pub fn color(mut self, color: impl Into<Option<crate::text::Color>>) -> Self {
        self.color = color.into();
        self
    }

    /// A tint behind the cell (`None`: no tint).
    pub fn background(mut self, color: impl Into<Option<crate::text::Color>>) -> Self {
        self.background = color.into();
        self
    }

    /// Italic text, when `on`.
    pub fn italic(mut self, on: bool) -> Self {
        self.italic = on;
        self
    }

    /// Struck-through text, when `on`.
    pub fn strikethrough(mut self, on: bool) -> Self {
        self.strikethrough = on;
        self
    }
}

/// A row's group (see [`TableModel::set_group_by`]).
pub type GroupKey<T> = Box<dyn Fn(&T) -> String>;

/// A column: an id (stable, used for sorting and saved state), a title, and
/// how to get the cell value from a row.
pub struct Column<T> {
    id: String,
    title: String,
    width: f64,
    min_width: f64,
    kind: Kind,
    sortable: bool,
    editable: bool,
    fit: bool,
    icon: Option<IconFn<T>>,
    icon_action: Option<String>,
    style: Option<StyleFn<T>>,
    value: Box<dyn Fn(&T) -> Value>,
}

impl<T> Column<T> {
    fn new(id: &str, title: &str, kind: Kind, value: Box<dyn Fn(&T) -> Value>) -> Self {
        Self { id: id.into(), title: title.into(), width: 120.0, min_width: 40.0, kind, sortable: true, editable: false, fit: false, icon: None, icon_action: None, style: None, value }
    }

    /// A text column.
    pub fn text(id: &str, title: &str, value: impl Fn(&T) -> String + 'static) -> Self {
        Self::new(id, title, Kind::Text, Box::new(move |row| Value::Text(value(row))))
    }

    /// A right-aligned number column, sorted numerically. `f64::NAN` is no
    /// value (a database's NULL, say): shown as nothing.
    pub fn number(id: &str, title: &str, value: impl Fn(&T) -> f64 + 'static) -> Self {
        Self::new(id, title, Kind::Number { decimals: 0, grouped: false }, Box::new(move |row| Value::Number(value(row))))
    }

    /// A checkbox column. Clicking a checkbox is reported to `Table::on_toggle`;
    /// the model doesn't change the row itself.
    pub fn check(id: &str, title: &str, value: impl Fn(&T) -> bool + 'static) -> Self {
        Self::new(id, title, Kind::Check, Box::new(move |row| Value::Bool(value(row)))).width(60.0)
    }

    /// A progress bar from 0 to 1 (values outside are clamped). Sorted and
    /// copied as the number; VoiceOver reads it as a percentage.
    pub fn progress(id: &str, title: &str, value: impl Fn(&T) -> f64 + 'static) -> Self {
        Self::new(id, title, Kind::Progress, Box::new(move |row| Value::Number(value(row).clamp(0.0, 1.0)))).width(100.0)
    }

    /// A date column: shown in the user's format and language ("12 Mar
    /// 2024", "Today", "Yesterday"), sorted by date, oldest first;
    /// `None` shows nothing and sorts before every date. Copied as shown.
    /// [`with_time`](Self::with_time) adds the time.
    pub fn date(id: &str, title: &str, value: impl Fn(&T) -> Option<std::time::SystemTime> + 'static) -> Self {
        Self::new(
            id,
            title,
            Kind::Date { time: false, none: None, short: false },
            Box::new(move |row| {
                let secs = value(row).map_or(f64::NEG_INFINITY, |t| match t.duration_since(std::time::UNIX_EPOCH) {
                    Ok(d) => d.as_secs_f64(),
                    Err(e) => -e.duration().as_secs_f64(),
                });
                Value::Number(secs)
            }),
        )
        .width(150.0)
    }

    /// Shows a date column's time too ("Today at 09:41").
    pub fn with_time(mut self) -> Self {
        if let Kind::Date { time, .. } = &mut self.kind {
            *time = true;
        }
        self
    }

    /// A date column in the short style, numbers only ("9/23/22, 4:26 PM";
    /// "23.09.22, 16:26" in German), not relative: a data grid's dates, where
    /// many must fit (the default is "Sep 23, 2022", "Today").
    pub fn short_dates(mut self) -> Self {
        if let Kind::Date { short, .. } = &mut self.kind {
            *short = true;
        }
        self
    }

    /// What a date column shows for `None` (default nothing): "Running"
    /// for a timer with no end yet, "Never" for a file never opened. It
    /// still sorts before every date, and is copied as shown.
    pub fn none_text(mut self, text: &str) -> Self {
        if let Kind::Date { none, .. } = &mut self.kind {
            *none = Some(text.into());
        }
        self
    }

    /// Shows an image before each cell's text (a text or number column),
    /// e.g. a file's icon before its name. `None` leaves the space empty.
    pub fn icon(mut self, image: impl Fn(&T) -> Option<CellImage> + 'static) -> Self {
        self.icon = Some(Box::new(image));
        self
    }

    /// Makes the [`icon`](Self::icon) a button: clicking it reports
    /// `Table::on_icon_click` (and doesn't select the row), as the
    /// arrow beside a linked value that opens what it links to. `label` is
    /// what VoiceOver says for it ("Open the linked row").
    pub fn icon_action(mut self, label: &str) -> Self {
        self.icon_action = Some(label.into());
        self
    }

    /// Styles each cell of a text or number column from its row: a colour,
    /// a background tint, italic or struck-through text. The style is read
    /// when a cell is shown; after changing what it depends on, refresh the
    /// rows ([`TableModel::update_row`]).
    pub fn style(mut self, style: impl Fn(&T) -> CellStyle + 'static) -> Self {
        self.style = Some(Box::new(style));
        self
    }

    /// Sizes the column to its widest content (and its title) whenever the
    /// rows change. Beyond 2,000 rows, it measures a sample spread through
    /// them, so a million rows cost what 2,000 do.
    pub fn fit(mut self) -> Self {
        self.fit = true;
        self
    }

    /// Initial width in points (default 120). The last column then grows to
    /// fill the table's width, and narrows when the window is narrower than
    /// the columns.
    pub fn width(mut self, width: f64) -> Self {
        self.width = width;
        self
    }

    /// Smallest width the user can drag the column to (default 40), and,
    /// for the last column, the narrowest it gets in a narrow window.
    pub fn min_width(mut self, min_width: f64) -> Self {
        self.min_width = min_width;
        self
    }

    /// Decimal places shown for a number column (default 0).
    pub fn decimals(mut self, decimals: usize) -> Self {
        if let Kind::Number { grouped, .. } = self.kind {
            self.kind = Kind::Number { decimals, grouped };
        }
        self
    }

    /// Groups a number column's digits as the user's region does: 1,234,567
    /// in the US, 1.234.567 in Germany, 12,34,567 in India. Off by default,
    /// as a column of years or ids would read 2,026. Sorting is by the
    /// number, unchanged; ⌘C copies what's shown, grouped.
    pub fn grouped(mut self) -> Self {
        if let Kind::Number { decimals, .. } = self.kind {
            self.kind = Kind::Number { decimals, grouped: true };
        }
        self
    }

    /// Lets the user edit this column's text or number cells (double-click,
    /// or Return on the selected row's cell). Finishing an edit (Return, Tab
    /// or a click elsewhere; not Escape) is reported to `Table::on_edit`; the model doesn't change the row: apply it with
    /// [`TableModel::update_row`]. No effect on checkbox columns.
    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    /// Whether a header click sorts by this column (default true).
    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }
}

fn display(kind: &Kind, value: &Value) -> String {
    match (kind, value) {
        (_, Value::Text(s)) => s.clone(),
        (Kind::Date { none: Some(text), .. }, Value::Number(n)) if !n.is_finite() => text.to_string(),
        (Kind::Date { time, short, .. }, Value::Number(n)) => format_date(*n, *time, *short),
        // NaN is no value (a database's NULL): shown as nothing.
        (Kind::Number { .. }, Value::Number(n)) if n.is_nan() => String::new(),
        (Kind::Number { decimals, grouped }, Value::Number(n)) => format_number(*n, *decimals, *grouped),
        (_, Value::Number(n)) => n.to_string(),
        (_, Value::Bool(b)) => if *b { "Yes".into() } else { "No".into() },
    }
}

thread_local! {
    /// The date formatters (date only, date and time), made once: making
    /// one is slow, and a table formats every visible cell.
    static DATE_FORMATS: UiCell<[Option<Retained<objc2_foundation::NSDateFormatter>>; 4]> = const { UiCell::new([None, None, None, None]) };
}

thread_local! {
    /// The user's decimal separator ("." or ","), read once.
    static DECIMAL: UiCell<Option<String>> = const { UiCell::new(None) };
}

/// The user's region's decimal separator: number columns show 78,4 in
/// Germany. (Grouping is `Column::grouped`'s: a column of years or ids
/// would read 2,026.)
fn decimal_separator() -> String {
    DECIMAL.with_borrow_mut(|d| d.get_or_insert_with(|| objc2_foundation::NSLocale::currentLocale().decimalSeparator().to_string()).clone())
}

thread_local! {
    /// The user's grouping: separator, first group's size, later groups' size.
    static GROUPING: UiCell<Option<(String, usize, usize)>> = const { UiCell::new(None) };
}

/// The user's region's digit grouping: ("," 3, 3) in the US, (".", 3, 3)
/// in Germany, (",", 3, 2) in India.
fn grouping() -> (String, usize, usize) {
    GROUPING.with_borrow_mut(|g| {
        g.get_or_insert_with(|| {
            let f = objc2_foundation::NSNumberFormatter::new();
            f.setLocale(Some(&objc2_foundation::NSLocale::currentLocale()));
            f.setNumberStyle(objc2_foundation::NSNumberFormatterStyle::DecimalStyle);
            let separator = f.groupingSeparator().to_string();
            let first = f.groupingSize().max(1);
            let later = match f.secondaryGroupingSize() {
                0 => first,
                n => n,
            };
            (separator, first, later)
        })
        .clone()
    })
}

/// `n` with `decimals` decimals and the user's decimal separator; with
/// `grouped`, its whole part grouped as the user's region groups digits.
fn format_number(n: f64, decimals: usize, grouped: bool) -> String {
    let text = format!("{n:.decimals$}");
    let (whole, fraction) = text.split_once('.').map_or((text.as_str(), None), |(w, f)| (w, Some(f)));
    let (sign, digits) = whole.strip_prefix('-').map_or(("", whole), |d| ("-", d));
    let whole = if grouped && digits.bytes().all(|b| b.is_ascii_digit()) {
        let (separator, first, later) = grouping();
        group_digits(digits, &separator, first, later)
    } else {
        digits.to_string()
    };
    match fraction {
        Some(f) => format!("{sign}{whole}{}{f}", decimal_separator()),
        None => format!("{sign}{whole}"),
    }
}

/// `digits` with `separator` between groups: the last `first` digits, then
/// groups of `later` (3 and 3 in most regions; 3 and 2 in India).
fn group_digits(digits: &str, separator: &str, first: usize, later: usize) -> String {
    if digits.len() <= first {
        return digits.to_string();
    }
    let (head, tail) = digits.split_at(digits.len() - first);
    let mut groups = vec![tail];
    let mut rest = head;
    while rest.len() > later {
        let (h, t) = rest.split_at(rest.len() - later);
        groups.push(t);
        rest = h;
    }
    groups.push(rest);
    groups.reverse();
    groups.join(separator)
}

/// `secs` since 1970 in the user's date format, relative where it can be
/// ("Today"); empty when not finite (no date).
fn format_date(secs: f64, time: bool, short: bool) -> String {
    use objc2_foundation::{NSDate, NSDateFormatter, NSDateFormatterStyle};
    if !secs.is_finite() {
        return String::new();
    }
    let formatter = DATE_FORMATS.with_borrow_mut(|f| {
        f[time as usize + 2 * short as usize]
            .get_or_insert_with(|| {
                let f = NSDateFormatter::new();
                f.setDateStyle(if short { NSDateFormatterStyle::ShortStyle } else { NSDateFormatterStyle::MediumStyle });
                f.setTimeStyle(if time { NSDateFormatterStyle::ShortStyle } else { NSDateFormatterStyle::NoStyle });
                f.setDoesRelativeDateFormatting(!short);
                f
            })
            .clone()
    });
    formatter.stringFromDate(&NSDate::dateWithTimeIntervalSince1970(secs)).to_string()
}

/// How rows animate in and out (see [`TableModel::set_animates`]): a fade
/// with a slide, as Mail's message list does.
const ANIMATION: objc2_app_kit::NSTableViewAnimationOptions =
    objc2_app_kit::NSTableViewAnimationOptions(objc2_app_kit::NSTableViewAnimationOptions::EffectFade.0 | objc2_app_kit::NSTableViewAnimationOptions::SlideDown.0);

/// Group header slots in `order` carry this bit (and the group's index).
const HEADER: usize = 1 << (usize::BITS - 1);

/// The table's sort: a column id and a direction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sort {
    /// The column id.
    pub column: String,
    /// Ascending (A→Z, 0→9) or descending.
    pub ascending: bool,
}

/// A column's place and width, as the user arranged them (for saving).
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnState {
    /// The column id.
    pub id: String,
    /// Width in points.
    pub width: f64,
}

#[doc(hidden)]
/// Something the user did in the table. Row indices are model indices
/// (positions in the rows given to [`TableModel::set_rows`]), whatever the sort.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum TableEvent {
    /// The selected rows changed.
    Selection(Vec<usize>),
    /// Double-click or Return on a row.
    Activate(usize),
    /// The user clicked a column header. With built-in sorting on (the
    /// default) the rows are already shown in the new order.
    Sort(Sort),
    /// A checkbox cell was clicked. The model doesn't change the row: apply
    /// it with [`TableModel::update_row`].
    Toggle {
        /// The row (model index).
        row: usize,
        /// The column id.
        column: String,
        /// The checkbox's new state.
        value: bool,
    },
    /// Columns were moved or resized; read [`TableModel::column_state`].
    ColumnsChanged,
    /// The user finished editing a cell of an [`Column::editable`] column.
    /// The model doesn't change the row: apply it with
    /// [`TableModel::update_row`].
    Edit {
        /// The row (model index).
        row: usize,
        /// The column id.
        column: String,
        /// The text the user entered.
        value: String,
    },
    /// The user dragged rows to a new place (see
    /// [`TableModel::set_reorderable`]). The model doesn't move them: apply
    /// it with [`TableModel::move_rows`].
    RowsMoved {
        /// The dragged rows (model indices).
        rows: Vec<usize>,
        /// The row they were dropped above (model index), or `None` for the end.
        before: Option<usize>,
    },
    /// Files were dropped on the table (see [`TableModel::set_file_drop`]).
    FilesDropped {
        /// The files' paths.
        paths: Vec<std::path::PathBuf>,
        /// The row they were dropped above (model index), or `None` for the end.
        before: Option<usize>,
    },
    /// Web addresses were dropped on the table, dragged from a browser (see
    /// [`TableModel::set_url_drop`]).
    UrlsDropped {
        /// The addresses, as text (`https://…`).
        urls: Vec<String>,
        /// The row they were dropped above (model index), or `None` for the end.
        before: Option<usize>,
    },
    /// The user pasted (⌘V) text (see [`TableModel::set_pastes`]); rows
    /// copied from a table arrive as tab-separated lines.
    Paste(String),
    /// The user pressed a bare key the table handles (see
    /// [`TableModel::set_keys`]) with rows selected.
    Key {
        /// The key.
        key: TableKey,
        /// The selected rows (model indices).
        rows: Vec<usize>,
    },
    /// The focused column changed (see [`TableModel::set_cell_focus`]): the
    /// user clicked a cell in another column, or pressed ← or →.
    FocusedColumn(Option<String>),
    /// A cell's icon was clicked (an [`Column::icon_action`] column).
    IconClicked {
        /// The row (model index).
        row: usize,
        /// The column id.
        column: String,
    },
}

/// Which transfers a table takes part in (see the `set_…` methods on
/// [`TableModel`]).
#[derive(Debug, Clone, Default)]
struct Transfer {
    drag: bool,
    reorder: bool,
    /// Bare keys reported to `Table::on_key`.
    keys: Vec<TableKey>,
    /// File drops: `None` off; `Some(extensions)`, any file if empty.
    files: Option<Vec<String>>,
    /// Web addresses dragged from a browser (`http`, `https` and others).
    urls: bool,
    pastes: bool,
    /// A focused column, moved by clicks and ← →, drawn in the selected rows.
    cell_focus: bool,
}

/// The pasteboard type carrying a dragged row's model index (only read back
/// by the table it came from).
fn row_type() -> Retained<NSString> {
    NSString::from_str("dev.ferrokit.table-row")
}

/// Type-erased view of a model for the Objective-C data source.
trait Data {
    fn count(&self) -> usize;
    fn cell(&self, view_row: usize, column: &str) -> Option<(Kind, Value)>;
    fn editable(&self, column: &str) -> bool;
    fn title(&self, column: &str) -> Option<String>;
    fn model_row(&self, view_row: usize) -> Option<usize>;
    /// The model row that something dropped above `view_row` goes before.
    fn drop_before(&self, view_row: usize) -> Option<usize>;
    fn sort_changed(&self, sort: Option<Sort>);
    fn push(&self, event: TableEvent);
    fn quiet(&self) -> bool;
    fn transfer(&self) -> Transfer;
    fn sorted(&self) -> bool;
    /// Tab-separated text of rows (view positions), columns in `columns` order.
    fn rows_text(&self, view_rows: &[usize], columns: &[String]) -> String;
    /// The title of the group header shown at `view_row`, if it is one.
    fn group_title(&self, view_row: usize) -> Option<String>;
    /// The cell's image (an [`Column::icon`] column).
    fn icon(&self, view_row: usize, column: &str) -> Option<CellImage>;
    /// Whether the column has icons.
    fn has_icon(&self, column: &str) -> bool;
    /// The VoiceOver label of the column's icon button, if its icon is one.
    fn icon_action(&self, column: &str) -> Option<String>;
    /// The cell's style (a [`Column::style`] column).
    fn style(&self, view_row: usize, column: &str) -> Option<CellStyle>;
    /// The focused column's id (see [`TableModel::set_cell_focus`]).
    fn focus(&self) -> Option<String>;
    /// Focuses `column`, reporting it as an event when `report`.
    fn set_focus(&self, column: Option<String>, report: bool);
}

struct SourceIvars {
    data: RefCell<Option<Weak<dyn Data>>>,
    /// Cell views created (not reused), for diagnostics.
    created: Cell<usize>,
}

define_class!(
    // Data source, delegate and action target for one table.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "FerrokitCoreTableSource"]
    #[ivars = SourceIvars]
    struct Source;

    unsafe impl NSObjectProtocol for Source {}
    unsafe impl NSControlTextEditingDelegate for Source {}

    unsafe impl NSTableViewDataSource for Source {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn number_of_rows(&self, _table: &NSTableView) -> NSInteger {
            crate::boundary::guarded("a table (number_of_rows)", 0, || {
                self.data().map_or(0, |d| d.count() as NSInteger)
            })
        }

        #[unsafe(method(tableView:sortDescriptorsDidChange:))]
        fn sort_descriptors_did_change(&self, table: &NSTableView, _old: &NSArray<NSSortDescriptor>) {
            crate::boundary::guarded("a table (sort_descriptors_did_change)", (), || {
                let sort = table.sortDescriptors().firstObject().and_then(|d| {
                    Some(Sort { column: d.key()?.to_string(), ascending: d.ascending() })
                });
                if let Some(data) = self.data() {
                    data.sort_changed(sort);
                }
            })
        }

        #[unsafe(method_id(tableView:pasteboardWriterForRow:))]
        fn writer_for_row(&self, table: &NSTableView, row: NSInteger) -> Option<Retained<ProtocolObject<dyn NSPasteboardWriting>>> {
            crate::boundary::guarded("a table (writer_for_row)", None, || {
                self.row_writer(table, row)
            })
        }

        #[unsafe(method(tableView:validateDrop:proposedRow:proposedDropOperation:))]
        fn validate_drop(
            &self,
            table: &NSTableView,
            info: &ProtocolObject<dyn NSDraggingInfo>,
            row: NSInteger,
            _operation: NSTableViewDropOperation,
        ) -> NSDragOperation {
            crate::boundary::guarded("a table (validate_drop)", NSDragOperation::None, || {
                let operation = match self.dropped(table, info) {
                    Some(Dropped::Rows(_)) => NSDragOperation::Move,
                    Some(Dropped::Files(_) | Dropped::Urls(_)) => NSDragOperation::Copy,
                    None => return NSDragOperation::None,
                };
                // Between rows, never onto one.
                table.setDropRow_dropOperation(row, NSTableViewDropOperation::Above);
                operation
            })
        }

        #[unsafe(method(tableView:acceptDrop:row:dropOperation:))]
        fn accept_drop(
            &self,
            table: &NSTableView,
            info: &ProtocolObject<dyn NSDraggingInfo>,
            row: NSInteger,
            _operation: NSTableViewDropOperation,
        ) -> bool {
            crate::boundary::guarded("a table (accept_drop)", false, || {
                self.accept(table, info, row)
            })
        }
    }

    unsafe impl NSTableViewDelegate for Source {
        #[unsafe(method_id(tableView:rowViewForRow:))]
        fn row_view_for(&self, table: &NSTableView, _row: NSInteger) -> Option<Retained<NSTableRowView>> {
            crate::boundary::guarded("a table (row_view_for)", None, || {
                // With cell focus, rows that draw the focused cell; otherwise AppKit's own.
                self.focus_row(table)
            })
        }

        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view_for(&self, table: &NSTableView, column: Option<&NSTableColumn>, row: NSInteger) -> Option<Retained<NSView>> {
            crate::boundary::guarded("a table (view_for)", None, || {
                match column {
                    Some(column) => self.cell_view(table, column, row),
                    // A group row spans the table (no column).
                    None => self.group_view(table, row),
                }
            })
        }

        #[unsafe(method(tableView:isGroupRow:))]
        fn is_group_row(&self, _table: &NSTableView, row: NSInteger) -> bool {
            crate::boundary::guarded("a table (is_group_row)", false, || {
                self.data().is_some_and(|d| d.group_title(row as usize).is_some())
            })
        }

        #[unsafe(method(tableView:shouldSelectRow:))]
        fn should_select_row(&self, _table: &NSTableView, row: NSInteger) -> bool {
            crate::boundary::guarded("a table (should_select_row)", false, || {
                self.data().is_none_or(|d| d.group_title(row as usize).is_none())
            })
        }

        #[unsafe(method(tableViewSelectionDidChange:))]
        fn selection_did_change(&self, notification: &NSNotification) {
            crate::boundary::guarded("a table (selection_did_change)", (), || {
                let Some(data) = self.data() else { return };
                if data.quiet() {
                    return;
                }
                let Some(table) = notification.object().and_then(|o| o.downcast::<NSTableView>().ok()) else { return };
                let rows = indexes(&table.selectedRowIndexes()).into_iter().filter_map(|r| data.model_row(r)).collect();
                data.push(TableEvent::Selection(rows));
            })
        }

        #[unsafe(method_id(tableView:typeSelectStringForTableColumn:row:))]
        fn type_select_string(&self, _table: &NSTableView, column: Option<&NSTableColumn>, row: NSInteger) -> Option<Retained<NSString>> {
            crate::boundary::guarded("a table (type_select_string)", None, || {
                self.cell_text(column, row)
            })
        }

        #[unsafe(method(tableViewColumnDidMove:))]
        fn column_did_move(&self, _notification: &NSNotification) {
            crate::boundary::guarded("a table (column_did_move)", (), || {
                if let Some(data) = self.data() {
                    data.push(TableEvent::ColumnsChanged);
                }
            })
        }

        #[unsafe(method(tableViewColumnDidResize:))]
        fn column_did_resize(&self, _notification: &NSNotification) {
            crate::boundary::guarded("a table (column_did_resize)", (), || {
                if let Some(data) = self.data() {
                    data.push(TableEvent::ColumnsChanged);
                }
            })
        }
    }

    impl Source {
        #[unsafe(method(activate:))]
        fn activate(&self, sender: &NSTableView) {
            crate::boundary::guarded("a table (activate)", (), || {
                let Some(data) = self.data() else { return };
                let row = sender.clickedRow();
                if let Some(row) = (row >= 0).then_some(row as usize).and_then(|r| data.model_row(r)) {
                    data.push(TableEvent::Activate(row));
                }
            })
        }

        #[unsafe(method(edit:))]
        fn edit(&self, sender: &NSTextField) {
            crate::boundary::guarded("a table (edit)", (), || {
                let Some(data) = self.data() else { return };
                let Some(table) = table_of(sender) else { return };
                let row = table.rowForView(sender);
                let Some(column) = sender.identifier().map(|i| i.to_string()) else { return };
                let value = crate::text::string_of(&sender.stringValue());
                // Editing ends with Return, Tab or the focus moving away; an
                // edit cancelled with Escape (or left as it was) isn't one.
                let shown = (row >= 0).then(|| data.cell(row as usize, &column)).flatten().map(|(kind, v)| display(&kind, &v));
                if shown.as_deref() == Some(value.as_str()) {
                    return;
                }
                if let Some(row) = (row >= 0).then_some(row as usize).and_then(|r| data.model_row(r)) {
                    data.push(TableEvent::Edit { row, column, value });
                }
            })
        }

        #[unsafe(method(iconClicked:))]
        fn icon_clicked(&self, sender: &NSButton) {
            crate::boundary::guarded("a table (icon clicked)", (), || {
                let Some(data) = self.data() else { return };
                let Some(table) = table_of(sender) else { return };
                let row = table.rowForView(sender);
                let Some(column) = sender.identifier().map(|i| i.to_string()) else { return };
                if let Some(row) = (row >= 0).then_some(row as usize).and_then(|r| data.model_row(r)) {
                    data.push(TableEvent::IconClicked { row, column });
                }
            })
        }

        #[unsafe(method(toggle:))]
        fn toggle(&self, sender: &NSButton) {
            crate::boundary::guarded("a table (toggle)", (), || {
                let Some(data) = self.data() else { return };
                let Some(table) = table_of(sender) else { return };
                let row = table.rowForView(sender);
                let Some(column) = sender.identifier().map(|i| i.to_string()) else { return };
                if let Some(row) = (row >= 0).then_some(row as usize).and_then(|r| data.model_row(r)) {
                    data.push(TableEvent::Toggle { row, column, value: sender.state() == NSControlStateValueOn });
                }
            })
        }
    }
);

/// A key a table can take without ⌘ (see [`TableModel::set_keys`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TableKey {
    /// Delete (⌫) or Forward Delete (⌦): remove the selected rows, say.
    Delete,
    /// Space: Quick Look the selected rows, say.
    Space,
}

impl TableKey {
    /// The key a key-down event is, if it's one of these without ⌘, ⌥ or ⌃.
    fn of(event: &NSEvent) -> Option<TableKey> {
        use objc2_app_kit::NSEventModifierFlags as F;
        if event.modifierFlags().intersects(F::Command | F::Option | F::Control) {
            return None;
        }
        // 51: Delete, 117: Forward Delete, 49: Space.
        match event.keyCode() {
            51 | 117 => Some(TableKey::Delete),
            49 => Some(TableKey::Space),
            _ => None,
        }
    }
}

/// What a drag carries that this table accepts.
enum Dropped {
    Rows(Vec<usize>),
    Files(Vec<std::path::PathBuf>),
    Urls(Vec<String>),
}

define_class!(
    // NSTableView that also activates the selected row on Return / Enter, and
    // copies and pastes rows.
    #[unsafe(super(NSTableView, NSControl, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "FerrokitCoreTableView"]
    struct HostTableView;

    impl HostTableView {
        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            crate::boundary::guarded("a table (key_down)", (), || {
                // 36: Return, 76: keypad Enter.
                if matches!(event.keyCode(), 36 | 76) {
                    let row = self.selectedRow();
                    let source = unsafe { self.dataSource() };
                    let source = source.and_then(|s| {
                        let any: &AnyObject = s.as_ref();
                        any.downcast_ref::<Source>().map(|s| s.retain())
                    });
                    if let (true, Some(source)) = (row >= 0, source) {
                        if let Some(data) = source.data()
                            && let Some(row) = data.model_row(row as usize)
                        {
                            data.push(TableEvent::Activate(row));
                        }
                        return;
                    }
                }
                // ← and → move the focused column, with cell focus on.
                if matches!(event.keyCode(), 123 | 124) && self.move_focus(event) {
                    return;
                }
                // A bare key the app handles, with rows selected.
                if let Some(key) = TableKey::of(event)
                    && let Some(data) = self.source().and_then(|s| s.data())
                    && data.transfer().keys.contains(&key)
                {
                    let rows: Vec<usize> = indexes(&self.selectedRowIndexes()).into_iter().filter_map(|r| data.model_row(r)).collect();
                    if !rows.is_empty() {
                        data.push(TableEvent::Key { key, rows });
                        return;
                    }
                }
                let () = unsafe { msg_send![super(self), keyDown: event] };
            })
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            crate::boundary::guarded("a table (mouse_down)", (), || {
                // With cell focus, a click focuses the clicked cell's column.
                if let Some(data) = self.source().and_then(|s| s.data())
                    && data.transfer().cell_focus
                {
                    let point = self.convertPoint_fromView(event.locationInWindow(), None);
                    let column = self.columnAtPoint(point);
                    if column >= 0 && self.rowAtPoint(point) >= 0 {
                        let id = self.tableColumns().objectAtIndex(column as usize).identifier().to_string();
                        data.set_focus(Some(id), true);
                    }
                }
                let () = unsafe { msg_send![super(self), mouseDown: event] };
            })
        }

        #[unsafe(method(copy:))]
        fn copy(&self, _sender: Option<&AnyObject>) {
            crate::boundary::guarded("a table (copy)", (), || {
                self.copy_rows(&NSPasteboard::generalPasteboard());
            })
        }

        #[unsafe(method(paste:))]
        fn paste(&self, _sender: Option<&AnyObject>) {
            crate::boundary::guarded("a table (paste)", (), || {
                self.paste_text(&NSPasteboard::generalPasteboard());
            })
        }

        #[unsafe(method(validateMenuItem:))]
        fn validate_menu_item(&self, item: &NSMenuItem) -> bool {
            crate::boundary::guarded("a table (validate_menu_item)", false, || {
                let action = item.action();
                if action == Some(sel!(copy:)) {
                    self.selectedRow() >= 0
                } else if action == Some(sel!(paste:)) {
                    let pastes = self.source().and_then(|s| s.data()).is_some_and(|d| d.transfer().pastes);
                    // SAFETY: AppKit's pasteboard type constant.
                    pastes && NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeString }).is_some()
                } else {
                    true
                }
            })
        }
    }
);

impl HostTableView {
    /// Moves the focused column one to the left or right (← or →, no
    /// modifier but Fn), scrolling it into view. Whether it was handled.
    fn move_focus(&self, event: &NSEvent) -> bool {
        use objc2_app_kit::NSEventModifierFlags as F;
        let Some(data) = self.source().and_then(|s| s.data()) else { return false };
        if !data.transfer().cell_focus || event.modifierFlags().intersects(F::Command | F::Option | F::Control | F::Shift) {
            return false;
        }
        let ids = column_ids(self);
        if ids.is_empty() {
            return false;
        }
        let now = data.focus().and_then(|f| ids.iter().position(|i| *i == f));
        let next = match (now, event.keyCode()) {
            (None, _) => 0,
            (Some(i), 123) => i.saturating_sub(1),
            (Some(i), _) => (i + 1).min(ids.len() - 1),
        };
        self.scrollColumnToVisible(next as NSInteger);
        data.set_focus(Some(ids[next].clone()), true);
        true
    }

    fn source(&self) -> Option<Retained<Source>> {
        let source = unsafe { self.dataSource() }?;
        let any: &AnyObject = source.as_ref();
        any.downcast_ref::<Source>().map(|s| s.retain())
    }

    /// Writes the selected rows to `pasteboard` as tab-separated text.
    fn copy_rows(&self, pasteboard: &NSPasteboard) -> bool {
        let Some(data) = self.source().and_then(|s| s.data()) else { return false };
        let rows = indexes(&self.selectedRowIndexes());
        if rows.is_empty() {
            return false;
        }
        let text = NSString::from_str(&data.rows_text(&rows, &column_ids(self)));
        pasteboard.clearContents();
        // SAFETY: AppKit's pasteboard type constants.
        unsafe {
            pasteboard.setString_forType(&text, NSPasteboardTypeString);
            pasteboard.setString_forType(&text, NSPasteboardTypeTabularText);
        }
        true
    }

    /// Reports `pasteboard`'s text as a paste, if the table takes pastes.
    fn paste_text(&self, pasteboard: &NSPasteboard) -> bool {
        let Some(data) = self.source().and_then(|s| s.data()) else { return false };
        // SAFETY: AppKit's pasteboard type constant.
        let text = pasteboard.stringForType(unsafe { NSPasteboardTypeString });
        match (data.transfer().pastes, text) {
            (true, Some(text)) => {
                data.push(TableEvent::Paste(crate::text::string_of(&text)));
                true
            }
            _ => false,
        }
    }
}

define_class!(
    // A row that draws the focused cell over its selection (cell focus).
    #[unsafe(super(NSTableRowView, NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "FerrokitFocusRowView"]
    struct FocusRowView;

    impl FocusRowView {
        #[unsafe(method(drawSelectionInRect:))]
        fn draw_selection(&self, rect: NSRect) {
            crate::boundary::guarded("a table (draw_selection)", (), || {
                let () = unsafe { msg_send![super(self), drawSelectionInRect: rect] };
                let Some(cell) = self.focus_rect() else { return };
                let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(cell, 4.0, 4.0);
                path.setLineWidth(1.5);
                if self.isEmphasized() {
                    NSColor::whiteColor().colorWithAlphaComponent(0.18).setFill();
                    path.fill();
                    NSColor::whiteColor().setStroke();
                } else {
                    NSColor::controlAccentColor().setStroke();
                }
                path.stroke();
            })
        }
    }
);

impl FocusRowView {
    /// The focused cell's rectangle in this row, if a column is focused.
    fn focus_rect(&self) -> Option<NSRect> {
        // SAFETY: a row view's superview is its table (or nothing).
        let table = unsafe { self.superview() }?.downcast::<HostTableView>().ok()?;
        let focus = table.source()?.data()?.focus()?;
        let column = table.columnWithIdentifier(&NSString::from_str(&focus));
        if column < 0 {
            return None;
        }
        let c = table.rectOfColumn(column);
        let x = c.origin.x - self.frame().origin.x;
        let h = self.bounds().size.height;
        Some(NSRect::new(objc2_foundation::NSPoint::new(x + 1.5, 1.5), objc2_foundation::NSSize::new((c.size.width - 3.0).max(0.0), (h - 3.0).max(0.0))))
    }
}

impl Source {
    /// A focus row view for `table`, reused when one is free, if the table
    /// has cell focus.
    fn focus_row(&self, table: &NSTableView) -> Option<Retained<NSTableRowView>> {
        if !self.data().is_some_and(|d| d.transfer().cell_focus) {
            return None;
        }
        let id = NSString::from_str("FerrokitFocusRow");
        // SAFETY: views under this identifier are focus rows made below.
        let reused = unsafe { table.makeViewWithIdentifier_owner(&id, None) }.and_then(|v| v.downcast::<NSTableRowView>().ok());
        Some(reused.unwrap_or_else(|| {
            // SAFETY: plain NSTableRowView init.
            let row: Retained<FocusRowView> = unsafe { msg_send![FocusRowView::alloc(mtm()), init] };
            row.setIdentifier(Some(&id));
            Retained::into_super(row)
        }))
    }
}

/// Redraws the selected rows' row views (the focused cell moved).
fn redraw_selected_rows(table: &NSTableView) {
    for row in indexes(&table.selectedRowIndexes()) {
        if let Some(view) = table.rowViewAtRow_makeIfNecessary(row as NSInteger, false) {
            view.setNeedsDisplay(true);
        }
    }
}

/// The table's column ids, in their current (user-arranged) order.
fn column_ids(table: &NSTableView) -> Vec<String> {
    table.tableColumns().iter().map(|c| c.identifier().to_string()).collect()
}

use objc2::Message as _;

fn table_of(view: &NSView) -> Option<Retained<NSTableView>> {
    // SAFETY: walking up a live view hierarchy on the main thread.
    let mut current = unsafe { view.superview() };
    while let Some(v) = current {
        if let Ok(table) = v.clone().downcast::<NSTableView>() {
            return Some(table);
        }
        current = unsafe { v.superview() };
    }
    None
}

/// Gives the keyboard back to a table whose rows changed under a cell
/// edit. AppKit ends the edit when the cell's row is reloaded (what was
/// typed isn't an edit: its row may be another one now) and leaves the
/// window with no first responder, so the arrow keys would do nothing.
struct KeepFocus {
    table: Retained<NSTableView>,
    editing: bool,
}

impl KeepFocus {
    fn new(table: &NSTableView) -> Self {
        let editing = table.window().and_then(|w| w.firstResponder()).and_then(|r| r.downcast::<objc2_app_kit::NSText>().ok()).is_some_and(|editor| {
            // SAFETY: a field editor's delegate is the control it edits for.
            let field: Option<Retained<objc2::runtime::AnyObject>> = unsafe { objc2::msg_send![&*editor, delegate] };
            field.and_then(|f| f.downcast::<NSView>().ok()).is_some_and(|f| f.isDescendantOf(table))
        });
        KeepFocus { table: table.retain(), editing }
    }
}

impl Drop for KeepFocus {
    fn drop(&mut self) {
        if !self.editing {
            return;
        }
        if let Some(window) = self.table.window() {
            let lost = window.firstResponder().is_none_or(|r| std::ptr::eq(Retained::as_ptr(&r).cast::<u8>(), Retained::as_ptr(&window).cast::<u8>()));
            if lost {
                window.makeFirstResponder(Some(&self.table));
            }
        }
    }
}

fn indexes(set: &NSIndexSet) -> Vec<usize> {
    let mut out = Vec::with_capacity(set.count());
    let mut i = set.firstIndex();
    while i != usize::MAX && out.len() < set.count() {
        out.push(i);
        i = set.indexGreaterThanIndex(i);
    }
    out
}

impl Source {
    fn cell_text(&self, column: Option<&NSTableColumn>, row: NSInteger) -> Option<Retained<NSString>> {
        let (kind, value) = self.data()?.cell(row as usize, &column?.identifier().to_string())?;
        Some(NSString::from_str(&display(&kind, &value)))
    }

    fn data(&self) -> Option<Rc<dyn Data>> {
        self.ivars().data.borrow().as_ref().and_then(Weak::upgrade)
    }

    fn row_writer(&self, table: &NSTableView, row: NSInteger) -> Option<Retained<ProtocolObject<dyn NSPasteboardWriting>>> {
        let data = self.data()?;
        if !data.transfer().drag {
            return None;
        }
        let model = data.model_row(usize::try_from(row).ok()?)?;
        let item = NSPasteboardItem::new();
        item.setString_forType(&NSString::from_str(&model.to_string()), &row_type());
        let text = data.rows_text(&[row as usize], &column_ids(table));
        // SAFETY: AppKit's pasteboard type constant.
        item.setString_forType(&NSString::from_str(&text), unsafe { NSPasteboardTypeString });
        Some(ProtocolObject::from_retained(item))
    }

    fn accept(&self, table: &NSTableView, info: &ProtocolObject<dyn NSDraggingInfo>, row: NSInteger) -> bool {
        let Some(data) = self.data() else { return false };
        let before = usize::try_from(row).ok().and_then(|r| data.drop_before(r));
        match self.dropped(table, info) {
            Some(Dropped::Rows(rows)) => data.push(TableEvent::RowsMoved { rows, before }),
            Some(Dropped::Files(paths)) => data.push(TableEvent::FilesDropped { paths, before }),
            Some(Dropped::Urls(urls)) => data.push(TableEvent::UrlsDropped { urls, before }),
            None => return false,
        }
        true
    }

    /// What a drag over `table` carries that the table takes: its own rows
    /// (when reorderable and unsorted), or files (when it takes them).
    fn dropped(&self, table: &NSTableView, info: &ProtocolObject<dyn NSDraggingInfo>) -> Option<Dropped> {
        let data = self.data()?;
        let transfer = data.transfer();
        let items = info.draggingPasteboard().pasteboardItems()?;
        let own = info.draggingSource().is_some_and(|s| std::ptr::eq(&*s as *const AnyObject, table as *const NSTableView as *const AnyObject));
        if own {
            // Reordering a sorted table has no meaning: the sort decides.
            if !transfer.reorder || data.sorted() {
                return None;
            }
            let rows: Vec<usize> = items.iter().filter_map(|i| i.stringForType(&row_type())?.to_string().parse().ok()).collect();
            return (!rows.is_empty()).then_some(Dropped::Rows(rows));
        }
        // Web addresses (a link or the address bar dragged from a browser),
        // not files: those go to the file drop.
        let urls: Vec<String> = items
            .iter()
            .filter(|i| i.stringForType(unsafe { NSPasteboardTypeFileURL }).is_none())
            // SAFETY: AppKit's pasteboard type constant.
            .filter_map(|i| i.stringForType(unsafe { NSPasteboardTypeURL }).map(|u| u.to_string()))
            .collect();
        if transfer.urls && !urls.is_empty() {
            return Some(Dropped::Urls(urls));
        }
        let extensions = transfer.files?;
        let paths: Vec<std::path::PathBuf> = items
            .iter()
            // SAFETY: AppKit's pasteboard type constant.
            .filter_map(|i| i.stringForType(unsafe { NSPasteboardTypeFileURL }))
            .filter_map(|u| NSURL::URLWithString(&u)?.path().map(|p| std::path::PathBuf::from(p.to_string())))
            .collect();
        let accepted = |p: &std::path::PathBuf| {
            extensions.is_empty()
                || p.extension().and_then(|e| e.to_str()).is_some_and(|e| extensions.iter().any(|x| x.eq_ignore_ascii_case(e)))
        };
        (!paths.is_empty() && paths.iter().all(accepted)).then_some(Dropped::Files(paths))
    }

    /// A group header: its title, in the table's group-row style.
    fn group_view(&self, table: &NSTableView, row: NSInteger) -> Option<Retained<NSView>> {
        let title = self.data()?.group_title(row as usize)?;
        let ident = NSString::from_str("ferrokit-core.group");
        // SAFETY: reuse lookup by identifier; owner may be nil.
        let field = match unsafe { table.makeViewWithIdentifier_owner(&ident, None) }.and_then(|v| v.downcast::<NSTextField>().ok()) {
            Some(f) => f,
            None => {
                let f = NSTextField::labelWithString(&NSString::new(), MainThreadMarker::from(self));
                f.setIdentifier(Some(&ident));
                f.setFont(Some(&objc2_app_kit::NSFont::boldSystemFontOfSize(objc2_app_kit::NSFont::smallSystemFontSize())));
                f.setTextColor(Some(&objc2_app_kit::NSColor::secondaryLabelColor()));
                f
            }
        };
        field.setStringValue(&NSString::from_str(&title));
        Some(Retained::into_super(Retained::into_super(field)))
    }

    fn progress_view(&self, table: &NSTableView, ident: &NSString, value: f64) -> Retained<NSView> {
        use objc2_app_kit::{NSProgressIndicator, NSProgressIndicatorStyle, NSTableCellView};
        let mtm = MainThreadMarker::from(self);
        // SAFETY: reuse lookup by identifier; owner may be nil.
        let cell = match unsafe { table.makeViewWithIdentifier_owner(ident, None) }.and_then(|v| v.downcast::<NSTableCellView>().ok()) {
            Some(c) => c,
            None => {
                self.ivars().created.set(self.ivars().created.get() + 1);
                // Sized to hold the bar, which resizes with it (as icon cells).
                let c = NSTableCellView::initWithFrame(NSTableCellView::alloc(mtm), objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(0.0, 0.0), objc2_foundation::NSSize::new(100.0, 17.0)));
                c.setIdentifier(Some(ident));
                let bar = NSProgressIndicator::new(mtm);
                bar.setStyle(NSProgressIndicatorStyle::Bar);
                bar.setIndeterminate(false);
                bar.setMinValue(0.0);
                bar.setMaxValue(1.0);
                bar.setControlSize(objc2_app_kit::NSControlSize::Small);
                bar.setAutoresizingMask(objc2_app_kit::NSAutoresizingMaskOptions::ViewWidthSizable | objc2_app_kit::NSAutoresizingMaskOptions::ViewMinYMargin | objc2_app_kit::NSAutoresizingMaskOptions::ViewMaxYMargin);
                bar.setFrame(objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(2.0, 2.0), objc2_foundation::NSSize::new(96.0, 12.0)));
                c.addSubview(&bar);
                if let Some(title) = self.data().and_then(|d| d.title(&ident.to_string())) {
                    // SAFETY: NSAccessibility's label setter.
                    let () = unsafe { msg_send![&*bar, setAccessibilityLabel: &*NSString::from_str(&title)] };
                }
                c
            }
        };
        if let Some(bar) = cell.subviews().iter().find_map(|v| v.downcast::<objc2_app_kit::NSProgressIndicator>().ok()) {
            bar.setDoubleValue(value);
        }
        Retained::into_super(cell)
    }

    fn cell_view(&self, table: &NSTableView, column: &NSTableColumn, row: NSInteger) -> Option<Retained<NSView>> {
        let ident = column.identifier();
        let (kind, value) = self.data()?.cell(row as usize, &ident.to_string())?;
        let mtm = MainThreadMarker::from(self);
        if kind == Kind::Progress {
            let v = if let Value::Number(n) = value { n } else { 0.0 };
            return Some(self.progress_view(table, &ident, v));
        }
        if self.data().is_some_and(|d| d.has_icon(&ident.to_string())) {
            return Some(self.icon_view(table, &ident, kind, &value, row));
        }
        // SAFETY: reuse lookup by identifier; owner may be nil.
        let reused = unsafe { table.makeViewWithIdentifier_owner(&ident, None) };
        if kind == Kind::Check {
            let button = match reused.and_then(|v| v.downcast::<NSButton>().ok()) {
                Some(b) => b,
                None => {
                    self.ivars().created.set(self.ivars().created.get() + 1);
                    // SAFETY: target is this source, which outlives the table's cells.
                    let b = unsafe { NSButton::checkboxWithTitle_target_action(&NSString::new(), Some(self), Some(sel!(toggle:)), mtm) };
                    b.setIdentifier(Some(&ident));
                    // An untitled checkbox reads as just "checkbox": title it after
                    // its column and show only the box.
                    if let Some(title) = self.data().and_then(|d| d.title(&ident.to_string())) {
                        let title = NSString::from_str(&title);
                        b.setTitle(&title);
                        b.setImagePosition(objc2_app_kit::NSCellImagePosition::ImageOnly);
                        // Image-only buttons report an empty AX title; label
                        // the button and its cell (which serves accessibility).
                        // SAFETY: NSAccessibility setters taking a string.
                        unsafe {
                            let () = msg_send![&*b, setAccessibilityLabel: &*title];
                            let cell: Option<Retained<AnyObject>> = msg_send![&*b, cell];
                            if let Some(cell) = cell {
                                let () = msg_send![&*cell, setAccessibilityLabel: &*title];
                            }
                        }
                    }
                    b
                }
            };
            button.setState(if value == Value::Bool(true) { NSControlStateValueOn } else { NSControlStateValueOff });
            return Some(Retained::into_super(Retained::into_super(button)));
        }
        let field = match reused.and_then(|v| v.downcast::<NSTextField>().ok()) {
            Some(f) => f,
            None => {
                self.ivars().created.set(self.ivars().created.get() + 1);
                let f = NSTextField::labelWithString(&NSString::new(), mtm);
                f.setIdentifier(Some(&ident));
                f.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                f
            }
        };
        // Set on reuse too: a column can change what it is (`set_columns`
        // with the same id), and its old cells are still in the reuse queue.
        let editable = self.data().is_some_and(|d| d.editable(&ident.to_string()));
        if field.isEditable() != editable {
            field.setEditable(editable);
            field.setSelectable(editable);
            if editable {
                let f = &field;
                // A borderless editable label: NSTableView starts editing
                // on double-click (or a click on the selected row), and
                // the action fires when editing ends: with Return, and
                // also with Tab or a click elsewhere (a label sends it
                // only on Return otherwise, and the edit was lost).
                if let Some(cell) = f.cell() {
                    cell.setSendsActionOnEndEditing(true);
                }
                // SAFETY: target is this source, which outlives the table's cells.
                unsafe {
                    f.setTarget(Some(self));
                    f.setAction(Some(sel!(edit:)));
                }
                // A field VoiceOver can name while it's empty: its
                // cell reads as its column's title ("Default").
                let title = column.title();
                let () = unsafe { msg_send![&**f, setAccessibilityLabel: &*title] };
            }
        }
        field.setAlignment(if let Kind::Number { .. } = kind { NSTextAlignment::Right } else { NSTextAlignment::Natural });
        let style = self.data().and_then(|d| d.style(row as usize, &ident.to_string()));
        Self::show_text(&field, &display(&kind, &value), style.as_ref());
        Some(Retained::into_super(Retained::into_super(field)))
    }

    /// Sets a cell's text in its style, or the table's plain look (every field
/// is set each time: cells are reused across rows).
fn show_text(field: &NSTextField, text: &str, style: Option<&CellStyle>) {
    use objc2_app_kit::{NSColor, NSFont, NSFontManager, NSFontTraitMask};
    let size = NSFont::systemFontSize();
    let font = match style {
        Some(s) if s.italic => NSFontManager::sharedFontManager(MainThreadMarker::from(field)).convertFont_toHaveTrait(&NSFont::systemFontOfSize(size), NSFontTraitMask::ItalicFontMask),
        _ => NSFont::systemFontOfSize(size),
    };
    let color = style.and_then(|s| s.color).map_or_else(NSColor::labelColor, |c| c.ns());
    field.setFont(Some(&font));
    field.setTextColor(Some(&color));
    match style.and_then(|s| s.background) {
        Some(bg) => {
            field.setDrawsBackground(true);
            field.setBackgroundColor(Some(&bg.ns()));
        }
        None => field.setDrawsBackground(false),
    }
    if style.is_some_and(|s| s.strikethrough) {
        use objc2_app_kit::{NSFontAttributeName, NSForegroundColorAttributeName, NSStrikethroughStyleAttributeName};
        use objc2_foundation::{NSAttributedString, NSDictionary, NSNumber};
        let one = NSNumber::new_isize(1);
        // SAFETY: AppKit's attribute names, with values of their types.
        let attrs = unsafe {
            NSDictionary::<NSString, objc2::runtime::AnyObject>::from_slices(
                &[NSStrikethroughStyleAttributeName, NSForegroundColorAttributeName, NSFontAttributeName],
                &[&*one as &objc2::runtime::AnyObject, &*color as &objc2::runtime::AnyObject, &*font as &objc2::runtime::AnyObject],
            )
        };
        // SAFETY: the dictionary holds attributes as NSAttributedString takes them.
        let text = unsafe { NSAttributedString::new_with_attributes(&NSString::from_str(text), &attrs) };
        field.setAttributedStringValue(&text);
    } else {
        field.setStringValue(&NSString::from_str(text));
    }
}

/// A cell with an image before its text (an icon column).
    fn icon_view(&self, table: &NSTableView, ident: &NSString, kind: Kind, value: &Value, row: NSInteger) -> Retained<NSView> {
        use objc2_app_kit::{NSImageView, NSTableCellView};
        let mtm = MainThreadMarker::from(self);
        // SAFETY: reuse lookup by identifier; owner may be nil.
        let action = self.data().and_then(|d| d.icon_action(&ident.to_string()));
        // (Not a cell from before the column's icon became a button, or
        // stopped being one.)
        let fits = |c: &Retained<NSTableCellView>| c.subviews().iter().any(|v| v.downcast::<NSButton>().is_ok()) == action.is_some();
        let cell = match unsafe { table.makeViewWithIdentifier_owner(ident, None) }.and_then(|v| v.downcast::<NSTableCellView>().ok()).filter(fits) {
            Some(c) => c,
            None => {
                self.ivars().created.set(self.ivars().created.get() + 1);
                // Sized to hold its subviews: they resize with it from
                // here (from a zero frame, the text would grow a column's
                // width past the cell, and right-aligned numbers with it).
                let c = NSTableCellView::initWithFrame(NSTableCellView::alloc(mtm), objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(0.0, 0.0), objc2_foundation::NSSize::new(124.0, 17.0)));
                c.setIdentifier(Some(ident));
                // An icon that acts is a borderless button (its own target,
                // so a click on it doesn't select the row).
                if let Some(label) = &action {
                    // SAFETY: target is this source, which outlives the table's cells.
                    let b = unsafe { NSButton::buttonWithImage_target_action(&objc2_app_kit::NSImage::new(), Some(self), Some(sel!(iconClicked:)), mtm) };
                    b.setBordered(false);
                    b.setImagePosition(objc2_app_kit::NSCellImagePosition::ImageOnly);
                    b.setImageScaling(objc2_app_kit::NSImageScaling::ScaleProportionallyDown);
                    b.setIdentifier(Some(ident));
                    // SAFETY: NSAccessibility's label setter, on a button.
                    // (Sent directly: this crate doesn't build objc2-app-kit's
                    // NSAccessibility feature, and alone it must compile.)
                    let () = unsafe { msg_send![&*b, setAccessibilityLabel: &*NSString::from_str(label)] };
                    b.setFrame(objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(2.0, 0.5), objc2_foundation::NSSize::new(16.0, 16.0)));
                    b.setAutoresizingMask(objc2_app_kit::NSAutoresizingMaskOptions::ViewMinYMargin);
                    c.addSubview(&b);
                }
                let image = NSImageView::new(mtm);
                // Image and text keep to the top, where plain cells draw their
                // text: a row's text shares one baseline, icon or not.
                image.setFrame(objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(2.0, 0.5), objc2_foundation::NSSize::new(16.0, 16.0)));
                image.setAutoresizingMask(objc2_app_kit::NSAutoresizingMaskOptions::ViewMinYMargin);
                // The icon is decoration: the text names the row. (macOS 15
                // and 26 otherwise read an unnamed image in every row.) The
                // view's cell answers for it there, so hide both.
                // SAFETY: NSAccessibility's setter taking a BOOL.
                unsafe {
                    let () = msg_send![&*image, setAccessibilityElement: false];
                    if let Some(cell) = image.cell() {
                        let () = msg_send![&*cell, setAccessibilityElement: false];
                    }
                }
                let text = NSTextField::labelWithString(&NSString::new(), mtm);
                text.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                text.setFrame(objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(22.0, 0.0), objc2_foundation::NSSize::new(100.0, 17.0)));
                text.setAutoresizingMask(objc2_app_kit::NSAutoresizingMaskOptions::ViewWidthSizable | objc2_app_kit::NSAutoresizingMaskOptions::ViewMinYMargin);
                c.addSubview(&image);
                c.addSubview(&text);
                // SAFETY: weak outlets; both views are the cell's subviews,
                // which keeps them alive.
                unsafe {
                    c.setImageView(Some(&image));
                    c.setTextField(Some(&text));
                }
                c
            }
        };
        let image = self.data().and_then(|d| d.icon(row as usize, &ident.to_string())).and_then(|i| match i {
            CellImage::Symbol(name) => objc2_app_kit::NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(&name), None),
            CellImage::FileIcon(path) => Some(objc2_app_kit::NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(&path.to_string_lossy()))),
            CellImage::Image(bytes) => objc2_app_kit::NSImage::initWithData(<objc2_app_kit::NSImage as objc2::AnyThread>::alloc(), &objc2_foundation::NSData::with_bytes(&bytes)),
        });
        // An acting icon is the button; the image view stays empty.
        let button = cell.subviews().iter().find_map(|v| v.downcast::<NSButton>().ok());
        if let Some(b) = &button {
            b.setImage(image.as_deref());
            b.setHidden(image.is_none());
        }
        // SAFETY: the outlets set above (subviews of the cell).
        if let Some(iv) = unsafe { cell.imageView() } {
            iv.setImage(if button.is_some() { None } else { image.as_deref() });
        }
        // SAFETY: as above.
        if let Some(tf) = unsafe { cell.textField() } {
            tf.setAlignment(if let Kind::Number { .. } = kind { NSTextAlignment::Right } else { NSTextAlignment::Natural });
            let style = self.data().and_then(|d| d.style(row as usize, &ident.to_string()));
            Self::show_text(&tf, &display(&kind, value), style.as_ref());
        }
        Retained::into_super(cell)
    }
}

struct Inner<T: 'static> {
    id: ViewId,
    columns: RefCell<Vec<Column<T>>>,
    rows: RefCell<Vec<T>>,
    /// View position → model index (identity when unsorted); a group
    /// header's slot is `HEADER | group`.
    order: RefCell<Vec<usize>>,
    /// Groups' titles (see `set_group_by`).
    groups: RefCell<Vec<String>>,
    group_by: RefCell<Option<GroupKey<T>>>,
    sort: RefCell<Option<Sort>>,
    sorts_in_place: Cell<bool>,
    /// `insert` and `remove` animate the row in and out (see `set_animates`).
    animates: Cell<bool>,
    events: RefCell<VecDeque<TableEvent>>,
    /// Set while the model changes the selection itself (no event).
    quiet: Cell<bool>,
    mounted: Cell<bool>,
    transfer: RefCell<Transfer>,
    /// The focused column's id (cell focus).
    focus: RefCell<Option<String>>,
    scroll: Retained<NSScrollView>,
    table: Retained<HostTableView>,
    _source: Retained<Source>,
}

impl<T: 'static> Data for Inner<T> {
    fn count(&self) -> usize {
        self.order.borrow().len()
    }

    fn cell(&self, view_row: usize, column: &str) -> Option<(Kind, Value)> {
        let columns = self.columns.borrow();
        let column = columns.iter().find(|c| c.id == column)?;
        let index = self.model_row(view_row)?;
        let rows = self.rows.borrow();
        Some((column.kind.clone(), (column.value)(rows.get(index)?)))
    }

    fn model_row(&self, view_row: usize) -> Option<usize> {
        self.order.borrow().get(view_row).copied().filter(|m| m & HEADER == 0)
    }

    fn drop_before(&self, view_row: usize) -> Option<usize> {
        let order = self.order.borrow();
        let slot = *order.get(view_row)?;
        if slot & HEADER == 0 {
            return Some(slot);
        }
        // Above a group's header is the end of the group before it: just
        // after that group's last row. Above the first header, the top.
        match view_row.checked_sub(1).and_then(|r| order.get(r)) {
            Some(&last) if last & HEADER == 0 => Some(last + 1).filter(|&r| r < self.rows.borrow().len()),
            _ => order.get(view_row + 1).copied().filter(|m| m & HEADER == 0),
        }
    }

    fn group_title(&self, view_row: usize) -> Option<String> {
        let slot = *self.order.borrow().get(view_row)?;
        (slot & HEADER != 0).then(|| self.groups.borrow().get(slot & !HEADER).cloned()).flatten()
    }

    fn icon(&self, view_row: usize, column: &str) -> Option<CellImage> {
        let columns = self.columns.borrow();
        let column = columns.iter().find(|c| c.id == column)?;
        let index = self.model_row(view_row)?;
        let rows = self.rows.borrow();
        column.icon.as_ref().and_then(|f| f(rows.get(index)?))
    }

    fn has_icon(&self, column: &str) -> bool {
        self.columns.borrow().iter().any(|c| c.id == column && c.icon.is_some())
    }

    fn icon_action(&self, column: &str) -> Option<String> {
        self.columns.borrow().iter().find(|c| c.id == column).and_then(|c| c.icon_action.clone())
    }

    fn style(&self, view_row: usize, column: &str) -> Option<CellStyle> {
        let columns = self.columns.borrow();
        let column = columns.iter().find(|c| c.id == column)?;
        let index = self.model_row(view_row)?;
        let rows = self.rows.borrow();
        column.style.as_ref().map(|f| f(&rows[index]))
    }

    fn editable(&self, column: &str) -> bool {
        self.columns.borrow().iter().any(|c| c.id == column && c.editable && c.kind != Kind::Check && !matches!(c.kind, Kind::Date { .. }))
    }

    fn title(&self, column: &str) -> Option<String> {
        self.columns.borrow().iter().find(|c| c.id == column).map(|c| c.title.clone())
    }

    fn sort_changed(&self, sort: Option<Sort>) {
        *self.sort.borrow_mut() = sort.clone();
        if self.sorts_in_place.get() {
            self.resort_keeping_selection();
        }
        if let Some(sort) = sort {
            self.push(TableEvent::Sort(sort));
        }
    }

    fn push(&self, event: TableEvent) {
        let mut events = self.events.borrow_mut();
        // Column resizes arrive continuously while dragging: keep one.
        if event == TableEvent::ColumnsChanged && events.back() == Some(&TableEvent::ColumnsChanged) {
            return;
        }
        events.push_back(event);
        drop(events);
        crate::request_redraw();
    }

    fn quiet(&self) -> bool {
        self.quiet.get()
    }

    fn transfer(&self) -> Transfer {
        self.transfer.borrow().clone()
    }

    fn focus(&self) -> Option<String> {
        self.focus.borrow().clone()
    }

    fn set_focus(&self, column: Option<String>, report: bool) {
        if *self.focus.borrow() == column {
            return;
        }
        *self.focus.borrow_mut() = column.clone();
        redraw_selected_rows(&self.table);
        if report {
            self.push(TableEvent::FocusedColumn(column));
        }
    }

    fn sorted(&self) -> bool {
        self.sort.borrow().is_some()
    }

    fn rows_text(&self, view_rows: &[usize], columns: &[String]) -> String {
        let all = self.columns.borrow();
        let columns: Vec<&Column<T>> = columns.iter().filter_map(|id| all.iter().find(|c| &c.id == id)).collect();
        let order = self.order.borrow();
        let rows = self.rows.borrow();
        let clean = |s: String| s.replace(['\t', '\n', '\r'], " ");
        view_rows
            .iter()
            .filter_map(|&r| rows.get(*order.get(r)?))
            .map(|row| columns.iter().map(|c| clean(display(&c.kind, &(c.value)(row)))).collect::<Vec<_>>().join("\t"))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl<T: 'static> Inner<T> {
    /// Recomputes `order` from the current sort. Keys are computed once per
    /// row (not per comparison) and the sort is stable.
    fn compute_order(&self) {
        let rows = self.rows.borrow();
        let mut order: Vec<usize> = (0..rows.len()).collect();
        // Sorted here only with built-in sorting on: otherwise the rows
        // come in the app's own order (a database's), and the sort is kept
        // for the header's arrow.
        let sort = self.sort.borrow().clone().filter(|_| self.sorts_in_place.get());
        let columns = self.columns.borrow();
        if let Some(column) = sort.as_ref().and_then(|s| columns.iter().find(|c| c.id == s.column)) {
            // One key per row, built once: text becomes a natural-order key
            // compared bytewise (comparing with case folding on every
            // comparison took 160 ms for 100k rows).
            enum Key {
                Number(f64),
                Text(String),
            }
            let keys: Vec<Key> = rows
                .iter()
                .map(|r| match (column.value)(r) {
                    Value::Number(n) => Key::Number(n),
                    Value::Bool(b) => Key::Number(b as u8 as f64),
                    Value::Text(t) => Key::Text(natural_key(&t)),
                })
                .collect();
            order.sort_by(|a, b| match (&keys[*a], &keys[*b]) {
                (Key::Number(x), Key::Number(y)) => x.total_cmp(y),
                (Key::Text(x), Key::Text(y)) => x.cmp(y),
                (Key::Number(_), Key::Text(_)) => std::cmp::Ordering::Less,
                (Key::Text(_), Key::Number(_)) => std::cmp::Ordering::Greater,
            });
            if sort.is_some_and(|s| !s.ascending) {
                order.reverse();
            }
        }
        // Groups: rows gathered by key (groups in order of first appearance
        // in the model, rows in the sort's order within each), each run
        // after a header slot.
        let mut groups = Vec::new();
        if let Some(key) = self.group_by.borrow().as_ref() {
            let keys: Vec<String> = rows.iter().map(key).collect();
            let mut index_of: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
            for k in &keys {
                if !index_of.contains_key(k.as_str()) {
                    index_of.insert(k, groups.len());
                    groups.push(k.clone());
                }
            }
            let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); groups.len()];
            for &m in &order {
                buckets[index_of[keys[m].as_str()]].push(m);
            }
            order = buckets.into_iter().enumerate().flat_map(|(g, rows)| std::iter::once(HEADER | g).chain(rows)).collect();
        }
        drop(rows);
        *self.groups.borrow_mut() = groups;
        *self.order.borrow_mut() = order;
        self.fit_columns();
    }

    /// Sizes `fit` columns to their widest content: the title and the 64
    /// longest values by character count, measured in the table's font.
    /// Beyond 2,000 rows, the values come from 2,000 rows spread evenly
    /// through them (formatting a million values took seconds per column).
    fn fit_columns(&self) {
        let rows = self.rows.borrow();
        for column in self.columns.borrow().iter().filter(|c| c.fit) {
            let Some(native) = self.table.tableColumnWithIdentifier(&NSString::from_str(&column.id)) else { continue };
            const SAMPLE: usize = 2_000;
            let n = rows.len();
            let mut texts: Vec<String> = if n > SAMPLE {
                (0..SAMPLE).map(|k| display(&column.kind, &(column.value)(&rows[k * n / SAMPLE]))).collect()
            } else {
                rows.iter().map(|r| display(&column.kind, &(column.value)(r))).collect()
            };
            if texts.len() > 64 {
                texts.sort_by_key(|t| std::cmp::Reverse(t.chars().count()));
                texts.truncate(64);
            }
            let font = objc2_app_kit::NSFont::systemFontOfSize(objc2_app_kit::NSFont::systemFontSize());
            let attrs = objc2_foundation::NSDictionary::from_retained_objects(
                // SAFETY: AppKit's font attribute key.
                &[unsafe { objc2_app_kit::NSFontAttributeName }],
                &[Retained::into_super(Retained::into_super(font)) as Retained<AnyObject>],
            );
            // SAFETY: measuring a string with font attributes.
            let width = |s: &str| unsafe { objc2_app_kit::NSStringDrawing::sizeWithAttributes(&*NSString::from_str(s), Some(&attrs)).width };
            let widest = texts.iter().map(|t| width(t)).fold(width(&column.title) + 16.0, f64::max);
            let icon = if column.icon.is_some() { 22.0 } else { 0.0 };
            native.setWidth((widest + icon + 12.0).ceil().max(column.min_width));
        }
    }

    fn selection_model_rows(&self) -> Vec<usize> {
        let order = self.order.borrow();
        indexes(&self.table.selectedRowIndexes()).into_iter().filter_map(|r| order.get(r).copied()).filter(|m| m & HEADER == 0).collect()
    }

    fn select_model_rows(&self, rows: &[usize]) {
        let order = self.order.borrow();
        let mut position = vec![usize::MAX; self.rows.borrow().len()];
        for (view, &model) in order.iter().enumerate() {
            if model & HEADER == 0 {
                position[model] = view;
            }
        }
        drop(order);
        let set = NSMutableIndexSet::new();
        for &r in rows {
            if let Some(&p) = position.get(r).filter(|p| **p != usize::MAX) {
                set.addIndex(p);
            }
        }
        self.quiet.set(true);
        self.table.selectRowIndexes_byExtendingSelection(&set, false);
        self.quiet.set(false);
    }

    /// Where model row `index` is shown, when changes to it animate (on,
    /// in a window, not grouped: a group's header would move too).
    fn animated_position(&self, index: usize) -> Option<usize> {
        if !self.animates.get() || self.group_by.borrow().is_some() || self.table.window().is_none() {
            return None;
        }
        self.order.borrow().iter().position(|&m| m == index)
    }

    fn resort_keeping_selection(&self) {
        let _focus = KeepFocus::new(&self.table);
        let selected = self.selection_model_rows();
        self.compute_order();
        self.table.reloadData();
        self.select_model_rows(&selected);
    }
}

impl<T: 'static> Drop for Inner<T> {
    fn drop(&mut self) {
        // AppKit holds these weakly: detach them before the source goes, in
        // case the table outlives the model (e.g. in an autorelease pool).
        // SAFETY: clearing to nil is always valid.
        unsafe {
            self.table.setDataSource(None);
            self.table.setDelegate(None);
            self.table.setTarget(None);
            self.table.setDoubleAction(None);
        }
        if self.mounted.get() {
            crate::unmount(self.id);
        }
        crate::testing::LIVE_MODELS.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Drop for SourceIvars {
    fn drop(&mut self) {
        crate::testing::LIVE_OBJC.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// A sort key giving natural order under plain byte comparison:
/// case-insensitive, digit runs compared as numbers ("Item 9" < "Item 10"),
/// like the Finder. Digit runs become their length (as a char) then the
/// digits without leading zeros, so longer numbers sort later.
fn natural_key(s: &str) -> String {
    let mut key = String::with_capacity(s.len() + 4);
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            let mut digits = String::from(c);
            while let Some(d) = chars.peek().filter(|d| d.is_ascii_digit()) {
                digits.push(*d);
                chars.next();
            }
            let trimmed = digits.trim_start_matches('0');
            // \u{1} sorts before any printable character.
            key.push('\u{1}');
            key.push(char::from_u32(0x30 + trimmed.len() as u32).unwrap_or('~'));
            key.push_str(trimmed);
        } else {
            key.extend(c.to_lowercase());
        }
    }
    key
}

/// Natural order for text (reference implementation for the key's tests).
#[cfg(test)]
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek(), b.peek()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = String::new();
                    while let Some(c) = it.peek().filter(|c| c.is_ascii_digit()) {
                        n.push(*c);
                        it.next();
                    }
                    n
                };
                let (x, y) = (take(&mut a), take(&mut b));
                let (xt, yt) = (x.trim_start_matches('0'), y.trim_start_matches('0'));
                let o = xt.len().cmp(&yt.len()).then_with(|| xt.cmp(yt));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                let o = x.to_lowercase().cmp(y.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                a.next();
                b.next();
            }
        }
    }
}

/// Adds a native column for each of `columns`.
fn add_columns<T>(table: &NSTableView, columns: &[Column<T>]) {
    for c in columns {
        let column = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm()), &NSString::from_str(&c.id));
        column.setTitle(&NSString::from_str(&c.title));
        column.setWidth(c.width);
        column.setMinWidth(c.min_width);
        // Every column can take the slack, but with the table's last-column
        // style only the one that is last (after any reordering) does.
        column.setResizingMask(NSTableColumnResizingOptions::UserResizingMask | NSTableColumnResizingOptions::AutoresizingMask);
        if c.sortable {
            let descriptor = NSSortDescriptor::sortDescriptorWithKey_ascending(Some(&NSString::from_str(&c.id)), true);
            column.setSortDescriptorPrototype(Some(&descriptor));
        }
        table.addTableColumn(&column);
    }
}

/// A native table backed by rows of `T`. See the module docs.
pub struct TableModel<T: 'static> {
    inner: Rc<Inner<T>>,
}

impl<T: 'static> Clone for TableModel<T> {
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone() }
    }
}

impl<T: 'static> std::fmt::Debug for TableModel<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TableModel({:?}, {} rows)", self.inner.id, self.inner.rows.borrow().len())
    }
}

impl<T: 'static> TableModel<T> {
    /// Creates the native table with these columns (not yet in a window:
    /// it's added the first time it's shown). Create it once and update its
    /// rows in place.
    pub fn new(columns: Vec<Column<T>>) -> Self {
        Self::with_id(ViewId::next(), columns)
    }

    fn with_id(id: ViewId, columns: Vec<Column<T>>) -> Self {
        let mtm = mtm();
        crate::testing::LIVE_OBJC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let source = Source::alloc(mtm).set_ivars(SourceIvars { data: RefCell::new(None), created: Cell::new(0) });
        // SAFETY: plain NSObject init.
        let source: Retained<Source> = unsafe { msg_send![super(source), init] };

        let table: Retained<HostTableView> = unsafe { msg_send![HostTableView::alloc(mtm), init] };
        table.setStyle(NSTableViewStyle::FullWidth);
        table.setUsesAlternatingRowBackgroundColors(true);
        table.setAllowsMultipleSelection(true);
        table.setAllowsColumnReordering(true);
        table.setAllowsColumnResizing(true);
        // The last column fills the width the others leave, as in Mail and
        // Finder, and gives way (down to its minimum) when the window is
        // narrower than the columns.
        table.setColumnAutoresizingStyle(objc2_app_kit::NSTableViewColumnAutoresizingStyle::LastColumnOnlyAutoresizingStyle);
        add_columns(&table, &columns);
        let scroll = NSScrollView::new(mtm);
        scroll.setHasVerticalScroller(true);
        scroll.setHasHorizontalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setDocumentView(Some(&table));

        let inner = Rc::new(Inner {
            id,
            columns: RefCell::new(columns),
            rows: RefCell::new(Vec::new()),
            order: RefCell::new(Vec::new()),
            animates: Cell::new(false),
            groups: RefCell::new(Vec::new()),
            group_by: RefCell::new(None),
            sort: RefCell::new(None),
            sorts_in_place: Cell::new(true),
            events: RefCell::new(VecDeque::new()),
            quiet: Cell::new(false),
            mounted: Cell::new(false),
            transfer: RefCell::new(Transfer::default()),
            focus: RefCell::new(None),
            scroll,
            table: table.clone(),
            _source: source.clone(),
        });
        crate::testing::LIVE_MODELS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let weak: Weak<dyn Data> = Rc::downgrade(&inner) as Weak<dyn Data>;
        *source.ivars().data.borrow_mut() = Some(weak);
        // SAFETY: the source is kept alive by the model (`_source`), and the
        // model removes the table when dropped.
        unsafe {
            table.setDataSource(Some(ProtocolObject::from_ref(&*source)));
            table.setDelegate(Some(ProtocolObject::from_ref(&*source)));
            table.setTarget(Some(&source));
            table.setDoubleAction(Some(sel!(activate:)));
        }
        Self { inner }
    }

    /// The view id the table was created with.
    pub fn id(&self) -> ViewId {
        self.inner.id
    }

    #[doc(hidden)]
    /// Adds the table to the attached window if it isn't yet. Called by the
    /// host widget before placing it.
    pub fn ensure_mounted(&self) {
        if !self.inner.mounted.get() && crate::is_attached() {
            crate::mount(self.inner.id, Retained::into_super(self.inner.scroll.clone()));
            self.inner.mounted.set(true);
        }
    }

    /// Replaces the columns, keeping the same native table (a query
    /// browser's results change shape with every query). The sort is
    /// cleared. Call [`set_rows`](Self::set_rows) after it when the rows
    /// change too: nothing is drawn in between.
    pub fn set_columns(&self, columns: Vec<Column<T>>) {
        let _focus = KeepFocus::new(&self.inner.table);
        let table = &self.inner.table;
        *self.inner.sort.borrow_mut() = None;
        self.inner.quiet.set(true);
        table.setSortDescriptors(&NSArray::new());
        let old: Vec<_> = table.tableColumns().iter().collect();
        for column in old {
            table.removeTableColumn(&column);
        }
        add_columns(table, &columns);
        let gone = self.inner.focus().is_some_and(|f| !columns.iter().any(|c| c.id == f));
        *self.inner.columns.borrow_mut() = columns;
        self.inner.compute_order();
        table.reloadData();
        self.inner.quiet.set(false);
        if gone {
            self.inner.set_focus(None, true);
        }
    }

    /// Replaces all rows (the current sort is applied). Clears the selection.
    pub fn set_rows(&self, rows: Vec<T>) {
        let _focus = KeepFocus::new(&self.inner.table);
        *self.inner.rows.borrow_mut() = rows;
        self.inner.compute_order();
        self.inner.quiet.set(true);
        self.inner.table.reloadData();
        // SAFETY: nil sender.
        unsafe { self.inner.table.deselectAll(None) };
        self.inner.quiet.set(false);
        // Views bound to the selection hear that it was cleared.
        crate::request_redraw();
    }

    /// The rows, in model order (unsorted).
    pub fn rows(&self) -> Ref<'_, Vec<T>> {
        self.inner.rows.borrow()
    }

    /// Number of rows.
    pub fn len(&self) -> usize {
        self.inner.rows.borrow().len()
    }

    /// Whether there are no rows.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Replaces one row. Redraws only that row unless the table is sorted
    /// (then the order is recomputed; the selection is kept).
    pub fn update_row(&self, index: usize, row: T) {
        if let Some(slot) = self.inner.rows.borrow_mut().get_mut(index) {
            *slot = row;
        } else {
            return;
        }
        // Sorted or grouped: the row may belong elsewhere now.
        if self.inner.group_by.borrow().is_some() || (self.inner.sort.borrow().is_some() && self.inner.sorts_in_place.get()) {
            self.inner.resort_keeping_selection();
            return;
        }
        let Some(view_row) = self.inner.order.borrow().iter().position(|&m| m == index) else { return };
        let _focus = KeepFocus::new(&self.inner.table);
        let columns = NSIndexSet::indexSetWithIndexesInRange(objc2_foundation::NSRange::new(0, self.inner.columns.borrow().len()));
        self.inner.table.reloadDataForRowIndexes_columnIndexes(&NSIndexSet::indexSetWithIndex(view_row), &columns);
    }

    /// Inserts a row at a model index (the selection is kept).
    pub fn insert(&self, index: usize, row: T) {
        let _focus = KeepFocus::new(&self.inner.table);
        let selected = self.inner.selection_model_rows();
        // Past the end is the end (an index from before a row went).
        let index = index.min(self.inner.rows.borrow().len());
        self.inner.rows.borrow_mut().insert(index, row);
        let selected: Vec<usize> = selected.into_iter().map(|r| if r >= index { r + 1 } else { r }).collect();
        self.inner.compute_order();
        match self.inner.animated_position(index) {
            // AppKit slides the new row in and keeps the others' views.
            Some(at) => self.inner.table.insertRowsAtIndexes_withAnimation(&NSIndexSet::indexSetWithIndex(at), ANIMATION),
            None => self.inner.table.reloadData(),
        }
        self.inner.select_model_rows(&selected);
    }

    /// Appends rows in one step, for live data (a log tail, a feed): when
    /// unsorted, the new rows are added to the end and AppKit only learns
    /// the new count (cost independent of the rows already there; the
    /// selection is kept). When sorted, the order is recomputed.
    pub fn append(&self, rows: Vec<T>) {
        if rows.is_empty() {
            return;
        }
        let start = self.len();
        self.inner.rows.borrow_mut().extend(rows);
        let grouped = self.inner.group_by.borrow().is_some();
        if grouped || (self.inner.sort.borrow().is_some() && self.inner.sorts_in_place.get()) {
            self.inner.resort_keeping_selection();
            return;
        }
        let end = self.len();
        self.inner.order.borrow_mut().extend(start..end);
        self.inner.table.noteNumberOfRowsChanged();
    }

    /// Scrolls so the last row is visible.
    pub fn scroll_to_end(&self) {
        let n = self.inner.order.borrow().len();
        if n > 0 {
            self.inner.table.scrollRowToVisible((n - 1) as NSInteger);
        }
    }

    /// Whether the table is scrolled to its last row (within one row), e.g.
    /// to keep following new rows only while the user hasn't scrolled up.
    pub fn is_at_end(&self) -> bool {
        let table = &self.inner.table;
        let visible = table.visibleRect();
        let bottom = visible.origin.y + visible.size.height;
        bottom >= table.bounds().size.height - table.rowHeight() - table.intercellSpacing().height - 1.0
    }

    /// Appends a row.
    pub fn push(&self, row: T) {
        let len = self.len();
        self.insert(len, row);
    }

    /// Removes a row (the selection is kept for the other rows).
    pub fn remove(&self, index: usize) -> Option<T> {
        let _focus = KeepFocus::new(&self.inner.table);
        if index >= self.len() {
            return None;
        }
        let selected = self.inner.selection_model_rows();
        let at = self.inner.animated_position(index);
        let row = self.inner.rows.borrow_mut().remove(index);
        let selected: Vec<usize> =
            selected.into_iter().filter(|&r| r != index).map(|r| if r > index { r - 1 } else { r }).collect();
        self.inner.compute_order();
        match at {
            Some(at) => self.inner.table.removeRowsAtIndexes_withAnimation(&NSIndexSet::indexSetWithIndex(at), ANIMATION),
            None => self.inner.table.reloadData(),
        }
        self.inner.select_model_rows(&selected);
        Some(row)
    }

    /// Moves `rows` (model indices) to just above the row `before` (or to
    /// the end), keeping their order, as a drop reported by
    /// `Table::reorderable` asks. Returns their new model indices; they
    /// end up selected.
    pub fn move_rows(&self, rows: &[usize], before: Option<usize>) -> Vec<usize> {
        let _focus = KeepFocus::new(&self.inner.table);
        let mut moving: Vec<usize> = rows.iter().copied().filter(|&r| r < self.len()).collect();
        moving.sort_unstable();
        moving.dedup();
        let at = {
            let mut all = self.inner.rows.borrow_mut();
            let end = before.unwrap_or(all.len());
            // Rows staying put above the drop point.
            let at = (0..end.min(all.len())).filter(|r| moving.binary_search(r).is_err()).count();
            let mut taken = Vec::with_capacity(moving.len());
            for &r in moving.iter().rev() {
                taken.push(all.remove(r));
            }
            for (i, row) in taken.into_iter().rev().enumerate() {
                all.insert(at + i, row);
            }
            at
        };
        let moved: Vec<usize> = (at..at + moving.len()).collect();
        self.inner.compute_order();
        self.inner.table.reloadData();
        self.inner.select_model_rows(&moved);
        moved
    }

    #[doc(hidden)]
    /// Lets rows be dragged out: each carries its cells as tab-separated
    /// text (for other apps), and its model index for
    /// [`set_reorderable`](Self::set_reorderable). Off by default (a drag
    /// then extends the selection).
    pub fn set_row_drag(&self, on: bool) {
        self.inner.transfer.borrow_mut().drag = on;
        self.inner.table.setDraggingSourceOperationMask_forLocal(NSDragOperation::Copy, false);
        self.register_drag_types();
    }

    #[doc(hidden)]
    /// Lets the user drag rows to a new place (also turns on
    /// [`set_row_drag`](Self::set_row_drag)); each drop is reported as
    /// `Table::reorderable`. Refused while the table is sorted.
    pub fn set_reorderable(&self, on: bool) {
        if on {
            self.set_row_drag(true);
            self.inner.table.setDraggingSourceOperationMask_forLocal(NSDragOperation::Move, true);
        }
        self.inner.transfer.borrow_mut().reorder = on;
        self.register_drag_types();
    }

    #[doc(hidden)]
    /// Accepts files dropped from the Finder: `Some(&["csv", "txt"])` for
    /// those extensions, `Some(&[])` for any file, `None` to stop. Each drop
    /// is reported to `Table::on_files_dropped`.
    pub fn set_file_drop(&self, extensions: Option<&[&str]>) {
        self.inner.transfer.borrow_mut().files = extensions.map(|e| e.iter().map(|s| s.to_string()).collect());
        self.register_drag_types();
    }

    #[doc(hidden)]
    /// Rows added by [`insert`](Self::insert) and [`push`](Self::push), and
    /// removed by [`remove`](Self::remove), fade and slide in and out
    /// instead of appearing at once; the other rows keep their cells. Not
    /// in a grouped table, and not for [`set_rows`](Self::set_rows) or
    /// [`append`](Self::append) (whole lists and live feeds). Off by default.
    pub fn set_animates(&self, on: bool) {
        self.inner.animates.set(on);
    }

    #[doc(hidden)]
    /// Accepts web addresses dragged from a browser (a link, or the address
    /// bar's icon). Each drop is reported to `Table::on_urls_dropped`.
    /// Off by default.
    pub fn set_url_drop(&self, on: bool) {
        self.inner.transfer.borrow_mut().urls = on;
        self.register_drag_types();
    }

    #[doc(hidden)]
    /// Reports ⌘V on the table as `Table::on_paste` (and enables Paste
    /// in the Edit menu while there is text to paste). Off by default.
    pub fn set_pastes(&self, on: bool) {
        self.inner.transfer.borrow_mut().pastes = on;
    }

    #[doc(hidden)]
    /// Reports these keys, pressed without ⌘, ⌥ or ⌃ while rows are
    /// selected, to `Table::on_key` instead of AppKit's handling
    /// (Space would type-select, Delete beep). None by default.
    pub fn set_keys(&self, keys: &[TableKey]) {
        self.inner.transfer.borrow_mut().keys = keys.to_vec();
    }

    #[doc(hidden)]
    /// Cell focus, as in a spreadsheet: the table keeps a focused column,
    /// which a click on a cell moves to its column and ← and → move one
    /// column at a time (`Table::cell_focus`). The focused cell of
    /// each selected row is outlined. With the selection it names the cells
    /// an action applies to (Set to NULL, Copy Cell). Off by default.
    pub fn set_cell_focus(&self, on: bool) {
        if self.inner.transfer.borrow().cell_focus == on {
            return;
        }
        self.inner.transfer.borrow_mut().cell_focus = on;
        if !on {
            *self.inner.focus.borrow_mut() = None;
        }
        // Row views are made again, as focus rows or AppKit's own.
        self.inner.table.reloadData();
    }

    /// The focused column's id (see [`set_cell_focus`](Self::set_cell_focus)).
    pub fn focused_column(&self) -> Option<String> {
        self.inner.focus()
    }

    /// Focuses a column by id (`None`: no column), scrolling it into view.
    /// Doesn't report an event.
    pub fn set_focused_column(&self, column: Option<&str>) {
        let index = column.map(|c| self.inner.table.columnWithIdentifier(&NSString::from_str(c))).unwrap_or(-1);
        if index >= 0 {
            self.inner.table.scrollColumnToVisible(index);
        }
        self.inner.set_focus(column.filter(|_| index >= 0).map(str::to_string), false);
    }

    #[doc(hidden)]
    /// The focused cell's outline in row `view_row` (a view position), in
    /// the row's coordinates, if the row is shown, selected and a column is
    /// focused. For checks.
    pub fn focus_ring(&self, view_row: usize) -> Option<(f64, f64, f64, f64)> {
        let table = &self.inner.table;
        if !table.isRowSelected(view_row as NSInteger) {
            return None;
        }
        let row = table.rowViewAtRow_makeIfNecessary(view_row as NSInteger, false)?;
        let row = row.downcast::<FocusRowView>().ok()?;
        let r = row.focus_rect()?;
        Some((r.origin.x, r.origin.y, r.size.width, r.size.height))
    }

    fn register_drag_types(&self) {
        let t = self.inner.transfer.borrow();
        let mut types = Vec::new();
        if t.reorder {
            types.push(row_type());
        }
        if t.files.is_some() {
            // SAFETY: AppKit's pasteboard type constant.
            types.push(NSString::from_str(&unsafe { NSPasteboardTypeFileURL }.to_string()));
        }
        if t.urls {
            // SAFETY: AppKit's pasteboard type constant.
            types.push(NSString::from_str(&unsafe { NSPasteboardTypeURL }.to_string()));
        }
        self.inner.table.unregisterDraggedTypes();
        if !types.is_empty() {
            self.inner.table.registerForDraggedTypes(&NSArray::from_retained_slice(&types));
        }
    }

    /// The selected rows as tab-separated text (columns in their current
    /// order, one line per row, as ⌘C copies them).
    pub fn selected_text(&self) -> String {
        let rows = indexes(&self.inner.table.selectedRowIndexes());
        self.inner.rows_text(&rows, &column_ids(&self.inner.table))
    }

    /// Copies the selected rows to `pasteboard` (what ⌘C does with the
    /// general pasteboard). False if nothing is selected.
    pub fn copy_to(&self, pasteboard: &NSPasteboard) -> bool {
        self.inner.table.copy_rows(pasteboard)
    }

    /// Pastes `pasteboard`'s text (what ⌘V does with the general
    /// pasteboard): goes to `Table::on_paste` if the table takes pastes.
    pub fn paste_from(&self, pasteboard: &NSPasteboard) -> bool {
        self.inner.table.paste_text(pasteboard)
    }

    /// The model index of the row shown at `position` (0 = top row as
    /// currently sorted); `None` past the end or for a group header.
    pub fn row_at(&self, position: usize) -> Option<usize> {
        self.inner.model_row(position)
    }

    #[doc(hidden)]
    /// The model row that something dropped above view row `position` goes
    /// before (`None`: the end). For checks.
    pub fn drop_before(&self, position: usize) -> Option<usize> {
        self.inner.drop_before(position)
    }

    /// Groups the rows under headers by `key` (e.g. a date or a category):
    /// groups appear in the order their first row has in the model, rows
    /// keep the sort's order within each group, and each group starts with
    /// a header row showing the key (full width, not selectable, floating
    /// while its rows scroll). `None` ungroups. Row indices in events stay
    /// model indices.
    pub fn set_group_by(&self, key: Option<GroupKey<T>>) {
        *self.inner.group_by.borrow_mut() = key;
        self.inner.table.setFloatsGroupRows(true);
        self.inner.resort_keeping_selection();
    }

    /// The groups' titles, in the order shown (empty when not grouped).
    pub fn groups(&self) -> Vec<String> {
        self.inner.groups.borrow().clone()
    }

    /// The number of rows shown, group headers included.
    pub fn shown_rows(&self) -> usize {
        self.inner.order.borrow().len()
    }

    /// Selected rows (model indices, ascending in view order).
    pub fn selection(&self) -> Vec<usize> {
        self.inner.selection_model_rows()
    }

    /// Selects rows by model index (emits no event).
    pub fn select(&self, rows: &[usize]) {
        self.inner.select_model_rows(rows);
        if let Some(&first) = rows.first()
            && let Some(view_row) = self.inner.order.borrow().iter().position(|&m| m == first)
        {
            self.inner.table.scrollRowToVisible(view_row as NSInteger);
        }
    }

    /// The current sort, if any.
    pub fn sort(&self) -> Option<Sort> {
        self.inner.sort.borrow().clone()
    }

    /// Sets the sort (shown in the header) and, with built-in sorting, applies it.
    pub fn set_sort(&self, sort: Option<Sort>) {
        let descriptors = match &sort {
            Some(s) => NSArray::from_retained_slice(&[NSSortDescriptor::sortDescriptorWithKey_ascending(
                Some(&NSString::from_str(&s.column)),
                s.ascending,
            )]),
            None => NSArray::new(),
        };
        *self.inner.sort.borrow_mut() = sort;
        // setSortDescriptors calls back sortDescriptorsDidChange; quiet the event.
        let events_before = self.inner.events.borrow().len();
        self.inner.table.setSortDescriptors(&descriptors);
        self.inner.events.borrow_mut().truncate(events_before);
        if self.inner.sorts_in_place.get() {
            self.inner.resort_keeping_selection();
        }
    }

    /// Built-in sorting (default on): header clicks reorder the rows here.
    /// Turn it off to sort yourself on `Table::on_sort` (e.g. in a database)
    /// and call [`TableModel::set_rows`].
    pub fn set_sorts_in_place(&self, on: bool) {
        self.inner.sorts_in_place.set(on);
    }

    /// Columns in their current order, with widths.
    pub fn column_state(&self) -> Vec<ColumnState> {
        self.inner
            .table
            .tableColumns()
            .iter()
            .map(|c| ColumnState { id: c.identifier().to_string(), width: c.width() })
            .collect()
    }

    /// Restores a saved arrangement (unknown ids are ignored).
    pub fn set_column_state(&self, state: &[ColumnState]) {
        let table = &self.inner.table;
        // Counting only the columns there are: an id the app no longer has
        // would shift the ones after it.
        let mut target = 0;
        for s in state {
            let index = table.columnWithIdentifier(&NSString::from_str(&s.id));
            if index < 0 {
                continue;
            }
            if let Some(column) = table.tableColumns().iter().nth(index as usize) {
                column.setWidth(s.width);
            }
            if index as usize != target && target < table.numberOfColumns() as usize {
                table.moveColumn_toColumn(index, target as NSInteger);
            }
            target += 1;
        }
        // moveColumn fires the delegate; this was the program, not the user.
        self.inner.events.borrow_mut().retain(|e| *e != TableEvent::ColumnsChanged);
    }

    #[doc(hidden)]
    /// Takes the queued user events (for the host widget).
    pub fn drain_events(&self) -> Vec<TableEvent> {
        self.inner.events.borrow_mut().drain(..).collect()
    }

    #[doc(hidden)]
    /// Diagnostics: cell views created so far (reuse keeps this near the
    /// number of visible cells).
    pub fn cells_created(&self) -> usize {
        self.inner._source.ivars().created.get()
    }

    /// The `NSScrollView` holding the table, for hosts that place it
    /// themselves (no [`crate::attach`]ed window).
    pub fn scroll_view(&self) -> Retained<NSScrollView> {
        self.inner.scroll.clone()
    }

    /// The underlying `NSTableView` (escape hatch).
    pub fn table_view(&self) -> Retained<NSTableView> {
        Retained::into_super(self.inner.table.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::natural_cmp;
    use std::cmp::Ordering::*;

    #[test]
    fn key_matches_natural_order() {
        use super::natural_key;
        let words = ["Item 10", "item 9", "Item 009", "apple", "Banana", "x", "x1", "a2b", "a10b", "Zo", "zoe 2"];
        for a in words {
            for b in words {
                let by_key = natural_key(a).cmp(&natural_key(b));
                let by_cmp = natural_cmp(a, b);
                if by_cmp != std::cmp::Ordering::Equal {
                    assert_eq!(by_key, by_cmp, "{a:?} vs {b:?}");
                }
            }
        }
    }

    #[test]
    fn dates_shown_in_the_users_format() {
        use super::{Kind, Value, display};
        let none = display(&Kind::Date { time: false, none: None, short: false }, &Value::Number(f64::NEG_INFINITY));
        assert_eq!(none, "");
        // 2020-09-13 12:26:40 UTC: the year shows in every medium style.
        let day = display(&Kind::Date { time: false, none: None, short: false }, &Value::Number(1_600_000_000.0));
        let with_time = display(&Kind::Date { time: true, none: None, short: false }, &Value::Number(1_600_000_000.0));
        assert!(day.contains("2020") && with_time.contains("2020") && with_time.len() > day.len(), "{day:?} {with_time:?}");
        // The short style: numbers only, shorter than the medium one.
        let short = display(&Kind::Date { time: true, none: None, short: true }, &Value::Number(1_600_000_000.0));
        assert!(short.len() < with_time.len() && short.chars().filter(char::is_ascii_digit).count() >= 6 && !short.contains("Sep"), "{short:?} {with_time:?}");
        // `none_text`: a word for a missing date; dates stay dates.
        let col = super::Column::<Option<std::time::SystemTime>>::date("end", "End", |t| *t).with_time().none_text("Running");
        assert_eq!(display(&col.kind, &(col.value)(&None)), "Running");
        assert_eq!(display(&col.kind, &(col.value)(&Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000)))), with_time);
    }

    #[test]
    fn natural_order() {
        assert_eq!(natural_cmp("Item 9", "Item 10"), Less);
        assert_eq!(natural_cmp("apple", "Banana"), Less);
        assert_eq!(natural_cmp("a2b", "a02b"), Equal);
        assert_eq!(natural_cmp("x", "x1"), Less);
    }
}

#[cfg(test)]
mod number_cells {
    use super::*;

    #[test]
    fn nan_is_no_value() {
        assert_eq!(display(&Kind::Number { decimals: 2, grouped: false }, &Value::Number(f64::NAN)), "");
        // The region's decimal separator (78,4 in Germany), no grouping.
        assert_eq!(display(&Kind::Number { decimals: 2, grouped: false }, &Value::Number(1.5)), format!("1{}50", decimal_separator()));
        assert_eq!(display(&Kind::Number { decimals: 0, grouped: false }, &Value::Number(2026.0)), "2026");
        // Grouped: the region's separator and group sizes; the sign and
        // the decimals stay as they were.
        let (sep, ..) = grouping();
        let grouped = |n: f64, d: usize| display(&Kind::Number { decimals: d, grouped: true }, &Value::Number(n));
        assert_eq!(grouped(1_234_567.0, 0), format!("1{sep}234{sep}567"));
        assert_eq!(grouped(-1_234.5, 2), format!("-1{sep}234{}50", decimal_separator()));
        assert_eq!(grouped(999.0, 0), "999");
        assert_eq!(grouped(f64::NAN, 0), "");
        assert_eq!(group_digits("1234567", ",", 3, 2), "12,34,567");
        assert_eq!(group_digits("1234567", ".", 3, 3), "1.234.567");
        assert_eq!(group_digits("123", ",", 3, 3), "123");
    }
}
