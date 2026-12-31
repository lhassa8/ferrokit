//! The text editor in full: plain or rich text, highlighting (a Python
//! function or a `Syntax`), completion, the selection. Offsets are Python
//! string indices; Ferrokit's are UTF-8 byte offsets, converted here.

use pyo3::exceptions::PyValueError;

use crate::prelude::*;

// ---- offsets ----

/// The byte offset of each character of `text`, and the length at the end:
/// `bytes[i]` is where Python's `text[i]` starts.
fn char_starts(text: &str) -> Vec<usize> {
    text.char_indices().map(|(b, _)| b).chain(std::iter::once(text.len())).collect()
}

/// The Python index of byte offset `b` in `text`.
pub(crate) fn char_at(text: &str, b: usize) -> usize {
    text[..b.min(text.len())].chars().count()
}

// ---- styles ----

/// How a run of text looks, for highlighting: a colour, a background, bold,
/// italic, underline. What it leaves unset stays as the editor's own.
#[pyclass(name = "TextStyle", module = "ferrokit", frozen, unsendable)]
#[derive(Clone)]
pub(crate) struct PyTextStyle(pub(crate) fk::TextStyle);

#[pymethods]
impl PyTextStyle {
    #[new]
    #[pyo3(signature = (color=None, *, background=None, bold=false, italic=false, underline=false))]
    fn new(color: Option<&Bound<'_, PyAny>>, background: Option<&Bound<'_, PyAny>>, bold: bool, italic: bool, underline: bool) -> PyResult<Self> {
        let mut s = fk::TextStyle::new();
        if let Some(c) = color {
            s = s.color(crate::values::color(c)?);
        }
        if let Some(c) = background {
            s = s.background(crate::values::color(c)?);
        }
        if bold {
            s = s.bold();
        }
        if italic {
            s = s.italic();
        }
        if underline {
            s = s.underline();
        }
        Ok(PyTextStyle(s))
    }

    /// The text colour, as "#rrggbb", or None.
    #[getter]
    fn color(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.0.color.map(|c| c.to_py(py)).transpose()
    }
    /// The background, as "#rrggbb", or None.
    #[getter]
    fn background(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        self.0.background.map(|c| c.to_py(py)).transpose()
    }
    #[getter]
    fn bold(&self) -> bool {
        self.0.bold
    }
    #[getter]
    fn italic(&self) -> bool {
        self.0.italic
    }
    #[getter]
    fn underline(&self) -> bool {
        self.0.underline
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let mut parts = Vec::new();
        if let Some(c) = self.color(py)? {
            parts.push(format!("color={}", c.bind(py).repr()?));
        }
        if let Some(c) = self.background(py)? {
            parts.push(format!("background={}", c.bind(py).repr()?));
        }
        for (on, name) in [(self.0.bold, "bold"), (self.0.italic, "italic"), (self.0.underline, "underline")] {
            if on {
                parts.push(format!("{name}=True"));
            }
        }
        Ok(format!("TextStyle({})", parts.join(", ")))
    }
}

fn style_of(v: &Bound<'_, PyAny>) -> PyResult<fk::TextStyle> {
    Ok(v.cast::<PyTextStyle>().map_err(|_| PyValueError::new_err("expected a TextStyle"))?.get().0)
}

