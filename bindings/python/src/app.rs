//! The app, its windows, the menu bar, and handles to open windows.

use pyo3::exceptions::PyValueError;

use crate::prelude::*;

fn action(place: &'static str, f: Py<PyAny>) -> impl Fn() + 'static {
    move || {
        call0(place, &f);
    }
}

/// A window: built with options, then given to `App.window`,
/// `App.settings`, `open_window` or `sheet`.
#[pyclass(unsendable, name = "Window", module = "ferrokit")]
pub(crate) struct PyWindow {
    pub(crate) w: Option<fk::Window>,
}

impl PyWindow {
    pub(crate) fn map(&mut self, f: impl FnOnce(fk::Window) -> fk::Window) -> PyResult<PyWindow> {
        let w = self.take()?;
        Ok(PyWindow { w: Some(f(w)) })
    }
    pub(crate) fn take(&mut self) -> PyResult<fk::Window> {
        self.w.take().ok_or_else(|| PyRuntimeError::new_err("this window was already used"))
    }
}

/// The `fk::Window` in `w` (a `Window`), taken.
pub(crate) fn take_window(w: &Bound<'_, PyAny>) -> PyResult<fk::Window> {
    w.cast::<PyWindow>().map_err(|_| PyValueError::new_err("expected a Window"))?.borrow_mut().take()
}

#[pymethods]
impl PyWindow {
    #[new]
    #[pyo3(signature = (title, size=None, view=None))]
    pub(crate) fn new(title: &str, size: Option<(f64, f64)>, view: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let mut w = fk::Window::new(title);
        if let Some((width, height)) = size {
            w = w.size(width, height);
        }
        if let Some(v) = view {
            w = w.view(take_view(v)?);
        }
        Ok(PyWindow { w: Some(w) })
    }
    /// The content size in points.
    pub(crate) fn size(&mut self, width: f64, height: f64) -> PyResult<PyWindow> {
        self.map(|w| w.size(width, height))
    }
    /// The window's content.
    pub(crate) fn view(&mut self, view: &Bound<'_, PyAny>) -> PyResult<PyWindow> {
        let v = take_view(view)?;
        self.map(|w| w.view(v))
    }
    /// A sidebar beside the content, as in Mail and the Finder. `hidden`, a
    /// `Signal[bool]`, shows or hides it, and follows the user's toggling.
    #[pyo3(signature = (view, *, hidden=None))]
    pub(crate) fn sidebar(&mut self, view: &Bound<'_, PyAny>, hidden: Option<PyRef<'_, PySignal>>) -> PyResult<PyWindow> {
        let v = take_view(view)?;
        let h = hidden.map(|h| h.typed::<bool>()).transpose()?;
        self.map(|w| {
            let w = w.sidebar(v);
            match h {
                Some(h) => w.sidebar_hidden(&h),
                None => w,
            }
        })
    }
    /// An inspector after the content, as in Keynote. `hidden` as for
    /// `sidebar`.
    #[pyo3(signature = (view, *, hidden=None))]
    pub(crate) fn inspector(&mut self, view: &Bound<'_, PyAny>, hidden: Option<PyRef<'_, PySignal>>) -> PyResult<PyWindow> {
        let v = take_view(view)?;
        let h = hidden.map(|h| h.typed::<bool>()).transpose()?;
        self.map(|w| {
            let w = w.inspector(v);
            match h {
                Some(h) => w.inspector_hidden(&h),
                None => w,
            }
        })
    }
    /// A toolbar of `items` (`ToolbarItem`s). `style`: "unified",
    /// "unified_compact", "expanded" or "preference". `customizable`: a
    /// name to remember the user's layout under.
    #[pyo3(signature = (items, *, style=None, customizable=None))]
    pub(crate) fn toolbar(&mut self, items: &Bound<'_, PyAny>, style: Option<&str>, customizable: Option<&str>) -> PyResult<PyWindow> {
        let items = crate::menus::toolbar_items(items)?;
        let style = style.map(toolbar_style).transpose()?;
        self.map(|w| {
            let mut w = w.toolbar(items);
            if let Some(s) = style {
                w = w.toolbar_style(s);
            }
            if let Some(n) = customizable {
                w = w.customizable_toolbar(n);
            }
            w
        })
    }
    /// A search field in the toolbar, bound to `query`.
    pub(crate) fn toolbar_search(&mut self, query: PyRef<'_, PySignal>) -> PyResult<PyWindow> {
        let q = query.typed::<String>()?;
        self.map(|w| w.toolbar(vec![fk::toolbar_space(), fk::toolbar_search("search", &q)]))
    }
    /// Hides the title in the title bar.
    pub(crate) fn hide_title(&mut self) -> PyResult<PyWindow> {
        self.map(|w| w.hide_title())
    }
    /// A title bar without its own background.
    pub(crate) fn transparent_title_bar(&mut self) -> PyResult<PyWindow> {
        self.map(|w| w.transparent_title_bar())
    }
    /// Content under the title bar and toolbar.
    pub(crate) fn full_size_content(&mut self) -> PyResult<PyWindow> {
        self.map(|w| w.full_size_content())
    }
    /// The window's background colour.
    pub(crate) fn background(&mut self, color: &Bound<'_, PyAny>) -> PyResult<PyWindow> {
        let c = crate::values::color(color)?;
        self.map(|w| w.background(c))
    }
    /// Makes it a panel: "floating", "utility" or "hud".
    pub(crate) fn panel(&mut self, style: &str) -> PyResult<PyWindow> {
        let s = match style {
            "floating" => fk::PanelStyle::Floating,
            "utility" => fk::PanelStyle::Utility,
            "hud" => fk::PanelStyle::Hud,
            _ => return Err(PyValueError::new_err(format!("unknown panel style {style:?}: use \"floating\", \"utility\" or \"hud\""))),
        };
        self.map(|w| w.panel(s))
    }
    /// No full screen: the green button only zooms.
    pub(crate) fn no_full_screen(&mut self) -> PyResult<PyWindow> {
        self.map(|w| w.no_full_screen())
    }
    /// Saves the window's position and size under `name` and reopens it
    /// there next time.
    pub(crate) fn remember_frame(&mut self, name: &str) -> PyResult<PyWindow> {
        self.map(|w| w.remember_frame(name))
    }
    /// How the window joins the app's others as tabs: "automatic",
    /// "preferred" or "disallowed", among those of `group`.
    #[pyo3(signature = (tabbing, group=None))]
    pub(crate) fn tabbing(&mut self, tabbing: &str, group: Option<&str>) -> PyResult<PyWindow> {
        let t = match tabbing {
            "automatic" => fk::Tabbing::Automatic,
            "preferred" => fk::Tabbing::Preferred,
            "disallowed" => fk::Tabbing::Disallowed,
            _ => return Err(PyValueError::new_err(format!("unknown tabbing {tabbing:?}"))),
        };
        self.map(|w| w.tabbing(t, group))
    }
    /// Handles the command named `command` while this window is focused;
    /// `enabled`, a function, says when it can.
    #[pyo3(signature = (command, action, enabled=None))]
    pub(crate) fn on_command(&mut self, command: &str, action: Py<PyAny>, enabled: Option<Py<PyAny>>) -> PyResult<PyWindow> {
        let c = crate::menus::command(command);
        let run = self::action("a command's action", action);
        self.map(|w| match enabled {
            Some(e) => w.on_command_when(c, move || crate::menus::truthy("a command's enabled", &e), run),
            None => w.on_command(c, run),
        })
    }
    /// Files dropped on the window go to `action` (a list of paths): those
    /// with one of `extensions`, or any file if it's empty.
    pub(crate) fn on_files_dropped(&mut self, extensions: Vec<String>, action: Py<PyAny>) -> PyResult<PyWindow> {
        let exts: Vec<&str> = extensions.iter().map(String::as_str).collect();
        let f = move |paths: Vec<std::path::PathBuf>| {
            call1("a window's dropped files", &action, move |py| PyList::new(py, paths).expect("a list of paths").into_any());
        };
        self.map(|w| w.on_drop_files(&exts, f))
    }
    /// Deprecated: `on_files_dropped`.
    pub(crate) fn on_drop_files(&mut self, py: Python<'_>, extensions: Vec<String>, action: Py<PyAny>) -> PyResult<PyWindow> {
        deprecated(py, "Window.on_drop_files", "Window.on_files_dropped")?;
        self.on_files_dropped(extensions, action)
    }
}

fn toolbar_style(s: &str) -> PyResult<fk::ToolbarStyle> {
    Ok(match s {
        "unified" => fk::ToolbarStyle::Unified,
        "unified_compact" => fk::ToolbarStyle::UnifiedCompact,
        "expanded" => fk::ToolbarStyle::Expanded,
        "preference" => fk::ToolbarStyle::Preference,
        _ => return Err(PyValueError::new_err(format!("unknown toolbar style {s:?}"))),
    })
}

/// One of the app's open windows: what `windows()`, `open_window` and
/// `focused_window` return, and what dialogs take.
#[pyclass(name = "WindowRef", module = "ferrokit", frozen)]
#[derive(Clone)]
pub(crate) struct PyWindowRef(pub(crate) OnMain);

impl PyWindowRef {
    pub(crate) fn of(w: fk::WindowRef) -> Self {
        PyWindowRef(OnMain(Some(w)))
    }
}

/// A window handle that Python may free on any thread: its cycle collector
/// runs wherever it allocates (a `spawn` worker, say), and a `WindowRef`
/// (an `NSWindow`) is released on the main thread only. Dropped elsewhere,
/// the release is sent to the main queue; used elsewhere, it panics (the
/// methods are called from Python on the main thread).
pub(crate) struct OnMain(Option<fk::WindowRef>);

// SAFETY: the WindowRef is only reached through `Deref`, which checks for
// the main thread, and dropped there (see `Drop`).
unsafe impl Send for OnMain {}
unsafe impl Sync for OnMain {}

impl std::ops::Deref for OnMain {
    type Target = fk::WindowRef;
    fn deref(&self) -> &fk::WindowRef {
        assert!(objc2::MainThreadMarker::new().is_some(), "a WindowRef is used on the main thread");
        self.0.as_ref().expect("a live WindowRef")
    }
}

impl Clone for OnMain {
    fn clone(&self) -> Self {
        OnMain(Some((**self).clone()))
    }
}

impl Drop for OnMain {
    fn drop(&mut self) {
        let Some(w) = self.0.take() else { return };
        if objc2::MainThreadMarker::new().is_none() {
            // Carried whole (a closure would capture only the field, not Send).
            #[allow(dead_code)]
            struct Carry(fk::WindowRef);
            // SAFETY: carried to the main queue untouched, and dropped there.
            unsafe impl Send for Carry {}
            let carry = Carry(w);
            dispatch2::DispatchQueue::main().exec_async(move || drop(carry));
        }
    }
}

#[pymethods]
impl PyWindowRef {
    /// The window's title.
    #[getter]
    fn title(&self) -> String {
        self.0.title()
    }
    #[setter]
    fn set_title(&self, title: &str) {
        self.0.set_title(title)
    }
    /// The content size in points.
    #[getter]
    fn size(&self) -> (f64, f64) {
        self.0.size()
    }
    /// Resizes the content, keeping the top left corner.
    fn set_size(&self, width: f64, height: f64) {
        self.0.set_size(width, height)
    }
    /// Whether it's still open.
    #[getter]
    fn is_open(&self) -> bool {
        self.0.is_open()
    }
    /// Whether it's the key window.
    #[getter]
    fn is_key(&self) -> bool {
        self.0.is_key()
    }
    /// Closes it and tears down its views.
    fn close(&self) {
        self.0.close()
    }
    /// Brings it to the front and makes it key.
    fn bring_to_front(&self) {
        self.0.bring_to_front()
    }
    /// Puts it into full screen, or takes it out.
    fn toggle_full_screen(&self) {
        fk::toggle_full_screen(&self.0)
    }
    /// Whether it's in full screen.
    #[getter]
    fn is_full_screen(&self) -> bool {
        fk::is_full_screen(&self.0)
    }
    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other.cast::<PyWindowRef>().is_ok_and(|o| std::ptr::eq(o.borrow().0.ns(), self.0.ns()))
    }
    fn __hash__(&self) -> u64 {
        self.0.ns() as *const _ as usize as u64
    }
    fn __repr__(&self) -> String {
        format!("<WindowRef {:?}>", self.0.title())
    }
}

