//! Document apps: a `DocumentType` gives the app New, Open…, Open Recent,
//! Save, Save As…, Revert to Saved, the edited dot, save prompts and
//! restoration. Also files beside a document, Quick Look, and commands and
//! undo aimed at a window.

use std::path::PathBuf;

use pyo3::exceptions::{PyOSError, PyValueError};

use crate::prelude::*;

// ---- a document's content ----

/// A document's content: a Python value compared with `==`, so undoing back
/// to the saved text clears the edited dot.
pub(crate) struct DocVal(pub(crate) Py<PyAny>);

impl Clone for DocVal {
    fn clone(&self) -> Self {
        Python::attach(|py| DocVal(self.0.clone_ref(py)))
    }
}

impl PartialEq for DocVal {
    fn eq(&self, other: &Self) -> bool {
        Python::attach(|py| self.0.is(&other.0) || self.0.bind(py).eq(other.0.bind(py)).unwrap_or(false))
    }
}

impl Bridge for DocVal {
    const NAME: &'static str = "a document's content";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(DocVal(v.clone().unbind()))
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(self.0.clone_ref(py))
    }
}

/// A Python exception from a document's `read` or `write`, as the
/// `io::Error` Ferrokit shows (the open error, the save alert).
fn io_error(py: Python<'_>, e: &PyErr) -> std::io::Error {
    use std::io::ErrorKind as K;
    let kind = if e.is_instance_of::<pyo3::exceptions::PyFileNotFoundError>(py) {
        K::NotFound
    } else if e.is_instance_of::<pyo3::exceptions::PyPermissionError>(py) {
        K::PermissionDenied
    } else {
        K::Other
    };
    let text = e.value(py).str().map(|s| s.to_string()).unwrap_or_default();
    let name = e.get_type(py).name().map(|n| n.to_string()).unwrap_or_default();
    std::io::Error::new(kind, if text.is_empty() { name } else { format!("{name}: {text}") })
}

pub(crate) fn os_error(e: std::io::Error) -> PyErr {
    PyOSError::new_err(e.to_string())
}

fn path_str(p: &std::path::Path) -> String {
    p.to_string_lossy().into_owned()
}

// ---- Document ----

/// An open document: its content (a Signal: bind views to it, or set it, to
/// edit the document) and its file.
#[pyclass(unsendable, name = "Document", module = "ferrokit")]
pub(crate) struct PyDocument {
    doc: fk::Document<DocVal>,
    content: RefCell<Option<Py<PySignal>>>,
}

impl PyDocument {
    fn new(doc: &fk::Document<DocVal>) -> Self {
        PyDocument { doc: doc.clone(), content: RefCell::new(None) }
    }
}

#[pymethods]
impl PyDocument {
    /// The content, as a Signal kept equal to the document's.
    #[getter]
    fn content(&self, py: Python<'_>) -> PyResult<Py<PySignal>> {
        if let Some(s) = self.content.borrow().as_ref() {
            return Ok(s.clone_ref(py));
        }
        let s = Py::new(py, PySignal::wrap::<DocVal>(*self.doc.content())?)?;
        *self.content.borrow_mut() = Some(s.clone_ref(py));
        Ok(s)
    }
    /// The file, once opened or saved; None before.
    #[getter]
    fn path(&self) -> Option<String> {
        self.doc.path().map(|p| path_str(&p))
    }
    /// The name in the title bar: the file's, or "Untitled".
    #[getter]
    fn title(&self) -> String {
        self.doc.title()
    }
    /// The document's window, while it's open.
    #[getter]
    fn window(&self) -> Option<PyWindowRef> {
        self.doc.window().map(PyWindowRef::of)
    }
    /// Whether the content differs from the file (or from empty).
    fn is_edited(&self) -> bool {
        self.doc.is_edited()
    }
}

// ---- DocumentType ----

/// One kind of document, for `App.documents`: its file extensions (the
/// first for new files), `empty()` (a new document's content) and
/// `view(document)` (its window's views).
///
/// - `read(path)` returns a file's content (Open…, Open Recent, Revert);
///   raise to refuse it (not UTF-8, say).
/// - `write(content, path)` saves it, given a new file in a temporary folder
///   that replaces the document's once it returns. `write_returning(content,
///   path)` instead writes in place and returns the content the document
///   holds after saving (a database whose staged changes saving commits).
/// - Without either, documents are read-only (a viewer): the File menu still
///   offers New, Save and Save As…, and saving raises OSError.
/// - `related`: suffixes of files beside each document that it reads and
///   writes too (a SQLite database's "-wal"); see `related_files`.
/// - `toolbar(document)` returns each window's toolbar items; `size` is new
///   windows' size; `window(w)` styles each window (`Window`'s methods). It
///   isn't given the document, so per-document panes go in the view (an
///   `fk.split`), not `Window.sidebar`.
#[pyclass(unsendable, name = "DocumentType", module = "ferrokit")]
pub(crate) struct PyDocumentType(pub(crate) Option<fk::DocumentType<DocVal>>);

