//! Menus, commands and toolbars: menu items (for context menus, menu
//! buttons and the menu bar), named commands, and toolbar items.

use std::collections::HashMap;

use pyo3::exceptions::PyValueError;

use crate::prelude::*;

thread_local! {
    static COMMANDS: RefCell<HashMap<String, &'static str>> = RefCell::new(HashMap::new());
}

/// The command named `name`. Ferrokit's commands are named by static
/// strings; each name is kept for the app's life (a few bytes per name).
pub(crate) fn command(name: &str) -> fk::Command {
    COMMANDS.with(|c| {
        let mut c = c.borrow_mut();
        let s = match c.get(name) {
            Some(s) => *s,
            None => {
                let s: &'static str = Box::leak(name.to_owned().into_boxed_str());
                c.insert(name.to_owned(), s);
                s
            }
        };
        fk::Command::new(s)
    })
}

/// Calls `f` and reads its result as a bool; failures are reported (false).
pub(crate) fn truthy(place: &'static str, f: &Py<PyAny>) -> bool {
    Python::attach(|py| match f.call0(py).and_then(|r| r.bind(py).is_truthy()) {
        Ok(b) => b,
        Err(e) => {
            report(py, place, &e);
            false
        }
    })
}

fn action(place: &'static str, f: Py<PyAny>) -> impl Fn() + 'static {
    move || {
        call0(place, &f);
    }
}

fn modifier(name: &str) -> PyResult<fk::Modifier> {
    Ok(match name {
        "command" | "cmd" => fk::Modifier::Command,
        "shift" => fk::Modifier::Shift,
        "option" | "alt" => fk::Modifier::Option,
        "control" | "ctrl" => fk::Modifier::Control,
        _ => return Err(PyValueError::new_err(format!("unknown modifier {name:?}: use \"shift\", \"option\" or \"control\""))),
    })
}

/// An item of a menu: made by `menu_item`, `menu_separator`, `submenu`,
/// `dynamic_submenu` or `menu_command`. Each item goes into one menu.
#[pyclass(name = "MenuItem", unsendable)]
pub(crate) struct PyMenuItem(Option<fk::MenuItem>);

impl PyMenuItem {
    fn take(&mut self) -> PyResult<fk::MenuItem> {
        self.0.take().ok_or_else(|| PyValueError::new_err("this menu item is already in a menu: make a new one for each menu"))
    }
}

/// The menu items in `items` (a list of `MenuItem`), each taken.
pub(crate) fn menu_items(items: &Bound<'_, PyAny>) -> PyResult<Vec<fk::MenuItem>> {
    let mut out = Vec::new();
    for i in items.try_iter()? {
        let i = i?;
        let mut m = i.cast::<PyMenuItem>().map_err(|_| PyValueError::new_err("a menu takes MenuItems (from menu_item, menu_separator, submenu…)"))?.borrow_mut();
        out.push(m.take()?);
    }
    Ok(out)
}

fn finish(mut m: fk::MenuItem, key: Option<&str>, modifiers: Option<Vec<String>>, checked: Option<&Bound<'_, PyAny>>, disabled: Option<&Bound<'_, PyAny>>) -> PyResult<PyMenuItem> {
    if let Some(k) = key {
        m = match modifiers {
            Some(ms) => m.key_with(k, &ms.iter().map(|s| modifier(s)).collect::<PyResult<Vec<_>>>()?),
            None => m.key(k),
        };
    }
    if let Some(c) = checked {
        let c = bool_value(c, "a menu item's checked")?;
        m = with_value!(c, |x| m.checked(x));
    }
    if let Some(d) = disabled {
        let d = bool_value(d, "a menu item's disabled")?;
        m = with_value!(d, |x| m.disabled(x));
    }
    Ok(PyMenuItem(Some(m)))
}

/// A menu command. `title` is a string or a function (read as the menu
/// opens); `key` a ⌘ shortcut ("n" is ⌘N, "N" ⇧⌘N), with more
/// `modifiers` ("shift", "option", "control"); `checked` and `disabled`
/// are bools or functions.
#[pyfunction]
#[pyo3(signature = (title, action, *, key=None, modifiers=None, checked=None, disabled=None))]
pub(crate) fn menu_item(title: &Bound<'_, PyAny>, action: Py<PyAny>, key: Option<&str>, modifiers: Option<Vec<String>>, checked: Option<&Bound<'_, PyAny>>, disabled: Option<&Bound<'_, PyAny>>) -> PyResult<PyMenuItem> {
    let t = string_value(title, "a menu item's title")?;
    let a = self::action("a menu item's action", action);
    let m = with_value!(t, |x| fk::menu_item(x, a));
    finish(m, key, modifiers, checked, disabled)
}

/// A menu item performing the command named `command` on whatever has
/// focus, enabled only while something handles it.
#[pyfunction]
#[pyo3(signature = (title, command, *, key=None, modifiers=None))]
pub(crate) fn menu_command(title: &Bound<'_, PyAny>, command: &str, key: Option<&str>, modifiers: Option<Vec<String>>) -> PyResult<PyMenuItem> {
    let t = string_value(title, "a menu item's title")?;
    let c = self::command(command);
    let m = with_value!(t, |x| fk::menu_command(x, c));
    finish(m, key, modifiers, None, None)
}

/// A separator line.
#[pyfunction]
pub(crate) fn menu_separator() -> PyMenuItem {
    PyMenuItem(Some(fk::menu_separator()))
}

/// A submenu of `items`.
#[pyfunction]
pub(crate) fn submenu(title: &str, items: &Bound<'_, PyAny>) -> PyResult<PyMenuItem> {
    Ok(PyMenuItem(Some(fk::submenu(title, menu_items(items)?))))
}

/// A submenu whose items `items()` builds each time it opens (Open Recent).
#[pyfunction]
pub(crate) fn dynamic_submenu(title: &str, items: Py<PyAny>) -> PyMenuItem {
    PyMenuItem(Some(fk::dynamic_submenu(title, move || {
        Python::attach(|py| match items.call0(py).and_then(|r| menu_items(r.bind(py))) {
            Ok(v) => v,
            Err(e) => {
                report(py, "a dynamic submenu's items", &e);
                Vec::new()
            }
        })
    })))
}

/// Runs the command named `command` in the focused window, or as if
/// `window` were focused; False if nothing handles it there.
#[pyfunction]
#[pyo3(signature = (command, *, window=None))]
pub(crate) fn perform(command: &str, window: Option<PyRef<'_, crate::app::PyWindowRef>>) -> bool {
    match window {
        Some(w) => fk::perform_in(Some(&*w.0), self::command(command)),
        None => fk::perform(self::command(command)),
    }
}

/// Whether `perform(command, window=window)` would run something now.
#[pyfunction]
#[pyo3(signature = (command, *, window=None))]
pub(crate) fn can_perform(command: &str, window: Option<PyRef<'_, crate::app::PyWindowRef>>) -> bool {
    match window {
        Some(w) => fk::can_perform_in(Some(&*w.0), self::command(command)),
        None => fk::can_perform(self::command(command)),
    }
}

/// An item of a window's toolbar: made by `toolbar_button`,
/// `toolbar_group`, `toolbar_picker`, `toolbar_search`, `toolbar_command`,
/// `toolbar_space` or `toolbar_fixed_space`.
#[pyclass(name = "ToolbarItem", unsendable)]
pub(crate) struct PyToolbarItem(Option<fk::ToolbarItem>);

impl PyToolbarItem {
    pub(crate) fn new(t: fk::ToolbarItem) -> Self {
        PyToolbarItem(Some(t))
    }
}

#[pymethods]
impl PyToolbarItem {
    /// Disabled: a bool, or a function reading signals.
    fn disabled(&mut self, when: &Bound<'_, PyAny>) -> PyResult<Self> {
        let t = self.take()?;
        let d = bool_value(when, "a toolbar item's disabled")?;
        Ok(Self::new(with_value!(d, |x| t.disabled(x))))
    }

    /// Offered in the customisation sheet only, until the user adds it.
    fn optional(&mut self) -> PyResult<Self> {
        Ok(Self::new(self.take()?.optional()))
    }
}

impl PyToolbarItem {
    fn take(&mut self) -> PyResult<fk::ToolbarItem> {
        self.0.take().ok_or_else(|| PyValueError::new_err("this toolbar item is already in a toolbar: make a new one"))
    }
}

/// The toolbar items in `items` (a list of `ToolbarItem`), each taken.
pub(crate) fn toolbar_items(items: &Bound<'_, PyAny>) -> PyResult<Vec<fk::ToolbarItem>> {
    let mut out = Vec::new();
    for i in items.try_iter()? {
        let i = i?;
        let mut t = i.cast::<PyToolbarItem>().map_err(|_| PyValueError::new_err("a toolbar takes ToolbarItems (from toolbar_button, toolbar_search…)"))?.borrow_mut();
        out.push(t.take()?);
    }
    Ok(out)
}

/// A toolbar button: identifier, label, SF Symbol, action.
#[pyfunction]
pub(crate) fn toolbar_button(id: &str, label: &str, symbol: &str, action: Py<PyAny>) -> PyToolbarItem {
    PyToolbarItem::new(fk::toolbar_button(id, label, symbol, self::action("a toolbar button's action", action)))
}

/// A toolbar button performing the command named `command`.
#[pyfunction]
pub(crate) fn toolbar_command(id: &str, label: &str, symbol: &str, command: &str) -> PyToolbarItem {
    PyToolbarItem::new(fk::toolbar_command(id, label, symbol, self::command(command)))
}

/// A toolbar search field bound two ways to `query` (a `Signal[str]`).
#[pyfunction]
pub(crate) fn toolbar_search(id: &str, query: PyRef<'_, PySignal>) -> PyResult<PyToolbarItem> {
    Ok(PyToolbarItem::new(fk::toolbar_search(id, &query.typed::<String>()?)))
}

/// Related buttons in one capsule.
#[pyfunction]
pub(crate) fn toolbar_group(id: &str, label: &str, buttons: &Bound<'_, PyAny>) -> PyResult<PyToolbarItem> {
    Ok(PyToolbarItem::new(fk::toolbar_group(id, label, toolbar_items(buttons)?)))
}

/// A choice of one as segments with SF Symbols: `choices` are (label,
/// symbol, value) triples; `value` is set to the chosen one's value.
#[pyfunction]
pub(crate) fn toolbar_picker(id: &str, label: &str, value: PyRef<'_, PySignal>, choices: Vec<(String, String, Py<PyAny>)>) -> PyToolbarItem {
    let index = value.index_in(Python::attach(|py| choices.iter().map(|(_, _, v)| v.clone_ref(py)).collect()));
    PyToolbarItem::new(fk::toolbar_picker(id, label, &index, choices.iter().enumerate().map(|(i, (l, s, _))| (l.as_str(), s.as_str(), i)).collect()))
}

/// Flexible space.
#[pyfunction]
pub(crate) fn toolbar_space() -> PyToolbarItem {
    PyToolbarItem::new(fk::toolbar_space())
}

/// A fixed space.
#[pyfunction]
pub(crate) fn toolbar_fixed_space() -> PyToolbarItem {
    PyToolbarItem::new(fk::toolbar_fixed_space())
}

/// TextEdit's Format menu, for rich text editors: Font (Show Fonts, Bold,
/// Italic, Underline, Bigger, Smaller, Show Colors, Copy and Paste Style)
/// and Text (alignment, Show Ruler, Copy and Paste Ruler). Give it to
/// `App.menu("Format", fk.format_menu())`.
#[pyfunction]
fn format_menu() -> Vec<PyMenuItem> {
    fk::format_menu().into_iter().map(|i| PyMenuItem(Some(i))).collect()
}

/// Customize Toolbar…, for a View menu: opens the main window's toolbar
/// customisation sheet when its toolbar is customisable.
#[pyfunction]
fn customize_toolbar_item() -> PyMenuItem {
    PyMenuItem(Some(fk::customize_toolbar_item()))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyMenuItem>()?;
    m.add_function(wrap_pyfunction!(format_menu, m)?)?;
    m.add_function(wrap_pyfunction!(customize_toolbar_item, m)?)?;
    m.add_class::<PyToolbarItem>()?;
    m.add_function(wrap_pyfunction!(menu_item, m)?)?;
    m.add_function(wrap_pyfunction!(menu_command, m)?)?;
    m.add_function(wrap_pyfunction!(menu_separator, m)?)?;
    m.add_function(wrap_pyfunction!(submenu, m)?)?;
    m.add_function(wrap_pyfunction!(dynamic_submenu, m)?)?;
    m.add_function(wrap_pyfunction!(perform, m)?)?;
    m.add_function(wrap_pyfunction!(can_perform, m)?)?;
    m.add_function(wrap_pyfunction!(toolbar_button, m)?)?;
    m.add_function(wrap_pyfunction!(toolbar_command, m)?)?;
    m.add_function(wrap_pyfunction!(toolbar_search, m)?)?;
    m.add_function(wrap_pyfunction!(toolbar_group, m)?)?;
    m.add_function(wrap_pyfunction!(toolbar_picker, m)?)?;
    m.add_function(wrap_pyfunction!(toolbar_space, m)?)?;
    m.add_function(wrap_pyfunction!(toolbar_fixed_space, m)?)?;
    Ok(())
}
