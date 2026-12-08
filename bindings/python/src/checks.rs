//! Self-checks from Python (`ferrokit.testing`): controls found by the name
//! VoiceOver reads (a form row's label, a button's title, a field's
//! placeholder), edited, pressed and inspected as a user's input would.

use objc2::rc::Retained;
use objc2_app_kit::{NSAppearanceCustomization, NSButton, NSControl, NSTextField, NSView};
use objc2_foundation::{NSArray, NSString};
use pyo3::exceptions::{PyLookupError, PyValueError};

use crate::prelude::*;

fn window(w: Option<PyRef<'_, PyWindowRef>>) -> PyResult<fk::WindowRef> {
    match w {
        Some(w) => Ok(w.0.clone()),
        None => fk::focused_window().or_else(|| fk::windows().into_iter().next()).ok_or_else(|| PyRuntimeError::new_err("no window open")),
    }
}

fn all_views(v: &NSView, out: &mut Vec<Retained<NSView>>) {
    out.push(objc2::Message::retain(v));
    for s in v.subviews().iter() {
        all_views(&s, out);
    }
}

fn views(w: &fk::WindowRef) -> Vec<Retained<NSView>> {
    let mut out = Vec::new();
    if let Some(c) = w.ns().contentView() {
        all_views(&c, &mut out);
    }
    out
}

/// The name a view goes by: its accessibility label, a button's title, a
/// field's placeholder.
fn names(v: &NSView) -> Vec<String> {
    let mut out = Vec::new();
    // SAFETY: NSView answers accessibilityLabel (NSAccessibility).
    let label: Option<Retained<NSString>> = unsafe { objc2::msg_send![v, accessibilityLabel] };
    if let Some(l) = label {
        out.push(l.to_string());
    }
    if let Some(b) = v.downcast_ref::<NSButton>() {
        out.push(b.title().to_string());
    }
    if let Some(f) = v.downcast_ref::<NSTextField>() {
        if let Some(p) = f.placeholderString() {
            out.push(p.to_string());
        }
        // A label goes by its text.
        if !f.isEditable() {
            out.push(f.stringValue().to_string());
        }
    }
    out
}

fn named(w: &fk::WindowRef, name: &str) -> PyResult<Retained<NSView>> {
    views(w)
        .into_iter()
        .find(|v| !v.isHiddenOrHasHiddenAncestor() && names(v).iter().any(|n| n == name))
        .ok_or_else(|| PyLookupError::new_err(format!("no control named {name:?} in {:?}", w.title())))
}

fn field(w: &fk::WindowRef, name: &str) -> PyResult<Retained<NSTextField>> {
    named(w, name)?.downcast::<NSTextField>().map_err(|_| PyValueError::new_err(format!("{name:?} isn't a text field")))
}

/// Reports one self-check: `[check] <name> PASS|FAIL <note>`.
#[pyfunction]
#[pyo3(signature = (name, ok, note=""))]
fn check(name: &str, ok: bool, note: &str) {
    fk::testing::check(name, ok, note)
}

/// Reports a check that couldn't run here: `[check] <name> SKIP <why>`.
#[pyfunction]
fn skip(name: &str, why: &str) {
    fk::testing::skip(name, why)
}

/// Ends the run: prints the failure count and exits (non-zero if any
/// failed). Output is flushed first.
#[pyfunction]
fn finish(py: Python<'_>) {
    for s in ["stdout", "stderr"] {
        if let Ok(f) = py.import("sys").and_then(|m| m.getattr(s)) {
            let _ = f.call_method0("flush");
        }
    }
    fk::testing::finish()
}

/// Calls `then(True)` as soon as `condition()` is true (looking every 20
/// ms, between events), or `then(False)` after `timeout_ms`.
#[pyfunction]
fn wait_until(timeout_ms: u64, condition: Py<PyAny>, then: Py<PyAny>) {
    fk::testing::wait_until(
        timeout_ms,
        move || crate::menus::truthy("wait_until's condition", &condition),
        move |ok| {
            call1("wait_until's then", &then, move |py| pyo3::types::PyBool::new(py, ok).to_owned().into_any());
        },
    )
}

