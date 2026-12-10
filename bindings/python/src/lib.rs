//! Ferrokit for Python: the native module (`ferrokit._ferrokit`). Not published.
//!
//! Python describes the interface and handles events; Ferrokit (0.17's
//! public API, unchanged) builds and updates the AppKit views. Tables read
//! their cells from Arrow memory in Rust: Python isn't called per cell.

mod app;
mod charts;
mod checks;
mod controls;
mod crash;
mod data;
mod dialogs;
mod documents;
mod form;
mod l10n;
mod measure;
mod menus;
mod native;
mod probes6;
mod signal;
mod table;
mod tasks;
mod text;
mod updates;
mod util;
mod values;
mod views;
mod visual;
mod widgets;

/// What every module uses.
mod prelude {
    #[allow(unused_imports)]
    pub(crate) use std::cell::RefCell;
    #[allow(unused_imports)]
    pub(crate) use std::rc::Rc;
    #[allow(unused_imports)]
    pub(crate) use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    #[allow(unused_imports)]
    pub(crate) use arrow_array::cast::AsArray;
    #[allow(unused_imports)]
    pub(crate) use arrow_array::types::{Float64Type, TimestampMillisecondType};
    #[allow(unused_imports)]
    pub(crate) use arrow_array::{Array, ArrayRef, RecordBatch};
    #[allow(unused_imports)]
    pub(crate) use arrow_schema::{DataType, TimeUnit};
    #[allow(unused_imports)]
    pub(crate) use ferrokit as fk;
    #[allow(unused_imports)]
    pub(crate) use fk::ViewExt;
    #[allow(unused_imports)]
    pub(crate) use pyo3::exceptions::PyRuntimeError;
    #[allow(unused_imports)]
    pub(crate) use pyo3::prelude::*;
    #[allow(unused_imports)]
    pub(crate) use pyo3::types::{PyDict, PyList, PyString, PyTuple};
    #[allow(unused_imports)]
    pub(crate) use pyo3_arrow::PyTable;
    #[allow(unused_imports)]
    pub(crate) use crate::{app::*, controls::*, menus::*, signal::*, table::*, tasks::*, util::*, values::*, views::*};
}

use pyo3::prelude::*;

#[pymodule]
fn _ferrokit(m: &Bound<'_, PyModule>) -> PyResult<()> {
    signal::register(m)?;
    views::register(m)?;
    controls::register(m)?;
    menus::register(m)?;
    form::register(m)?;
    data::register(m)?;
    charts::register(m)?;
    dialogs::register(m)?;
    documents::register(m)?;
    checks::register(m)?;
    probes6::register(m)?;
    table::register(m)?;
    tasks::register(m)?;
    text::register(m)?;
    visual::register(m)?;
    widgets::register(m)?;
    native::register(m)?;
    app::register(m)?;
    measure::register(m)?;
    updates::register(m)?;
    crash::register(m)?;
    l10n::register(m)?;
    Ok(())
}
