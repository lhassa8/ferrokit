//! Views: text, controls, stacks, splits, charts and their modifiers.

use crate::prelude::*;

/// A view: built into AppKit views the first time its window shows it. Each
/// view goes in one place.
#[pyclass(unsendable, name = "View", module = "ferrokit")]
pub(crate) struct PyView {
    pub(crate) v: Option<fk::AnyView>,
}

impl PyView {
    pub(crate) fn new(v: impl fk::View) -> Self {
        PyView { v: Some(fk::AnyView::new(v)) }
    }
    pub(crate) fn take(&mut self) -> PyResult<fk::AnyView> {
        self.v.take().ok_or_else(|| PyRuntimeError::new_err("this view is already used somewhere else (make a new one)"))
    }
}

pub(crate) fn take_view(v: &Bound<'_, PyAny>) -> PyResult<fk::AnyView> {
    v.extract::<PyRefMut<'_, PyView>>()?.take()
}

pub(crate) fn font(name: &str) -> PyResult<fk::Font> {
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
        _ => return Err(pyo3::exceptions::PyValueError::new_err(format!("no font style {name:?}"))),
    })
}

pub(crate) fn color(name: &str) -> PyResult<fk::Color> {
    Ok(match name {
        "secondary" => fk::Color::Secondary,
        "accent" => fk::Color::Accent,
        "red" => fk::Color::Red,
        "green" => fk::Color::Green,
        "blue" => fk::Color::Blue,
        "orange" => fk::Color::Orange,
        "purple" => fk::Color::Purple,
        _ => return Err(pyo3::exceptions::PyValueError::new_err(format!("no colour {name:?}"))),
    })
}

#[pymethods]
impl PyView {
    /// Inset on all sides, in points.
    pub(crate) fn padding(&mut self, points: f64) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.padding(points)))
    }
    /// A fixed width.
    pub(crate) fn width(&mut self, points: f64) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.width(points)))
    }
    /// A fixed height.
    pub(crate) fn height(&mut self, points: f64) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.height(points)))
    }
    /// Takes all the width its container offers.
    pub(crate) fn fill_width(&mut self) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.fill_width()))
    }
    /// The font of the text inside: "title", "headline", "caption"...
    pub(crate) fn font(&mut self, style: &str) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.font(font(style)?)))
    }
    /// The colour of the text inside: "secondary", "accent", "red"...
    pub(crate) fn color(&mut self, name: &str) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.color(color(name)?)))
    }
    /// Makes the whole view clickable.
    pub(crate) fn on_click(&mut self, action: Py<PyAny>) -> PyResult<PyView> {
        Ok(PyView::new(self.take()?.on_click(move || {
            call0("an on_click", &action);
        })))
    }
}

/// A string, or a callable computing one from signals.
pub(crate) fn text_value(content: Py<PyAny>) -> Box<dyn Fn() -> String> {
    let fixed = Python::attach(|py| content.bind(py).cast::<PyString>().ok().map(|s| s.to_string()));
    match fixed {
        Some(s) => Box::new(move || s.clone()),
        None => Box::new(move || call0("a text's value", &content).map(|v| py_str(&v)).unwrap_or_default()),
    }
}

