//! Tables from Arrow data (Polars, pandas, pyarrow): cells are read in Rust.

use crate::prelude::*;

pub(crate) fn load(v: &Bound<'_, PyAny>) -> PyResult<RecordBatch> {
    let t0 = Instant::now();
    let table: PyTable = v.extract()?;
    let (batches, schema) = table.into_inner();
    let batch = arrow_select::concat::concat_batches(&schema, &batches).map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
    timing("arrow import", t0.elapsed().as_secs_f64() * 1e3);
    Ok(batch)
}

/// One column's data, cast once into the form its cells read.
pub(crate) enum Data {
    Number(ArrayRef),
    Text(ArrayRef),
    Date(ArrayRef),
    Other(ArrayRef),
}

pub(crate) struct Frame {
    pub(crate) schema: Vec<(String, DataType)>,
    pub(crate) cols: Vec<Data>,
    pub(crate) rows: usize,
}

pub(crate) fn frame(batch: &RecordBatch) -> PyResult<Frame> {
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

pub(crate) type Shared = Rc<RefCell<Frame>>;

pub(crate) fn columns(shared: &Shared) -> Vec<fk::Column<u32>> {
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

pub(crate) fn is_reactive(s: &Bound<'_, PyAny>) -> bool {
    s.is_callable() && !s.hasattr("__arrow_c_stream__").unwrap_or(false)
}

/// The data a `table` shows: a data frame (Polars, pandas, pyarrow: anything
/// with `__arrow_c_stream__`), or a callable returning one, re-run when the
/// signals it reads change.
pub(crate) fn source_frame(source: &Py<PyAny>) -> PyResult<Frame> {
    Python::attach(|py| {
        let s = source.bind(py);
        let value = if is_reactive(s) { s.call0() } else { Ok(s.clone()) };
        value.and_then(|v| load(&v)).and_then(|b| frame(&b))
    })
}

/// A native table (`NSTableView`) of a data frame: millions of rows, sorting
/// by any column, ⌘C, type-select and VoiceOver. Cells are read from Arrow
/// memory in Rust; Python isn't called per cell.
#[pyfunction]
#[pyo3(signature = (source, selection=None, on_activate=None))]
pub(crate) fn table(source: Py<PyAny>, selection: Option<PyRef<'_, PySignal>>, on_activate: Option<Py<PyAny>>) -> PyResult<PyView> {
    // A failure now is the caller's: raised. Later ones are reported.
    let first = source_frame(&source)?;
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
            let f = match source_frame(&source) {
                Ok(f) => f,
                Err(e) => return Python::attach(|py| report(py, "a table's data", &e)),
            };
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
        t = t.selection(&sel.typed::<Vec<usize>>()?);
    }
    if let Some(action) = on_activate {
        t = t.on_activate(move |row| call1("a table's on_activate", &action, |py| row.into_pyobject(py).unwrap().into_any()));
    }
    Ok(PyView::new(t))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(table, m)?)?;
    Ok(())
}
