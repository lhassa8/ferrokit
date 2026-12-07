//! Spike: Ferrokit from Python (`docs/PYTHON_PLAN.md`, P0). Not published.
//!
//! Python describes the interface and handles events; Ferrokit (0.17's
//! public API, unchanged) builds and updates the AppKit views. Tables read
//! their cells from Arrow memory in Rust: Python isn't called per cell.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use arrow_array::cast::AsArray;
use arrow_array::types::{Float64Type, TimestampMillisecondType};
use arrow_array::{Array, ArrayRef, RecordBatch};
use arrow_schema::{DataType, TimeUnit};
use ferrokit as fk;
use fk::ViewExt;
use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};
use pyo3_arrow::PyTable;

thread_local! {
    /// Effects that live as long as the app (bridges, reactive tables).
    static KEEP: RefCell<Vec<fk::Effect>> = const { RefCell::new(Vec::new()) };
    static TIMING: RefCell<Vec<(String, f64)>> = const { RefCell::new(Vec::new()) };
}

fn keep(e: fk::Effect) {
    KEEP.with(|k| k.borrow_mut().push(e));
}

fn timing(name: &str, ms: f64) {
    TIMING.with(|t| t.borrow_mut().push((name.to_string(), ms)));
}

/// Calls a Python callable; an exception is printed (with its traceback) and
/// gives `None`, so one failing callback doesn't stop the app.
fn call0(f: &Py<PyAny>) -> Option<Py<PyAny>> {
    Python::attach(|py| match f.call0(py) {
        Ok(v) => Some(v),
        Err(e) => {
            e.print(py);
            None
        }
    })
}

fn call1(f: &Py<PyAny>, arg: impl for<'py> FnOnce(Python<'py>) -> Bound<'py, PyAny>) {
    Python::attach(|py| {
        let a = arg(py);
        if let Err(e) = f.call1(py, (a,)) {
            e.print(py);
        }
    })
}

fn py_str(v: &Py<PyAny>) -> String {
    Python::attach(|py| v.bind(py).str().map(|s| s.to_string()).unwrap_or_default())
}

// ---- signals ----

/// A Python value held by a Ferrokit signal.
struct Val(Py<PyAny>);

/// Identity: a memo's readers update when it returns a different object.
impl PartialEq for Val {
    fn eq(&self, other: &Self) -> bool {
        self.0.is(&other.0)
    }
}

impl Clone for Val {
    fn clone(&self) -> Self {
        Python::attach(|py| Val(self.0.clone_ref(py)))
    }
}

/// Mutable state. Reading it inside a computed view (a lambda passed to
/// `text`, `table`, `dynamic`...) subscribes that view: it updates when the
/// signal is set.
#[pyclass(unsendable, name = "Signal", module = "ferrokit")]
struct PySignal {
    s: fk::Signal<Val>,
    /// Bridges to typed signals (a text field's String), made once.
    text: RefCell<Option<fk::Signal<String>>>,
    rows: RefCell<Option<fk::Signal<Vec<usize>>>>,
}

#[pymethods]
impl PySignal {
    #[new]
    fn new(value: Py<PyAny>) -> Self {
        PySignal { s: fk::Signal::new(Val(value)), text: RefCell::new(None), rows: RefCell::new(None) }
    }

    /// The value (subscribing the view or effect computing now).
    fn get(&self, py: Python<'_>) -> Py<PyAny> {
        self.s.with(|v| v.0.clone_ref(py))
    }

    /// Sets the value; views reading it update.
    fn set(&self, value: Py<PyAny>) {
        self.s.set(Val(value));
    }

    /// Sets it to `f(value)`.
    fn update(&self, py: Python<'_>, f: Py<PyAny>) -> PyResult<()> {
        let old = self.s.with_untracked(|v| v.0.clone_ref(py));
        let new = f.call1(py, (old,))?;
        self.s.set(Val(new));
        Ok(())
    }

    fn __repr__(&self, py: Python<'_>) -> String {
        let v = self.s.with_untracked(|v| v.0.clone_ref(py));
        format!("Signal({})", v.bind(py).repr().map(|r| r.to_string()).unwrap_or_default())
    }
}

