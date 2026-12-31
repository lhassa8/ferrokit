//! Tables from Arrow data (Polars, pandas, pyarrow): cells are read in Rust.
//! Rows are the data frame's row numbers; Python is called per cell only
//! for what it asks for itself (a column's `style` or `icon`).

use objc2::rc::Retained;
use pyo3::exceptions::{PyTypeError, PyValueError};

use crate::prelude::*;

pub(crate) fn load(v: &Bound<'_, PyAny>) -> PyResult<RecordBatch> {
    let t0 = Instant::now();
    let table: PyTable = v.extract().map_err(|_| {
        PyTypeError::new_err(format!(
            "a table shows a data frame (Polars, pandas, pyarrow: anything with __arrow_c_stream__), not {}",
            v.get_type().name().map(|n| n.to_string()).unwrap_or_default()
        ))
    })?;
    let (batches, schema) = table.into_inner();
    let batch = arrow_select::concat::concat_batches(&schema, &batches).map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
    timing("arrow import", t0.elapsed().as_secs_f64() * 1e3);
    Ok(batch)
}

/// One column's data, cast once into the form its cells read.
pub(crate) enum Data {
    Number(ArrayRef),
    /// Whole numbers past 2^53 (ids), as they are and as numbers: a number
    /// column's f64 would round them.
    Big(ArrayRef, ArrayRef),
    Text(ArrayRef),
    Date(ArrayRef),
    Bool(ArrayRef),
    Other(ArrayRef),
}

#[derive(Default)]
pub(crate) struct Frame {
    pub(crate) schema: Vec<(String, DataType)>,
    pub(crate) cols: Vec<Data>,
    pub(crate) rows: usize,
}

impl Frame {
    fn index(&self, name: &str) -> Option<usize> {
        self.schema.iter().position(|(n, _)| n == name)
    }
}

pub(crate) fn frame(batch: &RecordBatch) -> PyResult<Frame> {
    let t0 = Instant::now();
    let err = |e: arrow_schema::ArrowError| PyRuntimeError::new_err(e.to_string());
    let mut cols = Vec::new();
    for col in batch.columns() {
        let dt = col.data_type();
        cols.push(if dt.is_numeric() {
            let numbers = arrow_cast::cast(col, &DataType::Float64).map_err(err)?;
            let past = |n: Option<f64>| n.is_some_and(|n| n.abs() >= 9_007_199_254_740_992.0);
            if matches!(dt, DataType::Int64 | DataType::UInt64) && numbers.as_primitive::<Float64Type>().iter().any(past) {
                Data::Big(col.clone(), numbers)
            } else {
                Data::Number(numbers)
            }
        } else if matches!(dt, DataType::Boolean) {
            Data::Bool(col.clone())
        } else if matches!(dt, DataType::Utf8 | DataType::LargeUtf8 | DataType::Utf8View | DataType::Dictionary(..)) {
            Data::Text(arrow_cast::cast(col, &DataType::Utf8View).map_err(err)?)
        } else if matches!(dt, DataType::Date32 | DataType::Date64 | DataType::Timestamp(..)) {
            Data::Date(instants(col).map_err(err)?)
        } else {
            Data::Other(col.clone())
        });
    }
    timing("columns cast", t0.elapsed().as_secs_f64() * 1e3);
    let schema = batch.schema().fields().iter().map(|f| (f.name().clone(), f.data_type().clone())).collect();
    Ok(Frame { schema, cols, rows: batch.num_rows() })
}

