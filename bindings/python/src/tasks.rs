//! Background work: spawn (with progress), stream (cancellable),
//! resources, later, quit.

use crate::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Runs `work()` on a background thread, then `on_done(result)` on the main
/// thread, where it can set signals.
#[pyfunction]
pub(crate) fn spawn(work: Py<PyAny>, on_done: Py<PyAny>) {
    fk::spawn(
        move || guarded(|| Python::attach(|py| work.call0(py).map_err(|e| describe(py, &e)))),
        move |r| match r {
            Ok(v) => call1("spawn's on_done", &on_done, |py| v.into_bound(py)),
            Err(e) => record("spawn's work", e),
        },
    );
}

pub(crate) enum Item {
    Next(Py<PyAny>),
    Done,
    Failed(String),
}

pub(crate) type Items = std::sync::Arc<std::sync::Mutex<std::sync::mpsc::Receiver<Item>>>;

/// Hands the main thread every item queued so far (waiting for at least
/// one), then waits for more: the generator never waits for the window.
pub(crate) fn deliver(rx: Items, on_item: Py<PyAny>, on_done: Option<Py<PyAny>>, stop: Arc<AtomicBool>) {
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
                if stop.load(Ordering::Relaxed) {
                    // Cancelled: nothing more reaches the window, and on_done
                    // doesn't run. Wait for the generator to wind down.
                    if matches!(item, Item::Next(_)) {
                        continue;
                    }
                    return;
                }
                match item {
                    Item::Next(v) => call1("stream's on_item", &on_item, |py| v.into_bound(py)),
                    Item::Done => {
                        if let Some(f) = &on_done {
                            call0("stream's on_done", f);
                        }
                        return;
                    }
                    Item::Failed(e) => {
                        record("stream's iterable", e);
                        return;
                    }
                }
            }
            deliver(rx, on_item, on_done, stop);
        },
    );
}

/// A running `stream`: `cancel()` stops it.
#[pyclass(name = "Stream", module = "ferrokit", frozen)]
pub(crate) struct PyStream {
    stop: Arc<AtomicBool>,
    over: Arc<AtomicBool>,
}

