//! Py6's self-check probes (`ferrokit.testing`): canvases, clickable
//! views, notifications, menu-bar extras, the time picker and PDFs.

use objc2::rc::Retained;
use objc2_app_kit::{NSTextField, NSView};
use objc2_foundation::NSString;

use crate::checks::{all_views, outline_at, row_title, views, window};
use crate::prelude::*;

fn label_of(v: &NSView) -> String {
    // SAFETY: NSView answers accessibilityLabel (NSAccessibility).
    let label: Option<Retained<NSString>> = unsafe { objc2::msg_send![v, accessibilityLabel] };
    label.map(|l| l.to_string()).unwrap_or_default()
}

/// Every view in the window, including tab panes not showing (a tab view
/// keeps them in its items, outside the hierarchy).
fn all(w: &fk::WindowRef) -> Vec<Retained<NSView>> {
    fn walk(v: &NSView, out: &mut Vec<Retained<NSView>>) {
        for s in v.subviews().iter() {
            out.push(s.clone());
            walk(&s, out);
            if let Some(tv) = s.downcast_ref::<objc2_app_kit::NSTabView>() {
                for item in tv.tabViewItems().iter() {
                    // SAFETY: reading the item's view and its superview on the main thread.
                    if let Some(pane) = item.view(mtm()).filter(|p| unsafe { p.superview() }.is_none()) {
                        out.push(pane.clone());
                        walk(&pane, out);
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    if let Some(c) = w.ns().contentView() {
        walk(&c, &mut out);
    }
    out
}

/// The canvases (and charts) whose VoiceOver description starts with
/// `prefix`, in view order.
fn canvases_in(w: &fk::WindowRef, prefix: &str) -> Vec<Retained<NSView>> {
    all(w).into_iter().filter(|v| fk::testing::canvas_drawing(v).is_some() && label_of(v).starts_with(prefix)).collect()
}

/// (description, drawing) for each canvas or chart whose description
/// starts with `prefix` (all of them for ""): the drawing is one line per
/// operation, as `fill rect 10,20 30x40 Blue`.
#[pyfunction]
#[pyo3(signature = (prefix="", *, window=None))]
fn canvases(prefix: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<(String, Vec<String>)>> {
    let w = self::window(window)?;
    Ok(canvases_in(&w, prefix).iter().map(|v| (label_of(v), fk::testing::canvas_drawing(v).unwrap_or_default())).collect())
}

fn canvas_at(prefix: &str, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Retained<NSView>> {
    let w = self::window(window)?;
    canvases_in(&w, prefix).into_iter().nth(index).ok_or_else(|| pyo3::exceptions::PyLookupError::new_err(format!("no canvas #{index} described {prefix:?}…")))
}

/// Clicks a canvas at `x, y` (points from its top left), running its
/// `on_click`; false if it has none.
#[pyfunction]
#[pyo3(signature = (prefix, x, y, *, index=0, window=None))]
fn canvas_click(prefix: &str, x: f64, y: f64, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let v = canvas_at(prefix, index, window)?;
    Ok(fk::testing::canvas_click(&v, x, y))
}

/// A canvas as PNG bytes (what its Copy Image puts on the clipboard).
#[pyfunction]
#[pyo3(signature = (prefix, *, index=0, window=None))]
fn canvas_png(prefix: &str, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Option<Vec<u8>>> {
    let v = canvas_at(prefix, index, window)?;
    Ok(fk::testing::canvas_png(&v))
}

/// The clickable view (`on_click`) VoiceOver names `name`, or, with
/// `prefix`, whose name starts with "`name`, " (a card named by its text).
fn clickable(w: &fk::WindowRef, name: &str, prefix: bool) -> Option<Retained<NSView>> {
    let start = format!("{name}, ");
    views(w).into_iter().find(|v| {
        let l = label_of(v);
        v.class().name().to_string_lossy() == "FerrokitInteraction" && if prefix { l.starts_with(&start) } else { l == name }
    })
}

/// Clicks the clickable view named `name` (see `clickable`), as the mouse
/// does: down, then up. False if there's none.
#[pyfunction]
#[pyo3(signature = (name, *, prefix=false, window=None))]
fn click_view(name: &str, prefix: bool, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let Some(v) = clickable(&w, name, prefix) else { return Ok(false) };
    Ok(fk::testing::press(&v, true) && fk::testing::press(&v, false))
}

/// Moves the pointer into (or out of) the clickable view named `name`.
#[pyfunction]
#[pyo3(signature = (name, inside=true, *, prefix=false, window=None))]
fn hover_view(name: &str, inside: bool, prefix: bool, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    Ok(clickable(&w, name, prefix).is_some_and(|v| fk::testing::hover(&v, inside)))
}

/// The text of every label the window shows fully: not hidden, not faded
/// (it and its ancestors opaque), outside outlines and sidebars.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn visible_labels(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<String>> {
    let w = self::window(window)?;
    let mut out = Vec::new();
    for f in views(&w).into_iter().filter_map(|v| v.downcast::<NSTextField>().ok()) {
        // SAFETY: walking up the view tree on the main thread.
        let (mut ok, mut a) = (f.alphaValue() > 0.99 && !f.isHiddenOrHasHiddenAncestor() && f.frame().size.width > 10.0, unsafe { f.superview() });
        while let Some(v) = a {
            ok &= v.alphaValue() > 0.99 && v.downcast_ref::<objc2_app_kit::NSOutlineView>().is_none();
            // SAFETY: as above.
            a = unsafe { v.superview() };
        }
        if ok {
            out.push(f.stringValue().to_string());
        }
    }
    Ok(out)
}

/// The colour of the icon of the outline's row titled `name` (as
/// `Color`'s name: "Green"), or None.
#[pyfunction]
#[pyo3(signature = (name, *, index=0, window=None))]
fn outline_icon_color(name: &str, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Option<String>> {
    let w = self::window(window)?;
    let ov = outline_at(&w, index)?;
    let Some(row) = (0..ov.numberOfRows()).find(|&r| row_title(&ov, r).as_deref() == Some(name)) else { return Ok(None) };
    let Some(cell) = ov.viewAtColumn_row_makeIfNecessary(0, row, true).and_then(|v| v.downcast::<objc2_app_kit::NSTableCellView>().ok()) else { return Ok(None) };
    // SAFETY: reading the cell's outlet on the main thread.
    let image = unsafe { cell.imageView() };
    Ok(image.and_then(|i| i.contentTintColor()).and_then(|c| fk::Color::from_ns(&c)).map(|c| format!("{c:?}")))
}

/// Sets the window's (first) time picker to `hour:minute` and sends its
/// action, as picking a time does. False without one.
#[pyfunction]
#[pyo3(signature = (hour, minute, *, window=None))]
fn set_time(hour: isize, minute: isize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    use objc2_foundation::{NSCalendar, NSCalendarOptions};
    let w = self::window(window)?;
    let Some(p) = views(&w).into_iter().find_map(|v| v.downcast::<objc2_app_kit::NSDatePicker>().ok()) else { return Ok(false) };
    let Some(d) = NSCalendar::currentCalendar().dateBySettingHour_minute_second_ofDate_options(hour, minute, 0, &p.dateValue(), NSCalendarOptions::empty()) else { return Ok(false) };
    p.setDateValue(&d);
    // SAFETY: the picker's own action, sent to its own target.
    Ok(unsafe { p.sendAction_to(p.action(), p.target().as_deref()) })
}

// ---- notifications ----

/// From now on `notify` records notifications instead of posting them.
#[pyfunction]
fn hold_notifications() {
    fk::testing::hold_notifications();
}

/// The notifications recorded since `hold_notifications`, oldest first:
/// dicts with id, title, subtitle, body, sound and daily ((hour, minute)
/// or None).
#[pyfunction]
fn sent_notifications(py: Python<'_>) -> PyResult<Vec<Bound<'_, PyDict>>> {
    fk::testing::sent_notifications()
        .into_iter()
        .map(|n| {
            let d = PyDict::new(py);
            d.set_item("id", n.id)?;
            d.set_item("title", n.title)?;
            d.set_item("subtitle", n.subtitle)?;
            d.set_item("body", n.body)?;
            d.set_item("sound", n.sound)?;
            d.set_item("daily", n.daily)?;
            Ok(d)
        })
        .collect()
}

/// Runs the click action of the notification `id`; false if it has none.
#[pyfunction]
fn click_notification(id: &str) -> bool {
    fk::testing::click_notification(id)
}

// ---- menu-bar extras ----

fn extra(index: usize) -> PyResult<(Retained<objc2_app_kit::NSStatusItem>, Option<Retained<objc2_app_kit::NSPopover>>)> {
    fk::testing::menu_bar_extras().into_iter().nth(index).ok_or_else(|| pyo3::exceptions::PyLookupError::new_err(format!("no menu-bar extra #{index}")))
}

fn mtm() -> objc2::MainThreadMarker {
    objc2::MainThreadMarker::new().expect("on the main thread")
}

/// The app's menu-bar extras' titles, oldest first.
#[pyfunction]
fn menu_bar_titles() -> Vec<String> {
    fk::testing::menu_bar_extras().into_iter().map(|(i, _)| i.button(mtm()).map(|b| b.title().to_string()).unwrap_or_default()).collect()
}

/// Clicks the menu-bar extra `index`, as the user does (its panel or menu
/// opens).
#[pyfunction]
#[pyo3(signature = (index=0))]
fn menu_bar_click(index: usize) -> PyResult<bool> {
    let (item, _) = extra(index)?;
    let Some(b) = item.button(mtm()) else { return Ok(false) };
    // SAFETY: clicking a button on the main thread.
    unsafe { b.performClick(None) };
    Ok(true)
}

fn panel_view(index: usize) -> PyResult<Option<Retained<NSView>>> {
    let (_, popover) = extra(index)?;
    Ok(popover.and_then(|p| p.contentViewController()).map(|c| c.view()))
}

/// Whether the panel of the menu-bar extra `index` is showing.
#[pyfunction]
#[pyo3(signature = (index=0))]
fn menu_bar_panel_shown(index: usize) -> PyResult<bool> {
    Ok(extra(index)?.1.is_some_and(|p| p.isShown()))
}

/// The labels in the panel of the menu-bar extra `index`, with whether
/// each lies wholly inside the panel.
#[pyfunction]
#[pyo3(signature = (index=0))]
fn menu_bar_panel_labels(index: usize) -> PyResult<Vec<(String, bool)>> {
    let Some(c) = panel_view(index)? else { return Ok(Vec::new()) };
    let mut all = Vec::new();
    all_views(&c, &mut all);
    let b = c.bounds();
    Ok(all
        .into_iter()
        .filter_map(|v| v.downcast::<NSTextField>().ok())
        .map(|f| {
            let r = f.convertRect_toView(f.bounds(), Some(&c));
            (f.stringValue().to_string(), r.origin.y >= b.origin.y && r.origin.y + r.size.height <= b.origin.y + b.size.height)
        })
        .collect())
}

/// Closes the panel of the menu-bar extra `index`.
#[pyfunction]
#[pyo3(signature = (index=0))]
fn menu_bar_close(index: usize) -> PyResult<()> {
    if let Some(p) = extra(index)?.1 {
        p.close();
    }
    Ok(())
}

// ---- PDFs ----

/// The text of a PDF (PDFKit's reading of it); "" if it can't be read.
#[pyfunction]
fn pdf_text(data: Vec<u8>) -> String {
    let bytes = objc2_foundation::NSData::with_bytes(&data);
    // SAFETY: PDFKit's class and initialiser (nil when unreadable), and
    // -string, on the main thread.
    unsafe {
        let Some(cls) = objc2::runtime::AnyClass::get(c"PDFDocument") else { return String::new() };
        let doc: objc2::rc::Allocated<objc2::runtime::AnyObject> = objc2::msg_send![cls, alloc];
        let doc: Option<Retained<objc2::runtime::AnyObject>> = objc2::msg_send![doc, initWithData: &*bytes];
        let Some(doc) = doc else { return String::new() };
        let s: Option<Retained<NSString>> = objc2::msg_send![&*doc, string];
        s.map(|s| s.to_string()).unwrap_or_default()
    }
}

/// (description, role, width, height) of each canvas or chart whose
/// description starts with `prefix`.
#[pyfunction]
#[pyo3(signature = (prefix="", *, window=None))]
fn canvas_info(prefix: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<(String, String, f64, f64)>> {
    let w = self::window(window)?;
    Ok(canvases_in(&w, prefix)
        .iter()
        .map(|v| {
            // SAFETY: NSView answers accessibilityRole (NSAccessibility).
            let role: Option<Retained<NSString>> = unsafe { objc2::msg_send![&**v, accessibilityRole] };
            let f = v.frame();
            (label_of(v), role.map(|r| r.to_string()).unwrap_or_default(), f.size.width, f.size.height)
        })
        .collect())
}

/// Scrolls a canvas or chart by `dx, dy` with the pointer at `x, y`, as a
/// trackpad would; whether it used the scroll.
#[pyfunction]
#[pyo3(signature = (prefix, dx, dy, x, y, *, index=0, window=None))]
#[allow(clippy::too_many_arguments)]
fn canvas_scroll(prefix: &str, dx: f64, dy: f64, x: f64, y: f64, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let v = canvas_at(prefix, index, window)?;
    Ok(fk::testing::canvas_scroll(&v, dx, dy, x, y))
}

/// Pinches a canvas or chart by `amount` (0.5 is 50% larger) at `x, y`;
/// whether it used it.
#[pyfunction]
#[pyo3(signature = (prefix, amount, x, y, *, index=0, window=None))]
fn canvas_magnify(prefix: &str, amount: f64, x: f64, y: f64, index: usize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let v = canvas_at(prefix, index, window)?;
    Ok(fk::testing::canvas_magnify(&v, amount, x, y))
}

// ---- tabs and widgets ----

fn first<T: objc2::DowncastTarget + objc2::ClassType>(w: &fk::WindowRef) -> PyResult<Retained<T>> {
    all(w).into_iter().find_map(|v| v.downcast::<T>().ok()).ok_or_else(|| pyo3::exceptions::PyLookupError::new_err(format!("no {} in {:?}", T::NAME, w.title())))
}

/// The window's tab view: its style ("segmented" for a tabless one under a
/// segmented control, "bordered"), its tabs, the one shown, and the
/// segments of the window's segmented control (None without one).
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn tab_view<'py>(py: Python<'py>, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Bound<'py, PyDict>> {
    use objc2_app_kit::{NSSegmentedControl, NSTabView, NSTabViewType};
    let w = self::window(window)?;
    let tv = first::<NSTabView>(&w)?;
    let style = match tv.tabViewType() {
        NSTabViewType::NoTabsNoBorder => "segmented",
        NSTabViewType::TopTabsBezelBorder => "bordered",
        _ => "other",
    };
    let d = PyDict::new(py);
    d.set_item("style", style)?;
    d.set_item("tabs", tv.numberOfTabViewItems())?;
    d.set_item("selected", tv.selectedTabViewItem().map(|t| tv.indexOfTabViewItem(&t)))?;
    d.set_item("segments", all(&w).into_iter().find_map(|v| v.downcast::<NSSegmentedControl>().ok()).map(|s| s.segmentCount()))?;
    Ok(d)
}

/// Chooses the tab at `index`, as a click on it does.
#[pyfunction]
#[pyo3(signature = (index, *, window=None))]
fn select_tab(index: isize, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    first::<objc2_app_kit::NSTabView>(&w)?.selectTabViewItemAtIndex(index);
    Ok(())
}

fn level_style(l: &objc2_app_kit::NSLevelIndicator) -> &'static str {
    use objc2_app_kit::NSLevelIndicatorStyle as S;
    match l.levelIndicatorStyle() {
        S::Rating => "rating",
        S::ContinuousCapacity => "continuous",
        S::DiscreteCapacity => "discrete",
        _ => "relevancy",
    }
}

/// The window's level indicators (gauges and ratings): style ("rating",
/// "continuous", "discrete"), value, warning, critical, editable.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn level_indicators<'py>(py: Python<'py>, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<Bound<'py, PyDict>>> {
    let w = self::window(window)?;
    all(&w)
        .into_iter()
        .filter_map(|v| v.downcast::<objc2_app_kit::NSLevelIndicator>().ok())
        .map(|l| {
            let d = PyDict::new(py);
            d.set_item("style", level_style(&l))?;
            d.set_item("value", l.doubleValue())?;
            d.set_item("warning", l.warningValue())?;
            d.set_item("critical", l.criticalValue())?;
            d.set_item("editable", l.isEditable())?;
            Ok(d)
        })
        .collect()
}

/// Sets the first level indicator of `style` to `value` and sends its
/// action, as a click on a star does.
#[pyfunction]
#[pyo3(signature = (style, value, *, window=None))]
fn set_level(style: &str, value: f64, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let Some(l) = all(&w).into_iter().filter_map(|v| v.downcast::<objc2_app_kit::NSLevelIndicator>().ok()).find(|l| level_style(l) == style) else { return Ok(false) };
    l.setDoubleValue(value);
    Ok(fk::testing::send_action(&l))
}

/// The window's token field's tokens.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn tokens(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<String>> {
    let w = self::window(window)?;
    let f = first::<objc2_app_kit::NSTokenField>(&w)?;
    Ok(f.objectValue()
        .and_then(|o| o.downcast::<objc2_foundation::NSArray>().ok())
        .map(|a| a.iter().filter_map(|o| o.downcast::<NSString>().ok()).map(|s| s.to_string()).collect())
        .unwrap_or_default())
}

/// Sets the token field's tokens as editing does (with the change
/// notification).
#[pyfunction]
#[pyo3(signature = (tokens, *, window=None))]
fn set_tokens(tokens: Vec<String>, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<()> {
    let w = self::window(window)?;
    let f = first::<objc2_app_kit::NSTokenField>(&w)?;
    let strings: Vec<Retained<NSString>> = tokens.iter().map(|t| NSString::from_str(t)).collect();
    let array = objc2_foundation::NSArray::from_retained_slice(&strings);
    // SAFETY: an array of strings is a token field's value; AppKit's
    // notification name, posted for the field.
    unsafe {
        f.setObjectValue(Some(&array));
        objc2_foundation::NSNotificationCenter::defaultCenter().postNotificationName_object(objc2_app_kit::NSControlTextDidChangeNotification, Some(&*f));
    }
    Ok(())
}

/// What the token field offers as completions for `typed`.
#[pyfunction]
#[pyo3(signature = (typed, *, window=None))]
fn token_completions(typed: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Vec<String>> {
    let w = self::window(window)?;
    let f = first::<objc2_app_kit::NSTokenField>(&w)?;
    let Some(delegate) = f.delegate() else { return Ok(Vec::new()) };
    let mut selected: isize = -1;
    // SAFETY: Ferrokit's delegate implements the completions method.
    let result: Option<Retained<objc2_foundation::NSArray>> = unsafe {
        objc2::msg_send![&*delegate, tokenField: &*f, completionsForSubstring: &*NSString::from_str(typed), indexOfToken: 0isize, indexOfSelectedItem: &mut selected]
    };
    Ok(result.map(|a| a.iter().filter_map(|o| o.downcast::<NSString>().ok()).map(|s| s.to_string()).collect()).unwrap_or_default())
}

/// The path control's path and height.
#[pyfunction]
#[pyo3(signature = (*, window=None))]
fn path_shown(window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<(Option<String>, f64)> {
    let w = self::window(window)?;
    let p = first::<objc2_app_kit::NSPathControl>(&w)?;
    Ok((p.URL().and_then(|u| u.path()).map(|p| p.to_string()), p.frame().size.height))
}

/// Chooses `path` in the path control, as clicking a folder does.
#[pyfunction]
#[pyo3(signature = (path, *, window=None))]
fn choose_path(path: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let p = first::<objc2_app_kit::NSPathControl>(&w)?;
    p.setURL(Some(&objc2_foundation::NSURL::fileURLWithPath(&NSString::from_str(path))));
    Ok(fk::testing::send_action(&p))
}

/// The link titled `title`: (its URL, VoiceOver's role, selectable).
#[pyfunction]
#[pyo3(signature = (title, *, window=None))]
fn link_info(title: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Option<(Option<String>, String, bool)>> {
    let w = self::window(window)?;
    let Some(f) = all(&w).into_iter().filter_map(|v| v.downcast::<NSTextField>().ok()).find(|f| f.stringValue().to_string() == title) else { return Ok(None) };
    let attrs = f.attributedStringValue();
    // SAFETY: reading an attribute at index 0 of a non-empty string; the
    // role through NSAccessibility.
    let (url, role) = unsafe {
        let url = attrs.attribute_atIndex_effectiveRange(objc2_app_kit::NSLinkAttributeName, 0, std::ptr::null_mut());
        let role: Option<Retained<NSString>> = objc2::msg_send![&*f, accessibilityRole];
        (url, role)
    };
    let url = url.and_then(|u| u.downcast::<objc2_foundation::NSURL>().ok()).and_then(|u| u.absoluteString()).map(|s| s.to_string());
    Ok(Some((url, role.map(|r| r.to_string()).unwrap_or_default(), f.isSelectable())))
}

/// The tooltip of the button titled `title`.
#[pyfunction]
#[pyo3(signature = (title, *, window=None))]
fn tooltip_of(title: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Option<String>> {
    let w = self::window(window)?;
    Ok(all(&w).into_iter().filter_map(|v| v.downcast::<objc2_app_kit::NSButton>().ok()).find(|b| b.title().to_string() == title).and_then(|b| b.toolTip()).map(|t| t.to_string()))
}

/// Whether the button (a radio button, a checkbox) titled `title` is on.
#[pyfunction]
#[pyo3(signature = (title, *, window=None))]
fn is_on(title: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<Option<bool>> {
    let w = self::window(window)?;
    Ok(all(&w).into_iter().filter_map(|v| v.downcast::<objc2_app_kit::NSButton>().ok()).find(|b| b.title().to_string() == title).map(|b| b.state() == objc2_app_kit::NSControlStateValueOn))
}

/// Clicks the button titled `title` (in any tab pane), as the mouse does.
#[pyfunction]
#[pyo3(signature = (title, *, window=None))]
fn click_button(title: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<bool> {
    let w = self::window(window)?;
    let Some(b) = all(&w).into_iter().filter_map(|v| v.downcast::<objc2_app_kit::NSButton>().ok()).find(|b| b.title().to_string() == title) else { return Ok(false) };
    // SAFETY: a click on a button of this window, on the main thread.
    unsafe { b.performClick(None) };
    Ok(true)
}

/// The width of the button titled `title` (0 if it isn't laid out).
#[pyfunction]
#[pyo3(signature = (title, *, window=None))]
fn button_width(title: &str, window: Option<PyRef<'_, PyWindowRef>>) -> PyResult<f64> {
    let w = self::window(window)?;
    Ok(all(&w).into_iter().filter_map(|v| v.downcast::<objc2_app_kit::NSButton>().ok()).find(|b| b.title().to_string() == title).map_or(0.0, |b| b.frame().size.width))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    for f in [
        wrap_pyfunction!(canvases, m)?,
        wrap_pyfunction!(canvas_click, m)?,
        wrap_pyfunction!(canvas_png, m)?,
        wrap_pyfunction!(click_view, m)?,
        wrap_pyfunction!(hover_view, m)?,
        wrap_pyfunction!(visible_labels, m)?,
        wrap_pyfunction!(outline_icon_color, m)?,
        wrap_pyfunction!(set_time, m)?,
        wrap_pyfunction!(hold_notifications, m)?,
        wrap_pyfunction!(sent_notifications, m)?,
        wrap_pyfunction!(click_notification, m)?,
        wrap_pyfunction!(menu_bar_titles, m)?,
        wrap_pyfunction!(menu_bar_click, m)?,
        wrap_pyfunction!(menu_bar_panel_shown, m)?,
        wrap_pyfunction!(menu_bar_panel_labels, m)?,
        wrap_pyfunction!(menu_bar_close, m)?,
        wrap_pyfunction!(pdf_text, m)?,
        wrap_pyfunction!(canvas_info, m)?,
        wrap_pyfunction!(canvas_scroll, m)?,
        wrap_pyfunction!(canvas_magnify, m)?,
        wrap_pyfunction!(tab_view, m)?,
        wrap_pyfunction!(select_tab, m)?,
        wrap_pyfunction!(level_indicators, m)?,
        wrap_pyfunction!(set_level, m)?,
        wrap_pyfunction!(tokens, m)?,
        wrap_pyfunction!(set_tokens, m)?,
        wrap_pyfunction!(token_completions, m)?,
        wrap_pyfunction!(path_shown, m)?,
        wrap_pyfunction!(choose_path, m)?,
        wrap_pyfunction!(link_info, m)?,
        wrap_pyfunction!(tooltip_of, m)?,
        wrap_pyfunction!(is_on, m)?,
        wrap_pyfunction!(click_button, m)?,
        wrap_pyfunction!(button_width, m)?,
    ] {
        let name = format!("_t_{}", f.getattr("__name__")?.extract::<String>()?);
        m.add(name, f)?;
    }
    Ok(())
}
