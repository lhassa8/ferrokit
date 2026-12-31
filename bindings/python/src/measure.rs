//! Measurement hooks for the self-checks (underscore names, not public API).

use pyo3::exceptions::PyValueError;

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

/// Scrolls an `fk.table` (`index` and `window` as the other table helpers) through `rows` rows in
/// `jumps` jumps, drawing each: (total ms, worst ms), as native_csv's check does.
#[pyfunction]
#[pyo3(signature = (rows, jumps, *, index=0, window=None))]
pub(crate) fn _scroll_bench(rows: isize, jumps: isize, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<(f64, f64)> {
    let w = crate::checks::window(window)?;
    let tv = crate::checks::table_at(&w, index)?;
    if tv.numberOfRows() < rows {
        return Err(PyValueError::new_err(format!(
            "table #{index} in {:?} shows {} rows, fewer than the {rows} to scroll",
            w.title(),
            tv.numberOfRows()
        )));
    }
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
pub(crate) fn _kept_effects() -> usize {
    crate::util::kept()
}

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
    m.add_function(wrap_pyfunction!(_kept_effects, m)?)?;
    Ok(())
}
