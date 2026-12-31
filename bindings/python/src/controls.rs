//! Controls: buttons, fields, checkboxes and switches, sliders, steppers,
//! pickers, date and time pickers, colour wells, progress, images. Each
//! binds two ways to a `Signal` holding the matching Python value.

use crate::prelude::*;

fn action(place: &'static str, f: Py<PyAny>) -> impl Fn() + 'static {
    move || {
        call0(place, &f);
    }
}

/// (title, value) options: a list of pairs, a dict {title: value}, or a
/// list of strings (each its own value).
pub(crate) fn options(v: &Bound<'_, PyAny>) -> PyResult<Vec<(String, Py<PyAny>)>> {
    if let Ok(d) = v.cast::<PyDict>() {
        return d.iter().map(|(k, v)| Ok((k.str()?.to_string(), v.unbind()))).collect();
    }
    let mut out = Vec::new();
    for o in v.try_iter()? {
        let o = o?;
        if let Ok(s) = o.cast::<PyString>() {
            out.push((s.to_string(), o.clone().unbind()));
        } else {
            let (title, value): (String, Py<PyAny>) = o.extract()?;
            out.push((title, value));
        }
    }
    Ok(out)
}

/// A push button. `default` makes it the window's default (Return presses
/// it), `cancel` the cancel button (Escape); `destructive` marks it red;
/// `symbol` adds an SF Symbol; `style` is "standard", "borderless",
/// "inline", "recessed", "circular", "toolbar" or "glass"; `size` is "mini",
/// "small", "regular" or "large"; `disabled` a bool or a function.
#[pyfunction]
#[pyo3(signature = (title, action, *, default=false, cancel=false, destructive=false, symbol=None, style=None, size=None, disabled=None))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn button(
    title: Py<PyAny>,
    action: Py<PyAny>,
    default: bool,
    cancel: bool,
    destructive: bool,
    symbol: Option<&Bound<'_, PyAny>>,
    style: Option<&str>,
    size: Option<&str>,
    disabled: Option<&Bound<'_, PyAny>>,
) -> PyResult<PyView> {
    let mut b = fk::button(text_value(title), self::action("a button's action", action));
    if default {
        b = b.default_action();
    }
    if cancel {
        b = b.cancel_action();
    }
    if destructive {
        b = b.destructive();
    }
    if let Some(s) = symbol {
        let s = string_value(s, "a button's symbol")?;
        b = with_value!(s, |x| b.symbol(x));
    }
    if let Some(s) = style {
        b = b.style(button_style(s)?);
    }
    if let Some(s) = size {
        b = b.control_size(control_size(s)?);
    }
    if let Some(d) = disabled {
        let d = bool_value(d, "a button's disabled")?;
        b = with_value!(d, |x| b.disabled(x));
    }
    Ok(PyView::new(b))
}

/// A button showing a menu of menu items when clicked ("Export" with
/// "CSV…", "JSON…").
#[pyfunction]
#[pyo3(signature = (title, items, *, symbol=None, style=None, size=None, disabled=None))]
pub(crate) fn menu_button(title: &str, items: &Bound<'_, PyAny>, symbol: Option<&str>, style: Option<&str>, size: Option<&str>, disabled: Option<&Bound<'_, PyAny>>) -> PyResult<PyView> {
    let mut b = fk::menu_button(title, crate::menus::menu_items(items)?);
    if let Some(s) = symbol {
        b = b.symbol(s);
    }
    if let Some(s) = style {
        b = b.style(button_style(s)?);
    }
    if let Some(s) = size {
        b = b.control_size(control_size(s)?);
    }
    if let Some(d) = disabled {
        let d = bool_value(d, "a menu button's disabled")?;
        b = with_value!(d, |x| b.disabled(x));
    }
    Ok(PyView::new(b))
}

/// The round "?" help button.
#[pyfunction]
pub(crate) fn help_button(action: Py<PyAny>) -> PyView {
    PyView::new(fk::help_button(self::action("a help button's action", action)))
}

