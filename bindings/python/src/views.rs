//! Views and layout: the `View` type with its modifiers, text, stacks,
//! grids, splits, scrolling, dynamic regions, lists of items and charts.

use std::collections::HashMap;

use crate::prelude::*;

/// A view: built into AppKit views the first time its window shows it. Each
/// view goes in one place; every modifier returns a new view.
#[pyclass(unsendable, name = "View", module = "ferrokit")]
pub(crate) struct PyView {
    pub(crate) v: Option<Inner>,
}

/// A view, or one with modifiers still being added: Rust's `view.on_click(..)
/// .accessibility_label(..)` is one `Modified`, so the label names the
/// clickable view; the chain stays open here the same way.
pub(crate) enum Inner {
    Any(fk::AnyView),
    Chain(Box<fk::Modified<fk::AnyView>>),
}

impl PyView {
    pub(crate) fn new(v: impl fk::View) -> Self {
        PyView { v: Some(Inner::Any(fk::AnyView::new(v))) }
    }
    pub(crate) fn take(&mut self) -> PyResult<fk::AnyView> {
        match self.v.take() {
            Some(Inner::Any(v)) => Ok(v),
            Some(Inner::Chain(m)) => Ok(fk::AnyView::new(*m)),
            None => Err(PyRuntimeError::new_err("this view is already used somewhere else (make a new one)")),
        }
    }
    fn take_inner(&mut self) -> PyResult<Inner> {
        self.v.take().ok_or_else(|| PyRuntimeError::new_err("this view is already used somewhere else (make a new one)"))
    }
}

pub(crate) fn take_view(v: &Bound<'_, PyAny>) -> PyResult<fk::AnyView> {
    v.extract::<PyRefMut<'_, PyView>>()?.take()
}

/// A modifier that ends the chain (`frame`).
fn modified(slf: &mut PyView, f: impl FnOnce(fk::AnyView) -> PyResult<fk::AnyView>) -> PyResult<PyView> {
    Ok(PyView { v: Some(Inner::Any(f(slf.take()?)?)) })
}

/// A modifier added to the view's open `Modified` (`v` is that, or the plain
/// view, whose `ViewExt` method starts one, as in Rust).
macro_rules! chain {
    ($slf:expr, |$v:ident| $body:expr) => {{
        let r: PyResult<fk::Modified<fk::AnyView>> = match $slf.take_inner()? {
            Inner::Chain($v) => {
                let $v = *$v;
                $body
            }
            Inner::Any($v) => $body,
        };
        Ok(PyView { v: Some(Inner::Chain(Box::new(r?))) })
    }};
}