/// A value computed from signals, once per change, however many views read
/// it: `rows = computed(lambda: df.filter(...))`, then `rows.get()`.
#[pyclass(unsendable, name = "Computed", module = "ferrokit")]
struct PyComputed {
    m: fk::Memo<Val>,
}

#[pymethods]
impl PyComputed {
    /// The value (subscribing the view or effect computing now).
    fn get(&self, py: Python<'_>) -> Py<PyAny> {
        self.m.get().0.clone_ref(py)
    }

    /// Calling it is the same as `get()`, so it can be passed where a
    /// function is expected (`table(rows)`).
    fn __call__(&self, py: Python<'_>) -> Py<PyAny> {
        self.get(py)
    }
}

#[pyfunction]
fn computed(f: Py<PyAny>) -> PyComputed {
    PyComputed {
        m: fk::Memo::new(move || {
            Python::attach(|py| match f.call0(py) {
                Ok(v) => Val(v),
                Err(e) => {
                    e.print(py);
                    Val(py.None())
                }
            })
        }),
    }
}

impl PySignal {
    /// A `Signal<String>` kept equal to this one, both ways.
    fn as_text(&self) -> fk::Signal<String> {
        if let Some(t) = *self.text.borrow() {
            return t;
        }
        let s = self.s;
        let t = fk::Signal::new(s.with_untracked(|v| py_str(&v.0)));
        keep(fk::Effect::new(move || {
            if s.is_alive() && t.is_alive() {
                let now = s.with(|v| py_str(&v.0));
                t.set_if_changed(now);
            }
        }));
        keep(fk::Effect::new(move || {
            if s.is_alive() && t.is_alive() {
                let typed = t.get();
                if fk::untrack(|| s.with(|v| py_str(&v.0))) != typed {
                    s.set(Python::attach(|py| Val(PyString::new(py, &typed).into_any().unbind())));
                }
            }
        }));
        *self.text.borrow_mut() = Some(t);
        t
    }

    /// A `Signal<Vec<usize>>` kept equal to this one (a list of ints).
    fn as_rows(&self) -> fk::Signal<Vec<usize>> {
        if let Some(r) = *self.rows.borrow() {
            return r;
        }
        let s = self.s;
        let read = move |v: &Val| Python::attach(|py| v.0.bind(py).extract::<Vec<usize>>().unwrap_or_default());
        let r = fk::Signal::new(s.with_untracked(read));
        keep(fk::Effect::new(move || {
            if s.is_alive() && r.is_alive() {
                let now = s.with(read);
                r.set_if_changed(now);
            }
        }));
        keep(fk::Effect::new(move || {
            if s.is_alive() && r.is_alive() {
                let typed = r.get();
                if fk::untrack(|| s.with(read)) != typed {
                    s.set(Python::attach(|py| Val(PyList::new(py, &typed).unwrap().into_any().unbind())));
                }
            }
        }));
        *self.rows.borrow_mut() = Some(r);
        r
    }
}

/// Runs `f`; signals set inside update the views once, at the end.
#[pyfunction]
fn batch(py: Python<'_>, f: Py<PyAny>) -> PyResult<Py<PyAny>> {
    fk::batch(|| f.call0(py))
}

// ---- views ----

/// A view: built into AppKit views the first time its window shows it. Each
/// view goes in one place.
#[pyclass(unsendable, name = "View", module = "ferrokit")]
struct PyView {
    v: Option<fk::AnyView>,
}

impl PyView {
    fn new(v: impl fk::View) -> Self {
        PyView { v: Some(fk::AnyView::new(v)) }
    }
    fn take(&mut self) -> PyResult<fk::AnyView> {
        self.v.take().ok_or_else(|| PyRuntimeError::new_err("this view is already used somewhere else (make a new one)"))
    }
}

fn take_view(v: &Bound<'_, PyAny>) -> PyResult<fk::AnyView> {
    v.extract::<PyRefMut<'_, PyView>>()?.take()
}

fn font(name: &str) -> PyResult<fk::Font> {
    Ok(match name {
        "large_title" => fk::Font::large_title(),
        "title" => fk::Font::title(),
        "title2" => fk::Font::title2(),
        "title3" => fk::Font::title3(),
        "headline" => fk::Font::headline(),
        "subheadline" => fk::Font::subheadline(),
        "body" => fk::Font::body(),
        "callout" => fk::Font::callout(),
        "footnote" => fk::Font::footnote(),
        "caption" => fk::Font::caption(),
        "monospaced" => fk::Font::monospaced(13.0),
        _ => return Err(PyRuntimeError::new_err(format!("no font style {name:?}"))),
    })
}