impl PyDocumentType {
    pub(crate) fn take(&mut self) -> PyResult<fk::DocumentType<DocVal>> {
        self.0.take().ok_or_else(|| PyRuntimeError::new_err("this document type was already given to an app"))
    }
}

#[pymethods]
impl PyDocumentType {
    #[new]
    #[pyo3(signature = (extensions, empty, view, *, read=None, write=None, write_returning=None, related=None, toolbar=None, size=None, window=None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        extensions: Vec<String>,
        empty: Py<PyAny>,
        view: Py<PyAny>,
        read: Option<Py<PyAny>>,
        write: Option<Py<PyAny>>,
        write_returning: Option<Py<PyAny>>,
        related: Option<Vec<String>>,
        toolbar: Option<Py<PyAny>>,
        size: Option<(f64, f64)>,
        window: Option<Py<PyAny>>,
    ) -> PyResult<Self> {
        if extensions.is_empty() {
            return Err(PyValueError::new_err("a document type needs at least one file extension"));
        }
        if write.is_some() && write_returning.is_some() {
            return Err(PyValueError::new_err("give `write` or `write_returning`, not both"));
        }
        let exts: Vec<&str> = extensions.iter().map(String::as_str).collect();
        let mut kind = fk::DocumentType::new(
            &exts,
            move || {
                Python::attach(|py| match empty.call0(py) {
                    Ok(v) => DocVal(v),
                    Err(e) => {
                        report(py, "a document type's empty", &e);
                        DocVal(py.None())
                    }
                })
            },
            move |doc: &fk::Document<DocVal>| {
                Python::attach(|py| {
                    let made = Py::new(py, PyDocument::new(doc)).and_then(|d| view.call1(py, (d,))).and_then(|v| take_view(v.bind(py)));
                    match made {
                        Ok(v) => v,
                        Err(e) => {
                            report(py, "a document type's view", &e);
                            fk::AnyView::new(fk::text("This document couldn't be shown."))
                        }
                    }
                })
            },
        );
        if let Some(f) = read {
            kind = kind.read(move |path| {
                Python::attach(|py| f.call1(py, (path_str(path),)).map(DocVal).map_err(|e| io_error(py, &e)))
            });
        }
        if let Some(f) = write {
            kind = kind.write(move |content, path| {
                Python::attach(|py| f.call1(py, (content.0.clone_ref(py), path_str(path))).map(|_| ()).map_err(|e| io_error(py, &e)))
            });
        }
        if let Some(f) = write_returning {
            kind = kind.write_returning(move |content, path| {
                Python::attach(|py| f.call1(py, (content.0.clone_ref(py), path_str(path))).map(DocVal).map_err(|e| io_error(py, &e)))
            });
        }
        if let Some(suffixes) = related {
            let s: Vec<&str> = suffixes.iter().map(String::as_str).collect();
            kind = kind.related(&s);
        }
        if let Some(f) = toolbar {
            kind = kind.toolbar(move |doc| {
                Python::attach(|py| {
                    let made = Py::new(py, PyDocument::new(doc))
                        .and_then(|d| f.call1(py, (d,)))
                        .and_then(|items| crate::menus::toolbar_items(items.bind(py)));
                    made.unwrap_or_else(|e| {
                        report(py, "a document type's toolbar", &e);
                        Vec::new()
                    })
                })
            });
        }
        if let Some((w, h)) = size {
            kind = kind.size(w, h);
        }
        if let Some(f) = window {
            kind = kind.window(move |w| {
                Python::attach(|py| {
                    let styled = Py::new(py, PyWindow { w: Some(w) }).and_then(|pw| {
                        let out = f.call1(py, (pw.clone_ref(py),))?;
                        take_window(out.bind(py))
                    });
                    styled.unwrap_or_else(|e| {
                        report(py, "a document type's window", &e);
                        fk::Window::new("Untitled")
                    })
                })
            });
        }
        Ok(PyDocumentType(Some(kind)))
    }
}

// ---- the document functions ----