#[pymethods]
impl PyView {
    /// Inset on all sides, in points; or (horizontal, vertical).
    pub(crate) fn padding(&mut self, points: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let p = if let Ok((h, v)) = points.extract::<(f64, f64)>() {
            (h, v)
        } else {
            let p: f64 = points.extract()?;
            (p, p)
        };
        chain!(self, |v| Ok(v.padding_xy(p.0, p.1)))
    }
    /// A fixed width.
    pub(crate) fn width(&mut self, points: f64) -> PyResult<PyView> {
        chain!(self, |v| Ok(v.width(points)))
    }
    /// A fixed height.
    pub(crate) fn height(&mut self, points: f64) -> PyResult<PyView> {
        chain!(self, |v| Ok(v.height(points)))
    }
    /// A fixed size.
    pub(crate) fn frame(&mut self, width: f64, height: f64) -> PyResult<PyView> {
        modified(self, |v| Ok(fk::AnyView::new(v.frame(width, height))))
    }
    /// At least `points` wide.
    pub(crate) fn min_width(&mut self, points: f64) -> PyResult<PyView> {
        chain!(self, |v| Ok(v.min_width(points)))
    }
    /// At least `points` tall.
    pub(crate) fn min_height(&mut self, points: f64) -> PyResult<PyView> {
        chain!(self, |v| Ok(v.min_height(points)))
    }
    /// Takes all the width its container offers.
    pub(crate) fn fill_width(&mut self) -> PyResult<PyView> {
        chain!(self, |v| Ok(v.fill_width()))
    }
    /// Takes all the height its container offers.
    pub(crate) fn fill_height(&mut self) -> PyResult<PyView> {
        chain!(self, |v| Ok(v.fill_height()))
    }
    /// The font of the text inside: a style ("headline", "body bold",
    /// "13 monospaced") or a size.
    pub(crate) fn font(&mut self, font: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let f = crate::values::font(font)?;
        chain!(self, |v| Ok(v.font(f)))
    }
    /// The colour of the text and symbols inside: a name ("secondary"), a
    /// hex string, a tuple, or a function computing one.
    pub(crate) fn color(&mut self, color: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let c = color_value(color, "a view's colour")?;
        chain!(self, |v| Ok(with_value!(c, |x| v.color(x))))
    }
    /// A background colour behind the view and its padding.
    pub(crate) fn background(&mut self, color: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let c = color_value(color, "a view's background")?;
        chain!(self, |v| Ok(with_value!(c, |x| v.background(x))))
    }
    /// Rounds the corners of the background and border.
    pub(crate) fn corner_radius(&mut self, points: f64) -> PyResult<PyView> {
        chain!(self, |v| Ok(v.corner_radius(points)))
    }
    /// A border `width` points wide.
    #[pyo3(signature = (color, width=1.0))]
    pub(crate) fn border(&mut self, color: &Bound<'_, PyAny>, width: f64) -> PyResult<PyView> {
        let c = crate::values::color(color)?;
        chain!(self, |v| Ok(v.border(c, width)))
    }
    /// The view at `opacity` (0–1), or a function computing it.
    pub(crate) fn opacity(&mut self, opacity: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let o = value(opacity, "a view's opacity", 1.0, |x| x.extract())?;
        chain!(self, |v| Ok(with_value!(o, |x| v.opacity(x))))
    }
    /// Disables the view's controls while `when` is true (a bool, or a
    /// function reading signals).
    pub(crate) fn disabled(&mut self, when: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let w = bool_value(when, "a view's disabled")?;
        chain!(self, |v| Ok(with_value!(w, |x| v.disabled(x))))
    }
    /// Hides the view while `when` is true; it takes no room then.
    pub(crate) fn hidden(&mut self, when: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let w = bool_value(when, "a view's hidden")?;
        chain!(self, |v| Ok(with_value!(w, |x| v.hidden(x))))
    }
    /// A tooltip (fixed, or a function).
    pub(crate) fn tooltip(&mut self, text: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let t = string_value(text, "a tooltip")?;
        chain!(self, |v| Ok(with_value!(t, |x| v.tooltip(x))))
    }
    /// The name VoiceOver reads for the view's controls.
    pub(crate) fn accessibility_label(&mut self, label: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let t = string_value(label, "an accessibility label")?;
        chain!(self, |v| Ok(with_value!(t, |x| v.accessibility_label(x))))
    }
    /// What VoiceOver reads as the view's value.
    pub(crate) fn accessibility_value(&mut self, value: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let t = string_value(value, "an accessibility value")?;
        chain!(self, |v| Ok(with_value!(t, |x| v.accessibility_value(x))))
    }
    /// Makes the whole view clickable.
    pub(crate) fn on_click(&mut self, action: Py<PyAny>) -> PyResult<PyView> {
        chain!(self, |v| Ok(v.on_click(move || {
            call0("an on_click", &action);
        })))
    }
    /// `action(inside)` as the pointer enters (True) and leaves (False).
    pub(crate) fn on_hover(&mut self, action: Py<PyAny>) -> PyResult<PyView> {
        chain!(self, |v| Ok(v.on_hover(move |inside| {
            call1("an on_hover", &action, |py| pyo3::types::PyBool::new(py, inside).to_owned().into_any());
        })))
    }
    /// A drop shadow under the view's background: "soft", "floating" or a
    /// `Shadow`.
    pub(crate) fn shadow(&mut self, shadow: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let s = crate::visual::shadow(shadow)?;
        chain!(self, |v| Ok(v.shadow(s)))
    }
    /// A system material behind the view and its padding: "sidebar",
    /// "header", "titlebar", "menu", "popover", "hud", "sheet", "window",
    /// "content", "under_window", "under_page", "selection" or "tooltip".
    pub(crate) fn material(&mut self, material: &str) -> PyResult<PyView> {
        let m = crate::visual::material(material)?;
        chain!(self, |v| Ok(v.material(m)))
    }
    /// Liquid Glass behind the view: "regular", "clear", or a colour to
    /// tint it (a translucent material before macOS 26).
    #[pyo3(signature = (glass=None))]
    pub(crate) fn glass(&mut self, glass: Option<&Bound<'_, PyAny>>) -> PyResult<PyView> {
        let g = glass.map(crate::visual::glass).transpose()?.unwrap_or(fk::Glass::Regular);
        chain!(self, |v| Ok(v.glass(g)))
    }
    /// How the view comes and goes inside `animated`: "fade", "slide", or
    /// "slide:leading" (below, above, leading, trailing).
    pub(crate) fn transition(&mut self, transition: &str) -> PyResult<PyView> {
        let t = crate::visual::transition(transition)?;
        chain!(self, |v| Ok(v.transition(t)))
    }
    /// When one view with this `id` goes and another comes in one
    /// `animated` change, the new one starts where the old one was.
    pub(crate) fn matched_geometry(&mut self, id: &str) -> PyResult<PyView> {
        chain!(self, |v| Ok(v.matched_geometry(id)))
    }
    /// A background of `color` while the pointer is over the view.
    pub(crate) fn hover_highlight(&mut self, color: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let c = crate::values::color(color)?;
        chain!(self, |v| Ok(v.hover_highlight(c)))
    }
    /// Shows `content()` (a View) in a popover pointing at this view while
    /// the bool signal `shown` is true; `edge` is "below" (default),
    /// "above", "leading" or "trailing".
    #[pyo3(signature = (shown, content, *, edge="below"))]
    pub(crate) fn popover(&mut self, shown: PyRef<'_, PySignal>, content: Py<PyAny>, edge: &str) -> PyResult<PyView> {
        let (s, e) = (shown.typed::<bool>()?, crate::visual::edge(edge)?);
        chain!(self, |v| Ok(v.popover_on(e, &s, move || crate::visual::build_view("a popover's content", &content))))
    }
    /// A right-click menu of menu items.
    pub(crate) fn context_menu(&mut self, items: &Bound<'_, PyAny>) -> PyResult<PyView> {
        let items = crate::menus::menu_items(items)?;
        chain!(self, |v| Ok(v.context_menu(items)))
    }
    /// Publishes `value` under `name` while the focus is in this view, for
    /// `focused_value(name)`: what a menu command acts on (the selected
    /// note of the focused list, the editor's document).
    pub(crate) fn focused_value(&mut self, name: String, value: Py<PyAny>) -> PyResult<PyView> {
        // Ferrokit keys focused values by a static name: each name is kept
        // once (an app has a few).
        thread_local! {
            static NAMES: RefCell<std::collections::HashSet<&'static str>> = RefCell::default();
        }
        let name: &'static str = NAMES.with_borrow_mut(|names| match names.get(name.as_str()) {
            Some(n) => *n,
            None => {
                let n: &'static str = Box::leak(name.into_boxed_str());
                names.insert(n);
                n
            }
        });
        chain!(self, |v| Ok(v.focused_value(name, Val(value))))
    }
    /// Handles `command` while the focus is in this view; with `enabled`,
    /// only while it returns true.
    #[pyo3(signature = (command, action, enabled=None))]
    pub(crate) fn on_command(&mut self, command: &str, action: Py<PyAny>, enabled: Option<Py<PyAny>>) -> PyResult<PyView> {
        let c = crate::menus::command(command);
        let run = move || {
            call0("a command's action", &action);
        };
        chain!(self, |v| Ok(match enabled {
            None => v.on_command(c, run),
            Some(e) => v.on_command_when(c, move || crate::menus::truthy("a command's enabled", &e), run),
        }))
    }
}

