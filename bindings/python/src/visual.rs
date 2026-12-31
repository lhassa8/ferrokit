//! The visual layer (Py6): canvas drawing, motion, materials, glass,
//! shadows, transitions and popovers.

use std::cell::Cell;

use pyo3::exceptions::PyValueError;

use crate::prelude::*;

// ---- names ----

pub(crate) fn edge(v: &str) -> PyResult<fk::Edge> {
    use fk::Edge as E;
    Ok([E::Below, E::Above, E::Leading, E::Trailing][choice(&["below", "above", "leading", "trailing"], v, "an edge")?])
}

pub(crate) fn material(v: &str) -> PyResult<fk::Material> {
    use fk::Material as M;
    let names = ["sidebar", "header", "titlebar", "menu", "popover", "hud", "sheet", "window", "content", "under_window", "under_page", "selection", "tooltip"];
    let all = [M::Sidebar, M::Header, M::Titlebar, M::Menu, M::Popover, M::Hud, M::Sheet, M::Window, M::Content, M::UnderWindow, M::UnderPage, M::Selection, M::ToolTip];
    let i = choice(&names, v, "a material")?;
    Ok(all.into_iter().nth(i).expect("as many materials as names"))
}

/// "regular", "clear", or a colour (tinted glass).
pub(crate) fn glass(v: &Bound<'_, PyAny>) -> PyResult<fk::Glass> {
    if let Ok(s) = v.extract::<String>() {
        match s.as_str() {
            "regular" => return Ok(fk::Glass::Regular),
            "clear" => return Ok(fk::Glass::Clear),
            _ => {}
        }
    }
    Ok(fk::Glass::Tinted(color(v).map_err(|_| PyValueError::new_err("glass is \"regular\", \"clear\", or a colour to tint it"))?))
}

/// "soft", "floating", or `Shadow(radius, y, ...)`.
pub(crate) fn shadow(v: &Bound<'_, PyAny>) -> PyResult<fk::Shadow> {
    if let Ok(s) = v.extract::<String>() {
        return match s.as_str() {
            "soft" => Ok(fk::Shadow::soft()),
            "floating" => Ok(fk::Shadow::floating()),
            _ => Err(PyValueError::new_err(format!("no shadow {s:?}: \"soft\", \"floating\" or a Shadow"))),
        };
    }
    let s = v.cast::<PyShadow>().map_err(|_| PyValueError::new_err("a shadow is \"soft\", \"floating\" or a Shadow"))?.borrow();
    let mut out = fk::Shadow::new(s.radius, s.y).color(s.color);
    out.x = s.x;
    Ok(out)
}

/// "fade", or "slide" from an edge ("slide:leading").
pub(crate) fn transition(v: &str) -> PyResult<fk::Transition> {
    match v.split_once(':') {
        None if v == "fade" => Ok(fk::Transition::Fade),
        None if v == "slide" => Ok(fk::Transition::Slide(fk::Edge::Below)),
        Some(("slide", e)) => Ok(fk::Transition::Slide(edge(e)?)),
        _ => Err(PyValueError::new_err(format!("no transition {v:?}: \"fade\", \"slide\" or \"slide:leading\" (below, above, leading, trailing)"))),
    }
}

/// A view built by calling `f`; a failure is reported and shows a note.
pub(crate) fn build_view(place: &'static str, f: &Py<PyAny>) -> fk::AnyView {
    Python::attach(|py| match f.call0(py).and_then(|v| take_view(v.bind(py))) {
        Ok(v) => v,
        Err(e) => {
            report(py, place, &e);
            fk::AnyView::new(fk::text("(failed: see the terminal)"))
        }
    })
}

// ---- shadow ----

/// A drop shadow: blurred over `radius` points, falling `y` points down
/// (and `x` right), in `color` (black at a third by default).
#[pyclass(name = "Shadow", module = "ferrokit", frozen)]
pub(crate) struct PyShadow {
    #[pyo3(get)]
    radius: f64,
    #[pyo3(get)]
    y: f64,
    #[pyo3(get)]
    x: f64,
    color: fk::Color,
}