fn color(name: &str) -> PyResult<fk::Color> {
    Ok(match name {
        "secondary" => fk::Color::Secondary,
        "accent" => fk::Color::Accent,
        "red" => fk::Color::Red,
        "green" => fk::Color::Green,
        "blue" => fk::Color::Blue,
        "orange" => fk::Color::Orange,
        "purple" => fk::Color::Purple,
        _ => return Err(PyRuntimeError::new_err(format!("no colour {name:?}"))),
    })
}

#[pymethods]
impl PyView {
    /// Inset on all sides, in points.
    fn padding(&mut self, points: f64) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.padding(points)))
    }
    /// A fixed width.
    fn width(&mut self, points: f64) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.width(points)))
    }
    /// A fixed height.
    fn height(&mut self, points: f64) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.height(points)))
    }
    /// Takes all the width its container offers.
    fn fill_width(&mut self) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.fill_width()))
    }
    /// The font of the text inside: "title", "headline", "caption"...
    fn font(&mut self, style: &str) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.font(font(style)?)))
    }
    /// The colour of the text inside: "secondary", "accent", "red"...
    fn color(&mut self, name: &str) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.color(color(name)?)))
    }
    /// Makes the whole view clickable.
    fn on_click(&mut self, action: Py<PyAny>) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.on_click(move || {
            call0(&action);
        })))
    }
}

/// A string, or a callable computing one from signals.
fn text_value(content: Py<PyAny>) -> Box<dyn Fn() -> String> {
    let fixed = Python::attach(|py| content.bind(py).cast::<PyString>().ok().map(|s| s.to_string()));
    match fixed {
        Some(s) => Box::new(move || s.clone()),
        None => Box::new(move || call0(&content).map(|v| py_str(&v)).unwrap_or_default()),
    }
}

/// Text: fixed, or a callable computing it (updated in place).
#[pyfunction]
#[pyo3(signature = (content, font=None, color=None, wrap=false))]
fn text(content: Py<PyAny>, font: Option<&str>, color: Option<&str>, wrap: bool) -> PyResult<PyView> {
    let f = text_value(content);
    let mut t = fk::text(move || f());
    if let Some(name) = font {
        t = t.font(self::font(name)?);
    }
    if let Some(name) = color {
        t = t.color(self::color(name)?);
    }
    if wrap {
        t = t.wrap();
    }
    Ok(PyView::new(t))
}

/// A push button.
#[pyfunction]
fn button(title: Py<PyAny>, action: Py<PyAny>) -> PyView {
    let f = text_value(title);
    PyView::new(fk::button(move || f(), move || {
        call0(&action);
    }))
}

/// A text field bound two ways to `value`.
#[pyfunction]
#[pyo3(signature = (value, placeholder=None, on_submit=None))]
fn text_field(value: PyRef<'_, PySignal>, placeholder: Option<String>, on_submit: Option<Py<PyAny>>) -> PyView {
    let mut f = fk::text_field(&value.as_text());
    if let Some(p) = placeholder {
        f = f.placeholder(&p);
    }
    if let Some(action) = on_submit {
        f = f.on_submit(move || {
            call0(&action);
        });
    }
    PyView::new(f)
}

/// A search field bound two ways to `value`.
#[pyfunction]
#[pyo3(signature = (value, placeholder=None))]
fn search_field(value: PyRef<'_, PySignal>, placeholder: Option<String>) -> PyView {
    let mut f = fk::search_field(&value.as_text());
    if let Some(p) = placeholder {
        f = f.placeholder(&p);
    }
    PyView::new(f)
}

fn children(views: &Bound<'_, PyTuple>) -> PyResult<Vec<fk::AnyView>> {
    views.iter().map(|v| take_view(&v)).collect()
}

/// Children top to bottom.
#[pyfunction]
#[pyo3(signature = (*views, spacing=None))]
fn vstack(views: &Bound<'_, PyTuple>, spacing: Option<f64>) -> PyResult<PyView> {
    let mut s = fk::vstack(children(views)?);
    if let Some(p) = spacing {
        s = s.spacing(p);
    }
    Ok(PyView::new(s))
}

