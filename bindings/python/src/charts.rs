//! Charts: each takes a function returning its data (re-run when the
//! signals it reads change), drawn natively, with hover readouts and
//! VoiceOver.

use pyo3::exceptions::{PyTypeError, PyValueError};

use crate::prelude::*;

// ---- data ----

/// (label, value) pairs: a dict, a list of pairs, or a two-column frame.
pub(crate) fn pairs(v: &Bound<'_, PyAny>) -> PyResult<Vec<(String, f64)>> {
    if let Ok(d) = v.cast::<PyDict>() {
        return d.iter().map(|(k, v)| Ok((k.str()?.to_string(), v.extract::<f64>()?))).collect();
    }
    if v.hasattr("__arrow_c_stream__")? {
        let batch = load(v)?;
        if batch.num_columns() < 2 {
            return Err(PyValueError::new_err("a chart's frame needs two columns: labels, then values"));
        }
        let labels = batch.column(0).clone();
        let values = arrow_cast::cast(batch.column(1), &DataType::Float64).map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
        let values = values.as_primitive::<Float64Type>();
        let fmt = arrow_cast::display::ArrayFormatter::try_new(labels.as_ref(), &Default::default()).map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
        return Ok((0..batch.num_rows()).map(|i| (fmt.value(i).to_string(), values.value(i))).collect());
    }
    v.try_iter()?.map(|p| p?.extract::<(String, f64)>()).collect()
}

/// Numbers: any iterable of them (a list, a NumPy array, a Polars series).
fn numbers(v: &Bound<'_, PyAny>) -> PyResult<Vec<f64>> {
    v.try_iter()?.map(|x| x?.extract::<f64>()).collect()
}

/// (x, y) points: a dict {x: y}, or an iterable of pairs.
fn points(v: &Bound<'_, PyAny>) -> PyResult<Vec<(f64, f64)>> {
    if let Ok(d) = v.cast::<PyDict>() {
        return d.iter().map(|(k, v)| Ok((k.extract::<f64>()?, v.extract::<f64>()?))).collect();
    }
    v.try_iter()?.map(|p| p?.extract::<(f64, f64)>()).collect()
}

/// Series: a dict {name: points}, or a list of (name, points) or (name,
/// points, colour).
fn series(v: &Bound<'_, PyAny>) -> PyResult<Vec<fk::Series>> {
    if let Ok(d) = v.cast::<PyDict>() {
        return d.iter().map(|(k, p)| Ok(fk::Series::new(&k.str()?.to_string(), points(&p)?))).collect();
    }
    let mut out = Vec::new();
    for s in v.try_iter()? {
        let s = s?;
        let t = s.cast::<PyTuple>().map_err(|_| PyTypeError::new_err("a series is (name, points) or (name, points, colour)"))?;
        let name: String = t.get_item(0)?.extract()?;
        let mut series = fk::Series::new(&name, points(&t.get_item(1)?)?);
        if t.len() > 2 {
            series = series.color(crate::values::color(&t.get_item(2)?)?);
        }
        out.push(series);
    }
    Ok(out)
}

fn stacks(v: &Bound<'_, PyAny>) -> PyResult<Vec<(String, Vec<f64>)>> {
    if let Ok(d) = v.cast::<PyDict>() {
        return d.iter().map(|(k, v)| Ok((k.str()?.to_string(), numbers(&v)?))).collect();
    }
    v.try_iter()?
        .map(|p| {
            let (l, vs): (String, Bound<'_, PyAny>) = p?.extract()?;
            Ok((l, numbers(&vs)?))
        })
        .collect()
}

fn cells(v: &Bound<'_, PyAny>) -> PyResult<Vec<(String, String, f64)>> {
    v.try_iter()?.map(|p| p?.extract::<(String, String, f64)>()).collect()
}

/// `f()` converted by `convert`; failures reported, giving nothing.
fn read<T>(place: &'static str, f: &Py<PyAny>, convert: impl Fn(&Bound<'_, PyAny>) -> PyResult<Vec<T>>) -> Vec<T> {
    let Some(v) = call0(place, f) else { return Vec::new() };
    Python::attach(|py| {
        convert(v.bind(py)).unwrap_or_else(|e| {
            report(py, place, &e);
            Vec::new()
        })
    })
}

