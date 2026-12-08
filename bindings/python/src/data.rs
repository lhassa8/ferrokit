//! Data views beyond tables: outlines and sidebars, collections, the filter
//! editor; and the clipboard and a plain text editor.

use std::path::PathBuf;

use pyo3::exceptions::{PyTypeError, PyValueError};

use crate::prelude::*;

// ---- items with keys, for outlines and collections ----

fn keyed(py: Python<'_>, item: &Bound<'_, PyAny>, key: &Option<Py<PyAny>>, place: &'static str) -> Option<Keyed> {
    let k = match key {
        Some(f) => match f.call1(py, (item,)) {
            Ok(k) => k,
            Err(e) => {
                report(py, place, &e);
                return None;
            }
        },
        None => item.clone().unbind(),
    };
    Some(Keyed { key: Val(k), item: Val(item.clone().unbind()) })
}

fn on_item<R>(place: &'static str, f: &Py<PyAny>, item: &Keyed, fallback: R, convert: impl FnOnce(&Bound<'_, PyAny>) -> PyResult<R>) -> R {
    Python::attach(|py| match f.call1(py, (item.item.0.clone_ref(py),)).and_then(|r| convert(r.bind(py))) {
        Ok(r) => r,
        Err(e) => {
            report(py, place, &e);
            fallback
        }
    })
}

fn opt_string(r: &Bound<'_, PyAny>) -> PyResult<Option<String>> {
    if r.is_none() { Ok(None) } else { Ok(Some(r.str()?.to_string())) }
}

impl Bridge for Key {
    const NAME: &'static str = "a value";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(Key(Val(v.clone().unbind())))
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(self.0.0.clone_ref(py))
    }
}

impl Bridge for Option<Key> {
    const NAME: &'static str = "a key or None";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(if v.is_none() { None } else { Some(Key(Val(v.clone().unbind()))) })
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(match self {
            Some(k) => k.0.0.clone_ref(py),
            None => py.None(),
        })
    }
}

impl Bridge for Vec<Key> {
    const NAME: &'static str = "a list of keys";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        v.try_iter()?.map(|k| Ok(Key(Val(k?.unbind())))).collect()
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(PyList::new(py, self.iter().map(|k| k.0.0.clone_ref(py)))?.into_any().unbind())
    }
}

/// An item of an outline with its children: `node(item, [children])`.
/// Anything else in a tree is a leaf.
#[pyclass(unsendable, name = "Node", module = "ferrokit")]
pub(crate) struct PyNode {
    item: Py<PyAny>,
    children: Vec<Py<PyAny>>,
}

/// An outline item with children (each an item, or a `node`).
#[pyfunction]
#[pyo3(signature = (item, children=None))]
fn node(item: Py<PyAny>, children: Option<Vec<Py<PyAny>>>) -> PyNode {
    PyNode { item, children: children.unwrap_or_default() }
}

fn tree(py: Python<'_>, v: &Bound<'_, PyAny>, key: &Option<Py<PyAny>>) -> Option<fk::TreeNode<Keyed>> {
    if let Ok(n) = v.cast::<PyNode>() {
        let n = n.borrow();
        let item = keyed(py, n.item.bind(py), key, "an outline's key")?;
        let children = n.children.iter().filter_map(|c| tree(py, c.bind(py), key)).collect();
        return Some(fk::TreeNode::branch(item, children));
    }
    keyed(py, v, key, "an outline's key").map(fk::TreeNode::leaf)
}

fn roots(place: &'static str, f: &Py<PyAny>, key: &Option<Py<PyAny>>) -> Vec<fk::TreeNode<Keyed>> {
    Python::attach(|py| {
        let list = match f.call0(py) {
            Ok(l) => l,
            Err(e) => {
                report(py, place, &e);
                return Vec::new();
            }
        };
        let iter = match list.bind(py).try_iter() {
            Ok(i) => i,
            Err(e) => {
                report(py, place, &e);
                return Vec::new();
            }
        };
        iter.flatten().filter_map(|v| tree(py, &v, key)).collect()
    })
}