/// A date or timestamp column as UTC milliseconds. Dates and timestamps
/// without a time zone are wall-clock times (Arrow's meaning), read in the
/// Mac's time zone; ones with a zone are instants.
fn instants(col: &ArrayRef) -> Result<ArrayRef, arrow_schema::ArrowError> {
    use arrow_array::TimestampMillisecondArray;
    let ms = DataType::Timestamp(TimeUnit::Millisecond, None);
    if let DataType::Timestamp(_, Some(_)) = col.data_type() {
        let utc = arrow_cast::cast(col, &DataType::Timestamp(TimeUnit::Millisecond, Some("UTC".into())))?;
        return arrow_cast::cast(&utc, &ms);
    }
    let wall = arrow_cast::cast(col, &ms)?;
    let wall = wall.as_primitive::<TimestampMillisecondType>();
    let zone = objc2_foundation::NSTimeZone::localTimeZone();
    let mut offsets: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    let mut offset = |ms: i64| {
        // The offset in force an hour either side of a wall time is the
        // same except across a change, which happens on the hour.
        *offsets.entry(ms.div_euclid(3_600_000)).or_insert_with(|| {
            let guess = objc2_foundation::NSDate::dateWithTimeIntervalSince1970(ms as f64 / 1e3);
            let first = zone.secondsFromGMTForDate(&guess) as i64 * 1000;
            let again = objc2_foundation::NSDate::dateWithTimeIntervalSince1970((ms - first) as f64 / 1e3);
            zone.secondsFromGMTForDate(&again) as i64 * 1000
        })
    };
    let utc: TimestampMillisecondArray = wall.iter().map(|v| v.map(|ms| ms - offset(ms))).collect();
    Ok(std::sync::Arc::new(utc))
}

pub(crate) type Shared = Rc<RefCell<Frame>>;

fn number(f: &Frame, i: usize, r: usize) -> f64 {
    match &f.cols[i] {
        Data::Number(a) | Data::Big(_, a) => {
            let a = a.as_primitive::<Float64Type>();
            if a.is_null(r) { f64::NAN } else { a.value(r) }
        }
        Data::Bool(a) => {
            let a = a.as_boolean();
            if a.is_null(r) { f64::NAN } else { f64::from(u8::from(a.value(r))) }
        }
        _ => f64::NAN,
    }
}

fn text(f: &Frame, i: usize, r: usize) -> String {
    match &f.cols[i] {
        Data::Text(a) => {
            let a = a.as_string_view();
            if a.is_null(r) { String::new() } else { a.value(r).to_string() }
        }
        Data::Number(a) | Data::Big(a, _) | Data::Date(a) | Data::Bool(a) | Data::Other(a) => {
            if a.is_null(r) {
                return String::new();
            }
            arrow_cast::display::ArrayFormatter::try_new(a.as_ref(), &Default::default()).map(|f| f.value(r).to_string()).unwrap_or_default()
        }
    }
}

fn date(f: &Frame, i: usize, r: usize) -> Option<SystemTime> {
    match &f.cols[i] {
        Data::Date(a) => {
            let a = a.as_primitive::<TimestampMillisecondType>();
            if a.is_null(r) {
                return None;
            }
            let ms = a.value(r);
            Some(if ms >= 0 { UNIX_EPOCH + Duration::from_millis(ms as u64) } else { UNIX_EPOCH - Duration::from_millis(ms.unsigned_abs()) })
        }
        _ => None,
    }
}

fn truthy(f: &Frame, i: usize, r: usize) -> bool {
    match &f.cols[i] {
        Data::Bool(a) => {
            let a = a.as_boolean();
            !a.is_null(r) && a.value(r)
        }
        Data::Number(_) | Data::Big(..) => {
            let n = number(f, i, r);
            !n.is_nan() && n != 0.0
        }
        _ => matches!(text(f, i, r).to_ascii_lowercase().as_str(), "true" | "yes" | "1"),
    }
}

/// How the app wants one column shown (`fk.column(...)`).
#[pyclass(unsendable, name = "Column", module = "ferrokit")]
pub(crate) struct PyColumn {
    name: String,
    title: Option<String>,
    kind: Option<String>,
    width: Option<f64>,
    min_width: Option<f64>,
    decimals: Option<usize>,
    grouped: Option<bool>,
    fit: Option<bool>,
    editable: bool,
    sortable: bool,
    with_time: Option<bool>,
    short_dates: bool,
    none_text: Option<String>,
    style: Option<Py<PyAny>>,
    icon: Option<Py<PyAny>>,
    icon_action: Option<String>,
}