fn field(mut f: fk::TextField, placeholder: Option<&str>, on_submit: Option<Py<PyAny>>, on_commit: Option<Py<PyAny>>) -> fk::TextField {
    if let Some(p) = placeholder {
        f = f.placeholder(p);
    }
    if let Some(a) = on_submit {
        f = f.on_submit(action("a field's on_submit", a));
    }
    if let Some(a) = on_commit {
        f = f.on_commit(action("a field's on_commit", a));
    }
    f
}

fn arrows(f: Py<PyAny>) -> impl Fn(i32) + 'static {
    move |d| call1("a field's on_arrows", &f, move |py| d.into_pyobject(py).expect("an int").into_any())
}

/// A text field bound two ways to `value` (a `Signal[str]`). `on_submit`
/// runs on Return; `on_commit` whenever editing ends; `on_arrows(-1 | 1)`
/// takes ↑ and ↓ while typing (a field filtering a list moves its selection).
#[pyfunction]
#[pyo3(signature = (value, placeholder=None, *, on_submit=None, on_commit=None, on_arrows=None))]
pub(crate) fn text_field(
    value: PyRef<'_, PySignal>,
    placeholder: Option<&str>,
    on_submit: Option<Py<PyAny>>,
    on_commit: Option<Py<PyAny>>,
    on_arrows: Option<Py<PyAny>>,
) -> PyResult<PyView> {
    let mut f = field(fk::text_field(&value.typed::<String>()?), placeholder, on_submit, on_commit);
    if let Some(a) = on_arrows {
        f = f.on_arrows(arrows(a));
    }
    Ok(PyView::new(f))
}

/// A password field bound two ways to `value`.
#[pyfunction]
#[pyo3(signature = (value, placeholder=None, *, on_submit=None, on_commit=None))]
pub(crate) fn secure_field(value: PyRef<'_, PySignal>, placeholder: Option<&str>, on_submit: Option<Py<PyAny>>, on_commit: Option<Py<PyAny>>) -> PyResult<PyView> {
    Ok(PyView::new(field(fk::secure_field(&value.typed::<String>()?), placeholder, on_submit, on_commit)))
}

/// A search field bound two ways to `value` (updated as the user types);
/// `on_arrows` as for `text_field`.
#[pyfunction]
#[pyo3(signature = (value, placeholder=None, *, on_submit=None, on_arrows=None))]
pub(crate) fn search_field(value: PyRef<'_, PySignal>, placeholder: Option<&str>, on_submit: Option<Py<PyAny>>, on_arrows: Option<Py<PyAny>>) -> PyResult<PyView> {
    let mut f = fk::search_field(&value.typed::<String>()?);
    if let Some(a) = on_arrows {
        f = f.on_arrows(arrows(a));
    }
    if let Some(p) = placeholder {
        f = f.placeholder(p);
    }
    if let Some(a) = on_submit {
        f = f.on_submit(action("a search field's on_submit", a));
    }
    Ok(PyView::new(f))
}

/// A text field with suggestions in a pop-up list: a list, or a function
/// returning one (re-read when the signals it reads change).
#[pyfunction]
#[pyo3(signature = (value, suggestions, *, placeholder=None))]
pub(crate) fn combo_box(value: PyRef<'_, PySignal>, suggestions: &Bound<'_, PyAny>, placeholder: Option<&str>) -> PyResult<PyView> {
    let v = value.typed::<String>()?;
    let mut c = if suggestions.is_callable() {
        let f = suggestions.clone().unbind();
        fk::combo_box_with(&v, move || {
            let Some(r) = call0("a combo box's suggestions", &f) else { return Vec::new() };
            Python::attach(|py| {
                r.bind(py).extract::<Vec<String>>().unwrap_or_else(|e| {
                    report(py, "a combo box's suggestions", &e);
                    Vec::new()
                })
            })
        })
    } else {
        let list: Vec<String> = suggestions.extract()?;
        fk::combo_box(&v, list.iter().map(String::as_str).collect())
    };
    if let Some(p) = placeholder {
        c = c.placeholder(p);
    }
    Ok(PyView::new(c))
}