/// Runs from Python, `(start, end, TextStyle)` with string indices, as
/// byte ranges of `text`.
fn runs_from_py(text: &str, runs: &Bound<'_, PyAny>) -> PyResult<Vec<(std::ops::Range<usize>, fk::TextStyle)>> {
    let starts = char_starts(text);
    let last = starts.len() - 1;
    let mut out = Vec::new();
    for run in runs.try_iter()? {
        let run = run?;
        let (a, b, style): (usize, usize, Bound<'_, PyAny>) = run.extract()?;
        let (a, b) = (a.min(last), b.min(last));
        if a < b {
            out.push((starts[a]..starts[b], style_of(&style)?));
        }
    }
    Ok(out)
}

fn runs_to_py(py: Python<'_>, text: &str, runs: Vec<(std::ops::Range<usize>, fk::TextStyle)>) -> PyResult<Py<PyAny>> {
    let list = PyList::empty(py);
    for (r, s) in runs {
        list.append((char_at(text, r.start), char_at(text, r.end), PyTextStyle(s)))?;
    }
    Ok(list.into_any().unbind())
}

// ---- syntax ----

/// How to colour a language: keywords, strings, comments, numbers. Each
/// method returns a new Syntax; start from `Syntax()`, `Syntax.sql()` or
/// `Syntax.rust()`.
#[pyclass(name = "Syntax", module = "ferrokit", frozen, unsendable)]
#[derive(Clone)]
pub(crate) struct PySyntax(pub(crate) fk::Syntax);

#[pymethods]
impl PySyntax {
    #[new]
    fn new() -> Self {
        PySyntax(fk::Syntax::new())
    }
    /// SQL (SQLite's dialect): keywords, types, functions, strings,
    /// numbers, comments.
    #[staticmethod]
    fn sql() -> Self {
        PySyntax(fk::Syntax::sql())
    }
    /// Rust: keywords, common types, strings, numbers, comments.
    #[staticmethod]
    fn rust() -> Self {
        PySyntax(fk::Syntax::rust())
    }
    /// Words shown in `style` (call again for other groups; a word's first
    /// group wins).
    fn keywords(&self, words: Vec<String>, style: &Bound<'_, PyAny>) -> PyResult<Self> {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        Ok(PySyntax(self.0.clone().keywords(&words, style_of(style)?)))
    }
    /// Keywords match in any case (SQL). Call before `keywords`.
    fn ignore_case(&self) -> Self {
        PySyntax(self.0.clone().ignore_case())
    }
    /// String literals: each character of `quotes` opens one.
    fn strings(&self, quotes: &str, style: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(PySyntax(self.0.clone().strings(quotes, style_of(style)?)))
    }
    /// Inside strings, `escape` makes the next character literal.
    fn escape(&self, escape: char) -> Self {
        PySyntax(self.0.clone().escape(escape))
    }
    /// Inside strings, a doubled quote is a literal quote ('it''s').
    fn doubled_quotes(&self) -> Self {
        PySyntax(self.0.clone().doubled_quotes())
    }
    /// Quoted identifiers ("name", [name]), left unstyled.
    fn quoted_identifiers(&self, pairs: Vec<(char, char)>) -> Self {
        PySyntax(self.0.clone().quoted_identifiers(&pairs))
    }
    /// Comments from `prefix` to the end of the line.
    fn line_comment(&self, prefix: &str, style: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(PySyntax(self.0.clone().line_comment(prefix, style_of(style)?)))
    }
    /// Comments from `open` to `close`.
    fn block_comment(&self, open: &str, close: &str, style: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(PySyntax(self.0.clone().block_comment(open, close, style_of(style)?)))
    }
    /// Numbers (a word starting with a digit).
    fn numbers(&self, style: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(PySyntax(self.0.clone().numbers(style_of(style)?)))
    }
    /// The styled runs of `text`: (start, end, TextStyle), string indices.
    fn highlight(&self, py: Python<'_>, text: &str) -> PyResult<Py<PyAny>> {
        runs_to_py(py, text, self.0.highlight(text))
    }
}

// ---- rich text's bytes ----

impl Bridge for Vec<u8> {
    const NAME: &'static str = "bytes";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        v.extract()
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(pyo3::types::PyBytes::new(py, self).into_any().unbind())
    }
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

// ---- editors by their text view, for checks ----

thread_local! {
    /// Recent editors' models by their `NSTextView`, for `testing`'s
    /// style_at, complete and select_text: the latest 64 (an editor isn't in
    /// a window yet when it's made, so whether it's shown can't say).
    static EDITORS: RefCell<Vec<(usize, fk::TextModel)>> = const { RefCell::new(Vec::new()) };
}

/// Takes an editor out of the list when its view goes: the list would
/// otherwise hold a closed document's text.
struct Registered(usize);

impl Drop for Registered {
    fn drop(&mut self) {
        let gone: Vec<_> = EDITORS.try_with(|e| e.borrow_mut().extract_if(.., |(p, _)| *p == self.0).collect()).unwrap_or_default();
        drop(gone);
    }
}

fn register_editor(model: &fk::TextModel) -> Registered {
    let ptr = &*model.text_view() as *const _ as usize;
    EDITORS.with_borrow_mut(|e| {
        e.push((ptr, model.clone()));
    });
    Registered(ptr)
}

pub(crate) fn editor_for(tv: &objc2_app_kit::NSTextView) -> Option<fk::TextModel> {
    let ptr = tv as *const _ as usize;
    EDITORS.with_borrow(|e| e.iter().find(|(p, _)| *p == ptr).map(|(_, m)| m.clone()))
}

/// The style of the character at Python index `at`, as the editor shows it.
pub(crate) fn style_at(model: &fk::TextModel, at: usize) -> PyTextStyle {
    let t = model.text();
    let starts = char_starts(&t);
    PyTextStyle(model.style_at(starts[at.min(starts.len() - 1)]))
}

/// Opens the completion list at the caret; the words it offered.
pub(crate) fn complete(model: &fk::TextModel) -> Vec<String> {
    model.complete();
    model.offered_completions()
}

/// Selects Python indices `start..end` as the user would (the editor's
/// on_selection runs).
pub(crate) fn select(model: &fk::TextModel, start: usize, end: usize) {
    let t = model.text();
    let starts = char_starts(&t);
    let last = starts.len() - 1;
    let utf16 = |i: usize| t[..starts[i.min(last)]].encode_utf16().count();
    let (a, b) = (utf16(start), utf16(end.max(start)));
    model.text_view().setSelectedRange(objc2_foundation::NSRange::new(a, b - a));
}

/// A native text editor (`NSTextView`): input methods, spell checking, find,
/// undo and VoiceOver come from AppKit.
///
/// - `value`: a `Signal[str]` bound two ways (plain text); or `rtf`, a
///   `Signal[bytes]` holding rich text's RTF.
/// - `editable` (fixed or a function), `on_change(text)`,
///   `on_selection(start, end)` (string indices), `on_composition(text)`
///   (an input method's marked text while composing, `None` when it stops).
/// - `code` keeps quotes and dashes as typed; `syntax` ("sql", "rust" or a
///   `Syntax`) highlights it as code; `highlight(text)` returns
///   `(start, end, TextStyle)` runs, again after every edit and when the
///   signals it reads change.
/// - `rich`, `ruler`, `format_bar`: rich text the user styles (⌘B, the font
///   panel, `format_menu()`).
/// - `shared_undo`: edits go in the window's undo history.
/// - `complete(text, caret)` returns `(start, words)` to offer in the
///   completion list (replacing `text[start:caret]`), or None.
/// - `font`: a size or "<family> <size>" ("monospaced 13").
#[pyfunction]
#[pyo3(signature = (value=None, *, rtf=None, editable=None, on_change=None, on_selection=None, on_composition=None, code=false, syntax=None,
    highlight=None, rich=false, ruler=false, format_bar=false, shared_undo=false, complete=None, font=None))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn text_editor(
    value: Option<PyRef<'_, PySignal>>,
    rtf: Option<PyRef<'_, PySignal>>,
    editable: Option<&Bound<'_, PyAny>>,
    on_change: Option<Py<PyAny>>,
    on_selection: Option<Py<PyAny>>,
    on_composition: Option<Py<PyAny>>,
    code: bool,
    syntax: Option<&Bound<'_, PyAny>>,
    highlight: Option<Py<PyAny>>,
    rich: bool,
    ruler: bool,
    format_bar: bool,
    shared_undo: bool,
    complete: Option<Py<PyAny>>,
    font: Option<&Bound<'_, PyAny>>,
) -> PyResult<PyView> {
    let text = value.as_ref().map(|v| v.typed::<String>()).transpose()?;
    let rtf = rtf.as_ref().map(|v| v.typed::<Vec<u8>>()).transpose()?;
    if text.is_some() && rtf.is_some() {
        return Err(PyValueError::new_err("a text editor binds `value` (plain text) or `rtf` (rich text), not both"));
    }
    if (highlight.is_some() || syntax.is_some()) && (rich || ruler || format_bar || rtf.is_some()) {
        return Err(PyValueError::new_err("highlighting restyles the text itself: it's for plain text, not rich"));
    }
    let model = fk::TextModel::new(&text.map(|s| fk::untrack(|| s.get())).unwrap_or_default());
    let registered = register_editor(&model);
    // (Held by a view beside the editor, so it goes with it.)
    let mut parts: Vec<fk::AnyView> = vec![fk::AnyView::new(fk::watch(move || {
        let _held = &registered;
    }))];
    // Linked here rather than with `TextEditor::bind`: in 0.17 `bind` skips a
    // value equal to the last one typed even after the signal moved away
    // and back (a note shown again for a record), leaving the editor stale.
    // `set_text` is quiet, so the editor doesn't echo the signal's changes.
    if let Some(s) = text {
        let m = model.clone();
        parts.push(fk::AnyView::new(fk::watch(move || {
            let want = s.get();
            fk::untrack(|| {
                if m.text() != want {
                    m.set_text(&want);
                }
            });
        })));
    }
    let mut e = fk::text_editor(&model).on_change(move |t| {
        if let Some(s) = text {
            s.set_if_changed(t.clone());
        }
        if let Some(f) = &on_change {
            call1("a text editor's on_change", f, move |py| PyString::new(py, &t).into_any());
        }
    });
    if let Some(f) = on_selection {
        let m = model.clone();
        e = e.on_selection(move |r| {
            let t = m.text();
            let (a, b) = (char_at(&t, r.start), char_at(&t, r.end));
            Python::attach(|py| {
                if let Err(err) = f.call1(py, (a, b)) {
                    report(py, "a text editor's on_selection", &err);
                }
            });
        });
    }
    if let Some(f) = on_composition {
        e = e.on_composition(move |marked| {
            Python::attach(|py| {
                if let Err(err) = f.call1(py, (marked,)) {
                    report(py, "a text editor's on_composition", &err);
                }
            });
        });
    }
    if code {
        e = e.code();
    }
    if let Some(s) = syntax {
        let syn = if let Ok(name) = s.extract::<String>() {
            match name.as_str() {
                "sql" => fk::Syntax::sql(),
                "rust" => fk::Syntax::rust(),
                other => return Err(PyValueError::new_err(format!("syntax is \"sql\", \"rust\" or a Syntax, not {other:?}"))),
            }
        } else {
            s.cast::<PySyntax>().map_err(|_| PyValueError::new_err("syntax is \"sql\", \"rust\" or a Syntax"))?.get().0.clone()
        };
        e = e.syntax(syn);
    }
    if let Some(f) = highlight {
        e = e.highlight(move |t| {
            Python::attach(|py| match f.call1(py, (t,)).and_then(|r| runs_from_py(t, r.bind(py))) {
                Ok(runs) => runs,
                Err(err) => {
                    report(py, "a text editor's highlight", &err);
                    Vec::new()
                }
            })
        });
    }
    if let Some(f) = complete {
        model.set_completer(Some(move |t: &str, caret: usize| {
            let at = char_at(t, caret);
            Python::attach(|py| {
                let got = f.call1(py, (t, at)).and_then(|r| r.extract::<Option<(usize, Vec<String>)>>(py));
                match got {
                    Ok(Some((start, items))) => {
                        let starts = char_starts(t);
                        let start = starts[start.min(at)];
                        Some(fk::Completion { range: start..caret, items })
                    }
                    Ok(None) => None,
                    Err(err) => {
                        report(py, "a text editor's complete", &err);
                        None
                    }
                }
            })
        }));
    }
    if let Some(r) = rtf {
        e = e.bind_rtf(&r);
    } else if rich {
        e = e.rich();
    }
    if ruler {
        e = e.ruler();
    }
    if format_bar {
        e = e.format_bar();
    }
    if shared_undo {
        e = e.shared_undo();
    }
    if let Some(f) = font {
        let (name, size) = editor_font(f)?;
        model.set_font(name.as_deref(), size);
    }
    match editable.map(|ed| bool_value(ed, "a text editor's editable")).transpose()? {
        Some(Value::Dynamic(f)) => {
            let m = model.clone();
            parts.push(fk::AnyView::new(fk::watch(move || m.set_editable(f()))));
        }
        Some(Value::Fixed(b)) => model.set_editable(b),
        None => {}
    }
    parts.push(fk::AnyView::new(e));
    Ok(PyView::new(fk::vstack(parts).spacing(0.0)))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyTextStyle>()?;
    m.add_class::<PySyntax>()?;
    m.add_function(wrap_pyfunction!(text_editor, m)?)?;
    Ok(())
}
