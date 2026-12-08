//! Any `NSView` as a view (`native`): one PyObjC made, or one at an
//! address (from ctypes, another binding).

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::NSView;
use pyo3::exceptions::{PyTypeError, PyValueError};

use crate::prelude::*;

/// The `NSView` that `obj` stands for: PyObjC's objects give their address
/// through `__c_void_p__()`; an int is taken as the address itself.
fn ns_view(obj: &Bound<'_, PyAny>) -> PyResult<Retained<NSView>> {
    let addr: usize = if obj.hasattr("__c_void_p__")? {
        obj.call_method0("__c_void_p__")?.getattr("value")?.extract::<Option<usize>>()?.unwrap_or(0)
    } else {
        obj.extract::<usize>().map_err(|_| PyTypeError::new_err("native's make must return an NSView: a PyObjC one, or its address as an int"))?
    };
    if addr == 0 {
        return Err(PyValueError::new_err("native's make returned a null view"));
    }
    // SAFETY: `make` promises a live Objective-C object at `addr` (PyObjC's
    // own objects are); it's retained here, so it lives as long as the view.
    let any = unsafe { Retained::<AnyObject>::retain(addr as *mut AnyObject) }.ok_or_else(|| PyValueError::new_err("native's make returned a null view"))?;
    any.downcast::<NSView>().map_err(|_| PyTypeError::new_err("native's make returned an object that isn't an NSView"))
}

/// The Python object `make` returned, while the view lives.
type Held = Rc<RefCell<Option<Py<PyAny>>>>;

fn with_held<R>(held: &Held, place: &'static str, f: impl FnOnce(Python<'_>, &Py<PyAny>) -> PyResult<R>) -> Option<R> {
    let o = held.borrow().as_ref().map(|o| Python::attach(|py| o.clone_ref(py)))?;
    Python::attach(|py| f(py, &o).map_err(|e| report(py, place, &e)).ok())
}

/// Wraps an `NSView` Ferrokit doesn't have (a PyObjC `MKMapView`, an
/// `NSView` subclass of the app's own): `make()` builds it, once, when the
/// view is built, and returns it (or its address as an int). Options:
/// - `update(view)`: changes it in place, again whenever a signal it read
///   changes; the view is then measured and redrawn;
/// - `measure(view)`: its ideal (width, height); without it, its Auto
///   Layout size;
/// - `flexible`: (across, down) whether it stretches; both by default;
/// - `on_remove(view)`: once it has left its window.
///
/// `view` is what `make` returned. An address must be of a live `NSView`.
#[pyfunction]
#[pyo3(signature = (make, *, update=None, measure=None, flexible=(true, true), on_remove=None))]
fn native(make: Py<PyAny>, update: Option<Py<PyAny>>, measure: Option<Py<PyAny>>, flexible: (bool, bool), on_remove: Option<Py<PyAny>>) -> PyView {
    let held: Held = Rc::default();
    let h = held.clone();
    let mut v = fk::native(move |mtm| {
        Python::attach(|py| match make.call0(py).and_then(|o| {
            let view = ns_view(o.bind(py))?;
            *h.borrow_mut() = Some(o);
            Ok(view)
        }) {
            Ok(view) => view,
            Err(e) => {
                report(py, "native's make", &e);
                NSView::new(mtm)
            }
        })
    });
    if let Some(f) = update {
        let h = held.clone();
        v = v.update(move |_| {
            with_held(&h, "native's update", |py, o| f.call1(py, (o.clone_ref(py),)).map(drop));
        });
    }
    if let Some(f) = measure {
        let h = held.clone();
        v = v.measure(move |_| {
            with_held(&h, "native's measure", |py, o| f.call1(py, (o.clone_ref(py),))?.extract::<(f64, f64)>(py))
                .map_or(fk::Size::default(), |(w, h)| fk::Size { w, h })
        });
    }
    v = v.flexible(flexible.0, flexible.1).on_remove(move |_| {
        if let Some(f) = on_remove {
            with_held(&held, "native's on_remove", |py, o| f.call1(py, (o.clone_ref(py),)).map(drop));
        }
        // Lets go of PyObjC's object.
        if let Some(o) = held.borrow_mut().take() {
            Python::attach(|_| drop(o));
        }
    });
    PyView::new(v)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(native, m)?)
}