impl PyColumn {
    fn copy(&self, py: Python<'_>) -> PyColumn {
        PyColumn {
            name: self.name.clone(),
            title: self.title.clone(),
            kind: self.kind.clone(),
            width: self.width,
            min_width: self.min_width,
            decimals: self.decimals,
            grouped: self.grouped,
            fit: self.fit,
            editable: self.editable,
            sortable: self.sortable,
            with_time: self.with_time,
            short_dates: self.short_dates,
            none_text: self.none_text.clone(),
            style: self.style.as_ref().map(|s| s.clone_ref(py)),
            icon: self.icon.as_ref().map(|s| s.clone_ref(py)),
            icon_action: self.icon_action.clone(),
        }
    }
}

/// How a table shows the data frame's column `name`: its `title`, its
/// `kind` ("text", "number", "check", "progress" or "date"; from the
/// data's type unless given), `width`, `min_width`, `decimals`, `grouped`
/// (digits grouped as the user's region does, 1,234,567; floats are by
/// default, whole numbers aren't, as ids and years would read 2,026), `fit` (to
/// its content), `editable`, `sortable`; for dates, `with_time`,
/// `short_dates` and `none_text`. `style(row)` returns a dict (`color`,
/// `background`, `italic`, `strikethrough`) and `icon(row)` an SF Symbol
/// name, for the rows shown (Python is called per visible cell). With
/// `icon_action` (what VoiceOver says for it, "Open"), the icon is a
/// button: clicking it calls the table's `on_icon_click(row, column)`.
#[pyfunction]
#[pyo3(signature = (name, title=None, *, kind=None, width=None, min_width=None, decimals=None, grouped=None, fit=None, editable=false, sortable=true, with_time=None, short_dates=true, none_text=None, style=None, icon=None, icon_action=None))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn column(
    name: String,
    title: Option<String>,
    kind: Option<String>,
    width: Option<f64>,
    min_width: Option<f64>,
    decimals: Option<usize>,
    grouped: Option<bool>,
    fit: Option<bool>,
    editable: bool,
    sortable: bool,
    with_time: Option<bool>,
    short_dates: bool,
    none_text: Option<String>,
    style: Option<Py<PyAny>>,
    icon: Option<Py<PyAny>>,
    icon_action: Option<String>,
) -> PyResult<PyColumn> {
    if let Some(k) = kind.as_deref().filter(|k| !["text", "number", "check", "progress", "date"].contains(k)) {
        return Err(PyValueError::new_err(format!("unknown column kind {k:?}: use \"text\", \"number\", \"check\", \"progress\" or \"date\"")));
    }
    if icon_action.is_some() && icon.is_none() {
        return Err(PyValueError::new_err("icon_action makes the column's icon a button: give the column an icon too"));
    }
    Ok(PyColumn { name, title, kind, width, min_width, decimals, grouped, fit, editable, sortable, with_time, short_dates, none_text, style, icon, icon_action })
}

type Specs = Rc<Vec<PyColumn>>;

fn cell_style(place: &'static str, f: &Py<PyAny>, row: usize) -> fk::CellStyle {
    Python::attach(|py| {
        let mut s = fk::CellStyle::new();
        let r = match f.call1(py, (row,)) {
            Ok(r) => r,
            Err(e) => {
                report(py, place, &e);
                return s;
            }
        };
        let Ok(d) = r.bind(py).cast::<PyDict>() else {
            if !r.is_none(py) {
                report(py, place, &PyTypeError::new_err("a column's style returns a dict (color, background, italic, strikethrough) or None"));
            }
            return s;
        };
        let get = |k: &str| d.get_item(k).ok().flatten().filter(|v| !v.is_none());
        if let Some(c) = get("color") {
            match crate::values::color(&c) {
                Ok(c) => s = s.color(c),
                Err(e) => report(py, place, &e),
            }
        }
        if let Some(c) = get("background") {
            match crate::values::color(&c) {
                Ok(c) => s = s.background(c),
                Err(e) => report(py, place, &e),
            }
        }
        if let Some(b) = get("italic") {
            s = s.italic(b.is_truthy().unwrap_or(false));
        }
        if let Some(b) = get("strikethrough") {
            s = s.strikethrough(b.is_truthy().unwrap_or(false));
        }
        s
    })
}