// ---- options ----

fn format(v: &Bound<'_, PyAny>) -> PyResult<fk::Format> {
    if let Ok(n) = v.extract::<usize>() {
        return Ok(fk::Format::Decimals(n));
    }
    let s: String = v.extract()?;
    Ok(match s.as_str() {
        "number" => fk::Format::Number,
        "percent" => fk::Format::Percent,
        "date" => fk::Format::Date,
        "datetime" => fk::Format::DateTime,
        _ => match s.strip_prefix("currency:") {
            Some(code) => fk::Format::Currency(code.to_string()),
            None => return Err(PyValueError::new_err(format!("unknown format {s:?}: \"number\", decimals (an int), \"percent\", \"date\", \"datetime\" or \"currency:USD\""))),
        },
    })
}

fn rule(d: &Bound<'_, PyDict>) -> PyResult<fk::Rule> {
    let get = |k: &str| d.get_item(k).ok().flatten().filter(|v| !v.is_none());
    let mut r = match (get("y"), get("x")) {
        (Some(y), None) => fk::Rule::y(y.extract()?),
        (None, Some(x)) => fk::Rule::x(x.extract()?),
        _ => return Err(PyValueError::new_err("a rule is a dict with \"y\" (across) or \"x\" (down), and optionally \"label\" and \"color\"")),
    };
    if let Some(l) = get("label") {
        r = r.label(&l.extract::<String>()?);
    }
    if let Some(c) = get("color") {
        r = r.color(crate::values::color(&c)?);
    }
    Ok(r)
}

impl Bridge for Option<usize> {
    const NAME: &'static str = "an int or None";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        if v.is_none() { Ok(None) } else { v.extract().map(Some) }
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(self.into_pyobject(py)?.into_any().unbind())
    }
}

impl Bridge for Option<f64> {
    const NAME: &'static str = "a float or None";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        if v.is_none() { Ok(None) } else { v.extract().map(Some) }
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(self.into_pyobject(py)?.into_any().unbind())
    }
}

impl Bridge for Option<(f64, f64)> {
    const NAME: &'static str = "a (from, to) tuple or None";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        if v.is_none() { Ok(None) } else { v.extract().map(Some) }
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(self.into_pyobject(py)?.into_any().unbind())
    }
}

/// The options every chart takes; each applies where it means something.
#[allow(clippy::too_many_arguments)]
fn options(
    mut c: fk::Chart,
    value_format: Option<&Bound<'_, PyAny>>,
    x_format: Option<&Bound<'_, PyAny>>,
    colors: Option<&Bound<'_, PyAny>>,
    rules: Option<&Bound<'_, PyAny>>,
    selection: Option<PyRef<'_, PySignal>>,
    x_selection: Option<PyRef<'_, PySignal>>,
    x_range: Option<PyRef<'_, PySignal>>,
    zoomable: bool,
    legend: bool,
    min_size: Option<(f64, f64)>,
    exportable: Option<&str>,
) -> PyResult<PyView> {
    if let Some(f) = value_format {
        c = c.value_format(format(f)?);
    }
    if let Some(f) = x_format {
        c = c.x_format(format(f)?);
    }
    if let Some(cs) = colors {
        let cs: Vec<fk::Color> = cs.try_iter()?.map(|c| crate::values::color(&c?)).collect::<PyResult<_>>()?;
        c = c.colors(&cs);
    }
    for r in rules.map(|r| r.try_iter()).transpose()?.into_iter().flatten() {
        let r = r?;
        c = c.rule(rule(r.cast::<PyDict>().map_err(|_| PyTypeError::new_err("each rule is a dict"))?)?);
    }
    if let Some(s) = selection {
        c = c.selection(&s.typed::<Option<usize>>()?);
    }
    if let Some(s) = x_selection {
        c = c.x_selection(&s.typed::<Option<f64>>()?);
    }
    if let Some(s) = x_range {
        c = c.x_range(&s.typed::<Option<(f64, f64)>>()?);
    }
    if zoomable {
        c = c.zoomable();
    }
    if !legend {
        c = c.no_legend();
    }
    if let Some((w, h)) = min_size {
        c = c.min_size(w, h);
    }
    if let Some(n) = exportable {
        c = c.exportable(n);
    }
    Ok(PyView::new(c))
}

