//! Background work: spawn, stream, later, quit.

use crate::prelude::*;

/// Runs `work()` on a background thread, then `then(result)` on the main
/// thread, where it can set signals.
#[pyfunction]
pub(crate) fn spawn(work: Py<PyAny>, then: Py<PyAny>) {
    fk::spawn(
        move || Python::attach(|py| work.call0(py).map_err(|e| describe(py, &e))),
        move |r| match r {
            Ok(v) => call1("spawn's then", &then, |py| v.into_bound(py)),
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
pub(crate) fn deliver(rx: Items, on_item: Py<PyAny>, on_done: Option<Py<PyAny>>) {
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
            deliver(rx, on_item, on_done);
        },
    );
}

/// Pulls items from `iterable` on a background thread, one at a time, and
/// calls `on_item(item)` on the main thread for each, then `on_done()`: a
/// model's reply streamed into the window, a long job's progress.
#[pyfunction]
#[pyo3(signature = (iterable, on_item, on_done=None))]
pub(crate) fn stream(py: Python<'_>, iterable: Py<PyAny>, on_item: Py<PyAny>, on_done: Option<Py<PyAny>>) -> PyResult<()> {
    let it = iterable.bind(py).try_iter()?.into_any().unbind();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        loop {
            let item = Python::attach(|py| match it.bind(py).call_method0("__next__") {
                Ok(v) => Item::Next(v.unbind()),
                Err(e) if e.is_instance_of::<pyo3::exceptions::PyStopIteration>(py) => Item::Done,
                Err(e) => Item::Failed(describe(py, &e)),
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
    m.add_function(wrap_pyfunction!(later, m)?)?;
    m.add_function(wrap_pyfunction!(quit, m)?)?;
    Ok(())
}