#[allow(clippy::too_many_arguments)]
fn outline_view(
    sidebar: bool,
    items: Py<PyAny>,
    title: Option<Py<PyAny>>,
    key: Option<Py<PyAny>>,
    selection: Option<PyRef<'_, PySignal>>,
    icon: Option<Py<PyAny>>,
    icon_color: Option<Py<PyAny>>,
    badge: Option<Py<PyAny>>,
    columns: Option<Vec<(String, f64, Py<PyAny>)>>,
    number_columns: Option<Vec<(String, f64, Py<PyAny>)>>,
    expanded: bool,
    on_activate: Option<Py<PyAny>>,
    has_children: Option<Py<PyAny>>,
    load_children: Option<Py<PyAny>>,
    transparent: bool,
) -> PyResult<PyView> {
    let place = if sidebar { "a sidebar's items" } else { "an outline's items" };
    let title_of = move |k: &Keyed| match &title {
        Some(f) => on_item("an outline's title", f, k, String::new(), |r| Ok(r.str()?.to_string())),
        None => Python::attach(|py| k.item.0.bind(py).str().map(|s| s.to_string()).unwrap_or_default()),
    };
    let make = move || roots(place, &items, &key);
    let mut o = if sidebar { fk::sidebar(make, title_of) } else { fk::outline(make, title_of) };
    if let Some(s) = selection {
        o = o.selection(&s.typed::<Option<Key>>()?);
    }
    if let Some(f) = icon {
        o = o.icon(move |k| on_item("an outline's icon", &f, k, None, opt_string));
    }
    if let Some(f) = icon_color {
        o = o.icon_color(move |k| {
            on_item("an outline's icon_color", &f, k, None, |r| if r.is_none() { Ok(None) } else { crate::values::color(r).map(Some) })
        });
    }
    if let Some(f) = badge {
        o = o.badge(move |k| on_item("an outline's badge", &f, k, None, opt_string));
    }
    for (t, w, f) in columns.unwrap_or_default() {
        o = o.column(&t, w, move |k| on_item("an outline's column", &f, k, String::new(), |r| Ok(r.str()?.to_string())));
    }
    for (t, w, f) in number_columns.unwrap_or_default() {
        o = o.number_column(&t, w, move |k| on_item("an outline's column", &f, k, String::new(), |r| Ok(r.str()?.to_string())));
    }
    if expanded {
        o = o.expanded();
    }
    if let Some(f) = on_activate {
        o = o.on_activate(move |k: &Key| call1("an outline's on_activate", &f, |py| k.0.0.bind(py).clone()));
    }
    match (has_children, load_children) {
        (Some(h), Some(l)) => {
            o = o.lazy_children(
                move |k| on_item("an outline's has_children", &h, k, false, |r| r.is_truthy()),
                move |k: Key| call1("an outline's load_children", &l, move |py| k.0.0.bind(py).clone()),
            );
        }
        (None, None) => {}
        _ => return Err(PyValueError::new_err("give has_children and load_children together")),
    }
    if transparent {
        o = o.transparent_background();
    }
    Ok(PyView::new(o))
}