/// Children left to right.
#[pyfunction]
#[pyo3(signature = (*views, spacing=None))]
fn hstack(views: &Bound<'_, PyTuple>, spacing: Option<f64>) -> PyResult<PyView> {
    let mut s = fk::hstack(children(views)?);
    if let Some(p) = spacing {
        s = s.spacing(p);
    }
    Ok(PyView::new(s))
}

/// Panes side by side with draggable dividers.
#[pyfunction]
#[pyo3(signature = (*views, position=None))]
fn split(views: &Bound<'_, PyTuple>, position: Option<f64>) -> PyResult<PyView> {
    let mut s = fk::split(children(views)?);
    if let Some(p) = position {
        s = s.position(p);
    }
    Ok(PyView::new(s))
}

/// Flexible empty space.
#[pyfunction]
fn spacer() -> PyView {
    PyView::new(fk::spacer())
}

/// Vertically scrolling content.
#[pyfunction]
fn scroll(view: &Bound<'_, PyAny>) -> PyResult<PyView> {
    Ok(PyView::new(fk::scroll(take_view(view)?)))
}

/// A region rebuilt from `build()` (which returns a view) whenever the
/// signals it reads change.
#[pyfunction]
fn dynamic(build: Py<PyAny>) -> PyView {
    PyView::new(fk::dynamic(move || {
        Python::attach(|py| match build.call0(py).and_then(|v| take_view(v.bind(py))) {
            Ok(v) => v,
            Err(e) => {
                e.print(py);
                fk::AnyView::new(fk::text("(failed: see the terminal)"))
            }
        })
    }))
}

/// A bar chart: `data()` returns a dict {label: value}, a list of
/// (label, value) pairs, or a two-column data frame.
#[pyfunction]
fn bar_chart(data: Py<PyAny>) -> PyView {
    PyView::new(
        fk::bar_chart(move || {
            let Some(v) = call0(&data) else { return Vec::new() };
            Python::attach(|py| {
                pairs(v.bind(py)).unwrap_or_else(|e| {
                    e.print(py);
                    Vec::new()
                })
            })
        })
        .min_size(300.0, 200.0),
    )
}

fn pairs(v: &Bound<'_, PyAny>) -> PyResult<Vec<(String, f64)>> {
    if let Ok(d) = v.cast::<PyDict>() {
        return d.iter().map(|(k, v)| Ok((k.str()?.to_string(), v.extract::<f64>()?))).collect();
    }
    if v.hasattr("__arrow_c_stream__")? {
        let batch = load(v)?;
        let labels = batch.column(0).clone();
        let values = arrow_cast::cast(batch.column(1), &DataType::Float64).map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
        let values = values.as_primitive::<Float64Type>();
        let fmt = arrow_cast::display::ArrayFormatter::try_new(labels.as_ref(), &Default::default()).map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
        return Ok((0..batch.num_rows()).map(|i| (fmt.value(i).to_string(), values.value(i))).collect());
    }
    v.try_iter()?.map(|p| p?.extract::<(String, f64)>()).collect()
}

// ---- tables from Arrow ----

fn load(v: &Bound<'_, PyAny>) -> PyResult<RecordBatch> {
    let t0 = Instant::now();
    let table: PyTable = v.extract()?;
    let (batches, schema) = table.into_inner();
    let batch = arrow_select::concat::concat_batches(&schema, &batches).map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
    timing("arrow import", t0.elapsed().as_secs_f64() * 1e3);
    Ok(batch)
}

/// One column's data, cast once into the form its cells read.
enum Data {
    Number(ArrayRef),
    Text(ArrayRef),
    Date(ArrayRef),
    Other(ArrayRef),
}

struct Frame {
    schema: Vec<(String, DataType)>,
    cols: Vec<Data>,
    rows: usize,
}

