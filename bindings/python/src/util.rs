//! Shared helpers: kept effects, timings, calling Python safely.

use crate::prelude::*;

thread_local! {
    /// Effects no view owns (bridges, reactive tables), each while what it
    /// serves lives ([`keep_while`]); and the length to look for ended ones at.
    static KEEP: RefCell<(Vec<Kept>, usize)> = const { RefCell::new((Vec::new(), 64)) };
    pub(crate) static TIMING: RefCell<Vec<(String, f64)>> = const { RefCell::new(Vec::new()) };
    /// Failures so far (the last 100): (where, what), for checks.
    pub(crate) static FAILURES: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    /// `App(on_error=...)`.
    pub(crate) static ON_ERROR: RefCell<Option<Py<PyAny>>> = const { RefCell::new(None) };
}

/// A Python exception as Python prints it: the traceback, then the error.
pub(crate) fn describe(py: Python<'_>, e: &PyErr) -> String {
    let formatted = py
        .import("traceback")
        // Type, value and traceback: before 3.12 PyO3 keeps the traceback
        // beside the exception, not on it.
        .and_then(|tb| tb.call_method1("format_exception", (e.get_type(py), e.value(py), e.traceback(py))))
        .and_then(|lines| lines.extract::<Vec<String>>());
    match formatted {
        Ok(lines) => lines.concat().trim_end().to_string(),
        Err(_) => e.to_string(),
    }
}

/// Reports a failure where Ferrokit called into the app: printed, kept for
/// checks (`ferrokit.testing.failures()`) and passed to
/// `App(on_error=...)`. The app goes on, as Ferrokit does for a panic.
pub(crate) fn record(place: &str, message: String) {
    eprintln!("ferrokit: a failure in {place} (the app goes on):\n{message}");
    FAILURES.with(|f| {
        let mut f = f.borrow_mut();
        if f.len() >= 100 {
            f.remove(0);
        }
        f.push((place.to_string(), message.clone()));
    });
    let hook = ON_ERROR.with(|h| h.borrow().as_ref().map(|h| Python::attach(|py| h.clone_ref(py))));
    if let Some(hook) = hook {
        Python::attach(|py| {
            // A hook that fails itself is only printed.
            if let Err(e) = hook.call1(py, (place, &message)) {
                eprintln!("ferrokit: the on_error hook failed:\n{}", describe(py, &e));
            }
        });
    }
}

/// [`record`] for a Python exception.
pub(crate) fn report(py: Python<'_>, place: &str, e: &PyErr) {
    let message = describe(py, e);
    record(place, message);
}

struct Kept {
    /// Held: an effect stops when it's dropped.
    _effect: fk::Effect,
    alive: Box<dyn Fn() -> bool>,
}

/// Keeps `effect` running while `alive()`: a table in a closed window, or a
/// signal a view owned, takes its effect with it (looked for as more are
/// kept, so what's held stays in proportion to what's alive).
pub(crate) fn keep_while(effect: fk::Effect, alive: impl Fn() -> bool + 'static) {
    let ended: Vec<Kept> = KEEP.with(|k| {
        let (kept, limit) = &mut *k.borrow_mut();
        kept.push(Kept { _effect: effect, alive: Box::new(alive) });
        if kept.len() < *limit {
            return Vec::new();
        }
        let (alive, ended) = std::mem::take(kept).into_iter().partition(|e| (e.alive)());
        *kept = alive;
        *limit = (kept.len() * 2).max(64);
        ended
    });
    // Outside the borrow: freeing Python objects can run Python code.
    drop(ended);
}

/// How many effects are kept (for checks).
pub(crate) fn kept() -> usize {
    KEEP.with(|k| k.borrow().0.len())
}

/// `a == b`, with a value unequal to itself (NaN) the same as another such:
/// two signals kept equal would otherwise set each other forever.
#[allow(clippy::eq_op)]
pub(crate) fn same<T: PartialEq>(a: &T, b: &T) -> bool {
    a == b || (a != a && b != b)
}

/// Runs `f` on a background thread, a panic as an error: Python code that
/// reaches a main-thread object there (a Signal, a View) panics in PyO3, and
/// the work would otherwise end without a word to the app.
pub(crate) fn guarded<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|p| {
        let text = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()));
        Err(text.unwrap_or_else(|| "a panic".into()))
    })
}

/// The items of the iterable `v`; one that fails part-way is reported under
/// `place`, and gives what came before.
pub(crate) fn items<'py>(place: &str, v: &Bound<'py, PyAny>) -> Vec<Bound<'py, PyAny>> {
    let mut out = Vec::new();
    match v.try_iter() {
        Err(e) => report(v.py(), place, &e),
        Ok(iter) => {
            for item in iter {
                match item {
                    Ok(i) => out.push(i),
                    Err(e) => {
                        report(v.py(), place, &e);
                        break;
                    }
                }
            }
        }
    }
    out
}

pub(crate) fn timing(name: &str, ms: f64) {
    TIMING.with(|t| t.borrow_mut().push((name.to_string(), ms)));
}

/// Calls a Python callable from `place` ("a button's action"); an
/// exception is [reported](report) and gives `None`, so one failing
/// callback doesn't stop the app.
pub(crate) fn call0(place: &str, f: &Py<PyAny>) -> Option<Py<PyAny>> {
    Python::attach(|py| match f.call0(py) {
        Ok(v) => Some(v),
        Err(e) => {
            report(py, place, &e);
            None
        }
    })
}

/// [`call0`] with one argument.
pub(crate) fn call1(place: &str, f: &Py<PyAny>, arg: impl for<'py> FnOnce(Python<'py>) -> Bound<'py, PyAny>) {
    Python::attach(|py| {
        let a = arg(py);
        if let Err(e) = f.call1(py, (a,)) {
            report(py, place, &e);
        }
    })
}

pub(crate) fn py_str(v: &Py<PyAny>) -> String {
    Python::attach(|py| v.bind(py).str().map(|s| s.to_string()).unwrap_or_default())
}

/// Warns that `old` is deprecated in favour of `new` (a `DeprecationWarning`
/// pointing at the caller). The deprecated names go in 0.1.0b1.
pub(crate) fn deprecated(py: Python<'_>, old: &str, new: &str) -> PyResult<()> {
    let msg = std::ffi::CString::new(format!("{old} is deprecated: use {new} (it goes in ferrokit 0.1.0b1)"))
        .expect("no NUL in a name");
    PyErr::warn(py, &py.get_type::<pyo3::exceptions::PyDeprecationWarning>(), &msg, 1)
}