/// A native outline (`NSOutlineView`): `items()` (reading signals) returns
/// the top-level items, each an item or a `node(item, children)`.
/// `title(item)` names each (default `str(item)`); `key(item)` identifies
/// it across changes (default the item). `selection` is a Signal holding
/// the selected key or None; `icon`, `icon_color`, `badge` per item;
/// `columns` are (title, width, value(item)) beside the tree.
#[pyfunction]
#[pyo3(signature = (items, title=None, *, key=None, selection=None, icon=None, icon_color=None, badge=None, columns=None, number_columns=None, expanded=false, on_activate=None, has_children=None, load_children=None, transparent=false))]
#[allow(clippy::too_many_arguments)]
fn outline(
    items: Py<PyAny>,
    title: Option<Py<PyAny>>,
    key: Option<Py<PyAny>>,
    selection: Option<PyRef<'_, PySignal>>,
    icon: Option<Py<PyAny>>,
    icon_color: Option<Py<PyAny>>,
    badge: Option<Py<PyAny>>,
    columns: Option<Vec<(String, f64, Py<PyAny>)>>,
    number_columns: Option<Vec<(String, f64, Py<PyAny>)>>,
    expanded: bool,
    on_activate: Option<Py<PyAny>>,
    has_children: Option<Py<PyAny>>,
    load_children: Option<Py<PyAny>>,
    transparent: bool,
) -> PyResult<PyView> {
    outline_view(false, items, title, key, selection, icon, icon_color, badge, columns, number_columns, expanded, on_activate, has_children, load_children, transparent)
}

/// A Mac sidebar (a source list, as in Mail and the Finder): `sections()`
/// returns `node(heading, items)`s. Options as for `outline`.
#[pyfunction]
#[pyo3(signature = (sections, title=None, *, key=None, selection=None, icon=None, icon_color=None, badge=None, on_activate=None))]
#[allow(clippy::too_many_arguments)]
fn sidebar(
    sections: Py<PyAny>,
    title: Option<Py<PyAny>>,
    key: Option<Py<PyAny>>,
    selection: Option<PyRef<'_, PySignal>>,
    icon: Option<Py<PyAny>>,
    icon_color: Option<Py<PyAny>>,
    badge: Option<Py<PyAny>>,
    on_activate: Option<Py<PyAny>>,
) -> PyResult<PyView> {
    outline_view(true, sections, title, key, selection, icon, icon_color, badge, None, None, false, on_activate, None, None, false)
}

/// A native grid of items (`NSCollectionView`): `items()` (reading signals)
/// returns them; `title(item)` names each, with an image from `symbol(item)`
/// (an SF Symbol), `file(item)` (the Finder's icon) or `swatch(item)` (a
/// colour), and `subtitle(item)`. `selection` is a Signal holding a list of
/// keys; `multiple` lets the user select several.
#[pyfunction]
#[pyo3(signature = (items, title=None, *, subtitle=None, symbol=None, file=None, swatch=None, key=None, item_size=None, selection=None, multiple=false, on_activate=None))]
#[allow(clippy::too_many_arguments)]
fn collection(
    items: Py<PyAny>,
    title: Option<Py<PyAny>>,
    subtitle: Option<Py<PyAny>>,
    symbol: Option<Py<PyAny>>,
    file: Option<Py<PyAny>>,
    swatch: Option<Py<PyAny>>,
    key: Option<Py<PyAny>>,
    item_size: Option<(f64, f64)>,
    selection: Option<PyRef<'_, PySignal>>,
    multiple: bool,
    on_activate: Option<Py<PyAny>>,
) -> PyResult<PyView> {
    let list = move || {
        Python::attach(|py| {
            let l = match items.call0(py).and_then(|l| l.bind(py).try_iter().map(|i| i.flatten().collect::<Vec<_>>())) {
                Ok(l) => l,
                Err(e) => {
                    report(py, "a collection's items", &e);
                    return Vec::new();
                }
            };
            l.iter().filter_map(|v| keyed(py, v, &key, "a collection's key")).collect::<Vec<_>>()
        })
    };
    let describe = move |k: &Keyed| {
        let t = match &title {
            Some(f) => on_item("a collection's title", f, k, String::new(), |r| Ok(r.str()?.to_string())),
            None => Python::attach(|py| k.item.0.bind(py).str().map(|s| s.to_string()).unwrap_or_default()),
        };
        let image = if let Some(f) = &symbol {
            on_item("a collection's symbol", f, k, None, opt_string).map(fk::ItemImage::Symbol)
        } else if let Some(f) = &file {
            on_item("a collection's file", f, k, None, |r| if r.is_none() { Ok(None) } else { r.extract::<PathBuf>().map(Some) }).map(fk::ItemImage::FileIcon)
        } else if let Some(f) = &swatch {
            on_item("a collection's swatch", f, k, None, |r| if r.is_none() { Ok(None) } else { crate::values::color(r).map(Some) }).map(fk::ItemImage::Color)
        } else {
            None
        };
        let mut item = fk::CollectionItem::new(t, image.unwrap_or(fk::ItemImage::None));
        if let Some(s) = subtitle.as_ref().and_then(|f| on_item("a collection's subtitle", f, k, None, opt_string)) {
            item = item.subtitle(s);
        }
        item
    };
    let mut c = fk::collection(list, describe);
    if let Some((w, h)) = item_size {
        c = c.item_size(w, h);
    }
    if let Some(s) = selection {
        c = c.selection(&s.typed::<Vec<Key>>()?);
    }
    if multiple {
        c = c.multiple();
    }
    if let Some(f) = on_activate {
        c = c.on_activate(move |k: &Keyed| call1("a collection's on_activate", &f, |py| k.item.0.bind(py).clone()));
    }
    Ok(PyView::new(c))
}