fn cell_icon(f: &Py<PyAny>, row: usize) -> Option<fk::CellImage> {
    Python::attach(|py| match f.call1(py, (row,)) {
        Ok(r) if r.is_none(py) => None,
        Ok(r) => match r.extract::<String>(py) {
            Ok(s) => Some(fk::CellImage::Symbol(s)),
            Err(e) => {
                report(py, "a column's icon", &e);
                None
            }
        },
        Err(e) => {
            report(py, "a column's icon", &e);
            None
        }
    })
}

/// The kind a column of this data type shows as by default.
fn default_kind(d: &Data) -> &'static str {
    match d {
        Data::Number(_) => "number",
        Data::Bool(_) => "check",
        Data::Date(_) => "date",
        Data::Text(_) | Data::Big(..) | Data::Other(_) => "text",
    }
}

/// The table's columns: those in `specs`, in their order, or every column of
/// the data. A spec naming a column the data hasn't got is skipped (and
/// reported).
pub(crate) fn columns(shared: &Shared, specs: &Option<Specs>) -> PyResult<Vec<fk::Column<u32>>> {
    let f = shared.borrow();
    let mut out = Vec::new();
    let chosen: Vec<(usize, Option<&PyColumn>)> = match specs {
        Some(specs) => specs
            .iter()
            .filter_map(|spec| match f.index(&spec.name) {
                Some(i) => Some((i, Some(spec))),
                None => {
                    Python::attach(|py| report(py, "a table's columns", &PyValueError::new_err(format!("the data has no column {:?}", spec.name))));
                    None
                }
            })
            .collect(),
        None => (0..f.schema.len()).map(|i| (i, None)).collect(),
    };
    for (i, spec) in chosen {
        let (name, dt) = &f.schema[i];
        let title = spec.and_then(|s| s.title.clone()).unwrap_or_else(|| name.clone());
        let kind = spec.and_then(|s| s.kind.as_deref()).unwrap_or_else(|| default_kind(&f.cols[i]));
        let d = shared.clone();
        let mut c = match kind {
            "number" => {
                let float = matches!(dt, DataType::Float16 | DataType::Float32 | DataType::Float64 | DataType::Decimal128(..));
                let c = fk::Column::number(name, &title, move |&r| number(&d.borrow(), i, r as usize)).decimals(spec.and_then(|s| s.decimals).unwrap_or(if float { 2 } else { 0 }));
                if spec.and_then(|s| s.grouped).unwrap_or(float) { c.grouped() } else { c }
            }
            "check" => fk::Column::check(name, &title, move |&r| truthy(&d.borrow(), i, r as usize)),
            "progress" => fk::Column::progress(name, &title, move |&r| number(&d.borrow(), i, r as usize)),
            "date" => {
                if !matches!(f.cols[i], Data::Date(_)) {
                    return Err(PyValueError::new_err(format!("column {name:?} isn't dates ({dt}): it can't be a date column")));
                }
                let mut c = fk::Column::date(name, &title, move |&r| date(&d.borrow(), i, r as usize));
                if spec.is_none_or(|s| s.short_dates) {
                    c = c.short_dates();
                }
                if spec.and_then(|s| s.with_time).unwrap_or(matches!(dt, DataType::Timestamp(..))) {
                    c = c.with_time();
                }
                if let Some(t) = spec.and_then(|s| s.none_text.as_deref()) {
                    c = c.none_text(t);
                }
                c
            }
            _ => fk::Column::text(name, &title, move |&r| text(&d.borrow(), i, r as usize)),
        };
        // Columns fit their content unless given a width.
        let fit = spec.and_then(|s| s.fit).unwrap_or(spec.and_then(|s| s.width).is_none() && matches!(kind, "number" | "text"));
        if fit {
            c = c.fit();
        }
        if let Some(s) = spec {
            if let Some(w) = s.width {
                c = c.width(w);
            }
            if let Some(w) = s.min_width {
                c = c.min_width(w);
            }
            if s.editable {
                c = c.editable(true);
            }
            if !s.sortable {
                c = c.sortable(false);
            }
            if let Some(st) = &s.style {
                let st = Python::attach(|py| st.clone_ref(py));
                c = c.style(move |&r| cell_style("a column's style", &st, r as usize));
            }
            if let Some(ic) = &s.icon {
                let ic = Python::attach(|py| ic.clone_ref(py));
                c = c.icon(move |&r| cell_icon(&ic, r as usize));
            }
            if let Some(label) = &s.icon_action {
                c = c.icon_action(label);
            }
        }
        out.push(c);
    }
    Ok(out)
}