// ---- text ----

/// A string, or a callable computing one from signals.
pub(crate) fn text_value(content: Py<PyAny>) -> Box<dyn Fn() -> String> {
    let fixed = Python::attach(|py| content.bind(py).cast::<PyString>().ok().map(|s| s.to_string()));
    match fixed {
        Some(s) => Box::new(move || s.clone()),
        None => Box::new(move || call0("a text's value", &content).map(|v| py_str(&v)).unwrap_or_default()),
    }
}

/// Text: fixed, or a callable computing it (updated in place). `wrap` lets
/// it run onto more lines; `truncate` shortens it with "…".
#[pyfunction]
#[pyo3(signature = (content, *, font=None, color=None, wrap=false, truncate=false))]
pub(crate) fn text(content: Py<PyAny>, font: Option<&Bound<'_, PyAny>>, color: Option<&Bound<'_, PyAny>>, wrap: bool, truncate: bool) -> PyResult<PyView> {
    let mut t = fk::text(text_value(content));
    if let Some(f) = font {
        t = t.font(crate::values::font(f)?);
    }
    if let Some(c) = color {
        let c = color_value(c, "a text's colour")?;
        t = with_value!(c, |x| t.color(x));
    }
    if wrap {
        t = t.wrap();
    }
    if truncate {
        t = t.truncate();
    }
    Ok(PyView::new(t))
}