/// The app's windows, in the order they opened.
#[pyfunction]
fn windows() -> Vec<PyWindowRef> {
    fk::windows().into_iter().map(PyWindowRef::of).collect()
}

/// The window commands go to: the key window, else the main one.
#[pyfunction]
fn focused_window() -> Option<PyWindowRef> {
    fk::focused_window().map(PyWindowRef::of)
}

/// Opens a window now (while the app runs) and returns it: a `Window`, or
/// a function building one (preferred in an action: the signals it makes
/// belong to the window).
#[pyfunction]
fn open_window(window: &Bound<'_, PyAny>) -> PyResult<PyWindowRef> {
    if window.is_callable() {
        let f = window.clone().unbind();
        let failed: Rc<RefCell<Option<PyErr>>> = Rc::default();
        let fail = failed.clone();
        let r = fk::open_with(move || {
            Python::attach(|py| match f.call0(py).and_then(|w| take_window(w.bind(py))) {
                Ok(w) => w,
                Err(e) => {
                    *fail.borrow_mut() = Some(e);
                    fk::Window::new("")
                }
            })
        });
        if let Some(e) = failed.borrow_mut().take() {
            r.close();
            return Err(e);
        }
        return Ok(PyWindowRef::of(r));
    }
    Ok(PyWindowRef::of(fk::open(take_window(window)?)))
}