#[pymethods]
impl PyShadow {
    #[new]
    #[pyo3(signature = (radius, y, *, x=0.0, color=None))]
    fn new(radius: f64, y: f64, x: f64, color: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let color = match color {
            Some(c) => crate::values::color(c)?,
            None => fk::Shadow::new(radius, y).color,
        };
        Ok(PyShadow { radius, y, x, color })
    }
    fn __repr__(&self) -> String {
        format!("Shadow({}, {}, x={})", self.radius, self.y, self.x)
    }
}

// ---- motion ----

/// How an animated change moves: `Animation.ease_in_out(0.3)`,
/// `Animation.spring(0.5, 0.7)`, `Animation.bouncy()`…
#[pyclass(name = "Animation", module = "ferrokit", frozen)]
#[derive(Clone, Copy)]
pub(crate) struct PyAnimation(pub(crate) fk::Animation);

#[pymethods]
impl PyAnimation {
    /// Easing in and out over `seconds`: for things that move.
    #[staticmethod]
    fn ease_in_out(seconds: f64) -> Self {
        PyAnimation(fk::Animation::ease_in_out(seconds))
    }
    /// Starting fast and settling: for things that appear.
    #[staticmethod]
    fn ease_out(seconds: f64) -> Self {
        PyAnimation(fk::Animation::ease_out(seconds))
    }
    /// Starting slowly: for things that leave.
    #[staticmethod]
    fn ease_in(seconds: f64) -> Self {
        PyAnimation(fk::Animation::ease_in(seconds))
    }
    /// At a constant pace.
    #[staticmethod]
    fn linear(seconds: f64) -> Self {
        PyAnimation(fk::Animation::linear(seconds))
    }
    /// A spring: `response` is how quickly it moves (seconds), `damping`
    /// how it settles (1 without overshooting, less with a bounce).
    #[staticmethod]
    fn spring(response: f64, damping: f64) -> Self {
        PyAnimation(fk::Animation::spring(response, damping))
    }
    /// A spring with a visible bounce.
    #[staticmethod]
    fn bouncy() -> Self {
        PyAnimation(fk::Animation::bouncy())
    }
    /// A quick spring with a hint of bounce.
    #[staticmethod]
    fn snappy() -> Self {
        PyAnimation(fk::Animation::snappy())
    }
    /// A spring that settles without overshooting.
    #[staticmethod]
    fn smooth() -> Self {
        PyAnimation(fk::Animation::smooth())
    }
    /// How far along it is `seconds` in: 0 at the start, 1 at the end.
    fn progress(&self, seconds: f64) -> f64 {
        self.0.progress(seconds)
    }
    /// How long it takes, in seconds.
    #[getter]
    fn duration(&self) -> f64 {
        self.0.duration()
    }
    fn __repr__(&self) -> String {
        format!("Animation({:.3} s)", self.0.duration())
    }
}

/// Values a signal goes through, each reached with its own animation:
/// `Keyframes(1).to(1.2, 0.1).to(1, 0.2)`.
#[pyclass(name = "Keyframes", module = "ferrokit", frozen)]
#[derive(Clone)]
pub(crate) struct PyKeyframes(fk::Keyframes);

#[pymethods]
impl PyKeyframes {
    /// Keyframes starting at `value`, or wherever the signal is (`None`).
    #[new]
    #[pyo3(signature = (value=None))]
    fn new(value: Option<f64>) -> Self {
        PyKeyframes(match value {
            Some(v) => fk::Keyframes::new(v),
            None => fk::Keyframes::from_current(),
        })
    }
    /// Then to `value` over `seconds`, easing in and out.
    fn to(&self, value: f64, seconds: f64) -> Self {
        PyKeyframes(self.0.clone().to(value, seconds))
    }
    /// Then to `value` at a constant pace.
    fn linear(&self, value: f64, seconds: f64) -> Self {
        PyKeyframes(self.0.clone().linear(value, seconds))
    }
    /// Then to `value` with `animation`.
    fn with_animation(&self, value: f64, animation: PyRef<'_, PyAnimation>) -> Self {
        PyKeyframes(self.0.clone().with(value, animation.0))
    }
    /// Over again from the start when it ends, until `stop_animation`.
    fn repeating(&self) -> Self {
        PyKeyframes(self.0.clone().repeating())
    }
    /// How long one run takes, in seconds.
    #[getter]
    fn duration(&self) -> f64 {
        self.0.duration()
    }
}