// ---- layout ----

pub(crate) fn children(views: &Bound<'_, PyTuple>) -> PyResult<Vec<fk::AnyView>> {
    let mut out = Vec::new();
    for v in views.iter() {
        // A list among the children is spliced in: `vstack(header, rows)`.
        if v.cast::<PyList>().is_ok() {
            for x in v.try_iter()? {
                out.push(take_view(&x?)?);
            }
        } else {
            out.push(take_view(&v)?);
        }
    }
    Ok(out)
}

/// Children top to bottom. `align`: "start", "center" or "end".
#[pyfunction]
#[pyo3(signature = (*views, spacing=None, align=None))]
pub(crate) fn vstack(views: &Bound<'_, PyTuple>, spacing: Option<f64>, align: Option<&str>) -> PyResult<PyView> {
    let mut s = fk::vstack(children(views)?);
    if let Some(p) = spacing {
        s = s.spacing(p);
    }
    if let Some(a) = align {
        s = s.alignment(crate::values::align(a)?);
    }
    Ok(PyView::new(s))
}

/// Children left to right.
#[pyfunction]
#[pyo3(signature = (*views, spacing=None, align=None))]
pub(crate) fn hstack(views: &Bound<'_, PyTuple>, spacing: Option<f64>, align: Option<&str>) -> PyResult<PyView> {
    let mut s = fk::hstack(children(views)?);
    if let Some(p) = spacing {
        s = s.spacing(p);
    }
    if let Some(a) = align {
        s = s.alignment(crate::values::align(a)?);
    }
    Ok(PyView::new(s))
}

/// Children on top of one another, the first at the back; `align` is
/// (across, down).
#[pyfunction]
#[pyo3(signature = (*views, align=None))]
pub(crate) fn zstack(views: &Bound<'_, PyTuple>, align: Option<(String, String)>) -> PyResult<PyView> {
    let mut s = fk::zstack(children(views)?);
    if let Some((h, v)) = align {
        s = s.alignment(crate::values::align(&h)?, crate::values::align(&v)?);
    }
    Ok(PyView::new(s))
}

/// Rows of cells in aligned columns. `align` maps a column to "start",
/// "center" or "end" (`{0: "end"}` right-aligns a label column).
#[pyfunction]
#[pyo3(signature = (rows, spacing=None, align=None))]
pub(crate) fn grid(rows: &Bound<'_, PyAny>, spacing: Option<(f64, f64)>, align: Option<HashMap<usize, String>>) -> PyResult<PyView> {
    let mut built: Vec<Vec<fk::AnyView>> = Vec::new();
    for row in rows.try_iter()? {
        let mut cells = Vec::new();
        for cell in row?.try_iter()? {
            cells.push(take_view(&cell?)?);
        }
        built.push(cells);
    }
    let mut g = fk::grid(built);
    if let Some((c, r)) = spacing {
        g = g.spacing(c, r);
    }
    for (column, a) in align.unwrap_or_default() {
        g = g.align_column(column, crate::values::align(&a)?);
    }
    Ok(PyView::new(g))
}

/// Panes side by side with draggable dividers: `position` is the first
/// divider's, `trailing` the last pane's width; `stacked` puts them top to
/// bottom; `remember` keeps the user's divider position under that name;
/// `collapsible` maps a pane's index to a `Signal[bool]`: the pane
/// collapses while it's true, and dragging it shut sets it.
#[pyfunction]
#[pyo3(signature = (*views, position=None, trailing=None, stacked=false, remember=None, collapsible=None))]
pub(crate) fn split(
    views: &Bound<'_, PyTuple>,
    position: Option<f64>,
    trailing: Option<f64>,
    stacked: bool,
    remember: Option<&str>,
    collapsible: Option<HashMap<usize, PyRef<'_, PySignal>>>,
) -> PyResult<PyView> {
    let mut s = fk::split(children(views)?);
    for (i, c) in collapsible.unwrap_or_default() {
        s = s.collapsible(i, &c.typed::<bool>()?);
    }
    if let Some(p) = position {
        s = s.position(p);
    }
    if let Some(t) = trailing {
        s = s.trailing(t);
    }
    if stacked {
        s = s.stacked();
    }
    if let Some(name) = remember {
        s = s.remember(name);
    }
    Ok(PyView::new(s))
}

/// Flexible empty space.
#[pyfunction]
pub(crate) fn spacer() -> PyView {
    PyView::new(fk::spacer())
}

/// A separator line across its stack.
#[pyfunction]
pub(crate) fn divider() -> PyView {
    PyView::new(fk::divider())
}