fn frame(batch: &RecordBatch) -> PyResult<Frame> {
    let t0 = Instant::now();
    let err = |e: arrow_schema::ArrowError| PyRuntimeError::new_err(e.to_string());
    let mut cols = Vec::new();
    for col in batch.columns() {
        let dt = col.data_type();
        cols.push(if dt.is_numeric() {
            Data::Number(arrow_cast::cast(col, &DataType::Float64).map_err(err)?)
        } else if matches!(dt, DataType::Utf8 | DataType::LargeUtf8 | DataType::Utf8View | DataType::Dictionary(..)) {
            Data::Text(arrow_cast::cast(col, &DataType::Utf8View).map_err(err)?)
        } else if matches!(dt, DataType::Date32 | DataType::Date64 | DataType::Timestamp(..)) {
            Data::Date(arrow_cast::cast(col, &DataType::Timestamp(TimeUnit::Millisecond, None)).map_err(err)?)
        } else {
            Data::Other(col.clone())
        });
    }
    timing("columns cast", t0.elapsed().as_secs_f64() * 1e3);
    let schema = batch.schema().fields().iter().map(|f| (f.name().clone(), f.data_type().clone())).collect();
    Ok(Frame { schema, cols, rows: batch.num_rows() })
}

type Shared = Rc<RefCell<Frame>>;

fn columns(shared: &Shared) -> Vec<fk::Column<u32>> {
    let f = shared.borrow();
    f.schema
        .iter()
        .enumerate()
        .map(|(i, (name, dt))| {
            let d = shared.clone();
            match &f.cols[i] {
                Data::Number(_) => {
                    let decimals = if matches!(dt, DataType::Float16 | DataType::Float32 | DataType::Float64 | DataType::Decimal128(..)) { 2 } else { 0 };
                    fk::Column::number(name, name, move |&r| match &d.borrow().cols[i] {
                        Data::Number(a) => {
                            let a = a.as_primitive::<Float64Type>();
                            if a.is_null(r as usize) { f64::NAN } else { a.value(r as usize) }
                        }
                        _ => f64::NAN,
                    })
                    .decimals(decimals)
                    .fit()
                }
                Data::Text(_) => fk::Column::text(name, name, move |&r| match &d.borrow().cols[i] {
                    Data::Text(a) => {
                        let a = a.as_string_view();
                        if a.is_null(r as usize) { String::new() } else { a.value(r as usize).to_string() }
                    }
                    _ => String::new(),
                })
                .fit(),
                Data::Date(_) => {
                    let with_time = matches!(dt, DataType::Timestamp(..));
                    let c = fk::Column::date(name, name, move |&r| match &d.borrow().cols[i] {
                        Data::Date(a) => {
                            let a = a.as_primitive::<TimestampMillisecondType>();
                            if a.is_null(r as usize) {
                                None
                            } else {
                                let ms = a.value(r as usize);
                                Some(if ms >= 0 { UNIX_EPOCH + Duration::from_millis(ms as u64) } else { UNIX_EPOCH - Duration::from_millis(ms.unsigned_abs()) })
                            }
                        }
                        _ => None::<SystemTime>,
                    })
                    .short_dates();
                    if with_time { c.with_time() } else { c }
                }
                Data::Other(_) => fk::Column::text(name, name, move |&r| match &d.borrow().cols[i] {
                    Data::Other(a) => arrow_cast::display::ArrayFormatter::try_new(a.as_ref(), &Default::default())
                        .map(|f| f.value(r as usize).to_string())
                        .unwrap_or_default(),
                    _ => String::new(),
                }),
            }
        })
        .collect()
}

fn is_reactive(s: &Bound<'_, PyAny>) -> bool {
    s.is_callable() && !s.hasattr("__arrow_c_stream__").unwrap_or(false)
}

/// The data a `table` shows: a data frame (Polars, pandas, pyarrow: anything
/// with `__arrow_c_stream__`), or a callable returning one, re-run when the
/// signals it reads change.
fn source_frame(source: &Py<PyAny>) -> Option<Frame> {
    Python::attach(|py| {
        let s = source.bind(py);
        let value = if is_reactive(s) { s.call0() } else { Ok(s.clone()) };
        match value.and_then(|v| load(&v)).and_then(|b| frame(&b)) {
            Ok(f) => Some(f),
            Err(e) => {
                e.print(py);
                None
            }
        }
    })
}