/// Opens `window` as a new tab of `beside` (what the tab bar's + and a
/// "New Tab" command do).
#[pyfunction]
fn open_tab(beside: PyRef<'_, PyWindowRef>, window: &Bound<'_, PyAny>) -> PyResult<PyWindowRef> {
    Ok(PyWindowRef::of(fk::open_tab(&beside.0, take_window(window)?)))
}

/// Opens the app's Settings window (see `App.settings`), or brings it to
/// the front; None if the app has none.
#[pyfunction]
fn open_settings() -> Option<PyWindowRef> {
    fk::open_settings().map(PyWindowRef::of)
}

/// The Dock icon's badge: a count or a short word, or None to remove it.
#[pyfunction]
#[pyo3(signature = (badge))]
fn set_dock_badge(badge: Option<&str>) {
    fk::set_dock_badge(badge)
}

/// The Dock icon's badge, if any.
#[pyfunction]
fn dock_badge() -> Option<String> {
    fk::dock_badge()
}

type AppStep = Box<dyn FnOnce(fk::App) -> fk::App>;

/// The app: its name, windows and menus. `run()` shows them and returns
/// when the app quits.
#[pyclass(unsendable, name = "App", module = "ferrokit")]
pub(crate) struct PyApp {
    pub(crate) name: String,
    steps: Vec<AppStep>,
}