/// Vertically scrolling content.
#[pyfunction]
pub(crate) fn scroll(view: &Bound<'_, PyAny>) -> PyResult<PyView> {
    Ok(PyView::new(fk::scroll(take_view(view)?)))
}

/// A region rebuilt from `build()` (which returns a view) whenever the
/// signals it reads change. Prefer views that update in place where you can.
#[pyfunction]
pub(crate) fn dynamic(build: Py<PyAny>) -> PyView {
    PyView::new(fk::dynamic(move || {
        Python::attach(|py| match build.call0(py).and_then(|v| take_view(v.bind(py))) {
            Ok(v) => v,
            Err(e) => {
                report(py, "dynamic's build", &e);
                fk::AnyView::new(fk::text("(failed: see the terminal)"))
            }
        })
    }))
}

/// An item of `for_each`: its Python value and its key.
#[derive(Clone)]
pub(crate) struct Keyed {
    pub(crate) key: Val,
    pub(crate) item: Val,
}

/// A `for_each` key, compared and hashed as Python does.
#[derive(Clone)]
pub(crate) struct Key(pub(crate) Val);

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        Python::attach(|py| self.0.0.bind(py).eq(other.0.0.bind(py)).unwrap_or(false))
    }
}
impl Eq for Key {}
impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        Python::attach(|py| self.0.0.bind(py).hash().unwrap_or(0)).hash(state)
    }
}

impl fk::Identifiable for Keyed {
    type Id = Key;
    fn id(&self) -> Key {
        Key(self.key.clone())
    }
}

/// One view per item of `items()` (re-run when the signals it reads
/// change): items whose `key(item)` is still there keep their views; new
/// ones are built with `row(item)`, removed ones go. `key` defaults to the
/// item itself.
#[pyfunction]
#[pyo3(signature = (items, row, key=None))]
pub(crate) fn for_each(items: Py<PyAny>, row: Py<PyAny>, key: Option<Py<PyAny>>) -> PyView {
    PyView::new(fk::for_each(
        move || {
            Python::attach(|py| {
                let list = match items.call0(py) {
                    Ok(l) => l,
                    Err(e) => {
                        report(py, "for_each's items", &e);
                        return Vec::new();
                    }
                };
                let mut out = Vec::new();
                let iter = match list.bind(py).try_iter() {
                    Ok(i) => i,
                    Err(e) => {
                        report(py, "for_each's items", &e);
                        return out;
                    }
                };
                for item in iter.flatten() {
                    let k = match &key {
                        Some(f) => match f.call1(py, (&item,)) {
                            Ok(k) => k,
                            Err(e) => {
                                report(py, "for_each's key", &e);
                                continue;
                            }
                        },
                        None => item.clone().unbind(),
                    };
                    out.push(Keyed { key: Val(k), item: Val(item.unbind()) });
                }
                out
            })
        },
        move |k: Keyed| {
            Python::attach(|py| match row.call1(py, (k.item.0.clone_ref(py),)).and_then(|v| take_view(v.bind(py))) {
                Ok(v) => v,
                Err(e) => {
                    report(py, "for_each's row", &e);
                    fk::AnyView::new(fk::text("(failed: see the terminal)"))
                }
            })
        },
    ))
}

/// Runs `f` now and whenever the signals it reads change, for as long as
/// this place in the view tree exists (applying a setting, saving a
/// value). Takes no space.
#[pyfunction]
pub(crate) fn watch(f: Py<PyAny>) -> PyView {
    PyView::new(fk::watch(move || {
        call0("a watch", &f);
    }))
}

// ---- charts ----

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyView>()?;
    m.add_function(wrap_pyfunction!(text, m)?)?;
    m.add_function(wrap_pyfunction!(vstack, m)?)?;
    m.add_function(wrap_pyfunction!(hstack, m)?)?;
    m.add_function(wrap_pyfunction!(zstack, m)?)?;
    m.add_function(wrap_pyfunction!(grid, m)?)?;
    m.add_function(wrap_pyfunction!(split, m)?)?;
    m.add_function(wrap_pyfunction!(spacer, m)?)?;
    m.add_function(wrap_pyfunction!(divider, m)?)?;
    m.add_function(wrap_pyfunction!(scroll, m)?)?;
    m.add_function(wrap_pyfunction!(dynamic, m)?)?;
    m.add_function(wrap_pyfunction!(for_each, m)?)?;
    m.add_function(wrap_pyfunction!(watch, m)?)?;
    Ok(())
}