pub(crate) fn is_reactive(s: &Bound<'_, PyAny>) -> bool {
    s.cast::<PySignal>().is_ok() || (s.is_callable() && !s.hasattr("__arrow_c_stream__").unwrap_or(false))
}

/// The data a `table` shows: a data frame (Polars, pandas, pyarrow: anything
/// with `__arrow_c_stream__`), a Signal holding one, or a callable returning
/// one, re-run when the signals it reads change.
pub(crate) fn source_frame(source: &Py<PyAny>) -> PyResult<Frame> {
    Python::attach(|py| {
        let s = source.bind(py);
        let value = if s.cast::<PySignal>().is_ok() {
            s.call_method0("get")
        } else if is_reactive(s) {
            s.call0()
        } else {
            Ok(s.clone())
        };
        value.and_then(|v| load(&v)).and_then(|b| frame(&b))
    })
}

type Registry = RefCell<Vec<(usize, std::rc::Weak<fk::TableModel<u32>>)>>;

thread_local! {
    /// The tables made, by their `NSTableView`, for `ferrokit.testing`.
    static TABLES: Registry = const { RefCell::new(Vec::new()) };
}

/// The model of the table whose `NSTableView` is at `ptr`.
pub(crate) fn model_for(ptr: usize) -> Option<Rc<fk::TableModel<u32>>> {
    TABLES.with(|t| {
        let mut t = t.borrow_mut();
        t.retain(|(_, m)| m.strong_count() > 0);
        t.iter().find(|(p, _)| *p == ptr).and_then(|(_, m)| m.upgrade())
    })
}