pub(crate) struct AssertSend<T>(pub(crate) T);
// SAFETY: only moved into `detach`'s closure, which runs on this same
// thread (the main thread) before `detach` returns.
unsafe impl<T> Send for AssertSend<T> {}

#[pymethods]
impl PyApp {
    #[new]
    #[pyo3(signature = (name, on_error=None))]
    pub(crate) fn new(name: String, on_error: Option<Py<PyAny>>) -> Self {
        ON_ERROR.with(|h| *h.borrow_mut() = on_error);
        PyApp { name, steps: Vec::new() }
    }
    /// Adds a window to open at launch.
    pub(crate) fn window<'py>(mut slf: PyRefMut<'py, Self>, window: &Bound<'py, PyAny>) -> PyResult<PyRefMut<'py, Self>> {
        let w = take_window(window)?;
        slf.steps.push(Box::new(move |a| a.window(w)));
        Ok(slf)
    }
    /// The app's Settings window: "Settings…" (⌘,) opens it.
    pub(crate) fn settings<'py>(mut slf: PyRefMut<'py, Self>, window: &Bound<'py, PyAny>) -> PyResult<PyRefMut<'py, Self>> {
        let w = take_window(window)?;
        slf.steps.push(Box::new(move |a| a.settings(w)));
        Ok(slf)
    }
    /// Adds a menu to the menu bar ("View", "Go"…); "File", "Edit" and
    /// "Help" add to the standard ones.
    pub(crate) fn menu<'py>(mut slf: PyRefMut<'py, Self>, title: String, items: &Bound<'py, PyAny>) -> PyResult<PyRefMut<'py, Self>> {
        let items = crate::menus::menu_items(items)?;
        slf.steps.push(Box::new(move |a| a.menu(&title, items)));
        Ok(slf)
    }
    /// Credits for About {app}, and a (title, url) link after them.
    #[pyo3(signature = (credits, link=None))]
    pub(crate) fn about(mut slf: PyRefMut<'_, Self>, credits: String, link: Option<(String, String)>) -> PyRefMut<'_, Self> {
        slf.steps.push(Box::new(move |a| a.about(&credits, link.as_ref().map(|(t, u)| (t.as_str(), u.as_str())))));
        slf
    }
    /// Makes this a document app for `kind` (a `DocumentType`): the File menu
    /// gets New, Open…, Open Recent, Save, Save As… and Revert to Saved;
    /// closing or quitting with changes asks to save; the documents open at
    /// quit come back at the next launch when the user keeps windows.
    pub(crate) fn documents<'py>(mut slf: PyRefMut<'py, Self>, kind: &Bound<'py, PyAny>) -> PyResult<PyRefMut<'py, Self>> {
        let kind = kind
            .cast::<crate::documents::PyDocumentType>()
            .map_err(|_| PyValueError::new_err("documents takes a DocumentType"))?
            .borrow_mut()
            .take()?;
        slf.steps.push(Box::new(move |a| a.documents(kind)));
        Ok(slf)
    }
    /// A welcome window for a document app, shown at launch instead of an
    /// untitled document (as Xcode's is): `make()` builds it each time it
    /// opens (recent documents, a sample, Open…).
    pub(crate) fn welcome(mut slf: PyRefMut<'_, Self>, make: Py<PyAny>) -> PyRefMut<'_, Self> {
        slf.steps.push(Box::new(move |a| {
            a.welcome(move || {
                Python::attach(|py| match make.call0(py).and_then(|w| take_window(w.bind(py))) {
                    Ok(w) => w,
                    Err(e) => {
                        report(py, "the welcome window", &e);
                        fk::Window::new("Welcome")
                    }
                })
            })
        }));
        slf
    }
    /// Adds an item to the right side of the menu bar.
    pub(crate) fn menu_bar_extra<'py>(mut slf: PyRefMut<'py, Self>, extra: &Bound<'py, PyAny>) -> PyResult<PyRefMut<'py, Self>> {
        let e = extra
            .cast::<crate::widgets::PyMenuBarExtra>()
            .map_err(|_| PyValueError::new_err("menu_bar_extra takes a MenuBarExtra"))?
            .borrow_mut()
            .0
            .take()
            .ok_or_else(|| PyRuntimeError::new_err("this MenuBarExtra is already in an app"))?;
        slf.steps.push(Box::new(move |a| a.menu_bar_extra(e)));
        Ok(slf)
    }
    /// Makes this a menu-bar app: no Dock icon and no menu bar of its own,
    /// only its menu-bar extras (and any windows it opens).
    pub(crate) fn menu_bar_only(mut slf: PyRefMut<'_, Self>) -> PyRefMut<'_, Self> {
        slf.steps.push(Box::new(|a| a.menu_bar_only()));
        slf
    }
    /// Items for the Dock icon's menu: `items()` returns a list of
    /// `MenuItem`s, built each time the menu opens.
    pub(crate) fn dock_menu(mut slf: PyRefMut<'_, Self>, items: Py<PyAny>) -> PyRefMut<'_, Self> {
        slf.steps.push(Box::new(move |a| {
            a.dock_menu(move || {
                Python::attach(|py| match items.call0(py).and_then(|r| crate::menus::menu_items(r.bind(py))) {
                    Ok(v) => v,
                    Err(e) => {
                        report(py, "the Dock menu's items", &e);
                        Vec::new()
                    }
                })
            })
        }));
        slf
    }
    /// The app's translations: a mapping of language (`"de"`, `"pt-BR"`) to
    /// a `.strings` table's text (`"Save" = "Sichern";`), or a folder of
    /// `<language>.strings` files. They name the languages the app speaks;
    /// `t(...)` uses the first of the user's preferred languages it has.
    /// Added at once, so `t` translates before `run()` too.
    pub(crate) fn translations<'py>(slf: PyRefMut<'py, Self>, tables: &Bound<'py, PyAny>) -> PyResult<PyRefMut<'py, Self>> {
        let tables = crate::l10n::tables(tables)?;
        crate::l10n::add(&slf.name, &tables);
        Ok(slf)
    }
    /// Calls `action()` when Dark Mode or the accent colour changes (the
    /// user's setting, or `set_appearance`). Native views follow by
    /// themselves; this is for what the app draws or picks itself (a
    /// canvas, an image, colours it chose). Read `is_dark()` and
    /// `system_colors()` there.
    pub(crate) fn on_appearance_change(mut slf: PyRefMut<'_, Self>, action: Py<PyAny>) -> PyRefMut<'_, Self> {
        slf.steps.push(Box::new(move |a| {
            a.on_event(move |e| {
                if e == fk::AppEvent::AppearanceChanged {
                    call0("an appearance change's action", &action);
                }
            })
        }));
        slf
    }
    /// Links in the app's own URL schemes: `action(url)` gets each one opened
    /// while the app runs or that launched it (`myapp://open?id=3`, from a web
    /// page, another app or `open` in Terminal), after its windows are up.
    /// Declare the schemes in `[tool.ferrokit] url-schemes`; macOS sends links
    /// only to the bundled app, which learns them the first time it runs.
    /// The link comes as macOS gives it, scheme first and percent-encoded;
    /// anyone can send one, so read it as untrusted input.
    pub(crate) fn on_open_url(mut slf: PyRefMut<'_, Self>, action: Py<PyAny>) -> PyRefMut<'_, Self> {
        slf.steps.push(Box::new(move |a| {
            a.on_open_url(move |url| {
                let url = url.to_string();
                call1("a link's handler", &action, move |py| pyo3::types::PyString::new(py, &url).into_any());
            })
        }));
        slf
    }
    /// Crash reports. From now on, what ends the app unexpectedly writes a
    /// report in `~/Library/Logs/<app>/Crashes`: an exception nothing caught
    /// (outside Ferrokit's callbacks, which `on_error` hears about and the app
    /// survives) on the main thread or a background thread, a panic in
    /// Ferrokit, or a hard crash in native code (through `faulthandler`). At
    /// the next launch, after the windows are on screen, `handler(report)`
    /// gets each `CrashReport` not yet marked sent: ask the user to send it,
    /// send it to a service, or keep it.
    pub(crate) fn crash_reports(mut slf: PyRefMut<'_, Self>, handler: Py<PyAny>) -> PyResult<PyRefMut<'_, Self>> {
        let py = slf.py();
        let name = slf.name.clone();
        let header = crate::crash::header(py, &name)?;
        py.import("ferrokit._crash")?.call_method1("install", (&name, header))?;
        slf.steps.push(Box::new(move |a| {
            a.crash_reports(move |r| {
                Python::attach(|py| {
                    let result = Py::new(py, crate::crash::PyCrashReport(r)).and_then(|r| handler.call1(py, (r,)));
                    if let Err(e) = result {
                        report(py, "a crash report's handler", &e);
                    }
                })
            })
        }));
        Ok(slf)
    }
    /// Handles the command named `command` when nothing nearer the focus
    /// does.
    pub(crate) fn on_command(mut slf: PyRefMut<'_, Self>, command: String, action: Py<PyAny>) -> PyRefMut<'_, Self> {
        let c = crate::menus::command(&command);
        slf.steps.push(Box::new(move |a| a.on_command(c, self::action("a command's action", action))));
        slf
    }
    /// Shows the windows and runs until the app quits. `on_launch()` runs
    /// once they're on screen.
    #[pyo3(signature = (on_launch=None))]
    pub(crate) fn run(&mut self, py: Python<'_>, on_launch: Option<Py<PyAny>>) -> PyResult<()> {
        // Ferrokit's own failures (an Objective-C exception, a panic) reach
        // the same place as Python's.
        let mut app = fk::App::new(&self.name).on_error(|f| record(f.place, f.message.clone()));
        for step in self.steps.drain(..) {
            app = step(app);
        }
        let started = Instant::now();
        let on_launch = RefCell::new(on_launch);
        app = app.on_launch(move || {
            let f = on_launch.borrow_mut().take();
            let f = RefCell::new(f);
            fk::later(move || {
                timing("run() to first idle pass", started.elapsed().as_secs_f64() * 1e3);
                if let Some(f) = f.borrow_mut().take() {
                    call0("on_launch", &f);
                }
            });
        });
        let app = AssertSend(app);
        // The run loop runs without the GIL; callbacks take it back.
        py.detach(move || {
            let app = app;
            app.0.run();
        });
        Ok(())
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyWindow>()?;
    m.add_class::<PyWindowRef>()?;
    m.add_class::<PyApp>()?;
    m.add_function(wrap_pyfunction!(windows, m)?)?;
    m.add_function(wrap_pyfunction!(focused_window, m)?)?;
    m.add_function(wrap_pyfunction!(open_window, m)?)?;
    m.add_function(wrap_pyfunction!(open_tab, m)?)?;
    m.add_function(wrap_pyfunction!(open_settings, m)?)?;
    m.add_function(wrap_pyfunction!(set_dock_badge, m)?)?;
    m.add_function(wrap_pyfunction!(dock_badge, m)?)?;
    Ok(())
}
