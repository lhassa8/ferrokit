//! Forms: settings and inspectors laid out as Mac apps lay them out.

use pyo3::exceptions::PyValueError;

use crate::prelude::*;

/// A row of a `section`: made by `form_row` or `form_content`.
#[pyclass(unsendable, name = "FormRow", module = "ferrokit")]
pub(crate) struct PyFormRow(Option<fk::FormRow>);

/// A section of a `form`: made by `section`.
#[pyclass(unsendable, name = "Section", module = "ferrokit")]
pub(crate) struct PySection(Option<fk::Section>);

/// A row with `label` and its control; `help` is smaller text under it.
#[pyfunction]
#[pyo3(signature = (label, control, *, help=None))]
fn form_row(label: &str, control: &Bound<'_, PyAny>, help: Option<&str>) -> PyResult<PyFormRow> {
    let mut r = fk::form_row(label, take_view(control)?);
    if let Some(h) = help {
        r = r.help(h);
    }
    Ok(PyFormRow(Some(r)))
}

/// A row of content without a label (a checkbox, a note, a button).
#[pyfunction]
#[pyo3(signature = (content, *, help=None))]
fn form_content(content: &Bound<'_, PyAny>, help: Option<&str>) -> PyResult<PyFormRow> {
    let mut r = fk::form_content(take_view(content)?);
    if let Some(h) = help {
        r = r.help(h);
    }
    Ok(PyFormRow(Some(r)))
}

/// A section: a title ("" for none) and rows; `footer` is smaller text
/// under it.
#[pyfunction]
#[pyo3(signature = (title, rows, *, footer=None))]
fn section(title: &str, rows: &Bound<'_, PyAny>, footer: Option<&str>) -> PyResult<PySection> {
    let mut out = Vec::new();
    for r in rows.try_iter()? {
        let r = r?;
        let row = r.cast::<PyFormRow>().map_err(|_| PyValueError::new_err("a section's rows are FormRows (form_row, form_content)"))?.borrow_mut().0.take();
        out.push(row.ok_or_else(|| PyValueError::new_err("this row is already in a section"))?);
    }
    let mut s = fk::section(title, out);
    if let Some(f) = footer {
        s = s.footer(f);
    }
    Ok(PySection(Some(s)))
}

/// A form of `sections`: "grouped" (as System Settings) or "columns" (as
/// classic settings windows, labels right-aligned).
#[pyfunction]
#[pyo3(signature = (sections, *, style="grouped"))]
fn form(sections: &Bound<'_, PyAny>, style: &str) -> PyResult<PyView> {
    let mut out = Vec::new();
    for s in sections.try_iter()? {
        let s = s?;
        let sec = s.cast::<PySection>().map_err(|_| PyValueError::new_err("a form's sections are Sections (from section)"))?.borrow_mut().0.take();
        out.push(sec.ok_or_else(|| PyValueError::new_err("this section is already in a form"))?);
    }
    let style = match style {
        "grouped" => fk::FormStyle::Grouped,
        "columns" => fk::FormStyle::Columns,
        _ => return Err(PyValueError::new_err(format!("unknown form style {style:?}: use \"grouped\" or \"columns\""))),
    };
    Ok(PyView::new(fk::form(out).style(style)))
}

/// A titled box around `content`.
#[pyfunction]
fn group_box(title: &str, content: &Bound<'_, PyAny>) -> PyResult<PyView> {
    Ok(PyView::new(fk::group_box(title, take_view(content)?)))
}

/// A title with a disclosure triangle showing or hiding what `content()`
/// builds; `expanded` (a `Signal[bool]`) says whether it shows.
#[pyfunction]
fn disclosure(title: &str, expanded: PyRef<'_, PySignal>, content: Py<PyAny>) -> PyResult<PyView> {
    let e = expanded.typed::<bool>()?;
    Ok(PyView::new(fk::disclosure(title, &e, move || {
        Python::attach(|py| match content.call0(py).and_then(|v| take_view(v.bind(py))) {
            Ok(v) => v,
            Err(err) => {
                report(py, "a disclosure's content", &err);
                fk::AnyView::new(fk::spacer())
            }
        })
    })))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyFormRow>()?;
    m.add_class::<PySection>()?;
    m.add_function(wrap_pyfunction!(form_row, m)?)?;
    m.add_function(wrap_pyfunction!(form_content, m)?)?;
    m.add_function(wrap_pyfunction!(section, m)?)?;
    m.add_function(wrap_pyfunction!(form, m)?)?;
    m.add_function(wrap_pyfunction!(group_box, m)?)?;
    m.add_function(wrap_pyfunction!(disclosure, m)?)?;
    Ok(())
}
