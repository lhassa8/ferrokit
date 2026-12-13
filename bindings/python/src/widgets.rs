//! Py6's widgets, media, the column browser, services and menu-bar extras.

use std::path::PathBuf;

use pyo3::exceptions::PyValueError;

use crate::prelude::*;
use crate::views::{Key, Keyed};

// ---- bridges ----

impl Bridge for PathBuf {
    const NAME: &'static str = "a path";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        v.extract()
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(py.import("pathlib")?.getattr("Path")?.call1((self.clone(),))?.unbind())
    }
}

impl Bridge for Vec<String> {
    const NAME: &'static str = "a list of str";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        v.extract()
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(PyList::new(py, self)?.into_any().unbind())
    }
}

/// `f()` as an optional path (`None` or empty shows nothing).
fn opt_path(place: &'static str, f: &Py<PyAny>) -> Option<PathBuf> {
    let v = call0(place, f)?;
    Python::attach(|py| {
        let v = v.bind(py);
        if v.is_none() {
            return None;
        }
        v.extract::<PathBuf>().map_err(|e| report(py, place, &e)).ok()
    })
}

// ---- widgets ----

/// A level indicator showing `value` (a number or a function) out of
/// `max`: `warning` and `critical` levels colour it; `discrete` shows
/// segments.
#[pyfunction]
#[pyo3(signature = (value, max, *, warning=None, critical=None, discrete=false))]
fn gauge(value: &Bound<'_, PyAny>, max: f64, warning: Option<f64>, critical: Option<f64>, discrete: bool) -> PyResult<PyView> {
    let v = crate::values::value(value, "a gauge's value", 0.0, |x| x.extract())?;
    let mut g = with_value!(v, |x| fk::gauge(x, max));
    if let Some(w) = warning {
        g = g.warning(w);
    }
    if let Some(c) = critical {
        g = g.critical(c);
    }
    if discrete {
        g = g.discrete();
    }
    Ok(PyView::new(g))
}

/// Stars from 0 to `max`, bound two ways to the float signal `value`.
#[pyfunction]
#[pyo3(signature = (value, max=5))]
fn rating(value: PyRef<'_, PySignal>, max: u32) -> PyResult<PyView> {
    Ok(PyView::new(fk::rating(&value.typed::<f64>()?, max)))
}

/// A link titled `title` that opens `url` when clicked.
#[pyfunction]
#[pyo3(name = "link")]
fn link_view(title: &str, url: &str) -> PyView {
    PyView::new(fk::link(title, url))
}

/// The folders down to a file, as the Finder's path bar shows them, bound
/// two ways to `path` (a `Signal[Path]`).
#[pyfunction]
fn path_control(path: PyRef<'_, PySignal>) -> PyResult<PyView> {
    Ok(PyView::new(fk::path_control(&path.typed::<PathBuf>()?)))
}

/// Radio buttons bound two ways to `value`, one per option (titles, a
/// dict {title: value}, or (title, value) pairs).
#[pyfunction]
#[pyo3(signature = (value, options, *, horizontal=false))]
fn radio_group(value: PyRef<'_, PySignal>, options: &Bound<'_, PyAny>, horizontal: bool) -> PyResult<PyView> {
    let opts = crate::controls::options(options)?;
    let index = value.index_in(Python::attach(|py| opts.iter().map(|(_, v)| v.clone_ref(py)).collect()));
    let mut r = fk::radio_group(&index, opts.iter().enumerate().map(|(i, (t, _))| (t.as_str(), i)).collect());
    if horizontal {
        r = r.horizontal();
    }
    Ok(PyView::new(r))
}