/// Animates the float signal `value` to `to`, setting it every frame.
#[pyfunction]
#[pyo3(signature = (value, to, animation=None))]
fn animate(value: PyRef<'_, PySignal>, to: f64, animation: Option<PyRef<'_, PyAnimation>>) -> PyResult<()> {
    fk::animate(&value.typed::<f64>()?, to, animation.map_or_else(fk::Animation::default, |a| a.0));
    Ok(())
}

/// Takes the float signal `value` through `frames`.
#[pyfunction]
fn keyframes(value: PyRef<'_, PySignal>, frames: PyRef<'_, PyKeyframes>) -> PyResult<()> {
    fk::keyframes(&value.typed::<f64>()?, frames.0.clone());
    Ok(())
}

/// Stops animating `value` where it is.
#[pyfunction]
fn stop_animation(value: PyRef<'_, PySignal>) -> PyResult<()> {
    fk::stop_animation(&value.typed::<f64>()?);
    Ok(())
}

/// Runs `f()` as a batch and animates what it changes (views that move or
/// resize, opacity and colours, views with a `transition` that come or go).
/// Returns what `f` returns.
#[pyfunction]
#[pyo3(signature = (f, animation=None))]
fn animated(py: Python<'_>, f: Py<PyAny>, animation: Option<PyRef<'_, PyAnimation>>) -> PyResult<Py<PyAny>> {
    let a = animation.map_or_else(fk::Animation::default, |a| a.0);
    fk::animated_with(a, || f.call0(py))
}

/// Whether the user asked for less motion (System Settings ▸
/// Accessibility ▸ Display ▸ Reduce motion).
#[pyfunction]
fn prefers_reduced_motion() -> bool {
    fk::reduce_motion()
}

/// Whether this Mac has Liquid Glass (macOS 26 and later).
#[pyfunction]
fn has_liquid_glass() -> bool {
    fk::has_liquid_glass()
}

/// The system's colours for the app's appearance, as hex strings, and
/// `dark`.
#[pyfunction]
fn system_colors(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let c = fk::system_colors();
    let d = PyDict::new(py);
    d.set_item("dark", c.dark)?;
    for (k, v) in [
        ("window_background", c.window_background),
        ("control_background", c.control_background),
        ("text", c.text),
        ("secondary_text", c.secondary_text),
        ("separator", c.separator),
        ("accent", c.accent),
        ("selected_content_background", c.selected_content_background),
        ("green", c.green),
        ("red", c.red),
        ("orange", c.orange),
    ] {
        d.set_item(k, format!("#{:02x}{:02x}{:02x}{:02x}", to8(v.r), to8(v.g), to8(v.b), to8(v.a)))?;
    }
    Ok(d)
}

fn to8(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A toolbar button that shows `content()` (a View) in a popover.
#[pyfunction]
fn toolbar_popover(id: &str, label: &str, symbol: &str, content: Py<PyAny>) -> PyToolbarItem {
    PyToolbarItem::new(fk::toolbar_popover(id, label, symbol, move || build_view("a toolbar popover's content", &content)))
}

// ---- canvas ----

/// Draws on a `canvas`: shapes and text, in points from the top-left
/// corner. Only valid inside the canvas's draw function.
#[pyclass(name = "Painter", module = "ferrokit", unsendable)]
pub(crate) struct PyPainter(Cell<*mut fk::Painter>);

impl PyPainter {
    fn with<R>(&self, f: impl FnOnce(&mut fk::Painter) -> R) -> PyResult<R> {
        let p = self.0.get();
        if p.is_null() {
            return Err(PyRuntimeError::new_err("a Painter draws only inside its canvas's draw function"));
        }
        // SAFETY: the pointer is set only while the draw function runs (on
        // this thread: the class is unsendable) and cleared before the
        // painter it points at goes away.
        Ok(f(unsafe { &mut *p }))
    }
}

struct Clear<'py>(PyRef<'py, PyPainter>);