// ---- filters ----

/// Rules rows must pass, as the filter editor builds them: `matches(row)`
/// tests a row (a dict, or a function from a field's key to its value);
/// `to_sql()` gives a SQL condition with the values quoted.
#[pyclass(unsendable, name = "Filter", module = "ferrokit")]
#[derive(Clone)]
pub(crate) struct PyFilter(pub(crate) fk::Filter);

fn field_value(v: &Bound<'_, PyAny>) -> fk::FieldValue {
    if v.is_none() {
        fk::FieldValue::Missing
    } else if v.cast::<pyo3::types::PyBool>().is_err() && (v.cast::<pyo3::types::PyInt>().is_ok() || v.cast::<pyo3::types::PyFloat>().is_ok()) {
        v.extract::<f64>().map(fk::FieldValue::Number).unwrap_or(fk::FieldValue::Missing)
    } else {
        v.str().map(|s| fk::FieldValue::Text(s.to_string())).unwrap_or(fk::FieldValue::Missing)
    }
}

#[pymethods]
impl PyFilter {
    /// A filter of `rules`, combined as `combine` says ("all", "any" or
    /// "none"). A rule is `(key, op, value)`: op "contains", "begins_with",
    /// "ends_with", "is" or "is_not" with text; "==", "!=", "<", ">", "<="
    /// or ">=" with a number. A Filter among the rules is a group. No rules:
    /// every row passes.
    #[new]
    #[pyo3(signature = (rules=None, combine="all"))]
    fn new(rules: Option<&Bound<'_, PyAny>>, combine: &str) -> PyResult<Self> {
        let combine = match combine {
            "all" => fk::Match::All,
            "any" => fk::Match::Any,
            "none" => fk::Match::None,
            other => return Err(PyValueError::new_err(format!("combine is \"all\", \"any\" or \"none\", not {other:?}"))),
        };
        let mut out = Vec::new();
        for r in rules.map(|r| r.try_iter()).transpose()?.into_iter().flatten() {
            let r = r?;
            if let Ok(g) = r.cast::<PyFilter>() {
                out.push(fk::FilterRule::Group(g.borrow().0.clone()));
                continue;
            }
            let (field, op, value): (String, String, Bound<'_, PyAny>) =
                r.extract().map_err(|_| PyTypeError::new_err(format!("a filter rule is (key, op, value) or a Filter, not {r}")))?;
            let text = || value.str().map(|s| s.to_string());
            let number = || value.extract::<f64>().map_err(|_| PyTypeError::new_err(format!("{op:?} compares with a number, not {value}")));
            use fk::FilterTest as T;
            let test = match op.as_str() {
                "contains" => T::Contains(text()?),
                "begins_with" => T::BeginsWith(text()?),
                "ends_with" => T::EndsWith(text()?),
                "is" => T::Is(text()?),
                "is_not" => T::IsNot(text()?),
                "==" => T::Equal(number()?),
                "!=" => T::NotEqual(number()?),
                "<" => T::Less(number()?),
                ">" => T::Greater(number()?),
                "<=" => T::AtMost(number()?),
                ">=" => T::AtLeast(number()?),
                other => return Err(PyValueError::new_err(format!("unknown filter op {other:?}"))),
            };
            out.push(fk::FilterRule::Field { field, test });
        }
        Ok(PyFilter(fk::Filter { combine, rules: out }))
    }
    /// How the rules combine: "all", "any" or "none".
    #[getter]
    fn combine(&self) -> &'static str {
        match self.0.combine {
            fk::Match::All => "all",
            fk::Match::Any => "any",
            fk::Match::None => "none",
        }
    }
    /// The rules, as given to `Filter(...)`: `(key, op, value)` tuples and
    /// Filters for groups.
    #[getter]
    fn rules(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        use fk::FilterTest as T;
        self.0
            .rules
            .iter()
            .map(|r| match r {
                fk::FilterRule::Group(g) => Ok(Py::new(py, PyFilter(g.clone()))?.into_any()),
                fk::FilterRule::Field { field, test } => {
                    let (op, v): (&str, Py<PyAny>) = match test {
                        T::Contains(s) => ("contains", s.into_pyobject(py)?.into_any().unbind()),
                        T::BeginsWith(s) => ("begins_with", s.into_pyobject(py)?.into_any().unbind()),
                        T::EndsWith(s) => ("ends_with", s.into_pyobject(py)?.into_any().unbind()),
                        T::Is(s) => ("is", s.into_pyobject(py)?.into_any().unbind()),
                        T::IsNot(s) => ("is_not", s.into_pyobject(py)?.into_any().unbind()),
                        T::Equal(n) => ("==", n.into_pyobject(py)?.into_any().unbind()),
                        T::NotEqual(n) => ("!=", n.into_pyobject(py)?.into_any().unbind()),
                        T::Less(n) => ("<", n.into_pyobject(py)?.into_any().unbind()),
                        T::Greater(n) => (">", n.into_pyobject(py)?.into_any().unbind()),
                        T::AtMost(n) => ("<=", n.into_pyobject(py)?.into_any().unbind()),
                        T::AtLeast(n) => (">=", n.into_pyobject(py)?.into_any().unbind()),
                        _ => ("?", py.None()),
                    };
                    Ok((field.as_str(), op, v).into_pyobject(py)?.into_any().unbind())
                }
            })
            .collect()
    }
    /// Whether `row` passes: a mapping from field keys to values (str, a
    /// number or None), or a function from a key to its value.
    fn matches(&self, row: &Bound<'_, PyAny>) -> PyResult<bool> {
        let failed: RefCell<Option<PyErr>> = RefCell::new(None);
        let ok = self.0.matches(|k| {
            let v = if row.is_callable() { row.call1((k,)) } else { row.get_item(k) };
            match v {
                Ok(v) => field_value(&v),
                Err(e) => {
                    if !e.is_instance_of::<pyo3::exceptions::PyKeyError>(row.py()) {
                        failed.borrow_mut().get_or_insert(e);
                    }
                    fk::FieldValue::Missing
                }
            }
        });
        match failed.into_inner() {
            Some(e) => Err(e),
            None => Ok(ok),
        }
    }
    /// The filter as a SQL condition (for a WHERE): keys become quoted
    /// column names and values quoted literals.
    fn to_sql(&self) -> String {
        self.0.to_sql()
    }
    /// Whether it has no rules (every row passes).
    #[getter]
    fn is_empty(&self) -> bool {
        self.0.rules.is_empty()
    }
    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other.cast::<PyFilter>().is_ok_and(|o| o.borrow().0 == self.0)
    }
    fn __repr__(&self) -> String {
        format!("Filter({:?})", self.0.to_sql())
    }
}