/// Panes chosen by tabs, bound two ways to `value`: `pages` is a list of
/// (title, value, View). Every pane is built once and keeps its state.
/// `style` is "bordered" (default) or "segmented".
#[pyfunction]
#[pyo3(signature = (value, pages, *, style="bordered"))]
fn tabs(value: PyRef<'_, PySignal>, pages: &Bound<'_, PyAny>, style: &str) -> PyResult<PyView> {
    let mut titles = Vec::new();
    let mut values = Vec::new();
    let mut views = Vec::new();
    for p in pages.try_iter()? {
        let (t, v, view): (String, Py<PyAny>, Bound<'_, PyAny>) = p?.extract()?;
        titles.push(t);
        values.push(v);
        views.push(take_view(&view)?);
    }
    let index = value.index_in(values);
    let style = [fk::TabStyle::Bordered, fk::TabStyle::Segmented][choice(&["bordered", "segmented"], style, "a tab style")?];
    let pages = titles.iter().zip(views).enumerate().map(|(i, (t, v))| (t.as_str(), i, v)).collect();
    Ok(PyView::new(fk::tabs(&index, pages).style(style)))
}

/// A token field bound two ways to `value` (a `Signal[list[str]]`).
#[pyfunction]
#[pyo3(signature = (value, placeholder=None, *, suggestions=None))]
fn token_field(value: PyRef<'_, PySignal>, placeholder: Option<&str>, suggestions: Option<Vec<String>>) -> PyResult<PyView> {
    let mut t = fk::token_field(&value.typed::<Vec<String>>()?);
    if let Some(s) = suggestions {
        t = t.suggestions(&s.iter().map(String::as_str).collect::<Vec<_>>());
    }
    if let Some(p) = placeholder {
        t = t.placeholder(p);
    }
    Ok(PyView::new(t))
}

// ---- media ----

/// A PDF view (Preview's): `source` is a function returning a path (or
/// `None`), or returning the document's bytes. `page` (an int signal) is
/// bound two ways; `page_count` is set to the number of pages;
/// `highlight` (a function) highlights a search; `layout` is "continuous",
/// "single" or "two_up".
#[pyfunction]
#[pyo3(signature = (source, *, page=None, page_count=None, highlight=None, layout="continuous"))]
fn pdf_view(source: Py<PyAny>, page: Option<PyRef<'_, PySignal>>, page_count: Option<PyRef<'_, PySignal>>, highlight: Option<Py<PyAny>>, layout: &str) -> PyResult<PyView> {
    // Bytes or a path: decided by the first call's answer, each time.
    let mut p = fk::pdf_view_data(move || {
        let Some(v) = call0("a PDF view's source", &source) else { return Vec::new() };
        Python::attach(|py| {
            let v = v.bind(py);
            if v.is_none() {
                return Vec::new();
            }
            if let Ok(b) = v.extract::<Vec<u8>>()
                && v.is_instance_of::<pyo3::types::PyBytes>()
            {
                return b;
            }
            match v.extract::<PathBuf>() {
                Ok(path) => std::fs::read(&path).unwrap_or_else(|e| {
                    crate::util::record("a PDF view's source", format!("{}: {e}", path.display()));
                    Vec::new()
                }),
                Err(e) => {
                    report(py, "a PDF view's source", &e);
                    Vec::new()
                }
            }
        })
    });
    if let Some(s) = page {
        p = p.page(&s.typed::<usize>()?);
    }
    if let Some(s) = page_count {
        p = p.page_count(&s.typed::<usize>()?);
    }
    if let Some(f) = highlight {
        p = p.highlight(move || call0("a PDF view's highlight", &f).map(|v| py_str(&v)).unwrap_or_default());
    }
    p = match choice(&["continuous", "single", "two_up"], layout, "a PDF layout")? {
        1 => p.single_page(),
        2 => p.two_up(),
        _ => p,
    };
    Ok(PyView::new(p))
}

/// A video player (AVKit's) for the file at `path()`, or streaming `url()`
/// (one of them). `playing` (bool) and `time` (float, seconds) are bound
/// two ways; `duration` is set once known; `muted` is a bool or a
/// function; `controls` is "inline", "floating", "minimal" or "hidden".
#[pyfunction]
#[pyo3(signature = (path=None, *, url=None, playing=None, time=None, duration=None, muted=None, loops=false, controls="inline"))]
#[allow(clippy::too_many_arguments)]
fn video_player(
    path: Option<Py<PyAny>>,
    url: Option<Py<PyAny>>,
    playing: Option<PyRef<'_, PySignal>>,
    time: Option<PyRef<'_, PySignal>>,
    duration: Option<PyRef<'_, PySignal>>,
    muted: Option<&Bound<'_, PyAny>>,
    loops: bool,
    controls: &str,
) -> PyResult<PyView> {
    let mut v = match (path, url) {
        (Some(p), None) => fk::video_player(move || opt_path("a video player's path", &p)),
        (None, Some(u)) => fk::video_stream(move || {
            let v = call0("a video player's url", &u)?;
            Python::attach(|py| if v.bind(py).is_none() { None } else { Some(py_str(&v)) })
        }),
        _ => return Err(PyValueError::new_err("give a video player a path function or url=, not both")),
    };
    if let Some(s) = playing {
        v = v.playing(&s.typed::<bool>()?);
    }
    if let Some(s) = time {
        v = v.time(&s.typed::<f64>()?);
    }
    if let Some(s) = duration {
        v = v.duration(&s.typed::<f64>()?);
    }
    if let Some(m) = muted {
        let m = bool_value(m, "a video player's muted")?;
        v = with_value!(m, |x| v.muted(x));
    }
    if loops {
        v = v.loops();
    }
    use fk::VideoControls as C;
    v = v.controls([C::Inline, C::Floating, C::Minimal, C::Hidden][choice(&["inline", "floating", "minimal", "hidden"], controls, "video controls")?]);
    Ok(PyView::new(v))
}

/// A web page shown by a `web_view`: load something, and read its title,
/// address and state (signal reads: views showing them follow).
#[pyclass(name = "WebPage", module = "ferrokit", unsendable)]
pub(crate) struct PyWebPage(fk::WebPage);

#[pymethods]
impl PyWebPage {
    #[new]
    fn new() -> Self {
        PyWebPage(fk::WebPage::new())
    }
    /// Loads a web address or a `file://` URL.
    fn load(&self, url: &str) {
        self.0.load(url);
    }
    /// Shows `html`; relative links resolve against `base_url`.
    #[pyo3(signature = (html, base_url=None))]
    fn load_html(&self, html: &str, base_url: Option<&str>) {
        self.0.load_html(html, base_url);
    }
    /// Shows a local HTML file, allowed to read its folder.
    fn load_file(&self, path: PathBuf) {
        self.0.load_file(path);
    }
    #[getter]
    fn title(&self) -> String {
        self.0.title()
    }
    #[getter]
    fn url(&self) -> String {
        self.0.url()
    }
    #[getter]
    fn is_loading(&self) -> bool {
        self.0.is_loading()
    }
    #[getter]
    fn can_go_back(&self) -> bool {
        self.0.can_go_back()
    }
    #[getter]
    fn can_go_forward(&self) -> bool {
        self.0.can_go_forward()
    }
    fn back(&self) {
        self.0.back();
    }
    fn forward(&self) {
        self.0.forward();
    }
    fn reload(&self) {
        self.0.reload();
    }
    /// Runs `script` in the page, then calls `on_done(result, error)`: the
    /// result as text, or `None` and the error's description.
    #[pyo3(signature = (script, on_done=None, *, then=None))]
    fn evaluate(&self, py: Python<'_>, script: &str, on_done: Option<Py<PyAny>>, then: Option<Py<PyAny>>) -> PyResult<()> {
        let on_done = match (on_done, then) {
            (Some(f), None) => f,
            (None, Some(f)) => {
                deprecated(py, "WebPage.evaluate(then=)", "on_done=")?;
                f
            }
            _ => return Err(pyo3::exceptions::PyTypeError::new_err("evaluate() needs on_done (and not then= as well)")),
        };
        self.0.evaluate(script, move |r| {
            Python::attach(|py| {
                let (ok, err) = match r {
                    Ok(s) => (Some(s), None),
                    Err(e) => (None, Some(e)),
                };
                if let Err(e) = on_done.call1(py, (ok, err)) {
                    report(py, "a web page's evaluate", &e);
                }
            })
        });
        Ok(())
    }
}

/// A web view (a real `WKWebView`) showing `page`. `links_open_in_browser`
/// sends clicked web and mail links to the user's browser.
#[pyfunction]
#[pyo3(signature = (page, *, links_open_in_browser=false))]
fn web_view(page: PyRef<'_, PyWebPage>, links_open_in_browser: bool) -> PyView {
    let w = fk::web_view(&page.0);
    if links_open_in_browser { PyView::new(w.links_open_in_browser()) } else { PyView::new(w) }
}

// ---- browser ----

/// A column browser, as Finder's column view: `items()` gives the roots
/// (items, or `node(item, children)`), `title(item)` each item's text,
/// `key(item)` its identity. `selection` (a `Signal[list]`) holds the keys
/// from a root down to the selected item.
#[pyfunction]
#[pyo3(signature = (items, *, title=None, key=None, icon=None, selection=None, on_activate=None, column_width=None))]
#[allow(clippy::too_many_arguments)]
fn column_browser(
    items: Py<PyAny>,
    title: Option<Py<PyAny>>,
    key: Option<Py<PyAny>>,
    icon: Option<Py<PyAny>>,
    selection: Option<PyRef<'_, PySignal>>,
    on_activate: Option<Py<PyAny>>,
    column_width: Option<f64>,
) -> PyResult<PyView> {
    let title_of = move |k: &Keyed| match &title {
        Some(f) => crate::data::on_item("a browser's title", f, k, String::new(), |r| Ok(r.str()?.to_string())),
        None => Python::attach(|py| k.item.0.bind(py).str().map(|s| s.to_string()).unwrap_or_default()),
    };
    let mut b = fk::column_browser(move || crate::data::roots("a browser's items", &items, &key), title_of);
    if let Some(f) = icon {
        b = b.icon(move |k| crate::data::on_item("a browser's icon", &f, k, None, crate::data::opt_string));
    }
    if let Some(s) = selection {
        b = b.selection(&s.typed::<Vec<Key>>()?);
    }
    if let Some(f) = on_activate {
        b = b.on_activate(move |k: &Keyed| call1("a browser's on_activate", &f, |py| k.item.0.bind(py).clone()));
    }
    if let Some(w) = column_width {
        b = b.column_width(w);
    }
    Ok(PyView::new(b))
}

// ---- services ----

/// Posts a notification through Notification Center (nothing without an
/// app bundle). `id` replaces an earlier one with the same id; `daily_at`
/// (hour, minute) repeats it every day instead of now; `on_click` runs
/// when the user clicks it.
#[pyfunction]
#[pyo3(signature = (title, *, subtitle=None, body=None, sound=false, id=None, daily_at=None, on_click=None))]
#[allow(clippy::too_many_arguments)]
fn notify(title: &str, subtitle: Option<&str>, body: Option<&str>, sound: bool, id: Option<&str>, daily_at: Option<(u32, u32)>, on_click: Option<Py<PyAny>>) {
    let mut n = fk::Notification::new(title);
    if let Some(s) = subtitle {
        n = n.subtitle(s);
    }
    if let Some(b) = body {
        n = n.body(b);
    }
    if sound {
        n = n.sound();
    }
    if let Some(i) = id {
        n = n.id(i);
    }
    if let Some((h, m)) = daily_at {
        n = n.daily_at(h, m);
    }
    if let Some(f) = on_click {
        n = n.on_click(move || {
            call0("a notification's on_click", &f);
        });
    }
    fk::notify(n);
}

/// Removes the notification `id` (a daily one stops repeating).
#[pyfunction]
fn cancel_notification(id: &str) {
    fk::cancel_notification(id);
}

/// Whether this app can post notifications (it runs from an app bundle).
#[pyfunction]
fn notifications_supported() -> bool {
    fk::notifications_supported()
}

/// Prints `view` with the Print sheet on `window`.
#[pyfunction]
fn print_view(window: PyRef<'_, PyWindowRef>, title: &str, view: &Bound<'_, PyAny>) -> PyResult<()> {
    fk::print(&window.0, title, take_view(view)?);
    Ok(())
}

/// `view` as PDF bytes, on the user's default paper.
#[pyfunction]
fn pdf_data(view: &Bound<'_, PyAny>) -> PyResult<Vec<u8>> {
    Ok(fk::pdf_data(take_view(view)?))
}

/// Saves `view` as a PDF at `path`.
#[pyfunction]
fn save_pdf(view: &Bound<'_, PyAny>, path: PathBuf) -> PyResult<()> {
    fk::save_pdf(take_view(view)?, &path).map_err(crate::documents::os_error)
}

/// Shows `paths` selected in the Finder.
#[pyfunction]
fn reveal_in_finder(paths: Vec<PathBuf>) {
    fk::reveal_in_finder(&paths);
}

/// A file's dates as `datetime`s (or `None`): modified, created, added,
/// last_opened.
#[pyfunction]
fn file_dates(py: Python<'_>, path: PathBuf) -> PyResult<Bound<'_, PyDict>> {
    let d = fk::file_dates(&path).map_err(crate::documents::os_error)?;
    let out = PyDict::new(py);
    for (k, t) in [("modified", d.modified), ("created", d.created), ("added", d.added), ("last_opened", d.last_opened)] {
        out.set_item(k, t.map(|t| t.to_py(py)).transpose()?)?;
    }
    Ok(out)
}

/// Whether this app has Full Disk Access (never prompts).
#[pyfunction]
fn has_full_disk_access() -> bool {
    fk::has_full_disk_access()
}

/// Whether reading the folder at `path` may stop to ask the user's
/// consent.
#[pyfunction]
fn asks_before_reading(path: PathBuf, full_disk_access: bool) -> bool {
    fk::asks_before_reading(path, full_disk_access)
}

/// A button showing the system's Share menu for what `items()` returns:
/// strings (text; "http…" addresses are shared as links) and paths (files).
#[pyfunction]
#[pyo3(signature = (items, *, title=None))]
fn share_button(items: Py<PyAny>, title: Option<&str>) -> PyView {
    let b = fk::share_button(move || {
        let Some(v) = call0("a share button's items", &items) else { return Vec::new() };
        Python::attach(|py| {
            let mut out = Vec::new();
            let Ok(iter) = v.bind(py).try_iter() else { return out };
            for i in iter.flatten() {
                if let Ok(s) = i.cast::<PyString>() {
                    let s = s.to_string();
                    out.push(if s.starts_with("http://") || s.starts_with("https://") { fk::ShareItem::Url(s) } else { fk::ShareItem::Text(s) });
                } else if let Ok(p) = i.extract::<PathBuf>() {
                    out.push(fk::ShareItem::File(p));
                }
            }
            out
        })
    });
    match title {
        Some(t) => PyView::new(b.title(t)),
        None => PyView::new(b),
    }
}

// ---- status ----

/// An item in the menu bar (see `App.menu_bar_extra`).
#[pyclass(name = "MenuBarExtra", module = "ferrokit", unsendable)]
pub(crate) struct PyMenuBarExtra(pub(crate) Option<fk::MenuBarExtra>);

#[pymethods]
impl PyMenuBarExtra {
    /// An extra showing the SF Symbol `symbol`, with `title` beside it (a
    /// str or a function), and either a `menu` (menu items) or a `panel`
    /// (a View shown under it when it's clicked).
    #[new]
    #[pyo3(signature = (symbol, *, title=None, accessibility_label=None, menu=None, panel=None))]
    fn new(symbol: &str, title: Option<&Bound<'_, PyAny>>, accessibility_label: Option<&str>, menu: Option<&Bound<'_, PyAny>>, panel: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let mut e = fk::MenuBarExtra::new(symbol);
        if let Some(t) = title {
            let t = string_value(t, "a menu-bar extra's title")?;
            e = with_value!(t, |x| e.title(x));
        }
        if let Some(l) = accessibility_label {
            e = e.accessibility_label(l);
        }
        if let Some(m) = menu {
            e = e.menu(crate::menus::menu_items(m)?);
        }
        if let Some(p) = panel {
            e = e.panel(take_view(p)?);
        }
        Ok(PyMenuBarExtra(Some(e)))
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyWebPage>()?;
    m.add_class::<PyMenuBarExtra>()?;
    for f in [
        wrap_pyfunction!(gauge, m)?,
        wrap_pyfunction!(rating, m)?,
        wrap_pyfunction!(link_view, m)?,
        wrap_pyfunction!(path_control, m)?,
        wrap_pyfunction!(radio_group, m)?,
        wrap_pyfunction!(tabs, m)?,
        wrap_pyfunction!(token_field, m)?,
        wrap_pyfunction!(pdf_view, m)?,
        wrap_pyfunction!(video_player, m)?,
        wrap_pyfunction!(web_view, m)?,
        wrap_pyfunction!(column_browser, m)?,
        wrap_pyfunction!(notify, m)?,
        wrap_pyfunction!(cancel_notification, m)?,
        wrap_pyfunction!(notifications_supported, m)?,
        wrap_pyfunction!(print_view, m)?,
        wrap_pyfunction!(pdf_data, m)?,
        wrap_pyfunction!(save_pdf, m)?,
        wrap_pyfunction!(reveal_in_finder, m)?,
        wrap_pyfunction!(file_dates, m)?,
        wrap_pyfunction!(has_full_disk_access, m)?,
        wrap_pyfunction!(asks_before_reading, m)?,
        wrap_pyfunction!(share_button, m)?,
    ] {
        m.add_function(f)?;
    }
    m.add("FULL_DISK_ACCESS_SETTINGS", fk::FULL_DISK_ACCESS_SETTINGS)?;
    Ok(())
}