impl Drop for Clear<'_> {
    fn drop(&mut self) {
        self.0.0.set(std::ptr::null_mut());
    }
}

fn col(c: &Bound<'_, PyAny>) -> PyResult<fk::Color> {
    crate::values::color(c)
}

fn pts(v: &Bound<'_, PyAny>) -> PyResult<Vec<(f64, f64)>> {
    v.try_iter()?.map(|p| p?.extract::<(f64, f64)>()).collect()
}

#[pymethods]
impl PyPainter {
    /// The canvas's width in points.
    #[getter]
    fn width(&self) -> PyResult<f64> {
        self.with(|p| p.width())
    }
    /// The canvas's height in points.
    #[getter]
    fn height(&self) -> PyResult<f64> {
        self.with(|p| p.height())
    }
    /// The opacity (0–1) of what's drawn next.
    fn set_opacity(&self, opacity: f64) -> PyResult<()> {
        self.with(|p| p.set_opacity(opacity))
    }
    /// Fills a rectangle (with rounded corners if `radius`).
    #[pyo3(signature = (x, y, w, h, color, *, radius=0.0))]
    fn fill_rect(&self, x: f64, y: f64, w: f64, h: f64, color: &Bound<'_, PyAny>, radius: f64) -> PyResult<()> {
        let c = col(color)?;
        self.with(|p| if radius > 0.0 { p.fill_rounded_rect(x, y, w, h, radius, c) } else { p.fill_rect(x, y, w, h, c) })
    }
    /// Outlines a rectangle.
    #[pyo3(signature = (x, y, w, h, color, width=1.0))]
    fn stroke_rect(&self, x: f64, y: f64, w: f64, h: f64, color: &Bound<'_, PyAny>, width: f64) -> PyResult<()> {
        let c = col(color)?;
        self.with(|p| p.stroke_rect(x, y, w, h, c, width))
    }
    /// Fills a circle around `cx, cy`.
    fn fill_circle(&self, cx: f64, cy: f64, r: f64, color: &Bound<'_, PyAny>) -> PyResult<()> {
        let c = col(color)?;
        self.with(|p| p.fill_circle(cx, cy, r, c))
    }
    /// Outlines a circle around `cx, cy`.
    #[pyo3(signature = (cx, cy, r, color, width=1.0))]
    fn stroke_circle(&self, cx: f64, cy: f64, r: f64, color: &Bound<'_, PyAny>, width: f64) -> PyResult<()> {
        let c = col(color)?;
        self.with(|p| p.stroke_circle(cx, cy, r, c, width))
    }
    /// Part of a circle, clockwise from `start` to `end` degrees (0 at the
    /// top), with round ends: progress rings and gauges.
    #[pyo3(signature = (cx, cy, r, start, end, color, width=1.0))]
    #[allow(clippy::too_many_arguments)]
    fn stroke_arc(&self, cx: f64, cy: f64, r: f64, start: f64, end: f64, color: &Bound<'_, PyAny>, width: f64) -> PyResult<()> {
        let c = col(color)?;
        self.with(|p| p.stroke_arc(cx, cy, r, start..end, c, width))
    }
    /// A straight line.
    #[pyo3(signature = (x1, y1, x2, y2, color, width=1.0))]
    #[allow(clippy::too_many_arguments)]
    fn line(&self, x1: f64, y1: f64, x2: f64, y2: f64, color: &Bound<'_, PyAny>, width: f64) -> PyResult<()> {
        let c = col(color)?;
        self.with(|p| p.line(x1, y1, x2, y2, c, width))
    }
    /// Lines through `points` (pairs).
    #[pyo3(signature = (points, color, width=1.0))]
    fn polyline(&self, points: &Bound<'_, PyAny>, color: &Bound<'_, PyAny>, width: f64) -> PyResult<()> {
        let (ps, c) = (pts(points)?, col(color)?);
        self.with(|p| p.polyline(&ps, c, width))
    }
    /// Fills the polygon through `points`.
    fn fill_polygon(&self, points: &Bound<'_, PyAny>, color: &Bound<'_, PyAny>) -> PyResult<()> {
        let (ps, c) = (pts(points)?, col(color)?);
        self.with(|p| p.fill_polygon(&ps, c))
    }
    /// Text in the system font at `size` points; `x` is its start, centre
    /// or end (`align`), `y` its top.
    #[pyo3(signature = (x, y, text, *, size=13.0, color=None, align="start", bold=false))]
    #[allow(clippy::too_many_arguments)]
    fn text(&self, x: f64, y: f64, text: &str, size: f64, color: Option<&Bound<'_, PyAny>>, align: &str, bold: bool) -> PyResult<()> {
        let c = color.map(col).transpose()?.unwrap_or(fk::Color::Primary);
        let a = crate::values::align(align)?;
        self.with(|p| if bold { p.bold_text(x, y, text, size, c, a) } else { p.text(x, y, text, size, c, a) })
    }
    /// The width and height of `text` at `size` points.
    #[pyo3(signature = (text, size=13.0))]
    fn measure(&self, text: &str, size: f64) -> PyResult<(f64, f64)> {
        self.with(|p| p.measure(text, size))
    }
}