/// Sets the text of the field named `name` and posts the change, as typing
/// does.
#[pyfunction]
#[pyo3(signature = (name, text, *, window=None))]
fn edit(name: &str, text: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    fk::testing::post_edit(&*field(&w, name)?, text);
    Ok(())
}

/// The text of the field named `name`.
#[pyfunction]
#[pyo3(signature = (name, *, window=None))]
fn text_of(name: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<String> {
    let w = self::window(window)?;
    Ok(field(&w, name)?.stringValue().to_string())
}

/// Clicks the control named `name` (a button's title, a label), running
/// its action as a click does. False if it's disabled.
#[pyfunction]
#[pyo3(signature = (name, *, window=None))]
fn press(name: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let v = named(&w, name)?;
    let c = v.downcast::<NSControl>().map_err(|_| PyValueError::new_err(format!("{name:?} isn't a control")))?;
    if !c.isEnabled() {
        return Ok(false);
    }
    // SAFETY: performClick: on a control, on the main thread.
    unsafe { objc2::msg_send![&*c, performClick: Option::<&objc2::runtime::AnyObject>::None] }
    Ok(true)
}

/// Whether the control named `name` is enabled.
#[pyfunction]
#[pyo3(signature = (name, *, window=None))]
fn is_enabled(name: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let v = named(&w, name)?;
    Ok(v.downcast::<NSControl>().map(|c| c.isEnabled()).unwrap_or(true))
}

/// Whether a control named `name` is in the window (and not hidden).
#[pyfunction]
#[pyo3(signature = (name, *, window=None))]
fn exists(name: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    Ok(named(&w, name).is_ok())
}

/// The text of every label (static text) showing in the window.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn labels(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<String>> {
    let w = self::window(window)?;
    Ok(views(&w)
        .into_iter()
        .filter(|v| !v.isHiddenOrHasHiddenAncestor())
        .filter_map(|v| v.downcast::<NSTextField>().ok())
        .filter(|f| !f.isEditable())
        .map(|f| f.stringValue().to_string())
        .filter(|s| !s.is_empty())
        .collect())
}

/// The frame of the view named `name` in the window's content: (x, y,
/// width, height), in points from its top left.
#[pyfunction]
#[pyo3(signature = (name, *, window=None))]
fn frame_of(name: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<(f64, f64, f64, f64)> {
    let w = self::window(window)?;
    let v = named(&w, name)?;
    let content = w.ns().contentView().ok_or_else(|| PyRuntimeError::new_err("the window has no content"))?;
    let r = v.convertRect_toView(v.bounds(), Some(&content));
    let y = if content.isFlipped() { r.origin.y } else { content.frame().size.height - r.origin.y - r.size.height };
    Ok((r.origin.x, y, r.size.width, r.size.height))
}

/// Puts the keyboard focus in the control named `name`; True if it took it.
#[pyfunction]
#[pyo3(signature = (name, *, window=None))]
fn focus(name: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let v = named(&w, name)?;
    w.ns().makeKeyAndOrderFront(None);
    Ok(w.ns().makeFirstResponder(Some(&v)))
}

/// The field the user is typing in: (field, its field editor).
fn editing(w: &fk::WindowRef) -> Option<(Retained<NSTextField>, Retained<objc2_app_kit::NSText>)> {
    views(w).into_iter().filter_map(|v| v.downcast::<NSTextField>().ok()).find_map(|f| f.currentEditor().map(|e| (f, e)))
}

/// The name of the field being edited (see `edit`), or None.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn focused(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Option<String>> {
    let w = self::window(window)?;
    Ok(editing(&w).and_then(|(f, _)| names(&f).into_iter().find(|n| !n.is_empty())))
}

/// Presses Tab in the field being edited: the focus moves to the next
/// control, as the key does. False if no field is being edited.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn tab(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let Some((_, e)) = editing(&w) else { return Ok(false) };
    // SAFETY: insertTab: on the field editor (an NSTextView), main thread.
    let _: () = unsafe { objc2::msg_send![&*e, insertTab: Option::<&objc2::runtime::AnyObject>::None] };
    Ok(true)
}

