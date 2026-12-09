//! Updates through Sparkle (`ferrokit.updates`, a Python module over these
//! underscore functions): Ferrokit starts Sparkle's updater by itself when
//! the bundle holds Sparkle.framework and names a feed (`ferrokit bundle`
//! with `[tool.ferrokit.updates]`).

use crate::prelude::*;
use fk::updates;

#[pyfunction]
fn _updates_available() -> bool {
    updates::available()
}

#[pyfunction]
fn _updates_check() {
    updates::check();
}

#[pyfunction]
fn _updates_check_in_background() {
    updates::check_in_background();
}

#[pyfunction]
fn _updates_can_check() -> bool {
    updates::can_check()
}

#[pyfunction]
fn _updates_automatic_checks() -> bool {
    updates::automatic_checks()
}

#[pyfunction]
fn _updates_set_automatic_checks(on: bool) {
    updates::set_automatic_checks(on);
}

#[pyfunction]
fn _updates_automatic_downloads() -> bool {
    updates::automatic_downloads()
}

#[pyfunction]
fn _updates_set_automatic_downloads(on: bool) {
    updates::set_automatic_downloads(on);
}

/// Seconds since 1970 of Sparkle's last check, or None.
#[pyfunction]
fn _updates_last_check() -> Option<f64> {
    updates::last_check().map(|t| t.duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()))
}

/// `f(kind, text)` for each event: ("found", version), ("up_to_date", ""),
/// ("ready_on_quit", version), ("failed", message).
#[pyfunction]
fn _updates_on_event(f: Py<PyAny>) {
    updates::on_event(move |event| {
        let (kind, text) = match event {
            fk::UpdateEvent::Found { version } => ("found", version.clone()),
            fk::UpdateEvent::UpToDate => ("up_to_date", String::new()),
            fk::UpdateEvent::ReadyOnQuit { version } => ("ready_on_quit", version.clone()),
            fk::UpdateEvent::Failed { message } => ("failed", message.clone()),
            other => ("other", format!("{other:?}")),
        };
        Python::attach(|py| {
            if let Err(e) = f.call1(py, (kind, text)) {
                report(py, "an update event's handler", &e);
            }
        });
    });
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_updates_available, m)?)?;
    m.add_function(wrap_pyfunction!(_updates_check, m)?)?;
    m.add_function(wrap_pyfunction!(_updates_check_in_background, m)?)?;
    m.add_function(wrap_pyfunction!(_updates_can_check, m)?)?;
    m.add_function(wrap_pyfunction!(_updates_automatic_checks, m)?)?;
    m.add_function(wrap_pyfunction!(_updates_set_automatic_checks, m)?)?;
    m.add_function(wrap_pyfunction!(_updates_automatic_downloads, m)?)?;
    m.add_function(wrap_pyfunction!(_updates_set_automatic_downloads, m)?)?;
    m.add_function(wrap_pyfunction!(_updates_last_check, m)?)?;
    m.add_function(wrap_pyfunction!(_updates_on_event, m)?)?;
    Ok(())
}