fn point(py: Python<'_>, x: f64, y: f64) -> Bound<'_, PyAny> {
    (x, y).into_pyobject(py).expect("a tuple").into_any()
}

fn call2(place: &str, f: &Py<PyAny>, x: f64, y: f64) {
    Python::attach(|py| {
        if let Err(e) = f.call1(py, (x, y)) {
            report(py, place, &e);
        }
    });
}

fn truthy(place: &str, f: &Py<PyAny>, args: &[f64]) -> bool {
    Python::attach(|py| match PyTuple::new(py, args).and_then(|a| f.call1(py, a)).and_then(|r| r.bind(py).is_truthy()) {
        Ok(b) => b,
        Err(e) => {
            report(py, place, &e);
            false
        }
    })
}

/// What a drag carries, from Python: see `Canvas.draggable`.
pub(crate) fn drag_item(v: &Bound<'_, PyAny>) -> PyResult<Option<fk::DragItem>> {
    if v.is_none() {
        return Ok(None);
    }
    if let Ok(s) = v.cast::<PyString>() {
        return Ok(Some(fk::DragItem::Text(s.to_string())));
    }
    if let Ok(b) = v.extract::<Vec<u8>>()
        && !v.is_instance_of::<PyList>()
    {
        return Ok(Some(fk::DragItem::Png(b)));
    }
    if let Ok(t) = v.cast::<PyTuple>()
        && t.len() == 2
    {
        let name: String = t.get_item(0)?.extract()?;
        let write: Py<PyAny> = t.get_item(1)?.unbind();
        return Ok(Some(fk::DragItem::promise(&name, move |path| {
            Python::attach(|py| write.call1(py, (path.to_path_buf(),)).map(drop).map_err(|e| std::io::Error::other(describe(py, &e))))
        })));
    }
    if let Ok(p) = v.extract::<std::path::PathBuf>() {
        return Ok(Some(fk::DragItem::File(p)));
    }
    Err(PyValueError::new_err("a drag carries a str, bytes (a PNG), a path, a (name, write) pair or None"))
}

/// A canvas drawn by `draw(painter)`, again whenever the signals it reads
/// change or the canvas resizes. The rest are optional:
/// - `on_hover(at)`: `(x, y)` as the pointer moves, `None` when it leaves;
/// - `on_click(x, y)`, `on_double_click(x, y)`;
/// - `on_drag(phase, x, y)`: phase "began", "moved" or "ended";
/// - `on_scroll(dx, dy, x, y)`, `on_magnify(amount, x, y)`: return whether
///   they used it;
/// - `description`: what VoiceOver reads (a str or a function);
/// - `draggable()`: what dragging the canvas carries (see `drag_item`);
/// - `exportable`: a name; Copy Image, Save Image… and dragging out `name`.png;
/// - `min_size`: (width, height), 200 × 120 by default.
#[pyfunction]
#[pyo3(signature = (draw, *, on_hover=None, on_click=None, on_double_click=None, on_drag=None, on_scroll=None, on_magnify=None, description=None, draggable=None, exportable=None, min_size=None))]
#[allow(clippy::too_many_arguments)]
fn canvas(
    draw: Py<PyAny>,
    on_hover: Option<Py<PyAny>>,
    on_click: Option<Py<PyAny>>,
    on_double_click: Option<Py<PyAny>>,
    on_drag: Option<Py<PyAny>>,
    on_scroll: Option<Py<PyAny>>,
    on_magnify: Option<Py<PyAny>>,
    description: Option<&Bound<'_, PyAny>>,
    draggable: Option<Py<PyAny>>,
    exportable: Option<&str>,
    min_size: Option<(f64, f64)>,
) -> PyResult<PyView> {
    let mut c = fk::canvas(move |p| {
        Python::attach(|py| {
            let painter = match Py::new(py, PyPainter(Cell::new(p as *mut fk::Painter))) {
                Ok(x) => x,
                Err(e) => return report(py, "a canvas's draw", &e),
            };
            // Cleared however the draw function ends (a panic too): the app
            // may have kept the Painter.
            let _clear = Clear(painter.borrow(py));
            if let Err(e) = draw.call1(py, (painter.clone_ref(py),)) {
                report(py, "a canvas's draw", &e);
            }
        })
    });
    if let Some(f) = on_hover {
        c = c.on_hover(move |at| {
            call1("a canvas's on_hover", &f, |py| match at {
                Some((x, y)) => point(py, x, y),
                None => py.None().into_bound(py),
            })
        });
    }
    if let Some(f) = on_click {
        c = c.on_click(move |x, y| call2("a canvas's on_click", &f, x, y));
    }
    if let Some(f) = on_double_click {
        c = c.on_double_click(move |x, y| call2("a canvas's on_double_click", &f, x, y));
    }
    if let Some(f) = on_drag {
        c = c.on_drag(move |d| {
            let (phase, x, y) = match d {
                fk::CanvasDrag::Began(x, y) => ("began", x, y),
                fk::CanvasDrag::Moved(x, y) => ("moved", x, y),
                fk::CanvasDrag::Ended(x, y) => ("ended", x, y),
            };
            Python::attach(|py| {
                if let Err(e) = f.call1(py, (phase, x, y)) {
                    report(py, "a canvas's on_drag", &e);
                }
            });
        });
    }
    if let Some(f) = on_scroll {
        c = c.on_scroll(move |dx, dy, x, y| truthy("a canvas's on_scroll", &f, &[dx, dy, x, y]));
    }
    if let Some(f) = on_magnify {
        c = c.on_magnify(move |m, x, y| truthy("a canvas's on_magnify", &f, &[m, x, y]));
    }
    if let Some(d) = description {
        c = match string_value(d, "a canvas's description")? {
            Value::Fixed(s) => c.description(move || s.clone()),
            Value::Dynamic(f) => c.description(f),
        };
    }
    if let Some(f) = draggable {
        c = c.draggable(move || {
            let v = call0("a canvas's draggable", &f)?;
            Python::attach(|py| {
                drag_item(v.bind(py)).unwrap_or_else(|e| {
                    report(py, "a canvas's draggable", &e);
                    None
                })
            })
        });
    }
    if let Some(n) = exportable {
        c = c.exportable(n);
    }
    if let Some((w, h)) = min_size {
        c = c.min_size(w, h);
    }
    Ok(PyView::new(c))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyShadow>()?;
    m.add_class::<PyAnimation>()?;
    m.add_class::<PyKeyframes>()?;
    m.add_class::<PyPainter>()?;
    m.add_function(wrap_pyfunction!(animate, m)?)?;
    m.add_function(wrap_pyfunction!(keyframes, m)?)?;
    m.add_function(wrap_pyfunction!(stop_animation, m)?)?;
    m.add_function(wrap_pyfunction!(animated, m)?)?;
    m.add_function(wrap_pyfunction!(prefers_reduced_motion, m)?)?;
    m.add_function(wrap_pyfunction!(has_liquid_glass, m)?)?;
    m.add_function(wrap_pyfunction!(system_colors, m)?)?;
    m.add_function(wrap_pyfunction!(toolbar_popover, m)?)?;
    m.add_function(wrap_pyfunction!(canvas, m)?)?;
    Ok(())
}
