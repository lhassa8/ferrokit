//! Alerts, Open and Save panels, sheets; stored settings; undo; the app's
//! appearance.

use std::path::PathBuf;

use pyo3::exceptions::{PyTypeError, PyValueError};

use crate::prelude::*;

fn window_or_focused(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<fk::WindowRef> {
    match window {
        Some(w) => Ok((*w.0).clone()),
        None => fk::focused_window().ok_or_else(|| PyRuntimeError::new_err("no window to show it on: pass window=")),
    }
}

/// Shows an alert as a sheet on `window` (the focused one if not given).
/// `buttons` are titles (the first is the default; one titled "Cancel"
/// answers Escape); `on_response(index)` gets the button chosen.
/// `destructive` is the index of a button to show in red.
#[pyfunction]
#[pyo3(signature = (title, message="", buttons=None, on_response=None, *, window=None, destructive=None, warning=false))]
#[allow(clippy::too_many_arguments)]
fn alert(
    title: &str,
    message: &str,
    buttons: Option<Vec<String>>,
    on_response: Option<Py<PyAny>>,
    window: Option<PyRef<'_, PyWindowRef>>,
    destructive: Option<usize>,
    warning: bool,
) -> PyResult<()> {
    let w = window_or_focused(window)?;
    let mut a = fk::Alert::new(title, message);
    for b in buttons.unwrap_or_else(|| vec!["OK".into()]) {
        a = a.button(&b);
    }
    if let Some(i) = destructive {
        a = a.destructive(i);
    }
    if warning {
        a = a.warning();
    }
    fk::alert(&w, a, move |i| {
        if let Some(f) = on_response {
            call1("an alert's on_response", &f, move |py| i.into_pyobject(py).expect("an int").into_any());
        }
    });
    Ok(())
}

/// Shows the Open panel as a sheet; `on_done` gets a list of paths, or
/// None if cancelled.
#[pyfunction]
#[pyo3(signature = (on_done, *, window=None, extensions=None, multiple=false, directories=false, folder=None, message=None, prompt=None))]
#[allow(clippy::too_many_arguments)]
fn open_panel(
    on_done: Py<PyAny>,
    window: Option<PyRef<'_, PyWindowRef>>,
    extensions: Option<Vec<String>>,
    multiple: bool,
    directories: bool,
    folder: Option<PathBuf>,
    message: Option<&str>,
    prompt: Option<&str>,
) -> PyResult<()> {
    let w = window_or_focused(window)?;
    let mut o = fk::OpenOptions::new();
    if let Some(e) = extensions {
        o = o.extensions(&e.iter().map(String::as_str).collect::<Vec<_>>());
    }
    if multiple {
        o = o.multiple();
    }
    if directories {
        o = o.directories();
    }
    if let Some(f) = folder {
        o = o.starting_in(f);
    }
    if let Some(m) = message {
        o = o.message(m);
    }
    if let Some(p) = prompt {
        o = o.prompt(p);
    }
    fk::open_panel(&w, o, move |paths| {
        call1("an Open panel's on_done", &on_done, move |py| paths.into_pyobject(py).expect("paths").into_any());
    });
    Ok(())
}

/// Shows the Save panel as a sheet proposing `name`; `on_done` gets the
/// chosen path, or None. Nothing is written: saving is the app's job.
#[pyfunction]
#[pyo3(signature = (name, on_done, *, window=None, directory=None))]
fn save_panel(name: &str, on_done: Py<PyAny>, window: Option<PyRef<'_, PyWindowRef>>, directory: Option<PathBuf>) -> PyResult<()> {
    let w = window_or_focused(window)?;
    fk::save_panel(&w, name, directory.as_deref(), move |path| {
        call1("a Save panel's on_done", &on_done, move |py| path.into_pyobject(py).expect("a path").into_any());
    });
    Ok(())
}

/// A sheet showing a window's views (see `sheet`).
#[pyclass(unsendable, name = "SheetHandle", module = "ferrokit")]
struct PySheetHandle(fk::SheetHandle);

#[pymethods]
impl PySheetHandle {
    /// Closes the sheet (its `on_close` runs).
    fn close(&self) {
        self.0.close()
    }
    /// The sheet's window.
    #[getter]
    fn window(&self) -> PyWindowRef {
        PyWindowRef::of(self.0.window())
    }
}

/// Shows a `Window` (or a function building one, whose signals then belong
/// to the sheet) as a sheet on `parent` (the focused window if not given).
/// `on_close()` runs when it closes.
#[pyfunction]
#[pyo3(signature = (window, *, parent=None, on_close=None))]
fn sheet(window: &Bound<'_, PyAny>, parent: Option<PyRef<'_, PyWindowRef>>, on_close: Option<Py<PyAny>>) -> PyResult<PySheetHandle> {
    let p = window_or_focused(parent)?;
    let close = move || {
        if let Some(f) = &on_close {
            call0("a sheet's on_close", f);
        }
    };
    if window.is_callable() {
        let f = window.clone().unbind();
        let failed: Rc<RefCell<Option<PyErr>>> = Rc::default();
        let fail = failed.clone();
        let h = fk::sheet_with(
            &p,
            move || {
                Python::attach(|py| match f.call0(py).and_then(|w| take_window(w.bind(py))) {
                    Ok(w) => w,
                    Err(e) => {
                        *fail.borrow_mut() = Some(e);
                        fk::Window::new("")
                    }
                })
            },
            close,
        );
        if let Some(e) = failed.borrow_mut().take() {
            h.close();
            return Err(e);
        }
        return Ok(PySheetHandle(h));
    }
    Ok(PySheetHandle(fk::sheet(&p, take_window(window)?, close)))
}

/// A Signal holding the user-defaults value under `key` (or `default`
/// until one is set); every change is written back. The default's type
/// (bool, int, float or str) is the value's type.
#[pyfunction]
fn stored(key: &str, default: &Bound<'_, PyAny>) -> PyResult<PySignal> {
    // bool before int: a bool is an int in Python.
    if let Ok(b) = default.cast::<pyo3::types::PyBool>() {
        return PySignal::wrap(fk::stored(key, b.is_true()));
    }
    if let Ok(i) = default.cast::<pyo3::types::PyInt>() {
        return PySignal::wrap(fk::stored(key, i.extract::<i64>()?));
    }
    if let Ok(f) = default.cast::<pyo3::types::PyFloat>() {
        return PySignal::wrap(fk::stored(key, f.value()));
    }
    if let Ok(s) = default.cast::<PyString>() {
        return PySignal::wrap(fk::stored(key, s.to_string()));
    }
    Err(PyTypeError::new_err("stored keeps a bool, int, float or str: the default says which"))
}

/// The user-defaults value under `key`, read as `type` (bool, int, float or
/// str), or None: for values kept per document or per item, where a
/// `stored` signal for each would be too many.
#[pyfunction]
#[pyo3(signature = (key, r#type))]
fn read_stored(py: Python<'_>, key: &str, r#type: &Bound<'_, pyo3::types::PyType>) -> PyResult<Py<PyAny>> {
    let b = py.get_type::<pyo3::types::PyBool>();
    let out = if r#type.is(&b) {
        fk::read_stored::<bool>(key).map(|v| v.into_pyobject(py).map(|x| x.to_owned().into_any().unbind()))
    } else if r#type.is(py.get_type::<pyo3::types::PyInt>()) {
        fk::read_stored::<i64>(key).map(|v| v.into_pyobject(py).map(|x| x.into_any().unbind()))
    } else if r#type.is(py.get_type::<pyo3::types::PyFloat>()) {
        fk::read_stored::<f64>(key).map(|v| v.into_pyobject(py).map(|x| x.into_any().unbind()))
    } else if r#type.is(py.get_type::<PyString>()) {
        fk::read_stored::<String>(key).map(|v| v.into_pyobject(py).map(|x| x.into_any().unbind()))
    } else {
        return Err(PyTypeError::new_err("read_stored reads a bool, int, float or str"));
    };
    Ok(out.transpose()?.unwrap_or_else(|| py.None()))
}