/// Text: fixed, or a callable computing it (updated in place).
#[pyfunction]
#[pyo3(signature = (content, font=None, color=None, wrap=false))]
pub(crate) fn text(content: Py<PyAny>, font: Option<&str>, color: Option<&str>, wrap: bool) -> PyResult<PyView> {
    let f = text_value(content);
    let mut t = fk::text(f);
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
pub(crate) fn button(title: Py<PyAny>, action: Py<PyAny>) -> PyView {
    let f = text_value(title);
    PyView::new(fk::button(f, move || {
        call0("a button's action", &action);
    }))
}

/// A text field bound two ways to `value`.
#[pyfunction]
#[pyo3(signature = (value, placeholder=None, on_submit=None))]
pub(crate) fn text_field(value: PyRef<'_, PySignal>, placeholder: Option<String>, on_submit: Option<Py<PyAny>>) -> PyView {
    let mut f = fk::text_field(&value.as_text());
    if let Some(p) = placeholder {
        f = f.placeholder(&p);
    }
    if let Some(action) = on_submit {
        f = f.on_submit(move || {
            call0("a field's on_submit", &action);
        });
    }
    PyView::new(f)
}

/// A search field bound two ways to `value`.
#[pyfunction]
#[pyo3(signature = (value, placeholder=None))]
pub(crate) fn search_field(value: PyRef<'_, PySignal>, placeholder: Option<String>) -> PyView {
    let mut f = fk::search_field(&value.as_text());
    if let Some(p) = placeholder {
        f = f.placeholder(&p);
    }
    PyView::new(f)
}

pub(crate) fn children(views: &Bound<'_, PyTuple>) -> PyResult<Vec<fk::AnyView>> {
    views.iter().map(|v| take_view(&v)).collect()
}

/// Children top to bottom.
#[pyfunction]
#[pyo3(signature = (*views, spacing=None))]
pub(crate) fn vstack(views: &Bound<'_, PyTuple>, spacing: Option<f64>) -> PyResult<PyView> {
    let mut s = fk::vstack(children(views)?);
    if let Some(p) = spacing {
        s = s.spacing(p);
    }
    Ok(PyView::new(s))
}

/// Children left to right.
#[pyfunction]
#[pyo3(signature = (*views, spacing=None))]
pub(crate) fn hstack(views: &Bound<'_, PyTuple>, spacing: Option<f64>) -> PyResult<PyView> {
    let mut s = fk::hstack(children(views)?);
    if let Some(p) = spacing {
        s = s.spacing(p);
    }
    Ok(PyView::new(s))
}

/// Panes side by side with draggable dividers.
#[pyfunction]
#[pyo3(signature = (*views, position=None))]
pub(crate) fn split(views: &Bound<'_, PyTuple>, position: Option<f64>) -> PyResult<PyView> {
    let mut s = fk::split(children(views)?);
    if let Some(p) = position {
        s = s.position(p);
    }
    Ok(PyView::new(s))
}

/// Flexible empty space.
#[pyfunction]
pub(crate) fn spacer() -> PyView {
    PyView::new(fk::spacer())
}

/// Vertically scrolling content.
#[pyfunction]
pub(crate) fn scroll(view: &Bound<'_, PyAny>) -> PyResult<PyView> {
    Ok(PyView::new(fk::scroll(take_view(view)?)))
}

/// A region rebuilt from `build()` (which returns a view) whenever the
/// signals it reads change.
#[pyfunction]
pub(crate) fn dynamic(build: Py<PyAny>) -> PyView {
    PyView::new(fk::dynamic(move || {
        Python::attach(|py| match build.call0(py).and_then(|v| take_view(v.bind(py))) {
            Ok(v) => v,
            Err(e) => {
                report(py, "dynamic's build", &e);
                fk::AnyView::new(fk::text("(failed: see the terminal)"))
            }
        })
    }))
}

/// A bar chart: `data()` returns a dict {label: value}, a list of
/// (label, value) pairs, or a two-column data frame.
#[pyfunction]
pub(crate) fn bar_chart(data: Py<PyAny>) -> PyView {
    PyView::new(
        fk::bar_chart(move || {
            let Some(v) = call0("a chart's data", &data) else { return Vec::new() };
            Python::attach(|py| {
                pairs(v.bind(py)).unwrap_or_else(|e| {
                    report(py, "a chart's data", &e);
                    Vec::new()
                })
            })
        })
        .min_size(300.0, 200.0),
    )
}

pub(crate) fn pairs(v: &Bound<'_, PyAny>) -> PyResult<Vec<(String, f64)>> {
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

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyView>()?;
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
    Ok(())
}