/// A checkbox bound two ways to `value` (a `Signal[bool]`).
#[pyfunction]
pub(crate) fn checkbox(title: &str, value: PyRef<'_, PySignal>) -> PyResult<PyView> {
    Ok(PyView::new(fk::checkbox(title, &value.typed::<bool>()?)))
}

/// A labelled switch bound two ways to `value` (a `Signal[bool]`); with an
/// empty title, the switch alone.
#[pyfunction]
#[pyo3(signature = (title, value))]
pub(crate) fn toggle(title: &str, value: PyRef<'_, PySignal>) -> PyResult<PyView> {
    Ok(PyView::new(fk::toggle(title, &value.typed::<bool>()?)))
}

/// A slider over `min..max` bound two ways to `value` (a `Signal[float]`).
#[pyfunction]
#[pyo3(signature = (value, min=0.0, max=1.0, *, ticks=None, snap=false, vertical=false, circular=false, size=None))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn slider(value: PyRef<'_, PySignal>, min: f64, max: f64, ticks: Option<usize>, snap: bool, vertical: bool, circular: bool, size: Option<&str>) -> PyResult<PyView> {
    let mut s = fk::slider(&value.typed::<f64>()?, min, max);
    if let Some(n) = ticks {
        s = s.ticks(n);
    }
    if snap {
        s = s.snap_to_ticks();
    }
    if vertical {
        s = s.vertical();
    }
    if circular {
        s = s.circular();
    }
    if let Some(sz) = size {
        s = s.control_size(control_size(sz)?);
    }
    Ok(PyView::new(s))
}

/// Up and down arrows stepping `value` (a `Signal[float]`) by `step`
/// within `min..max`.
#[pyfunction]
#[pyo3(signature = (value, min, max, step=1.0))]
pub(crate) fn stepper(value: PyRef<'_, PySignal>, min: f64, max: f64, step: f64) -> PyResult<PyView> {
    Ok(PyView::new(fk::stepper(&value.typed::<f64>()?, min, max, step)))
}

/// A pop-up menu choosing `value` from `options`: (title, value) pairs, a
/// dict {title: value}, or strings. Values are compared with `==`.
#[pyfunction]
pub(crate) fn picker(value: PyRef<'_, PySignal>, options: &Bound<'_, PyAny>) -> PyResult<PyView> {
    let opts = self::options(options)?;
    let index = value.index_in(Python::attach(|py| opts.iter().map(|(_, v)| v.clone_ref(py)).collect()));
    Ok(PyView::new(fk::picker(&index, opts.iter().enumerate().map(|(i, (t, _))| (t.as_str(), i)).collect())))
}

/// A segmented control choosing `value` from `options` (as `picker`), or
/// from a function returning them, re-read when the signals it reads change
/// (segments come and go).
#[pyfunction]
pub(crate) fn segmented(value: PyRef<'_, PySignal>, options: &Bound<'_, PyAny>) -> PyResult<PyView> {
    if options.is_callable() {
        let f = options.clone().unbind();
        let opts = move || {
            Python::attach(|py| match f.call0(py).and_then(|o| self::options(o.bind(py))) {
                Ok(o) => o.into_iter().map(|(t, v)| (t, crate::views::Key(Val(v)))).collect(),
                Err(e) => {
                    report(py, "a segmented control's options", &e);
                    Vec::new()
                }
            })
        };
        return Ok(PyView::new(fk::segmented_with(&value.typed::<crate::views::Key>()?, opts)));
    }
    let opts = self::options(options)?;
    let index = value.index_in(Python::attach(|py| opts.iter().map(|(_, v)| v.clone_ref(py)).collect()));
    Ok(PyView::new(fk::segmented(&index, opts.iter().enumerate().map(|(i, (t, _))| (t.as_str(), i)).collect())))
}