/// Writes `value` (a bool, int, float or str) under `key` in user defaults
/// now (see `read_stored`).
#[pyfunction]
fn write_stored(key: &str, value: &Bound<'_, PyAny>) -> PyResult<()> {
    if let Ok(b) = value.cast::<pyo3::types::PyBool>() {
        fk::write_stored(key, &b.is_true());
    } else if let Ok(i) = value.cast::<pyo3::types::PyInt>() {
        fk::write_stored(key, &i.extract::<i64>()?);
    } else if let Ok(f) = value.cast::<pyo3::types::PyFloat>() {
        fk::write_stored(key, &f.value());
    } else if let Ok(s) = value.cast::<PyString>() {
        fk::write_stored(key, &s.to_string());
    } else {
        return Err(PyTypeError::new_err("write_stored keeps a bool, int, float or str"));
    }
    Ok(())
}

/// Removes the user-defaults value under `key`.
#[pyfunction]
fn remove_stored(key: &str) {
    fk::remove_stored(key)
}

/// Makes a change the user can undo: runs `apply()` now and records
/// `revert` under `title` in the front window's undo history (⌘Z), or in
/// `window`'s (one per document window).
#[pyfunction]
#[pyo3(signature = (title, apply, revert, *, window=None))]
fn undoable(title: &str, apply: Py<PyAny>, revert: Py<PyAny>, window: Option<PyRef<'_, crate::app::PyWindowRef>>) {
    let apply = move || {
        call0("an undoable change's apply", &apply);
    };
    let revert = move || {
        call0("an undoable change's revert", &revert);
    };
    match window {
        Some(w) => fk::undoable_in(&w.0, title, apply, revert),
        None => fk::undoable(title, apply, revert),
    }
}