#[pymethods]
impl PyStream {
    /// Stops the stream: no more items reach `on_item`, `on_done` doesn't
    /// run, and the generator is closed (its `finally` blocks run) once the
    /// item it's computing now is ready. Nothing happens if it's over.
    fn cancel(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Whether `cancel()` was called.
    #[getter]
    fn is_cancelled(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Deprecated: `is_cancelled`.
    #[getter]
    fn cancelled(&self, py: Python<'_>) -> PyResult<bool> {
        deprecated(py, "Stream.cancelled", "Stream.is_cancelled")?;
        Ok(self.is_cancelled())
    }

    /// Whether the generator is done: exhausted, failed or closed after a
    /// cancel.
    #[getter]
    fn is_finished(&self) -> bool {
        self.over.load(Ordering::Relaxed)
    }

    /// Deprecated: `is_finished`.
    #[getter]
    fn finished(&self, py: Python<'_>) -> PyResult<bool> {
        deprecated(py, "Stream.finished", "Stream.is_finished")?;
        Ok(self.is_finished())
    }
}

/// Pulls items from `iterable` on a background thread, one at a time, and
/// calls `on_item(item)` on the main thread for each, then `on_done()`: a
/// model's reply streamed into the window, a long job's progress. Returns a
/// `Stream` whose `cancel()` stops it (a Stop button).
#[pyfunction]
#[pyo3(signature = (iterable, on_item, on_done=None))]
pub(crate) fn stream(py: Python<'_>, iterable: Py<PyAny>, on_item: Py<PyAny>, on_done: Option<Py<PyAny>>) -> PyResult<PyStream> {
    let it = iterable.bind(py).try_iter()?.into_any().unbind();
    let (tx, rx) = std::sync::mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let over = Arc::new(AtomicBool::new(false));
    let (stop2, over2) = (stop.clone(), over.clone());
    std::thread::spawn(move || {
        loop {
            let item = guarded(|| Ok(Python::attach(|py| {
                if stop2.load(Ordering::Relaxed) {
                    // Runs the generator's finally blocks (a model's cleanup).
                    if let Ok(close) = it.bind(py).getattr("close")
                        && let Err(e) = close.call0()
                    {
                        return Item::Failed(describe(py, &e));
                    }
                    return Item::Done;
                }
                match it.bind(py).call_method0("__next__") {
                    Ok(v) => Item::Next(v.unbind()),
                    Err(e) if e.is_instance_of::<pyo3::exceptions::PyStopIteration>(py) => Item::Done,
                    Err(e) => Item::Failed(describe(py, &e)),
                }
            })))
            .unwrap_or_else(Item::Failed);
            let last = !matches!(item, Item::Next(_));
            if last {
                over2.store(true, Ordering::Relaxed);
            }
            if tx.send(item).is_err() || last {
                break;
            }
        }
    });
    deliver(Arc::new(Mutex::new(rx)), on_item, on_done, stop.clone());
    Ok(PyStream { stop, over })
}

/// What `spawn_with_progress`'s work reports how far it is through.
#[pyclass(name = "Reporter", module = "ferrokit", frozen)]
pub(crate) struct PyReporter {
    /// The job's `Reporter`, while its work runs (0 after).
    live: Arc<Mutex<usize>>,
}

#[pymethods]
impl PyReporter {
    /// How far the job is, from 0 to 1 (clamped). Cheap to call often: the
    /// progress signal takes the latest value on the main thread's next
    /// pass. Ignored once the work has returned.
    fn report(&self, fraction: f64) {
        let live = self.live.lock().unwrap();
        if *live != 0 {
            // SAFETY: non-zero only while `spawn_with_progress`'s work runs,
            // which borrows the Reporter for that long; it's zeroed (under
            // this lock) before the work returns.
            unsafe { &*(*live as *const fk::Reporter) }.report(fraction);
        }
    }
}

/// `spawn` for a long job that reports how far it is: `work(reporter)` runs
/// on a background thread and calls `reporter.report(fraction)`; `progress`
/// (a Signal holding None or a float) reads 0.0 at once, the fractions as
/// they come, and None once it's done, just before `on_done(result)` runs.
/// Show it with `fk.progress(progress)`.
#[pyfunction]
pub(crate) fn spawn_with_progress(progress: PyRef<'_, PySignal>, work: Py<PyAny>, on_done: Py<PyAny>) -> PyResult<()> {
    let p = progress.typed::<Option<f64>>()?;
    fk::spawn_with_progress(
        &p,
        move |r| {
            let live = Arc::new(Mutex::new(r as *const fk::Reporter as usize));
            // (A panic too must leave no pointer behind for a Reporter kept.)
            let out = guarded(|| Python::attach(|py| {
                let rep = Py::new(py, PyReporter { live: live.clone() }).map_err(|e| describe(py, &e))?;
                work.call1(py, (rep,)).map_err(|e| describe(py, &e))
            }));
            *live.lock().unwrap() = 0;
            out
        },
        move |r| match r {
            Ok(v) => call1("spawn_with_progress's on_done", &on_done, |py| v.into_bound(py)),
            Err(e) => record("spawn_with_progress's work", e),
        },
    );
    Ok(())
}

/// Tells a resource's load whether its result is still wanted.
#[pyclass(name = "Cancel", module = "ferrokit", frozen)]
pub(crate) struct PyCancel(fk::Cancel);

#[pymethods]
impl PyCancel {
    /// Whether a newer load replaced this one (its result will be dropped):
    /// long work can check and stop early.
    fn is_cancelled(&self) -> bool {
        self.0.is_cancelled()
    }
}

/// A value loaded on a background thread from inputs read on the main
/// thread: `fetch(source(), cancel)` runs again whenever the signals
/// `source` reads change, and a running load is cancelled, so only the
/// newest result is ever shown (search as you type can't show an older
/// query's rows). The last value stays readable while a new one loads.
#[pyclass(unsendable, name = "Resource", module = "ferrokit")]
pub(crate) struct PyResource(fk::Resource<Val>);

#[pymethods]
impl PyResource {
    #[new]
    fn new(source: Py<PyAny>, fetch: Py<PyAny>) -> Self {
        let fetch = Arc::new(fetch);
        PyResource(fk::Resource::new(
            move || {
                Python::attach(|py| match source.call0(py) {
                    Ok(v) => Val(v),
                    Err(e) => {
                        report(py, "a resource's source", &e);
                        Val(py.None())
                    }
                })
            },
            move |input: Val, cancel: &fk::Cancel| -> Result<Val, String> {
                Python::attach(|py| {
                    let c = Py::new(py, PyCancel(cancel.clone())).map_err(|e| e.to_string())?;
                    match fetch.call1(py, (input.0.clone_ref(py), c)) {
                        Ok(v) => Ok(Val(v)),
                        // The error's text, as Rust shows an error's Display.
                        Err(e) => Err(e.value(py).str().map(|s| s.to_string()).unwrap_or_else(|_| e.to_string())),
                    }
                })
            },
        ))
    }

    /// The latest loaded value (kept while a newer load runs), subscribing
    /// the view or effect computing now; None until the first load succeeds.
    fn get(&self, py: Python<'_>) -> Py<PyAny> {
        self.0.with(|v| v.map_or_else(|| py.None(), |v| v.0.clone_ref(py)))
    }

    /// The latest value, without subscribing.
    fn peek(&self, py: Python<'_>) -> Py<PyAny> {
        fk::untrack(|| self.get(py))
    }

    /// Whether a load is running (subscribing).
    fn is_loading(&self) -> bool {
        self.0.loading()
    }

    /// Deprecated: `is_loading()`.
    fn loading(&self, py: Python<'_>) -> PyResult<bool> {
        deprecated(py, "Resource.loading()", "Resource.is_loading()")?;
        Ok(self.is_loading())
    }

    /// The latest finished load's error text, if it failed.
    fn error(&self) -> Option<String> {
        self.0.error()
    }

    /// Loads again with the same inputs (the running load is cancelled).
    fn refetch(&self) {
        self.0.refetch();
    }
}

/// Reports a failure from Python code Ferrokit runs (an asyncio task):
/// printed, kept for checks and passed to `App(on_error=...)`.
#[pyfunction]
fn _record_failure(place: &str, message: String) {
    record(place, message);
}

/// Runs `f` on a later pass of the main run loop.
#[pyfunction]
pub(crate) fn later(f: Py<PyAny>) {
    let f = RefCell::new(Some(f));
    fk::later(move || {
        if let Some(f) = f.borrow_mut().take() {
            call0("later", &f);
        }
    });
}

/// Ends the app.
#[pyfunction]
pub(crate) fn quit() {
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

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(spawn, m)?)?;
    m.add_function(wrap_pyfunction!(stream, m)?)?;
    m.add_function(wrap_pyfunction!(spawn_with_progress, m)?)?;
    m.add_function(wrap_pyfunction!(_record_failure, m)?)?;
    m.add_class::<PyStream>()?;
    m.add_class::<PyReporter>()?;
    m.add_class::<PyCancel>()?;
    m.add_class::<PyResource>()?;
    m.add_function(wrap_pyfunction!(later, m)?)?;
    m.add_function(wrap_pyfunction!(quit, m)?)?;
    Ok(())
}
