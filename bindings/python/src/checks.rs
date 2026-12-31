//! Self-checks from Python (`ferrokit.testing`): controls found by the name
//! VoiceOver reads (a form row's label, a button's title, a field's
//! placeholder), edited, pressed and inspected as a user's input would.

use objc2::rc::Retained;
use objc2_app_kit::{NSAppearanceCustomization, NSButton, NSControl, NSTextField, NSView};
use objc2_foundation::{NSArray, NSString};
use pyo3::exceptions::{PyLookupError, PyValueError};

use crate::prelude::*;

pub(crate) fn window(w: Option<PyRef<'_, PyWindowRef>>) -> PyResult<fk::WindowRef> {
    match w {
        Some(w) => Ok((*w.0).clone()),
        None => fk::focused_window().or_else(|| fk::windows().into_iter().next()).ok_or_else(|| PyRuntimeError::new_err("no window open")),
    }
}

/// The window a sheet is attached to, or `w` itself: the sheet helpers ask the
/// parent, and with no window named the focused one can be the sheet.
fn sheet_host(w: fk::WindowRef) -> fk::WindowRef {
    w.ns().sheetParent().map(|p| fk::WindowRef::from_ns(&p)).unwrap_or(w)
}

pub(crate) fn all_views(v: &NSView, out: &mut Vec<Retained<NSView>>) {
    out.push(objc2::Message::retain(v));
    for s in v.subviews().iter() {
        all_views(&s, out);
    }
}

