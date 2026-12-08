//! The app and its windows.

use crate::prelude::*;

/// A window to open when the app starts.
#[pyclass(unsendable, name = "Window", module = "ferrokit")]
pub(crate) struct PyWindow {
    pub(crate) w: Option<fk::Window>,
}

impl PyWindow {
    pub(crate) fn map(&mut self, f: impl FnOnce(fk::Window) -> fk::Window) -> PyResult<PyWindow> {
        let w = self.w.take().ok_or_else(|| PyRuntimeError::new_err("this window was already used"))?;
        Ok(PyWindow { w: Some(f(w)) })
    }
}

#[pymethods]
impl PyWindow {
    #[new]
    #[pyo3(signature = (title, size=None, view=None))]
    pub(crate) fn new(title: &str, size: Option<(f64, f64)>, view: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let mut w = fk::Window::new(title);
        if let Some((width, height)) = size {
            w = w.size(width, height);
        }
        if let Some(v) = view {
            w = w.view(take_view(v)?);
        }
        Ok(PyWindow { w: Some(w) })
    }
    /// The window's content.
    pub(crate) fn view(&mut self, view: &Bound<'_, PyAny>) -> PyResult<PyWindow> {
        let v = take_view(view)?;
        self.map(|w| w.view(v))
    }
    /// A sidebar beside the content, as in Mail and the Finder.
    pub(crate) fn sidebar(&mut self, view: &Bound<'_, PyAny>) -> PyResult<PyWindow> {
        let v = take_view(view)?;
        self.map(|w| w.sidebar(v))
    }
    /// A search field in the toolbar, bound to `query`.
    pub(crate) fn toolbar_search(&mut self, query: PyRef<'_, PySignal>) -> PyResult<PyWindow> {
        let q = query.as_text();
        self.map(|w| w.toolbar(vec![fk::toolbar_space(), fk::toolbar_search("search", &q)]))
    }
}

/// The app: its name and windows. `run()` shows them and returns when the
/// app quits.
#[pyclass(unsendable, name = "App", module = "ferrokit")]
pub(crate) struct PyApp {
    pub(crate) name: String,
    pub(crate) windows: Vec<fk::Window>,
}

pub(crate) struct AssertSend<T>(pub(crate) T);
// SAFETY: only moved into `detach`'s closure, which runs on this same
// thread (the main thread) before `detach` returns.
unsafe impl<T> Send for AssertSend<T> {}

#[pymethods]
impl PyApp {
    #[new]
    #[pyo3(signature = (name, on_error=None))]
    pub(crate) fn new(name: String, on_error: Option<Py<PyAny>>) -> Self {
        ON_ERROR.with(|h| *h.borrow_mut() = on_error);
        PyApp { name, windows: Vec::new() }
    }
    /// Adds a window to open at launch.
    pub(crate) fn window<'py>(mut slf: PyRefMut<'py, Self>, window: &Bound<'py, PyAny>) -> PyResult<PyRefMut<'py, Self>> {
        let w = window.extract::<PyRefMut<'_, PyWindow>>()?.w.take().ok_or_else(|| PyRuntimeError::new_err("this window was already used"))?;
        slf.windows.push(w);
        Ok(slf)
    }
    /// Shows the windows and runs until the app quits. `on_launch()` runs
    /// once they're on screen.
    #[pyo3(signature = (on_launch=None))]
    pub(crate) fn run(&mut self, py: Python<'_>, on_launch: Option<Py<PyAny>>) -> PyResult<()> {
        // Ferrokit's own failures (an Objective-C exception, a panic) reach
        // the same place as Python's.
        let mut app = fk::App::new(&self.name).on_error(|f| record(f.place, f.message.clone()));
        for w in self.windows.drain(..) {
            app = app.window(w);
        }
        let started = Instant::now();
        let on_launch = RefCell::new(on_launch);
        app = app.on_launch(move || {
            let f = on_launch.borrow_mut().take();
            let f = RefCell::new(f);
            fk::later(move || {
                timing("run() to first idle pass", started.elapsed().as_secs_f64() * 1e3);
                if let Some(f) = f.borrow_mut().take() {
                    call0("on_launch", &f);
                }
            });
        });
        let app = AssertSend(app);
        // The run loop runs without the GIL; callbacks take it back.
        py.detach(move || {
            let app = app;
            app.0.run();
        });
        Ok(())
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyWindow>()?;
    m.add_class::<PyApp>()?;
    Ok(())
}
