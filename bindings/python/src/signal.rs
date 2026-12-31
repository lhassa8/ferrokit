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
    /// Typed signals kept equal to this one (a checkbox's bool), made once
    /// per type (`values::PySignal::typed`).
    pub(crate) bridges: crate::values::Bridges,
    /// For a signal of Ferrokit's own ([`wrap`](Self::wrap): a document's
    /// content), gives it this one's value now.
    pub(crate) push: Option<Rc<dyn Fn()>>,
}

#[pymethods]
impl PySignal {
    #[new]
    pub(crate) fn new(value: Py<PyAny>) -> Self {
        PySignal::from_val(Val(value))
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

    /// The value, without subscribing: an effect or view reading it this
    /// way doesn't re-run when it changes.
    pub(crate) fn peek(&self, py: Python<'_>) -> Py<PyAny> {
        self.s.with_untracked(|v| v.0.clone_ref(py))
    }

    /// Sets the value; views reading it update.
    pub(crate) fn set(&self, value: Py<PyAny>) {
        self.put(Val(value));
    }

    /// Sets it to `f(value)`.
    pub(crate) fn update(&self, py: Python<'_>, f: Py<PyAny>) -> PyResult<()> {
        let old = self.s.with_untracked(|v| v.0.clone_ref(py));
        let new = f.call1(py, (old,))?;
        self.put(Val(new));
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

    /// The value, without subscribing (see `Signal.peek`).
    pub(crate) fn peek(&self, py: Python<'_>) -> Py<PyAny> {
        fk::untrack(|| self.m.get().0.clone_ref(py))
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
    pub(crate) fn from_val(v: Val) -> Self {
        PySignal { s: fk::Signal::new(v), bridges: Default::default(), push: None }
    }

    /// Sets the value, and Ferrokit's own signal with it. (Their link is an
    /// effect, which inside a batch runs at its end: too late for an action
    /// that sets a document's content and saves it.)
    fn put(&self, v: Val) {
        put(self.s, &self.push, v);
    }
}

/// [`PySignal::put`], for a signal's parts (an undoable change keeps them).
pub(crate) fn put(s: fk::Signal<Val>, push: &Option<Rc<dyn Fn()>>, v: Val) {
    fk::batch(|| {
        s.set(v);
        if let Some(push) = push {
            push();
        }
    });
}

/// Runs `f`; signals set inside update the views once, at the end.
#[pyfunction]
pub(crate) fn batch(py: Python<'_>, f: Py<PyAny>) -> PyResult<Py<PyAny>> {
    fk::batch(|| f.call0(py))
}

/// Runs `f` without subscribing to the signals it reads: the effect or
/// view running it doesn't re-run when they change.
#[pyfunction]
pub(crate) fn untrack(py: Python<'_>, f: Py<PyAny>) -> PyResult<Py<PyAny>> {
    fk::untrack(|| f.call0(py))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PySignal>()?;
    m.add_class::<PyComputed>()?;
    m.add_function(wrap_pyfunction!(computed, m)?)?;
    m.add_function(wrap_pyfunction!(batch, m)?)?;
    m.add_function(wrap_pyfunction!(untrack, m)?)?;
    Ok(())
}