/// Sets `signal` to `value` as an undoable change named `title`.
#[pyfunction]
fn set_undoable(title: &str, signal: PyRef<'_, PySignal>, value: Py<PyAny>) {
    let old = signal.s.get_untracked();
    let new = Val(value);
    if old == new {
        return;
    }
    // Through `put`, as `Signal.set`: a document saved in the same action
    // has the new content.
    let (s1, p1) = (signal.s, signal.push.clone());
    let (s2, p2) = (s1, p1.clone());
    fk::undoable(title, move || crate::signal::put(s1, &p1, new.clone()), move || crate::signal::put(s2, &p2, old.clone()));
}

/// Sets the app's appearance: "system", "light" or "dark".
#[pyfunction]
fn set_appearance(appearance: &str) -> PyResult<()> {
    fk::set_appearance(crate::values::appearance(appearance)?);
    Ok(())
}

/// Whether the app currently looks dark.
#[pyfunction]
fn is_dark() -> bool {
    fk::is_dark()
}

/// Opens `url` in the app that handles it; False if none does.
#[pyfunction]
fn open_url(url: &str) -> bool {
    fk::open_url(url)
}

/// Moves `path` to the Trash and returns where it is now.
#[pyfunction]
fn move_to_trash(path: PathBuf) -> PyResult<PathBuf> {
    fk::move_to_trash(&path).map_err(|e| PyValueError::new_err(format!("couldn't move {} to the Trash: {e}", path.display())))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySheetHandle>()?;
    m.add_function(wrap_pyfunction!(alert, m)?)?;
    m.add_function(wrap_pyfunction!(open_panel, m)?)?;
    m.add_function(wrap_pyfunction!(save_panel, m)?)?;
    m.add_function(wrap_pyfunction!(sheet, m)?)?;
    m.add_function(wrap_pyfunction!(stored, m)?)?;
    m.add_function(wrap_pyfunction!(remove_stored, m)?)?;
    m.add_function(wrap_pyfunction!(read_stored, m)?)?;
    m.add_function(wrap_pyfunction!(write_stored, m)?)?;
    m.add_function(wrap_pyfunction!(undoable, m)?)?;
    m.add_function(wrap_pyfunction!(set_undoable, m)?)?;
    m.add_function(wrap_pyfunction!(set_appearance, m)?)?;
    m.add_function(wrap_pyfunction!(is_dark, m)?)?;
    m.add_function(wrap_pyfunction!(open_url, m)?)?;
    m.add_function(wrap_pyfunction!(move_to_trash, m)?)?;
    Ok(())
}