/// The selection in the field being edited: (start, length), in
/// characters (UTF-16 units, as AppKit counts), or None.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn selection(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Option<(usize, usize)>> {
    let w = self::window(window)?;
    Ok(editing(&w).map(|(_, e)| {
        let r = e.selectedRange();
        (r.location, r.length)
    }))
}

/// Performs ⌘`key` (⇧⌘ with `shift`) the way the menu bar does; True if a
/// menu item took it.
#[pyfunction]
#[pyo3(signature = (key, shift=false, *, window=None))]
fn shortcut(key: &str, shift: bool, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    Ok(fk::testing::shortcut(&w, key, shift))
}

/// Presses the button titled `title` in the sheet on the window (an
/// alert's, a sheet's own); False if there's none.
#[pyfunction]
#[pyo3(signature = (title, *, window=None))]
fn press_sheet_button(title: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    Ok(fk::testing::press_sheet_button(&w, title))
}

/// Every accessibility element in the window, depth first, as VoiceOver
/// sees it: dicts of role, subrole, name, label, value and depth.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn ax_elements<'py>(py: Python<'py>, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<Bound<'py, PyDict>>> {
    let w = self::window(window)?;
    fk::testing::ax_elements(&w)
        .into_iter()
        .map(|e| {
            let d = PyDict::new(py);
            d.set_item("role", e.role)?;
            d.set_item("subrole", e.subrole)?;
            d.set_item("name", e.name)?;
            d.set_item("label", e.label)?;
            d.set_item("value", e.value)?;
            d.set_item("depth", e.depth)?;
            Ok(d)
        })
        .collect()
}

/// What VoiceOver users would miss in the window: controls with no name
/// to read, images with no description. Empty when all is well.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn ax_audit(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<String>> {
    let w = self::window(window)?;
    Ok(fk::testing::ax_audit(&w))
}

/// (dark, total): how many of the window's views draw dark now, of all.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn dark_views(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<(usize, usize)> {
    let w = self::window(window)?;
    // SAFETY: the appearance names are AppKit's constants.
    let names = unsafe { NSArray::from_slice(&[objc2_app_kit::NSAppearanceNameAqua, objc2_app_kit::NSAppearanceNameDarkAqua]) };
    let all = views(&w);
    let dark = all
        .iter()
        .filter(|v| v.effectiveAppearance().bestMatchFromAppearancesWithNames(&names).is_some_and(|n: Retained<NSString>| n.to_string().contains("Dark")))
        .count();
    Ok((dark, all.len()))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    for f in [
        wrap_pyfunction!(check, m)?,
        wrap_pyfunction!(skip, m)?,
        wrap_pyfunction!(finish, m)?,
        wrap_pyfunction!(wait_until, m)?,
        wrap_pyfunction!(edit, m)?,
        wrap_pyfunction!(text_of, m)?,
        wrap_pyfunction!(press, m)?,
        wrap_pyfunction!(is_enabled, m)?,
        wrap_pyfunction!(exists, m)?,
        wrap_pyfunction!(labels, m)?,
        wrap_pyfunction!(focus, m)?,
        wrap_pyfunction!(frame_of, m)?,
        wrap_pyfunction!(focused, m)?,
        wrap_pyfunction!(tab, m)?,
        wrap_pyfunction!(selection, m)?,
        wrap_pyfunction!(shortcut, m)?,
        wrap_pyfunction!(press_sheet_button, m)?,
        wrap_pyfunction!(ax_elements, m)?,
        wrap_pyfunction!(ax_audit, m)?,
        wrap_pyfunction!(dark_views, m)?,
    ] {
        // Private in the native module; `ferrokit.testing` re-exports them.
        let name = format!("_t_{}", f.getattr("__name__")?.extract::<String>()?);
        m.add(name, f)?;
    }
    Ok(())
}
