//! Measurement hooks for the self-checks (underscore names, not public API).

use crate::prelude::*;

/// Timings the binding recorded (milliseconds), oldest first.
#[pyfunction]
pub(crate) fn _timings() -> Vec<(String, f64)> {
    TIMING.with(|t| t.borrow().clone())
}

/// Saves each window's image as a PNG in `dir`.
#[pyfunction]
pub(crate) fn _snapshot(dir: &str) {
    fk::testing::snapshot_windows(dir);
}

/// The process's memory footprint, in MB.
#[pyfunction]
pub(crate) fn _footprint_mb() -> f64 {
    fk::testing::footprint_mb()
}

/// Scrolls the first window's first `fk.table` table through `rows` rows in `jumps` jumps,
/// drawing each: (total ms, worst ms), as native_csv's check does.
#[pyfunction]
pub(crate) fn _scroll_bench(rows: isize, jumps: isize) -> PyResult<(f64, f64)> {
    use objc2_app_kit::{NSTableView, NSView};
    pub(crate) fn find(v: &NSView) -> Option<objc2::rc::Retained<NSTableView>> {
        for s in v.subviews().iter() {
            if let Ok(t) = s.clone().downcast::<NSTableView>()
                && crate::table::model_for(&*t as *const NSTableView as usize).is_some()
            {
                return Some(t);
            }
            if let Some(t) = find(&s) {
                return Some(t);
            }
        }
        None
    }
    let w = fk::windows().into_iter().next().ok_or_else(|| PyRuntimeError::new_err("no window"))?;
    let content = w.ns().contentView().ok_or_else(|| PyRuntimeError::new_err("no content"))?;
    let tv = find(&content).ok_or_else(|| PyRuntimeError::new_err("no fk.table in the first window"))?;
    let (t, mut worst) = (Instant::now(), 0.0f64);
    let step = (rows / jumps).max(1);
    let mut row = 0;
    while row < rows {
        let s = Instant::now();
        tv.scrollRowToVisible(row);
        tv.displayIfNeeded();
        worst = worst.max(s.elapsed().as_secs_f64() * 1e3);
        row += step;
    }
    Ok((t.elapsed().as_secs_f64() * 1e3, worst))
}

/// The failures reported so far: (where, what), oldest first.
#[pyfunction]
pub(crate) fn _failures() -> Vec<(String, String)> {
    FAILURES.with(|f| f.borrow().clone())
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_snapshot, m)?)?;
    m.add_function(wrap_pyfunction!(_timings, m)?)?;
    m.add_function(wrap_pyfunction!(_footprint_mb, m)?)?;
    m.add_function(wrap_pyfunction!(_scroll_bench, m)?)?;
    m.add_function(wrap_pyfunction!(_failures, m)?)?;
    Ok(())
}