pub(crate) fn views(w: &fk::WindowRef) -> Vec<Retained<NSView>> {
    let mut out = Vec::new();
    if let Some(c) = w.ns().contentView() {
        all_views(&c, &mut out);
    }
    // The toolbar's controls (a search field, a picker) too.
    if let Some(bar) = w.ns().toolbar() {
        for item in bar.items().iter() {
            if let Some(search) = item.downcast_ref::<objc2_app_kit::NSSearchToolbarItem>() {
                out.push(Retained::into_super(Retained::into_super(Retained::into_super(search.searchField()))));
            } else if let Some(v) = item.view() {
                out.push(v.clone());
                all_views(&v, &mut out);
            }
        }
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
        match f.placeholderString() {
            Some(p) => out.push(p.to_string()),
            // A search field shows "Search" when it has no placeholder.
            None if v.downcast_ref::<objc2_app_kit::NSSearchField>().is_some() => out.push("Search".into()),
            None => {}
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

/// A field or a text editor (an `NSTextView`, named on it or its scroll view).
enum Editable {
    Field(Retained<NSTextField>),
    Editor(Retained<objc2_app_kit::NSTextView>),
}

fn editable(w: &fk::WindowRef, name: &str) -> PyResult<Editable> {
    let v = named(w, name)?;
    let v = match v.downcast::<NSTextField>() {
        Ok(f) => return Ok(Editable::Field(f)),
        Err(v) => v,
    };
    let v = match v.downcast::<objc2_app_kit::NSScrollView>() {
        Ok(s) => s.documentView().ok_or_else(|| PyValueError::new_err(format!("{name:?} is empty")))?,
        Err(v) => v,
    };
    v.downcast::<objc2_app_kit::NSTextView>()
        .map(Editable::Editor)
        .map_err(|_| PyValueError::new_err(format!("{name:?} isn't a text field or editor")))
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

/// Runs a soak test: random actions for a long time, watching for hangs
/// and growth (Ferrokit's `testing::soak`). Each action gets a
/// `random.Random` seeded from the run's generator, so a seed repeats a
/// run. An exception in an action is reported (`[soak] exception ...`)
/// and the run goes on. Exits the process when done.
#[pyfunction]
#[pyo3(signature = (actions, minutes=None, interval_ms=None, seed=None))]
fn soak(py: Python<'_>, actions: Vec<(String, u32, Py<PyAny>)>, minutes: Option<f64>, interval_ms: Option<u64>, seed: Option<u64>) -> PyResult<()> {
    use fk::testing::soak::{Settings, action, run};
    let mut settings = Settings::from_env();
    if let Some(m) = minutes {
        settings.duration = std::time::Duration::try_from_secs_f64(m * 60.0).map_err(|e| PyValueError::new_err(format!("minutes={m}: {e}")))?;
    }
    if let Some(ms) = interval_ms {
        settings.interval = std::time::Duration::from_millis(ms);
    }
    if let Some(s) = seed {
        settings.seed = s.max(1);
    }
    let random: Py<PyAny> = py.import("random")?.getattr("Random")?.unbind();
    let actions = actions
        .into_iter()
        .map(|(name, weight, f)| {
            // The driver keeps names for the whole run; there are a few.
            let name: &'static str = Box::leak(name.into_boxed_str());
            let random = random.clone_ref(py);
            action(name, weight, move |r| {
                let seed = r.below(usize::MAX) as u64;
                Python::attach(|py| {
                    let result = random.call1(py, (seed,)).and_then(|g| f.call1(py, (g,)));
                    if let Err(e) = result {
                        // One line here; the traceback follows in the report.
                        eprintln!("[soak] exception in {name}: {e}");
                        crate::util::report(py, &format!("the soak action {name:?}"), &e);
                    }
                });
            })
        })
        .collect();
    run(settings, actions);
    Ok(())
}

/// Types `marked` into the text editor named `name` as an input method
/// composes it (marked text at the end), then commits `commit` in its place,
/// as choosing a conversion does.
#[pyfunction]
#[pyo3(signature = (name, marked, commit, *, window=None))]
fn compose(name: &str, marked: &str, commit: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    let Editable::Editor(tv) = editable(&w, name)? else {
        return Err(PyValueError::new_err(format!("{name:?} isn't a text editor")));
    };
    let end = tv.string().length();
    tv.setSelectedRange(objc2_foundation::NSRange::new(end, 0));
    let not_found = objc2_foundation::NSRange::new(usize::MAX >> 1, 0);
    let marked_len = marked.encode_utf16().count();
    use objc2_app_kit::NSTextInputClient;
    // SAFETY: NSTextInputClient's methods with NSStrings, on the main thread.
    unsafe {
        tv.setMarkedText_selectedRange_replacementRange(&NSString::from_str(marked), objc2_foundation::NSRange::new(marked_len, 0), not_found);
        tv.insertText_replacementRange(&NSString::from_str(commit), not_found);
    }
    Ok(())
}

/// Sets the text of the field or text editor named `name`, as typing does.
#[pyfunction]
#[pyo3(signature = (name, text, *, window=None))]
fn edit(name: &str, text: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    match editable(&w, name)? {
        Editable::Field(f) => fk::testing::post_edit(&f, text),
        Editable::Editor(tv) => {
            // As typing over a select-all: through the text view's own
            // input path, so its delegate, undo and bindings all see it.
            if !tv.isEditable() {
                return Err(PyValueError::new_err(format!("{name:?} isn't editable")));
            }
            // SAFETY: selectAll: and insertText: (an NSString) on the main thread.
            unsafe {
                tv.selectAll(None);
                objc2::msg_send![&*tv, insertText: &*NSString::from_str(text)]
            }
        }
    }
    Ok(())
}

/// The text of the field or text editor named `name`.
#[pyfunction]
#[pyo3(signature = (name, *, window=None))]
fn text_of(name: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<String> {
    let w = self::window(window)?;
    Ok(match editable(&w, name)? {
        Editable::Field(f) => ferrokit_core::text::string_of(&f.stringValue()),
        Editable::Editor(tv) => ferrokit_core::text::string_of(&tv.string()),
    })
}

/// Clicks the control named `name` (a button's title, a label), running
/// its action as a click does. False if it's disabled.
#[pyfunction]
#[pyo3(signature = (name, *, window=None))]
fn press(name: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let v = match named(&w, name) {
        Ok(v) => v,
        Err(e) => return toolbar_press(&w, name).ok_or(e),
    };
    let c = v.downcast::<NSControl>().map_err(|_| PyValueError::new_err(format!("{name:?} isn't a control")))?;
    if !c.isEnabled() {
        return Ok(false);
    }
    // SAFETY: performClick: on a control, on the main thread.
    unsafe { objc2::msg_send![&*c, performClick: Option::<&objc2::runtime::AnyObject>::None] }
    Ok(true)
}

/// Clicks the toolbar item labelled `name` (one without a view of its own,
/// such as an image button): sends its action to its target, as a click
/// does. None if there's no such item; false if it's disabled.
fn toolbar_press(w: &fk::WindowRef, name: &str) -> Option<bool> {
    let bar = w.ns().toolbar()?;
    let item = bar.items().iter().find(|i| i.label().to_string() == name)?;
    if !item.isEnabled() {
        return Some(false);
    }
    let action = item.action()?;
    let app = objc2_app_kit::NSApplication::sharedApplication(objc2::MainThreadMarker::new()?);
    // SAFETY: the item's own target/action pair, sent from the item on the main thread.
    Some(unsafe { app.sendAction_to_from(action, item.target().as_deref(), Some(&item)) })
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
    let w = sheet_host(self::window(window)?);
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

/// Whether `v` draws with a dark appearance now.
fn is_dark(v: &NSView) -> bool {
    // SAFETY: the appearance names are AppKit's constants.
    let names = unsafe { NSArray::from_slice(&[objc2_app_kit::NSAppearanceNameAqua, objc2_app_kit::NSAppearanceNameDarkAqua]) };
    v.effectiveAppearance().bestMatchFromAppearancesWithNames(&names).is_some_and(|n: Retained<NSString>| n.to_string().contains("Dark"))
}

/// (dark, total): how many of the window's views draw dark now, of all.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn dark_views(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<(usize, usize)> {
    let w = self::window(window)?;
    let all = views(&w);
    let dark = all.iter().filter(|v| is_dark(v)).count();
    Ok((dark, all.len()))
}

/// The class names of the window's views that draw light now.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn light_views(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<String>> {
    let w = self::window(window)?;
    Ok(views(&w).iter().filter(|v| !is_dark(v)).map(|v| v.class().name().to_string_lossy().into_owned()).collect())
}

// ---- tables ----

/// The window's `fk.table` tables, in view order (outlines, sidebars and other
/// table views don't count).
fn tables(w: &fk::WindowRef) -> Vec<Retained<objc2_app_kit::NSTableView>> {
    views(w)
        .into_iter()
        .filter_map(|v| v.downcast::<objc2_app_kit::NSTableView>().ok())
        .filter(|tv| crate::table::model_for(&**tv as *const _ as usize).is_some())
        .collect()
}

pub(crate) fn table_at(w: &fk::WindowRef, index: usize) -> PyResult<Retained<objc2_app_kit::NSTableView>> {
    tables(w).into_iter().nth(index).ok_or_else(|| PyLookupError::new_err(format!("no table #{index} in {:?}", w.title())))
}

fn model(tv: &objc2_app_kit::NSTableView) -> PyResult<Rc<fk::TableModel<u32>>> {
    crate::table::model_for(tv as *const _ as usize).ok_or_else(|| PyLookupError::new_err("that table wasn't made by fk.table"))
}

/// How many rows the table shows (group headers included).
#[pyfunction]
#[pyo3(signature = (*, index=0, window=None))]
fn table_rows(index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<usize> {
    let w = self::window(window)?;
    Ok(table_at(&w, index)?.numberOfRows() as usize)
}

/// The table's column titles, in the order shown.
#[pyfunction]
#[pyo3(signature = (*, index=0, window=None))]
fn table_columns(index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<String>> {
    let w = self::window(window)?;
    Ok(table_at(&w, index)?.tableColumns().iter().map(|c| c.title().to_string()).collect())
}

/// The cells of the row shown at `position` (0: the top), as ⌘C copies
/// them. IndexError past the end or for a group header.
#[pyfunction]
#[pyo3(signature = (position, *, index=0, window=None))]
fn table_row(position: usize, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<String>> {
    let w = self::window(window)?;
    let m = model(&*table_at(&w, index)?)?;
    let Some(row) = m.row_at(position) else {
        return Err(pyo3::exceptions::PyIndexError::new_err(format!("no data row shown at {position}")));
    };
    let before = m.selection();
    m.select(&[row]);
    let text = m.selected_text();
    m.select(&before);
    Ok(text.split('\t').map(str::to_string).collect())
}

/// The selected rows (data frame row numbers).
#[pyfunction]
#[pyo3(signature = (*, index=0, window=None))]
fn table_selection(index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<usize>> {
    let w = self::window(window)?;
    Ok(model(&*table_at(&w, index)?)?.selection())
}

// ---- outlines and sidebars ----

pub(crate) fn outline_at(w: &fk::WindowRef, index: usize) -> PyResult<Retained<objc2_app_kit::NSOutlineView>> {
    views(w)
        .into_iter()
        .filter_map(|v| v.downcast::<objc2_app_kit::NSOutlineView>().ok())
        .nth(index)
        .ok_or_else(|| PyLookupError::new_err(format!("no outline #{index} in {:?}", w.title())))
}

/// The text a row's first cell shows.
pub(crate) fn row_title(ov: &objc2_app_kit::NSOutlineView, row: isize) -> Option<String> {
    let cell = ov.viewAtColumn_row_makeIfNecessary(0, row, true)?;
    let mut all = vec![cell.clone()];
    all_views(&cell, &mut all);
    all.into_iter().filter_map(|v| v.downcast::<NSTextField>().ok()).map(|f| f.stringValue().to_string()).find(|s| !s.is_empty())
}

/// Selects the row titled `name` in an outline or sidebar, as a click does.
/// False if no row (of those expanded) has that title.
#[pyfunction]
#[pyo3(signature = (name, *, index=0, window=None))]
fn outline_select(name: &str, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let ov = outline_at(&w, index)?;
    let Some(row) = (0..ov.numberOfRows()).find(|&r| row_title(&ov, r).as_deref() == Some(name)) else { return Ok(false) };
    ov.selectRowIndexes_byExtendingSelection(&objc2_foundation::NSIndexSet::indexSetWithIndex(row as usize), false);
    Ok(true)
}

/// The title of the outline's or sidebar's selected row, or None.
#[pyfunction]
#[pyo3(signature = (*, index=0, window=None))]
fn outline_selected(index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Option<String>> {
    let w = self::window(window)?;
    let ov = outline_at(&w, index)?;
    let row = ov.selectedRow();
    Ok(if row < 0 { None } else { row_title(&ov, row) })
}

/// Sorts by the column `column` (its name), as a header click does.
#[pyfunction]
#[pyo3(signature = (column, ascending=true, *, index=0, window=None))]
fn table_sort(column: &str, ascending: bool, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    let tv = table_at(&w, index)?;
    let d = objc2_foundation::NSSortDescriptor::sortDescriptorWithKey_ascending(Some(&NSString::from_str(column)), ascending);
    tv.setSortDescriptors(&NSArray::from_retained_slice(&[d]));
    tv.displayIfNeeded();
    Ok(())
}

/// Selects the rows shown at `positions`, as clicks do (the table's
/// selection signal and `on_select` hear of it).
#[pyfunction]
#[pyo3(signature = (positions, *, index=0, window=None))]
fn table_select(positions: Vec<usize>, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    let tv = table_at(&w, index)?;
    let set = objc2_foundation::NSMutableIndexSet::new();
    for p in positions {
        set.addIndex(p);
    }
    tv.selectRowIndexes_byExtendingSelection(&set, false);
    Ok(())
}

fn key(w: &fk::WindowRef, view: &NSView, chars: &str, code: u16) {
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
    let ev = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        NSEventType::KeyDown,
        objc2_foundation::NSPoint::new(0.0, 0.0),
        NSEventModifierFlags::empty(),
        0.0,
        w.ns().windowNumber(),
        None,
        &NSString::from_str(chars),
        &NSString::from_str(chars),
        false,
        code,
    );
    if let Some(ev) = ev {
        view.keyDown(&ev);
    }
}

/// Presses a key in the table: "return" (opens the selected row), "delete",
/// "space", or "left" and "right" (which move the focused cell's column).
#[pyfunction]
#[pyo3(signature = (name, *, index=0, window=None))]
fn table_key(name: &str, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    let tv = table_at(&w, index)?;
    let (chars, code) = match name {
        "return" => ("\r", 36),
        "delete" => ("\u{7f}", 51),
        "space" => (" ", 49),
        "left" => ("\u{f702}", 123),
        "right" => ("\u{f703}", 124),
        _ => return Err(PyValueError::new_err(format!("unknown key {name:?}: use \"return\", \"delete\", \"space\", \"left\" or \"right\""))),
    };
    w.ns().makeFirstResponder(Some(&tv));
    key(&w, &tv, chars, code);
    Ok(())
}

/// Edits the cell of the row shown at `position` in column `column` (its
/// name) as the user does: starts editing, types `text`, presses Return
/// (without `finish`, the text stays being typed).
#[pyfunction]
#[pyo3(signature = (position, column, text, *, finish=true, index=0, window=None))]
fn table_edit(position: usize, column: &str, text: &str, finish: bool, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let tv = table_at(&w, index)?;
    let col = tv.columnWithIdentifier(&NSString::from_str(column));
    if col < 0 {
        return Err(PyLookupError::new_err(format!("no column {column:?}")));
    }
    tv.selectRowIndexes_byExtendingSelection(&objc2_foundation::NSIndexSet::indexSetWithIndex(position), false);
    tv.editColumn_row_withEvent_select(col, position as isize, None, true);
    let Some(editor) = w.ns().firstResponder().and_then(|r| r.downcast::<objc2_app_kit::NSTextView>().ok()) else { return Ok(false) };
    if !finish {
        // SAFETY: selectAll: and insertText: (an NSString) on the main thread.
        unsafe {
            editor.selectAll(None);
            let _: () = objc2::msg_send![&*editor, insertText: &*NSString::from_str(text)];
        }
        return Ok(true);
    }
    editor.setString(&NSString::from_str(text));
    // SAFETY: insertNewline: on the field editor, main thread.
    let _: () = unsafe { objc2::msg_send![&*editor, insertNewline: Option::<&objc2::runtime::AnyObject>::None] };
    Ok(true)
}

/// Clicks the icon button in column `column` (its name) of the row shown at
/// `position` (a column with `icon_action`). False if that cell has no
/// icon button showing.
#[pyfunction]
#[pyo3(signature = (position, column, *, index=0, window=None))]
fn table_icon_click(position: usize, column: &str, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let tv = table_at(&w, index)?;
    let col = tv.columnWithIdentifier(&NSString::from_str(column));
    if col < 0 {
        return Err(PyLookupError::new_err(format!("no column {column:?}")));
    }
    let button = tv
        .viewAtColumn_row_makeIfNecessary(col, position as isize, true)
        .and_then(|v| v.subviews().iter().find_map(|s| s.downcast::<objc2_app_kit::NSButton>().ok()))
        .filter(|b| !b.isHidden());
    let Some(button) = button else { return Ok(false) };
    // SAFETY: a control's click, on the main thread.
    unsafe { button.performClick(None) };
    Ok(true)
}

/// Drops web addresses on the table above the row shown at `position`, as
/// a link dragged from a browser. Returns whether the table took them.
#[pyfunction]
#[pyo3(signature = (urls, position, *, index=0, window=None))]
fn table_drop_urls(urls: Vec<String>, position: usize, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let tv = table_at(&w, index)?;
    let urls: Vec<&str> = urls.iter().map(String::as_str).collect();
    let pasteboard = ferrokit_core::testing::urls_pasteboard(&urls);
    let taken = ferrokit_core::testing::drop_on_table(&tv, &pasteboard, position, false);
    ferrokit_core::testing::release_pasteboard(&pasteboard);
    Ok(taken)
}

/// The focused cell's column (its name), with `cell_focus`.
#[pyfunction]
#[pyo3(signature = (*, index=0, window=None))]
fn table_focused_column(index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Option<String>> {
    let w = self::window(window)?;
    let tv = table_at(&w, index)?;
    Ok(model(&tv)?.focused_column())
}

/// Chooses `title` in the right-click menu of the row shown at `position`.
#[pyfunction]
#[pyo3(signature = (position, title, *, index=0, window=None))]
fn table_menu(position: usize, title: &str, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let tv = table_at(&w, index)?;
    tv.selectRowIndexes_byExtendingSelection(&objc2_foundation::NSIndexSet::indexSetWithIndex(position), false);
    let Some(menu) = tv.menu() else { return Ok(false) };
    let Some(i) = menu.itemArray().iter().position(|m| m.title().to_string() == title) else { return Ok(false) };
    menu.update();
    menu.performActionForItemAtIndex(i as isize);
    Ok(true)
}

// ---- documents: editors, the File menu, sheets, the title bar ----

/// The text view named `name`, or the window's first.
fn text_view(w: &fk::WindowRef, name: Option<&str>) -> PyResult<Retained<objc2_app_kit::NSTextView>> {
    if let Some(name) = name {
        return match editable(w, name)? {
            Editable::Editor(tv) => Ok(tv),
            Editable::Field(_) => Err(PyValueError::new_err(format!("{name:?} is a field, not a text editor"))),
        };
    }
    views(w)
        .into_iter()
        .find_map(|v| v.downcast::<objc2_app_kit::NSTextView>().ok())
        .ok_or_else(|| PyLookupError::new_err(format!("no text editor in {:?}", w.title())))
}

/// Types `text` at the end of a text editor, as one undoable step.
#[pyfunction]
#[pyo3(signature = (text, *, name=None, window=None))]
fn type_text(text: &str, name: Option<&str>, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    let tv = text_view(&w, name)?;
    let um = tv.undoManager().ok_or_else(|| PyRuntimeError::new_err("the editor has no undo manager"))?;
    um.setGroupsByEvent(false);
    um.beginUndoGrouping();
    let end = tv.string().length();
    // SAFETY: insertText:replacementRange: on an NSTextView, main thread.
    unsafe { objc2::msg_send![&*tv, insertText: &*NSString::from_str(text), replacementRange: objc2_foundation::NSRange::new(end, 0)] }
    um.endUndoGrouping();
    um.setGroupsByEvent(true);
    Ok(())
}

fn editor_model(w: &fk::WindowRef, name: Option<&str>) -> PyResult<fk::TextModel> {
    let tv = text_view(w, name)?;
    crate::text::editor_for(&tv).ok_or_else(|| PyLookupError::new_err("that editor wasn't made by fk.text_editor"))
}

/// The style of a text editor's character at Python index `at`, as shown.
#[pyfunction]
#[pyo3(signature = (at, *, name=None, window=None))]
fn style_at(at: usize, name: Option<&str>, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<crate::text::PyTextStyle> {
    let w = self::window(window)?;
    Ok(crate::text::style_at(&editor_model(&w, name)?, at))
}

/// Opens a text editor's completion list at the caret; the words offered.
#[pyfunction]
#[pyo3(signature = (*, name=None, window=None))]
fn complete(name: Option<&str>, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<String>> {
    let w = self::window(window)?;
    Ok(crate::text::complete(&editor_model(&w, name)?))
}

/// Selects `start..end` (Python indices) in a text editor, as the user would.
#[pyfunction]
#[pyo3(signature = (start, end, *, name=None, window=None))]
fn select_text(start: usize, end: usize, name: Option<&str>, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    crate::text::select(&editor_model(&w, name)?, start, end);
    Ok(())
}

/// Undoes a text editor's latest step (Edit ▸ Undo in it).
#[pyfunction]
#[pyo3(signature = (*, name=None, window=None))]
fn undo(name: Option<&str>, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    let tv = text_view(&w, name)?;
    if let Some(um) = tv.undoManager() {
        um.undo();
    }
    Ok(())
}

/// The titles of a menu in the menu bar, by path ("File", "Open Recent"),
/// as it shows them when opened (its delegate updates it first).
#[pyfunction]
fn menu_titles(path: Vec<String>) -> PyResult<Vec<String>> {
    let mtm = objc2::MainThreadMarker::new().ok_or_else(|| PyRuntimeError::new_err("not on the main thread"))?;
    let mut menu = objc2_app_kit::NSApplication::sharedApplication(mtm).mainMenu().ok_or_else(|| PyLookupError::new_err("no menu bar"))?;
    for title in &path {
        menu = menu
            .itemWithTitle(&NSString::from_str(title))
            .and_then(|i| i.submenu())
            .ok_or_else(|| PyLookupError::new_err(format!("no menu {title:?} in {path:?}")))?;
    }
    if let Some(d) = menu.delegate() {
        // SAFETY: menuNeedsUpdate: is the delegate's NSMenuDelegate method.
        let () = unsafe { objc2::msg_send![&*d, menuNeedsUpdate: &*menu] };
    }
    Ok((0..menu.numberOfItems()).filter_map(|i| menu.itemAtIndex(i)).map(|i| i.title().to_string()).collect())
}

/// The titles of the buttons in the sheet on the window, sorted.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn sheet_buttons(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<String>> {
    let w = sheet_host(self::window(window)?);
    let Some(sheet) = w.ns().attachedSheet() else { return Ok(Vec::new()) };
    let mut all = Vec::new();
    if let Some(c) = sheet.contentView() {
        all_views(&c, &mut all);
    }
    let mut t: Vec<String> = all
        .into_iter()
        .filter_map(|v| v.downcast::<objc2_app_kit::NSButton>().ok())
        .map(|b| b.title().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    t.sort();
    Ok(t)
}

/// Closes the window as its close button does (asking to save a changed
/// document).
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn perform_close(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    w.ns().performClose(None);
    Ok(())
}

/// Whether the window shows the edited dot (unsaved changes).
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn edited_dot(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    Ok(self::window(window)?.ns().isDocumentEdited())
}

/// The file the window's title bar stands for (its proxy icon), if any.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn represented_path(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Option<String>> {
    Ok(self::window(window)?.ns().representedURL().and_then(|u| u.path()).map(|p| p.to_string()))
}

/// Hands `urls` to the app as macOS does when links in its schemes are
/// opened (the app delegate's `application:openURLs:`), so `App.on_open_url`
/// can be checked from source. False if a link isn't a URL or the app has no
/// handler.
#[pyfunction]
fn open_urls(urls: Vec<String>) -> bool {
    let Some(mtm) = objc2::MainThreadMarker::new() else { return false };
    let app = objc2_app_kit::NSApplication::sharedApplication(mtm);
    let parsed: Vec<Retained<objc2_foundation::NSURL>> =
        urls.iter().filter_map(|u| objc2_foundation::NSURL::URLWithString(&NSString::from_str(u))).collect();
    if parsed.len() != urls.len() {
        return false;
    }
    let Some(d) = app.delegate() else { return false };
    let sel = objc2::sel!(application:openURLs:);
    if !objc2_foundation::NSObjectProtocol::respondsToSelector(&*d, sel) {
        return false;
    }
    let list = NSArray::from_retained_slice(&parsed);
    // SAFETY: Ferrokit's app delegate answers application:openURLs:, checked above.
    let () = unsafe { objc2::msg_send![&*d, application: &*app, openURLs: &*list] };
    true
}

/// The window's frame on screen: (x, y, width, height), y up from the
/// bottom of the main screen.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn window_frame(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<(f64, f64, f64, f64)> {
    let f = self::window(window)?.ns().frame();
    Ok((f.origin.x, f.origin.y, f.size.width, f.size.height))
}

/// Moves and sizes the window (its frame on screen).
#[pyfunction]
#[pyo3(signature = (x, y, width, height, *, window=None))]
fn set_window_frame(x: f64, y: f64, width: f64, height: f64, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    let r = objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(x, y), objc2_foundation::NSSize::new(width, height));
    w.ns().setFrame_display(r, true);
    Ok(())
}

/// The sheet on the window (an alert, a sheet's window), if one is showing.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn sheet_window(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Option<PyWindowRef>> {
    let w = sheet_host(self::window(window)?);
    Ok(w.ns().attachedSheet().map(|s| PyWindowRef::of(fk::WindowRef::from_ns(&s))))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    for f in [
        wrap_pyfunction!(open_urls, m)?,
        wrap_pyfunction!(check, m)?,
        wrap_pyfunction!(type_text, m)?,
        wrap_pyfunction!(undo, m)?,
        wrap_pyfunction!(style_at, m)?,
        wrap_pyfunction!(complete, m)?,
        wrap_pyfunction!(select_text, m)?,
        wrap_pyfunction!(menu_titles, m)?,
        wrap_pyfunction!(sheet_buttons, m)?,
        wrap_pyfunction!(perform_close, m)?,
        wrap_pyfunction!(edited_dot, m)?,
        wrap_pyfunction!(represented_path, m)?,
        wrap_pyfunction!(window_frame, m)?,
        wrap_pyfunction!(set_window_frame, m)?,
        wrap_pyfunction!(skip, m)?,
        wrap_pyfunction!(finish, m)?,
        wrap_pyfunction!(wait_until, m)?,
        wrap_pyfunction!(soak, m)?,
        wrap_pyfunction!(edit, m)?,
        wrap_pyfunction!(compose, m)?,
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
        wrap_pyfunction!(light_views, m)?,
        wrap_pyfunction!(table_rows, m)?,
        wrap_pyfunction!(table_columns, m)?,
        wrap_pyfunction!(table_row, m)?,
        wrap_pyfunction!(table_selection, m)?,
        wrap_pyfunction!(outline_select, m)?,
        wrap_pyfunction!(outline_selected, m)?,
        wrap_pyfunction!(table_sort, m)?,
        wrap_pyfunction!(table_select, m)?,
        wrap_pyfunction!(table_key, m)?,
        wrap_pyfunction!(table_edit, m)?,
        wrap_pyfunction!(table_menu, m)?,
        wrap_pyfunction!(table_icon_click, m)?,
        wrap_pyfunction!(table_drop_urls, m)?,
        wrap_pyfunction!(table_focused_column, m)?,
        wrap_pyfunction!(sheet_window, m)?,
    ] {
        // Private in the native module; `ferrokit.testing` re-exports them.
        let name = format!("_t_{}", f.getattr("__name__")?.extract::<String>()?);
        m.add(name, f)?;
    }
    Ok(())
}