/// A date picker bound two ways to `value` (a `Signal[datetime]`):
/// `with_time` also picks the time; `calendar` shows a month calendar;
/// `min` and `max` limit the range.
#[pyfunction]
#[pyo3(signature = (value, *, with_time=false, calendar=false, min=None, max=None))]
pub(crate) fn date_picker(value: PyRef<'_, PySignal>, with_time: bool, calendar: bool, min: Option<&Bound<'_, PyAny>>, max: Option<&Bound<'_, PyAny>>) -> PyResult<PyView> {
    use std::time::SystemTime;
    let mut d = fk::date_picker(&value.typed::<SystemTime>()?);
    if with_time {
        d = d.with_time();
    }
    if calendar {
        d = d.calendar();
    }
    if min.is_some() || max.is_some() {
        // One alone limits its own side (the years 1 to 9999: a datetime's).
        let from = min.map(SystemTime::from_py).transpose()?.unwrap_or(UNIX_EPOCH - Duration::from_secs(62_135_596_800));
        let to = max.map(SystemTime::from_py).transpose()?.unwrap_or(UNIX_EPOCH + Duration::from_secs(253_402_214_400));
        d = d.range(from, to);
    }
    Ok(PyView::new(d))
}

/// A time-of-day picker bound two ways to `value` (a `Signal[time]`).
#[pyfunction]
pub(crate) fn time_picker(value: PyRef<'_, PySignal>) -> PyResult<PyView> {
    Ok(PyView::new(fk::time_picker(&value.typed::<(u32, u32)>()?)))
}

/// A colour well bound two ways to `value` (a `Signal[str]` holding a
/// colour: a hex string, read back as one).
#[pyfunction]
pub(crate) fn color_well(value: PyRef<'_, PySignal>) -> PyResult<PyView> {
    Ok(PyView::new(fk::color_well(&value.typed::<fk::Color>()?)))
}

/// A progress bar: `value` is 0–1, None while the amount is unknown, or a
/// function returning either. `spinner` makes it a spinner.
#[pyfunction]
#[pyo3(signature = (value, *, spinner=false, size=None))]
pub(crate) fn progress(value: &Bound<'_, PyAny>, spinner: bool, size: Option<&str>) -> PyResult<PyView> {
    let v = crate::values::value(value, "a progress value", None, |x| x.extract::<Option<f64>>())?;
    let mut p = with_value!(v, |x| fk::progress(x));
    if spinner {
        p = p.spinner();
    }
    if let Some(s) = size {
        p = p.control_size(control_size(s)?);
    }
    Ok(PyView::new(p))
}

fn symbol_effect(name: &str) -> PyResult<fk::SymbolEffect> {
    use fk::SymbolEffect as E;
    Ok(match name {
        "bounce" => E::Bounce,
        "pulse" => E::Pulse,
        "variable_color" => E::VariableColor,
        "scale" => E::Scale,
        "wiggle" => E::Wiggle,
        "rotate" => E::Rotate,
        "breathe" => E::Breathe,
        _ => {
            return Err(pyo3::exceptions::PyValueError::new_err(format!(
                "no symbol effect {name:?}: bounce, pulse, variable_color, scale, wiggle, rotate or breathe"
            )))
        }
    })
}