impl Bridge for fk::Filter {
    const NAME: &'static str = "a Filter";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(v.cast::<PyFilter>().map_err(|_| PyTypeError::new_err("expected a Filter"))?.borrow().0.clone())
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(Py::new(py, PyFilter(self.clone()))?.into_any())
    }
}

/// A field the filter editor offers: its `key` (what rules and `to_sql`
/// name it by), `title`, and `kind`: "text", "number", or a list of
/// choices.
#[pyclass(unsendable, name = "FilterField", module = "ferrokit")]
pub(crate) struct PyFilterField(fk::FilterField);

#[pyfunction]
#[pyo3(signature = (key, title=None, kind=None))]
fn filter_field(key: &str, title: Option<&str>, kind: Option<&Bound<'_, PyAny>>) -> PyResult<PyFilterField> {
    let title = title.unwrap_or(key);
    let f = match kind {
        None => fk::FilterField::text(key, title),
        Some(k) => match k.extract::<String>() {
            Ok(s) if s == "text" => fk::FilterField::text(key, title),
            Ok(s) if s == "number" => fk::FilterField::number(key, title),
            Ok(s) => return Err(PyValueError::new_err(format!("unknown field kind {s:?}: \"text\", \"number\" or a list of choices"))),
            Err(_) => {
                let choices: Vec<String> = k.extract()?;
                fk::FilterField::choice(key, title, &choices.iter().map(String::as_str).collect::<Vec<_>>())
            }
        },
    };
    Ok(PyFilterField(f))
}