macro_rules! chart {
    ($(#[$doc:meta])* $name:ident, $place:literal, $convert:expr, $make:expr $(, $extra:ident : $ety:ty = $edef:tt => |$c:ident, $v:ident| $apply:expr)*) => {
        $(#[$doc])*
        #[pyfunction]
        #[pyo3(signature = (data, *, value_format=None, x_format=None, colors=None, rules=None, selection=None, x_selection=None, x_range=None, zoomable=false, legend=true, min_size=None, exportable=None $(, $extra = $edef)*))]
        #[allow(clippy::too_many_arguments)]
        fn $name(
            data: Py<PyAny>,
            value_format: Option<&Bound<'_, PyAny>>,
            x_format: Option<&Bound<'_, PyAny>>,
            colors: Option<&Bound<'_, PyAny>>,
            rules: Option<&Bound<'_, PyAny>>,
            selection: Option<PyRef<'_, PySignal>>,
            x_selection: Option<PyRef<'_, PySignal>>,
            x_range: Option<PyRef<'_, PySignal>>,
            zoomable: bool,
            legend: bool,
            min_size: Option<(f64, f64)>,
            exportable: Option<&str>,
            $($extra: $ety,)*
        ) -> PyResult<PyView> {
            #[allow(unused_mut)]
            let mut c = $make(move || read($place, &data, $convert));
            $(
                let $c = c;
                let $v = $extra;
                c = $apply;
            )*
            options(c, value_format, x_format, colors, rules, selection, x_selection, x_range, zoomable, legend, min_size, exportable)
        }
    };
}

chart!(
    /// A bar chart: `data()` returns {label: value}, (label, value) pairs or
    /// a two-column frame.
    bar_chart, "a bar chart's data", pairs, fk::bar_chart
);
chart!(
    /// Shares of a whole: data as for `bar_chart`; `donut` makes a ring.
    pie_chart, "a pie chart's data", pairs, fk::pie_chart,
    donut: bool = false => |c, v| if v { c.donut() } else { c }
);
chart!(
    /// Lines: `data()` returns {name: points} or (name, points[, colour])
    /// series, points being (x, y) pairs or {x: y}.
    line_chart, "a line chart's data", series, fk::line_chart
);
chart!(
    /// Lines filled down to zero (data as for `line_chart`).
    area_chart, "an area chart's data", series, fk::area_chart
);
chart!(
    /// Points without lines (data as for `line_chart`).
    scatter_chart, "a scatter chart's data", series, fk::scatter_chart
);
chart!(
    /// How many values fall in each range: `data()` returns numbers.
    histogram, "a histogram's data", numbers, fk::histogram,
    bins: Option<usize> = None => |c, v| match v { Some(n) => c.bins(n), None => c }
);
chart!(
    /// A small trend line with no axes: `data()` returns numbers.
    sparkline, "a sparkline's data", numbers, fk::sparkline
);
chart!(
    /// Cells shaded by value: `data()` returns (column, row, value) triples.
    heatmap, "a heatmap's data", cells, fk::heatmap
);
chart!(
    /// Bars of several series per category: `data()` returns {label:
    /// values} or (label, values) pairs; `series_names` names the series;
    /// `side_by_side` puts them side by side rather than stacked.
    stacked_bar_chart, "a stacked bar chart's data", stacks, fk::stacked_bar_chart,
    series_names: Option<Vec<String>> = None => |c, v| match v { Some(n) => c.series_names(&n.iter().map(String::as_str).collect::<Vec<_>>()), None => c },
    side_by_side: bool = false => |c, v| if v { c.grouped() } else { c }
);

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(bar_chart, m)?)?;
    m.add_function(wrap_pyfunction!(pie_chart, m)?)?;
    m.add_function(wrap_pyfunction!(line_chart, m)?)?;
    m.add_function(wrap_pyfunction!(area_chart, m)?)?;
    m.add_function(wrap_pyfunction!(scatter_chart, m)?)?;
    m.add_function(wrap_pyfunction!(histogram, m)?)?;
    m.add_function(wrap_pyfunction!(sparkline, m)?)?;
    m.add_function(wrap_pyfunction!(heatmap, m)?)?;
    m.add_function(wrap_pyfunction!(stacked_bar_chart, m)?)?;
    Ok(())
}