/// A native table (`NSTableView`) of a data frame: millions of rows, sorting
/// by any column, ⌘C, type-select and VoiceOver. Cells are read from Arrow
/// memory in Rust; Python isn't called per cell.
#[pyfunction]
#[pyo3(signature = (source, selection=None, on_activate=None))]
fn table(source: Py<PyAny>, selection: Option<PyRef<'_, PySignal>>, on_activate: Option<Py<PyAny>>) -> PyResult<PyView> {
    let first = source_frame(&source).ok_or_else(|| PyRuntimeError::new_err("couldn't read the table's data (see above)"))?;
    let rows = first.rows;
    let shared: Shared = Rc::new(RefCell::new(first));
    let model = Rc::new(fk::TableModel::new(columns(&shared)));
    let t0 = Instant::now();
    model.set_rows((0..rows as u32).collect());
    timing("rows set", t0.elapsed().as_secs_f64() * 1e3);
    if Python::attach(|py| is_reactive(source.bind(py))) {
        let (m, d) = (model.clone(), shared.clone());
        let mut first_run = true;
        keep(fk::Effect::new(move || {
            // Each run reads the signals the source reads (so it re-runs);
            // the first one's data is already loaded.
            let Some(f) = source_frame(&source) else { return };
            if std::mem::take(&mut first_run) {
                return;
            }
            let same_shape = d.borrow().schema == f.schema;
            let n = f.rows;
            *d.borrow_mut() = f;
            fk::untrack(|| {
                if !same_shape {
                    m.set_columns(columns(&d));
                }
                m.set_rows((0..n as u32).collect());
            });
        }));
    }
    let mut t = fk::table(&model);
    if let Some(sel) = selection {
        t = t.selection(&sel.as_rows());
    }
    if let Some(action) = on_activate {
        t = t.on_activate(move |row| call1(&action, |py| row.into_pyobject(py).unwrap().into_any()));
    }
    Ok(PyView::new(t))
}

// ---- background work ----

/// Runs `work()` on a background thread, then `then(result)` on the main
/// thread, where it can set signals.
#[pyfunction]
fn spawn(work: Py<PyAny>, then: Py<PyAny>) {
    fk::spawn(
        move || Python::attach(|py| work.call0(py).map_err(|e| e.to_string())),
        move |r| match r {
            Ok(v) => call1(&then, |py| v.into_bound(py)),
            Err(e) => eprintln!("ferrokit.spawn: {e}"),
        },
    );
}

enum Item {
    Next(Py<PyAny>),
    Done,
    Failed(String),
}

type Items = std::sync::Arc<std::sync::Mutex<std::sync::mpsc::Receiver<Item>>>;

/// Hands the main thread every item queued so far (waiting for at least
/// one), then waits for more: the generator never waits for the window.
fn deliver(rx: Items, on_item: Py<PyAny>, on_done: Option<Py<PyAny>>) {
    let rx2 = rx.clone();
    fk::spawn(
        move || {
            let rx = rx2.lock().unwrap();
            let mut got = vec![rx.recv().unwrap_or(Item::Done)];
            got.extend(rx.try_iter());
            got
        },
        move |items| {
            for item in items {
                match item {
                    Item::Next(v) => call1(&on_item, |py| v.into_bound(py)),
                    Item::Done => {
                        if let Some(f) = &on_done {
                            call0(f);
                        }
                        return;
                    }
                    Item::Failed(e) => {
                        eprintln!("ferrokit.stream: {e}");
                        return;
                    }
                }
            }
            deliver(rx, on_item, on_done);
        },
    );
}

/// Pulls items from `iterable` on a background thread, one at a time, and
/// calls `on_item(item)` on the main thread for each, then `on_done()`: a
/// model's reply streamed into the window, a long job's progress.
#[pyfunction]
#[pyo3(signature = (iterable, on_item, on_done=None))]
fn stream(py: Python<'_>, iterable: Py<PyAny>, on_item: Py<PyAny>, on_done: Option<Py<PyAny>>) -> PyResult<()> {
    let it = iterable.bind(py).try_iter()?.into_any().unbind();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        loop {
            let item = Python::attach(|py| match it.bind(py).call_method0("__next__") {
                Ok(v) => Item::Next(v.unbind()),
                Err(e) if e.is_instance_of::<pyo3::exceptions::PyStopIteration>(py) => Item::Done,
                Err(e) => Item::Failed(e.to_string()),
            });
            let last = !matches!(item, Item::Next(_));
            if tx.send(item).is_err() || last {
                break;
            }
        }
    });
    deliver(std::sync::Arc::new(std::sync::Mutex::new(rx)), on_item, on_done);
    Ok(())
}