/// Opens a new, empty document; None if the app has no document type.
#[pyfunction]
fn new_document() -> Option<PyWindowRef> {
    fk::new_document().map(PyWindowRef::of)
}

/// Opens the document at `path` (or brings its window to the front);
/// raises OSError if it can't be read.
#[pyfunction]
fn open_document(path: PathBuf) -> PyResult<PyWindowRef> {
    fk::open_document(&path).map(PyWindowRef::of).map_err(os_error)
}

/// Shows the Open panel for the app's document types (as File ▸ Open…).
#[pyfunction]
fn choose_documents() {
    fk::choose_documents();
}

/// Saves the document in `window` to its file (OSError if it has none yet).
#[pyfunction]
fn save_document(window: PyRef<'_, PyWindowRef>) -> PyResult<()> {
    fk::save_document(&window.0).map_err(os_error)
}

/// Saves the document in `window` to `path` (Save As… without the panel).
#[pyfunction]
fn save_document_as(window: PyRef<'_, PyWindowRef>, path: PathBuf) -> PyResult<()> {
    fk::save_document_as(&window.0, &path).map_err(os_error)
}

/// Reads the document in `window` back from its file, dropping changes.
#[pyfunction]
fn revert_document(window: PyRef<'_, PyWindowRef>) -> PyResult<()> {
    fk::revert_document(&window.0).map_err(os_error)
}

/// Whether the document in `window` has unsaved changes.
#[pyfunction]
fn document_edited(window: PyRef<'_, PyWindowRef>) -> bool {
    fk::document_edited(&window.0)
}

/// The recently opened or saved documents, newest first.
#[pyfunction]
fn recent_documents() -> Vec<String> {
    fk::recent_documents().iter().map(|p| path_str(p)).collect()
}

/// Replaces File ▸ Open Recent's list, newest first.
#[pyfunction]
fn set_recent_documents(paths: Vec<PathBuf>) {
    fk::set_recent_documents(&paths);
}

/// Keeps the app's access to `path` (chosen in an Open panel, or dropped)
/// for later launches in the App Sandbox.
#[pyfunction]
fn remember_access(path: PathBuf) {
    fk::remember_access(&path);
}

/// Reaches `path` again in the App Sandbox; whether the app can.
#[pyfunction]
fn regain_access(path: PathBuf) -> bool {
    fk::regain_access(&path)
}

/// Shows the app's welcome window (`App.welcome`); False if it has none.
#[pyfunction]
fn show_welcome() -> bool {
    fk::show_welcome()
}

/// The welcome window, while it's open.
#[pyfunction]
fn welcome_window() -> Option<PyWindowRef> {
    fk::welcome_window().map(PyWindowRef::of)
}

/// Remembers the documents open now, as quitting does (for checks of
/// restoration).
#[pyfunction]
fn _remember_open_documents() {
    fk::testing::probes::remember_open_documents();
}

// ---- files beside a document ----

/// Access to the files beside a document (`related_files`), held until
/// `close()` or the end of a `with` block.
#[pyclass(unsendable, name = "RelatedFiles", module = "ferrokit")]
pub(crate) struct PyRelatedFiles(Option<fk::RelatedFiles>);

#[pymethods]
impl PyRelatedFiles {
    /// The related files' paths (whether or not they exist yet).
    #[getter]
    fn paths(&self) -> Vec<String> {
        self.0.as_ref().map(|r| r.paths().iter().map(|p| path_str(p)).collect()).unwrap_or_default()
    }
    /// Gives the access up.
    fn close(&mut self) {
        self.0 = None;
    }
    fn __enter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }
    fn __exit__(&mut self, _a: Py<PyAny>, _b: Py<PyAny>, _c: Py<PyAny>) {
        self.0 = None;
    }
}

/// Lets the app create, read and write the files beside `document` named
/// by appending each suffix to its name ("-wal": data.sqlite-wal).
#[pyfunction]
fn related_files(document: PathBuf, suffixes: Vec<String>) -> PyRelatedFiles {
    let s: Vec<&str> = suffixes.iter().map(String::as_str).collect();
    PyRelatedFiles(Some(fk::related_files(&document, &s)))
}

// ---- Quick Look ----

/// Opens the Quick Look panel on `paths` at `paths[index]`, as Space does
/// in the Finder.
#[pyfunction]
#[pyo3(signature = (paths, index=0))]
fn quick_look(paths: Vec<PathBuf>, index: usize) {
    fk::quick_look(paths, index);
}