/// An SF Symbol by name ("star.fill"), or a picture from a file with
/// `file=` or from bytes (PNG, JPEG…) with `data=`. `description` is what
/// VoiceOver says (none: decorative). A symbol's colours: `color` (one),
/// `hierarchical` (shades of one), `palette` (one per layer) or
/// `multicolor`. `effect` ("bounce", "pulse", "variable_color", "scale",
/// "wiggle", "rotate", "breathe") runs while `effect_while` is true (a
/// bool, or a function reading signals; always without it), or plays once
/// each time `effect_on()`'s value changes.
#[pyfunction]
#[pyo3(signature = (symbol=None, *, file=None, data=None, description=None, size=None, weight=None, color=None, hierarchical=None, palette=None, multicolor=false, fill=false, corner_radius=None, effect=None, effect_while=None, effect_on=None))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn image(
    symbol: Option<&str>,
    file: Option<std::path::PathBuf>,
    data: Option<Vec<u8>>,
    description: Option<&str>,
    size: Option<f64>,
    weight: Option<&str>,
    color: Option<&Bound<'_, PyAny>>,
    hierarchical: Option<&Bound<'_, PyAny>>,
    palette: Option<Vec<Bound<'_, PyAny>>>,
    multicolor: bool,
    fill: bool,
    corner_radius: Option<f64>,
    effect: Option<&str>,
    effect_while: Option<&Bound<'_, PyAny>>,
    effect_on: Option<Py<PyAny>>,
) -> PyResult<PyView> {
    let mut i = match (symbol, file, data) {
        (Some(s), None, None) => fk::image(s),
        (None, Some(f), None) => fk::image_file(f),
        (None, None, Some(d)) => fk::image_data(&d),
        _ => return Err(pyo3::exceptions::PyValueError::new_err("give one of a symbol name, file= or data=")),
    };
    if let Some(d) = description {
        i = i.description(d);
    }
    if let Some(s) = size {
        i = i.symbol_size(s);
    }
    if let Some(w) = weight {
        i = i.symbol_weight(crate::values::weight(w)?);
    }
    if let Some(c) = color {
        i = i.color(crate::values::color(c)?);
    }
    if let Some(c) = hierarchical {
        i = i.hierarchical(crate::values::color(c)?);
    }
    if let Some(p) = palette {
        let colors = p.iter().map(crate::values::color).collect::<PyResult<Vec<_>>>()?;
        i = i.palette(&colors);
    }
    if multicolor {
        i = i.multicolor();
    }
    if fill {
        i = i.fill();
    }
    if let Some(r) = corner_radius {
        i = i.corner_radius(r);
    }
    match (effect.map(symbol_effect).transpose()?, effect_on) {
        (Some(e), Some(trigger)) => {
            // Played when the trigger's value (its Python hash) changes.
            i = i.effect_on(e, move || {
                Python::attach(|py| trigger.call0(py).and_then(|v| v.bind(py).hash()).map_err(|err| report(py, "an image's effect_on", &err)).unwrap_or(0))
            });
        }
        (Some(e), None) => {
            i = match effect_while {
                None => i.effect(e, true),
                Some(w) => {
                    let v = crate::values::value(w, "an image's effect_while", false, |x| x.extract::<bool>())?;
                    with_value!(v, |x| i.effect(e, x))
                }
            };
        }
        (None, Some(_)) => return Err(pyo3::exceptions::PyValueError::new_err("effect_on needs an effect")),
        (None, None) if effect_while.is_some() => return Err(pyo3::exceptions::PyValueError::new_err("effect_while needs an effect")),
        (None, None) => {}
    }
    Ok(PyView::new(i))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(button, m)?)?;
    m.add_function(wrap_pyfunction!(menu_button, m)?)?;
    m.add_function(wrap_pyfunction!(help_button, m)?)?;
    m.add_function(wrap_pyfunction!(text_field, m)?)?;
    m.add_function(wrap_pyfunction!(secure_field, m)?)?;
    m.add_function(wrap_pyfunction!(search_field, m)?)?;
    m.add_function(wrap_pyfunction!(combo_box, m)?)?;
    m.add_function(wrap_pyfunction!(checkbox, m)?)?;
    m.add_function(wrap_pyfunction!(toggle, m)?)?;
    m.add_function(wrap_pyfunction!(slider, m)?)?;
    m.add_function(wrap_pyfunction!(stepper, m)?)?;
    m.add_function(wrap_pyfunction!(picker, m)?)?;
    m.add_function(wrap_pyfunction!(segmented, m)?)?;
    m.add_function(wrap_pyfunction!(date_picker, m)?)?;
    m.add_function(wrap_pyfunction!(time_picker, m)?)?;
    m.add_function(wrap_pyfunction!(color_well, m)?)?;
    m.add_function(wrap_pyfunction!(progress, m)?)?;
    m.add_function(wrap_pyfunction!(image, m)?)?;
    Ok(())
}