fn rows_arg(py: Python<'_>, rows: Vec<usize>) -> Bound<'_, PyAny> {
    PyList::new(py, rows).expect("a list of rows").into_any()
}

fn int_arg(py: Python<'_>, n: usize) -> Bound<'_, PyAny> {
    n.into_pyobject(py).expect("an int").into_any()
}

fn call_with(place: &'static str, f: &Py<PyAny>, args: impl for<'py> pyo3::call::PyCallArgs<'py>) {
    Python::attach(|py| {
        if let Err(e) = f.call1(py, args) {
            report(py, place, &e);
        }
    })
}

/// A table's model and data, for the effect that follows its source.
type Live = Rc<RefCell<Option<(std::rc::Weak<fk::TableModel<u32>>, std::rc::Weak<RefCell<Frame>>)>>>;

/// Reads `source` again (subscribing the effect running this) into the table.
fn reload(m: &fk::TableModel<u32>, d: &Shared, source: &Py<PyAny>, specs: &Option<Specs>) {
    let f = match source_frame(source) {
        Ok(f) => f,
        Err(e) => return Python::attach(|py| report(py, "a table's data", &e)),
    };
    let kinds = |f: &Frame| f.cols.iter().map(default_kind).collect::<Vec<_>>();
    let same_shape = d.borrow().schema == f.schema && kinds(&d.borrow()) == kinds(&f);
    let n = f.rows;
    if !same_shape {
        // New columns measure their cells to fit: no rows may point past the
        // new frame's end while they do.
        fk::untrack(|| m.set_rows(Vec::new()));
    }
    let old = std::mem::replace(&mut *d.borrow_mut(), f);
    drop(old);
    fk::untrack(|| {
        if !same_shape {
            match self::columns(d, specs) {
                Ok(c) => m.set_columns(c),
                // The columns are still the old data's: no rows.
                Err(e) => return Python::attach(|py| report(py, "a table's columns", &e)),
            }
        }
        m.set_rows((0..n as u32).collect());
    });
}

/// A native table (`NSTableView`) of a data frame, or of a function
/// returning one (re-run when the signals it reads change).
#[pyfunction]
#[pyo3(signature = (
    source, selection=None, *, on_activate=None, columns=None, on_select=None,
    on_sort=None, sort_in_place=true, on_edit=None, on_toggle=None, row_menu=None,
    on_delete=None, on_space=None, row_drag=false, reorderable=None,
    on_files_dropped=None, extensions=None, on_paste=None, group_by=None,
    alternating_rows=true, column_lines=false, cell_spacing=None, on_columns_changed=None,
    cell_focus=None, on_icon_click=None, on_urls_dropped=None,
))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn table(
    py: Python<'_>,
    source: Py<PyAny>,
    selection: Option<PyRef<'_, PySignal>>,
    on_activate: Option<Py<PyAny>>,
    columns: Option<Vec<Py<PyColumn>>>,
    on_select: Option<Py<PyAny>>,
    on_sort: Option<Py<PyAny>>,
    sort_in_place: bool,
    on_edit: Option<Py<PyAny>>,
    on_toggle: Option<Py<PyAny>>,
    row_menu: Option<&Bound<'_, PyAny>>,
    on_delete: Option<Py<PyAny>>,
    on_space: Option<Py<PyAny>>,
    row_drag: bool,
    reorderable: Option<Py<PyAny>>,
    on_files_dropped: Option<Py<PyAny>>,
    extensions: Option<Vec<String>>,
    on_paste: Option<Py<PyAny>>,
    group_by: Option<Py<PyAny>>,
    alternating_rows: bool,
    column_lines: bool,
    cell_spacing: Option<f64>,
    on_columns_changed: Option<Py<PyAny>>,
    cell_focus: Option<PyRef<'_, PySignal>>,
    on_icon_click: Option<Py<PyAny>>,
    on_urls_dropped: Option<Py<PyAny>>,
) -> PyResult<PyView> {
    let specs: Option<Specs> = columns.map(|cs| Rc::new(cs.iter().map(|c| c.bind(py).borrow().copy(py)).collect()));
    // A source that follows signals is read by an effect; its first run gives
    // the data to start with. A failure then is the caller's: raised. Later
    // ones are reported.
    let live: Live = Rc::default();
    let first = if is_reactive(source.bind(py)) {
        let got = Rc::new(RefCell::new(None));
        let effect = fk::Effect::new({
            let (source, live, specs, got) = (source.clone_ref(py), live.clone(), specs.clone(), got.clone());
            move || {
                let now = live.borrow().as_ref().map(|(m, d)| (m.upgrade(), d.upgrade()));
                match now {
                    None => *got.borrow_mut() = Some(source_frame(&source)),
                    // The table has gone.
                    Some((None, _)) => {}
                    Some((Some(m), d)) => {
                        // The columns hold the data: a table that has had none
                        // so far starts with its own.
                        let d = d.unwrap_or_default();
                        *live.borrow_mut() = Some((Rc::downgrade(&m), Rc::downgrade(&d)));
                        reload(&m, &d, &source, &specs);
                    }
                };
            }
        });
        let first = got.borrow_mut().take().unwrap_or_else(|| source_frame(&source))?;
        let live = live.clone();
        keep_while(effect, move || live.borrow().as_ref().is_none_or(|(m, _)| m.strong_count() > 0));
        first
    } else {
        source_frame(&source)?
    };
    let rows = first.rows;
    let shared: Shared = Rc::new(RefCell::new(first));
    let model = Rc::new(fk::TableModel::new(self::columns(&shared, &specs)?));
    if !sort_in_place {
        model.set_sorts_in_place(false);
    }
    if let Some(g) = group_by {
        model.set_group_by(Some(Box::new(move |&r: &u32| {
            Python::attach(|py| match g.call1(py, (r as usize,)).and_then(|t| t.bind(py).str().map(|s| s.to_string())) {
                Ok(s) => s,
                Err(e) => {
                    report(py, "a table's group_by", &e);
                    String::new()
                }
            })
        })));
    }
    TABLES.with(|t| t.borrow_mut().push((Retained::as_ptr(&model.table_view()) as usize, Rc::downgrade(&model))));
    let t0 = Instant::now();
    model.set_rows((0..rows as u32).collect());
    timing("rows set", t0.elapsed().as_secs_f64() * 1e3);
    // Weakly: the effect mustn't hold the table and its data once their
    // window has closed.
    *live.borrow_mut() = Some((Rc::downgrade(&model), Rc::downgrade(&shared)));
    let mut t = fk::table(&model).alternating_rows(alternating_rows);
    if let Some(sel) = selection {
        t = t.selection(&sel.typed::<Vec<usize>>()?);
    }
    if let Some(f) = on_select {
        t = t.on_select(move |rows| call1("a table's on_select", &f, |py| rows_arg(py, rows)));
    }
    if let Some(f) = on_activate {
        t = t.on_activate(move |row| call1("a table's on_activate", &f, |py| int_arg(py, row)));
    }
    if let Some(f) = on_sort {
        t = t.on_sort(move |s| call_with("a table's on_sort", &f, (s.column, s.ascending)));
    }
    if let Some(f) = on_edit {
        t = t.on_edit(move |row, col, text| call_with("a table's on_edit", &f, (row, col, text)));
    }
    if let Some(f) = on_toggle {
        t = t.on_toggle(move |row, col, on| call_with("a table's on_toggle", &f, (row, col, on)));
    }
    if let Some(items) = row_menu {
        let items: Vec<(String, Py<PyAny>)> = match items.cast::<PyDict>() {
            Ok(d) => d.iter().map(|(k, v)| Ok((k.extract::<String>()?, v.unbind()))).collect::<PyResult<_>>()?,
            Err(_) => items.extract()?,
        };
        for (title, f) in items {
            t = t.row_menu(&title, move |row| call1("a table's row menu", &f, |py| int_arg(py, row)));
        }
    }
    if let Some(f) = on_delete {
        t = t.on_key(fk::TableKey::Delete, move |rows| call1("a table's on_delete", &f, |py| rows_arg(py, rows)));
    }
    if let Some(f) = on_space {
        t = t.on_key(fk::TableKey::Space, move |rows| call1("a table's on_space", &f, |py| rows_arg(py, rows)));
    }
    if row_drag {
        t = t.row_drag();
    }
    if let Some(f) = reorderable {
        t = t.reorderable(move |rows, before| call_with("a table's reorderable", &f, (rows, before)));
    }
    if let Some(f) = on_files_dropped {
        let types = extensions.unwrap_or_default();
        let types: Vec<&str> = types.iter().map(String::as_str).collect();
        t = t.on_files_dropped(&types, move |paths, before| call_with("a table's on_files_dropped", &f, (paths, before)));
    }
    if let Some(f) = on_paste {
        t = t.on_paste(move |text| call_with("a table's on_paste", &f, (text,)));
    }
    if column_lines {
        t = t.column_lines();
    }
    if let Some(s) = cell_spacing {
        t = t.cell_spacing(s);
    }
    if let Some(f) = on_columns_changed {
        t = t.on_columns_changed(move |cols| {
            let v: Vec<(String, f64)> = cols.into_iter().map(|c| (c.id, c.width)).collect();
            call_with("a table's on_columns_changed", &f, (v,))
        });
    }
    if let Some(column) = cell_focus {
        t = t.cell_focus(&column.typed::<Option<String>>()?);
    }
    if let Some(f) = on_icon_click {
        t = t.on_icon_click(move |row, column| call_with("a table's on_icon_click", &f, (row, column)));
    }
    if let Some(f) = on_urls_dropped {
        t = t.on_urls_dropped(move |urls, before| call_with("a table's on_urls_dropped", &f, (urls, before)));
    }
    Ok(PyView::new(t))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyColumn>()?;
    m.add_function(wrap_pyfunction!(table, m)?)?;
    m.add_function(wrap_pyfunction!(column, m)?)?;
    Ok(())
}
