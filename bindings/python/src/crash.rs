//! Crash reports: `App.crash_reports`, `CrashReport`, and what the Python
//! side (`ferrokit._crash`) needs to write reports in the framework's format.

use std::time::UNIX_EPOCH;

use pyo3::exceptions::PyOSError;

use crate::prelude::*;

/// A report of a crash in an earlier run (see `App.crash_reports`).
#[pyclass(unsendable, name = "CrashReport", module = "ferrokit")]
pub(crate) struct PyCrashReport(pub(crate) fk::CrashReport);

#[pymethods]
impl PyCrashReport {
    /// The report's file.
    #[getter]
    fn path(&self) -> String {
        self.0.path.to_string_lossy().into_owned()
    }
    /// What it says: the app and its version, macOS, when, the thread, the
    /// exception or panic and where, and the traceback.
    #[getter]
    fn text(&self) -> String {
        self.0.text.clone()
    }
    /// When the app crashed, in seconds since 1970 (`datetime.fromtimestamp`).
    #[getter]
    fn when(&self) -> Option<f64> {
        self.0.when.and_then(|w| w.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs_f64())
    }
    /// Moves the report to the `Sent` folder beside it, so it isn't handed
    /// to the app again: call it once it's sent (or the user declined).
    fn mark_sent(&self) -> PyResult<()> {
        self.0.mark_sent().map_err(|e| PyOSError::new_err(e.to_string()))
    }
    fn __repr__(&self) -> String {
        format!("<CrashReport {:?}>", self.0.path.file_name().unwrap_or_default())
    }
}

/// The app, its version, macOS, Ferrokit and Python, as the framework's
/// reports begin (`ferrokit._crash` writes Python's in the same form).
pub(crate) fn header(py: Python<'_>, name: &str) -> PyResult<String> {
    use objc2_foundation::{NSBundle, NSProcessInfo, NSString};
    let info = NSBundle::mainBundle().infoDictionary();
    let get = |key: &str| {
        info.as_ref().and_then(|i| i.objectForKey(&NSString::from_str(key))).and_then(|v| v.downcast::<NSString>().ok()).map(|s| s.to_string())
    };
    let version = match (get("CFBundleShortVersionString"), get("CFBundleVersion")) {
        (Some(v), Some(b)) if v != b => format!("{v} ({b})"),
        (Some(v), _) => v,
        _ => "(not bundled)".to_string(),
    };
    let id = get("CFBundleIdentifier").map_or_else(String::new, |id| format!(" ({id})"));
    let macos = NSProcessInfo::processInfo().operatingSystemVersionString().to_string();
    let python: String = py.import("sys")?.getattr("version")?.extract()?;
    let python = python.split_whitespace().next().unwrap_or_default().to_string();
    Ok(format!("App: {name} {version}{id}\nmacOS: {macos}\nFerrokit: {}\nPython: {python}\n", env!("CARGO_PKG_VERSION")))
}

static FAULT_LOG: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

unsafe extern "C" {
    fn atexit(f: extern "C" fn()) -> std::ffi::c_int;
}

extern "C" fn remove_fault_log() {
    if let Ok(mut log) = FAULT_LOG.lock()
        && let Some(path) = log.take()
    {
        let _ = std::fs::remove_file(path);
    }
}

/// Removes `path` (this run's `faulthandler` log) when the process exits
/// normally: AppKit's terminate ends the app with C's `exit`, which skips
/// Python's `atexit`.
#[pyfunction]
fn _remove_at_exit(path: std::path::PathBuf) {
    let first = FAULT_LOG.lock().map(|mut log| log.replace(path).is_none()).unwrap_or(false);
    if first {
        // SAFETY: registers a plain function with no captured state.
        unsafe { atexit(remove_fault_log) };
    }
}

/// The reports in `folder` not yet marked sent, oldest first: what
/// `App.crash_reports` hands the app at launch.
#[pyfunction]
fn _pending_crash_reports(folder: &str) -> Vec<PyCrashReport> {
    fk::testing::pending_crash_reports(std::path::Path::new(folder)).into_iter().map(PyCrashReport).collect()
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyCrashReport>()?;
    m.add_function(wrap_pyfunction!(_pending_crash_reports, m)?)?;
    m.add_function(wrap_pyfunction!(_remove_at_exit, m)?)?;
    Ok(())
}