/// Closes the Quick Look panel.
#[pyfunction]
fn close_quick_look() {
    fk::close_quick_look();
}

/// Whether the Quick Look panel is open.
#[pyfunction]
fn is_quick_look_open() -> bool {
    fk::is_quick_look_open()
}

/// A file's thumbnail, as the Finder draws it (a PDF's page, a video's
/// frame, a picture): `path` is a path, or a function returning one (or
/// None) that it follows.
#[pyfunction]
#[pyo3(signature = (path, *, size=None))]
fn thumbnail(path: &Bound<'_, PyAny>, size: Option<(f64, f64)>) -> PyResult<PyView> {
    let mut t = if path.is_callable() {
        let f = path.clone().unbind();
        fk::thumbnail(move || {
            Python::attach(|py| match f.call0(py).and_then(|p| p.extract::<Option<PathBuf>>(py)) {
                Ok(p) => p,
                Err(e) => {
                    report(py, "a thumbnail's path", &e);
                    None
                }
            })
        })
    } else {
        let p: PathBuf = path.extract()?;
        fk::thumbnail(move || Some(p.clone()))
    };
    if let Some((w, h)) = size {
        t = t.size(w, h);
    }
    Ok(PyView::new(t))
}

// ---- commands, focus and undo aimed at a window ----

/// Runs `command` as if `window` were focused (None: the app's handler).
#[pyfunction]
fn perform_in(window: Option<PyRef<'_, PyWindowRef>>, command: &str) -> bool {
    fk::perform_in(window.as_ref().map(|w| &*w.0), crate::menus::command(command))
}

/// Whether `perform_in` would run something.
#[pyfunction]
fn can_perform_in(window: Option<PyRef<'_, PyWindowRef>>, command: &str) -> bool {
    fk::can_perform_in(window.as_ref().map(|w| &*w.0), crate::menus::command(command))
}

/// The value published under `name` nearest the focus (`View.focused_value`):
/// what a menu command acts on. None if nothing near the focus publishes it.
#[pyfunction]
fn focused_value(py: Python<'_>, name: &str) -> Py<PyAny> {
    fk::focused_value::<Val>(name).map_or_else(|| py.None(), |v| v.0)
}

/// `focused_value` as if `window` were focused.
#[pyfunction]
fn focused_value_in(py: Python<'_>, window: PyRef<'_, PyWindowRef>, name: &str) -> Py<PyAny> {
    fk::focused_value_in::<Val>(&window.0, name).map_or_else(|| py.None(), |v| v.0)
}

/// As `undoable`, in `window`'s undo history (one per document window).
#[pyfunction]
fn undoable_in(window: PyRef<'_, PyWindowRef>, title: &str, apply: Py<PyAny>, revert: Py<PyAny>) {
    fk::undoable_in(
        &window.0,
        title,
        move || {
            call0("an undoable change's apply", &apply);
        },
        move || {
            call0("an undoable change's revert", &revert);
        },
    );
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyDocument>()?;
    m.add_class::<PyDocumentType>()?;
    m.add_class::<PyRelatedFiles>()?;
    for f in [
        wrap_pyfunction!(new_document, m)?,
        wrap_pyfunction!(open_document, m)?,
        wrap_pyfunction!(choose_documents, m)?,
        wrap_pyfunction!(save_document, m)?,
        wrap_pyfunction!(save_document_as, m)?,
        wrap_pyfunction!(revert_document, m)?,
        wrap_pyfunction!(document_edited, m)?,
        wrap_pyfunction!(recent_documents, m)?,
        wrap_pyfunction!(set_recent_documents, m)?,
        wrap_pyfunction!(remember_access, m)?,
        wrap_pyfunction!(regain_access, m)?,
        wrap_pyfunction!(show_welcome, m)?,
        wrap_pyfunction!(welcome_window, m)?,
        wrap_pyfunction!(_remember_open_documents, m)?,
        wrap_pyfunction!(related_files, m)?,
        wrap_pyfunction!(quick_look, m)?,
        wrap_pyfunction!(close_quick_look, m)?,
        wrap_pyfunction!(is_quick_look_open, m)?,
        wrap_pyfunction!(thumbnail, m)?,
        wrap_pyfunction!(perform_in, m)?,
        wrap_pyfunction!(can_perform_in, m)?,
        wrap_pyfunction!(focused_value, m)?,
        wrap_pyfunction!(focused_value_in, m)?,
        wrap_pyfunction!(undoable_in, m)?,
    ] {
        m.add_function(f)?;
    }
    Ok(())
}