/// Runs `f` on a later pass of the main run loop.
#[pyfunction]
fn later(f: Py<PyAny>) {
    let f = RefCell::new(Some(f));
    fk::later(move || {
        if let Some(f) = f.borrow_mut().take() {
            call0(&f);
        }
    });
}

/// Ends the app.
#[pyfunction]
fn quit() {
    // AppKit ends the process without Python's shutdown: flush its output.
    Python::attach(|py| {
        for name in ["stdout", "stderr"] {
            if let Ok(f) = py.import("sys").and_then(|m| m.getattr(name)) {
                let _ = f.call_method0("flush");
            }
        }
    });
    fk::quit();
}

// ---- app and windows ----

/// A window to open when the app starts.
#[pyclass(unsendable, name = "Window", module = "ferrokit")]
struct PyWindow {
    w: Option<fk::Window>,
}

impl PyWindow {
    fn map(&mut self, f: impl FnOnce(fk::Window) -> fk::Window) -> PyResult<PyWindow> {
        let w = self.w.take().ok_or_else(|| PyRuntimeError::new_err("this window was already used"))?;
        Ok(PyWindow { w: Some(f(w)) })
    }
}

#[pymethods]
impl PyWindow {
    #[new]
    #[pyo3(signature = (title, size=None, view=None))]
    fn new(title: &str, size: Option<(f64, f64)>, view: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let mut w = fk::Window::new(title);
        if let Some((width, height)) = size {
            w = w.size(width, height);
        }
        if let Some(v) = view {
            w = w.view(take_view(v)?);
        }
        Ok(PyWindow { w: Some(w) })
    }
    /// The window's content.
    fn view(&mut self, view: &Bound<'_, PyAny>) -> PyResult<PyWindow> {
        let v = take_view(view)?;
        self.map(|w| w.view(v))
    }
    /// A sidebar beside the content, as in Mail and the Finder.
    fn sidebar(&mut self, view: &Bound<'_, PyAny>) -> PyResult<PyWindow> {
        let v = take_view(view)?;
        self.map(|w| w.sidebar(v))
    }
    /// A search field in the toolbar, bound to `query`.
    fn toolbar_search(&mut self, query: PyRef<'_, PySignal>) -> PyResult<PyWindow> {
        let q = query.as_text();
        self.map(|w| w.toolbar(vec![fk::toolbar_space(), fk::toolbar_search("search", &q)]))
    }
}

/// The app: its name and windows. `run()` shows them and returns when the
/// app quits.
#[pyclass(unsendable, name = "App", module = "ferrokit")]
struct PyApp {
    name: String,
    windows: Vec<fk::Window>,
}

struct AssertSend<T>(T);
// SAFETY: only moved into `detach`'s closure, which runs on this same
// thread (the main thread) before `detach` returns.
unsafe impl<T> Send for AssertSend<T> {}

#[pymethods]
impl PyApp {
    #[new]
    fn new(name: String) -> Self {
        PyApp { name, windows: Vec::new() }
    }
    /// Adds a window to open at launch.
    fn window<'py>(mut slf: PyRefMut<'py, Self>, window: &Bound<'py, PyAny>) -> PyResult<PyRefMut<'py, Self>> {
        let w = window.extract::<PyRefMut<'_, PyWindow>>()?.w.take().ok_or_else(|| PyRuntimeError::new_err("this window was already used"))?;
        slf.windows.push(w);
        Ok(slf)
    }
    /// Shows the windows and runs until the app quits. `on_launch()` runs
    /// once they're on screen.
    #[pyo3(signature = (on_launch=None))]
    fn run(&mut self, py: Python<'_>, on_launch: Option<Py<PyAny>>) -> PyResult<()> {
        let mut app = fk::App::new(&self.name);
        for w in self.windows.drain(..) {
            app = app.window(w);
        }
        let started = Instant::now();
        let on_launch = RefCell::new(on_launch);
        app = app.on_launch(move || {
            let f = on_launch.borrow_mut().take();
            let f = RefCell::new(f);
            fk::later(move || {
                timing("run() to first idle pass", started.elapsed().as_secs_f64() * 1e3);
                if let Some(f) = f.borrow_mut().take() {
                    call0(&f);
                }
            });
        });
        let app = AssertSend(app);
        // The run loop runs without the GIL; callbacks take it back.
        py.detach(move || {
            let app = app;
            app.0.run();
        });
        Ok(())
    }
}