/// A text editor's font: a size (the system font), or "<family> <size>",
/// "monospaced" standing for Menlo.
fn editor_font(f: &Bound<'_, PyAny>) -> PyResult<(Option<String>, f64)> {
    if let Ok(size) = f.extract::<f64>() {
        return Ok((None, size));
    }
    let spec: String = f.extract()?;
    let (name, size) = match spec.rsplit_once(' ').map(|(n, s)| (n, s.parse::<f64>())) {
        Some((n, Ok(size))) => (n.to_string(), size),
        _ => (spec.clone(), 13.0),
    };
    let name = if name == "monospaced" { "Menlo".to_string() } else { name };
    Ok((Some(name), size))
}

/// AppKit's filter builder (`NSPredicateEditor`, as Mail's rules use),
/// bound two ways to `value`, a `Signal[Filter]`.
#[pyfunction]
fn filter_editor(value: PyRef<'_, PySignal>, fields: Vec<PyRef<'_, PyFilterField>>) -> PyResult<PyView> {
    let f = value.typed::<fk::Filter>()?;
    Ok(PyView::new(fk::filter_editor(&f, fields.iter().map(|x| x.0.clone()).collect())))
}

// ---- the clipboard ----

/// A pasteboard: `Clipboard.general()` is the system clipboard;
/// `Clipboard.private()` one of the app's own (for checks).
#[pyclass(unsendable, name = "Clipboard", module = "ferrokit")]
pub(crate) struct PyClipboard(fk::Clipboard);

#[pymethods]
impl PyClipboard {
    /// The system clipboard.
    #[staticmethod]
    fn general() -> Self {
        PyClipboard(fk::Clipboard::general())
    }
    /// A new pasteboard of the app's own.
    #[staticmethod]
    fn private() -> Self {
        PyClipboard(fk::Clipboard::private())
    }
    /// Replaces the contents with `text`.
    fn set_text(&self, text: &str) {
        self.0.set_text(text)
    }
    /// The text on it, if any.
    fn text(&self) -> Option<String> {
        self.0.text()
    }
    /// Replaces the contents with a PNG image.
    fn set_png(&self, png: &[u8]) {
        self.0.set_png(png)
    }
    /// The PNG image on it, if any.
    fn png<'py>(&self, py: Python<'py>) -> Option<Bound<'py, pyo3::types::PyBytes>> {
        self.0.png().map(|b| pyo3::types::PyBytes::new(py, &b))
    }
    /// Replaces the contents with files.
    fn set_files(&self, paths: Vec<PathBuf>) {
        self.0.set_files(&paths)
    }
    /// The files on it.
    fn files(&self) -> Vec<PathBuf> {
        self.0.files()
    }
    /// Empties it.
    fn clear(&self) {
        self.0.clear()
    }
}

