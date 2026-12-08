//! Signals, computed values and batches: Python values in Ferrokit's reactive graph.

use crate::prelude::*;

/// A Python value held by a Ferrokit signal.
pub(crate) struct Val(pub(crate) Py<PyAny>);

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
pub(crate) struct PySignal {
    pub(crate) s: fk::Signal<Val>,
    /// Bridges to typed signals (a text field's String), made once.
    pub(crate) text: RefCell<Option<fk::Signal<String>>>,
    pub(crate) rows: RefCell<Option<fk::Signal<Vec<usize>>>>,
}

#[pymethods]
impl PySignal {
    #[new]
    pub(crate) fn new(value: Py<PyAny>) -> Self {
        PySignal { s: fk::Signal::new(Val(value)), text: RefCell::new(None), rows: RefCell::new(None) }
    }

    /// `Signal[int]`: for type annotations (evaluated at runtime before
    /// Python 3.14) and `Signal[int](0)`.
    #[classmethod]
    pub(crate) fn __class_getitem__<'py>(cls: &Bound<'py, pyo3::types::PyType>, item: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = cls.py();
        py.import("types")?.getattr("GenericAlias")?.call1((cls, item))
    }

    /// The value (subscribing the view or effect computing now).
    pub(crate) fn get(&self, py: Python<'_>) -> Py<PyAny> {
        self.s.with(|v| v.0.clone_ref(py))
    }

    /// Sets the value; views reading it update.
    pub(crate) fn set(&self, value: Py<PyAny>) {
        self.s.set(Val(value));
    }

    /// Sets it to `f(value)`.
    pub(crate) fn update(&self, py: Python<'_>, f: Py<PyAny>) -> PyResult<()> {
        let old = self.s.with_untracked(|v| v.0.clone_ref(py));
        let new = f.call1(py, (old,))?;
        self.s.set(Val(new));
        Ok(())
    }

    pub(crate) fn __repr__(&self, py: Python<'_>) -> String {
        let v = self.s.with_untracked(|v| v.0.clone_ref(py));
        format!("Signal({})", v.bind(py).repr().map(|r| r.to_string()).unwrap_or_default())
    }
}

/// A value computed from signals, once per change, however many views read
/// it: `rows = computed(lambda: df.filter(...))`, then `rows.get()`.
#[pyclass(unsendable, name = "Computed", module = "ferrokit")]
pub(crate) struct PyComputed {
    pub(crate) m: fk::Memo<Val>,
}

#[pymethods]
impl PyComputed {
    /// `Signal[int]`: for type annotations (evaluated at runtime before
    /// Python 3.14) and `Signal[int](0)`.
    #[classmethod]
    pub(crate) fn __class_getitem__<'py>(cls: &Bound<'py, pyo3::types::PyType>, item: Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = cls.py();
        py.import("types")?.getattr("GenericAlias")?.call1((cls, item))
    }

    /// The value (subscribing the view or effect computing now).
    pub(crate) fn get(&self, py: Python<'_>) -> Py<PyAny> {
        self.m.get().0.clone_ref(py)
    }

    /// Calling it is the same as `get()`, so it can be passed where a
    /// function is expected (`table(rows)`).
    pub(crate) fn __call__(&self, py: Python<'_>) -> Py<PyAny> {
        self.get(py)
    }
}

#[pyfunction]
pub(crate) fn computed(f: Py<PyAny>) -> PyComputed {
    PyComputed {
        m: fk::Memo::new(move || {
            Python::attach(|py| match f.call0(py) {
                Ok(v) => Val(v),
                Err(e) => {
                    report(py, "a computed value", &e);
                    Val(py.None())
                }
            })
        }),
    }
}

impl PySignal {
    /// A `Signal<String>` kept equal to this one, both ways.
    pub(crate) fn as_text(&self) -> fk::Signal<String> {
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
    pub(crate) fn as_rows(&self) -> fk::Signal<Vec<usize>> {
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
pub(crate) fn batch(py: Python<'_>, f: Py<PyAny>) -> PyResult<Py<PyAny>> {
    fk::batch(|| f.call0(py))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySignal>()?;
    m.add_class::<PyComputed>()?;
    m.add_function(wrap_pyfunction!(computed, m)?)?;
    m.add_function(wrap_pyfunction!(batch, m)?)?;
    Ok(())
}