// ---- measurement (the spike's questions) ----

/// Timings the binding recorded (milliseconds), oldest first.
#[pyfunction]
fn _timings() -> Vec<(String, f64)> {
    TIMING.with(|t| t.borrow().clone())
}

/// Saves each window's image as a PNG in `dir`.
#[pyfunction]
fn _snapshot(dir: &str) {
    fk::testing::snapshot_windows(dir);
}

/// The process's memory footprint, in MB.
#[pyfunction]
fn _footprint_mb() -> f64 {
    fk::testing::footprint_mb()
}

/// Scrolls the first window's table through `rows` rows in `jumps` jumps,
/// drawing each: (total ms, worst ms), as native_csv's check does.
#[pyfunction]
fn _scroll_bench(rows: isize, jumps: isize) -> PyResult<(f64, f64)> {
    use objc2_app_kit::{NSTableView, NSView};
    fn find(v: &NSView) -> Option<objc2::rc::Retained<NSTableView>> {
        for s in v.subviews().iter() {
            if let Ok(t) = s.clone().downcast::<NSTableView>() {
                return Some(t);
            }
            if let Some(t) = find(&s) {
                return Some(t);
            }
        }
        None
    }
    let w = fk::windows().into_iter().next().ok_or_else(|| PyRuntimeError::new_err("no window"))?;
    let content = w.ns().contentView().ok_or_else(|| PyRuntimeError::new_err("no content"))?;
    let tv = find(&content).ok_or_else(|| PyRuntimeError::new_err("no table"))?;
    let (t, mut worst) = (Instant::now(), 0.0f64);
    let step = (rows / jumps).max(1);
    let mut row = 0;
    while row < rows {
        let s = Instant::now();
        tv.scrollRowToVisible(row);
        tv.displayIfNeeded();
        worst = worst.max(s.elapsed().as_secs_f64() * 1e3);
        row += step;
    }
    Ok((t.elapsed().as_secs_f64() * 1e3, worst))
}

#[pymodule]
fn _ferrokit(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySignal>()?;
    m.add_class::<PyView>()?;
    m.add_class::<PyWindow>()?;
    m.add_class::<PyApp>()?;
    m.add_class::<PyComputed>()?;
    m.add_function(wrap_pyfunction!(_snapshot, m)?)?;
    m.add_function(wrap_pyfunction!(computed, m)?)?;
    m.add_function(wrap_pyfunction!(batch, m)?)?;
    m.add_function(wrap_pyfunction!(text, m)?)?;
    m.add_function(wrap_pyfunction!(button, m)?)?;
    m.add_function(wrap_pyfunction!(text_field, m)?)?;
    m.add_function(wrap_pyfunction!(search_field, m)?)?;
    m.add_function(wrap_pyfunction!(vstack, m)?)?;
    m.add_function(wrap_pyfunction!(hstack, m)?)?;
    m.add_function(wrap_pyfunction!(split, m)?)?;
    m.add_function(wrap_pyfunction!(spacer, m)?)?;
    m.add_function(wrap_pyfunction!(scroll, m)?)?;
    m.add_function(wrap_pyfunction!(dynamic, m)?)?;
    m.add_function(wrap_pyfunction!(bar_chart, m)?)?;
    m.add_function(wrap_pyfunction!(table, m)?)?;
    m.add_function(wrap_pyfunction!(spawn, m)?)?;
    m.add_function(wrap_pyfunction!(stream, m)?)?;
    m.add_function(wrap_pyfunction!(later, m)?)?;
    m.add_function(wrap_pyfunction!(quit, m)?)?;
    m.add_function(wrap_pyfunction!(_timings, m)?)?;
    m.add_function(wrap_pyfunction!(_footprint_mb, m)?)?;
    m.add_function(wrap_pyfunction!(_scroll_bench, m)?)?;
    Ok(())
}