// ---- a plain text editor ----

/// A native plain-text editor (`NSTextView`) bound two ways to `value`
/// (a `Signal[str]`): input methods, spelling, find and undo from AppKit.
/// `editable` is a bool or a function; `on_change(text)` hears each edit.
/// `code` keeps quotes and dashes as typed (no smart quotes, no
/// autocorrection); `syntax` ("sql" or "rust") highlights it as code;
/// `font` is a size or "<family> <size>" ("monospaced 13").
#[pyfunction]
#[pyo3(signature = (value, *, editable=None, on_change=None, code=false, syntax=None, font=None))]
fn text_editor(
    value: PyRef<'_, PySignal>,
    editable: Option<&Bound<'_, PyAny>>,
    on_change: Option<Py<PyAny>>,
    code: bool,
    syntax: Option<&str>,
    font: Option<&Bound<'_, PyAny>>,
) -> PyResult<PyView> {
    let s = value.typed::<String>()?;
    let model = fk::TextModel::new(&fk::untrack(|| s.get()));
    // Linked here rather than with `TextEditor::bind`: in 0.17 `bind` skips a
    // value equal to the last one typed even after the signal moved away
    // and back (a note shown again for a record), leaving the editor stale.
    // `set_text` is quiet, so the editor doesn't echo the signal's changes.
    let m = model.clone();
    let link = fk::watch(move || {
        let want = s.get();
        fk::untrack(|| {
            if m.text() != want {
                m.set_text(&want);
            }
        });
    });
    let mut e = fk::text_editor(&model).on_change(move |t| {
        s.set_if_changed(t.clone());
        if let Some(f) = &on_change {
            call1("a text editor's on_change", f, move |py| PyString::new(py, &t).into_any());
        }
    });
    if code {
        e = e.code();
    }
    match syntax {
        None => {}
        Some("sql") => e = e.syntax(fk::Syntax::sql()),
        Some("rust") => e = e.syntax(fk::Syntax::rust()),
        Some(other) => return Err(PyValueError::new_err(format!("syntax is \"sql\" or \"rust\", not {other:?}"))),
    }
    if let Some(f) = font {
        let (name, size) = editor_font(f)?;
        model.set_font(name.as_deref(), size);
    }
    let dynamic = match editable.map(|ed| bool_value(ed, "a text editor's editable")).transpose()? {
        Some(Value::Dynamic(f)) => Some(f),
        Some(Value::Fixed(b)) => {
            model.set_editable(b);
            None
        }
        None => None,
    };
    let m = model.clone();
    let editable = fk::watch(move || {
        if let Some(f) = &dynamic {
            m.set_editable(f());
        }
    });
    Ok(PyView::new(fk::vstack((link, editable, e)).spacing(0.0)))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyNode>()?;
    m.add_class::<PyFilter>()?;
    m.add_class::<PyFilterField>()?;
    m.add_class::<PyClipboard>()?;
    m.add_function(wrap_pyfunction!(node, m)?)?;
    m.add_function(wrap_pyfunction!(outline, m)?)?;
    m.add_function(wrap_pyfunction!(sidebar, m)?)?;
    m.add_function(wrap_pyfunction!(collection, m)?)?;
    m.add_function(wrap_pyfunction!(filter_field, m)?)?;
    m.add_function(wrap_pyfunction!(filter_editor, m)?)?;
    m.add_function(wrap_pyfunction!(text_editor, m)?)?;
    Ok(())
}
