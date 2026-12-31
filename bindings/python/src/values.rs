//! Python values to Ferrokit's: the typed signals controls bind to, colours,
//! fonts, style names, and values that are fixed or computed.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pyo3::exceptions::PyValueError;

use crate::prelude::*;

// ---- values that are fixed or computed from signals ----

/// A value given as itself, or as a function computing it from signals
/// (re-run when they change): Ferrokit's `IntoValue`.
pub(crate) enum Value<T> {
    Fixed(T),
    Dynamic(Box<dyn Fn() -> T>),
}

/// Applies a [`Value`] to a builder method taking `impl IntoValue<T>`:
/// `with_value!(v, |x| button.disabled(x))`.
macro_rules! with_value {
    ($v:expr, |$x:ident| $body:expr) => {
        match $v {
            $crate::values::Value::Fixed($x) => $body,
            $crate::values::Value::Dynamic(f) => {
                let $x = move || f();
                $body
            }
        }
    };
}
pub(crate) use with_value;

/// `v` as a [`Value`]: a callable is computed (its failures reported under
/// `place`, giving `fallback`), anything else converted now with `convert`.
pub(crate) fn value<T: Clone + 'static>(
    v: &Bound<'_, PyAny>,
    place: &'static str,
    fallback: T,
    convert: impl Fn(&Bound<'_, PyAny>) -> PyResult<T> + 'static,
) -> PyResult<Value<T>> {
    if v.is_callable() {
        let f = v.clone().unbind();
        return Ok(Value::Dynamic(Box::new(move || {
            Python::attach(|py| match f.call0(py).and_then(|r| convert(r.bind(py))) {
                Ok(x) => x,
                Err(e) => {
                    report(py, place, &e);
                    fallback.clone()
                }
            })
        })));
    }
    Ok(Value::Fixed(convert(v)?))
}

pub(crate) fn bool_value(v: &Bound<'_, PyAny>, place: &'static str) -> PyResult<Value<bool>> {
    value(v, place, false, |x| x.is_truthy())
}

pub(crate) fn string_value(v: &Bound<'_, PyAny>, place: &'static str) -> PyResult<Value<String>> {
    value(v, place, String::new(), |x| Ok(x.str()?.to_string()))
}

pub(crate) fn color_value(v: &Bound<'_, PyAny>, place: &'static str) -> PyResult<Value<fk::Color>> {
    value(v, place, fk::Color::Primary, color)
}

// ---- typed signals: a Python Signal bound to a control ----

/// A Python value as one of the types Ferrokit's controls bind to.
pub(crate) trait Bridge: Clone + PartialEq + 'static {
    /// What the type is called in errors ("a bool").
    const NAME: &'static str;
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self>;
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>>;
}

impl Bridge for String {
    const NAME: &'static str = "a str";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok(v.str()?.to_string())
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(PyString::new(py, self).into_any().unbind())
    }
}

/// Text or nothing: a `str` or `None` (a table's focused column).
impl Bridge for Option<String> {
    const NAME: &'static str = "a str or None";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        if v.is_none() { Ok(None) } else { Ok(Some(v.extract::<String>()?)) }
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(match self {
            Some(s) => PyString::new(py, s).into_any().unbind(),
            None => py.None(),
        })
    }
}

impl Bridge for bool {
    const NAME: &'static str = "a bool";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        v.extract()
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(pyo3::types::PyBool::new(py, *self).to_owned().into_any().unbind())
    }
}

impl Bridge for f64 {
    const NAME: &'static str = "a number";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        v.extract()
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(self.into_pyobject(py)?.into_any().unbind())
    }
}

impl Bridge for i64 {
    const NAME: &'static str = "an int";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        v.extract()
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(self.into_pyobject(py)?.into_any().unbind())
    }
}

impl Bridge for usize {
    const NAME: &'static str = "an int (0 or more)";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        v.extract()
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(self.into_pyobject(py)?.into_any().unbind())
    }
}

impl Bridge for Vec<usize> {
    const NAME: &'static str = "a list of ints";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        v.extract()
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(PyList::new(py, self)?.into_any().unbind())
    }
}

/// A moment: a `datetime.datetime` (naive ones are local time).
impl Bridge for SystemTime {
    const NAME: &'static str = "a datetime";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        let secs: f64 = v.call_method0("timestamp")?.extract()?;
        Ok(if secs >= 0.0 { UNIX_EPOCH + Duration::from_secs_f64(secs) } else { UNIX_EPOCH - Duration::from_secs_f64(-secs) })
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let secs = match self.duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_secs_f64(),
            Err(e) => -e.duration().as_secs_f64(),
        };
        Ok(py.import("datetime")?.getattr("datetime")?.call_method1("fromtimestamp", (secs,))?.unbind())
    }
}

/// A time of day: a `datetime.time` (hour and minute).
impl Bridge for (u32, u32) {
    const NAME: &'static str = "a datetime.time";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        Ok((v.getattr("hour")?.extract()?, v.getattr("minute")?.extract()?))
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        Ok(py.import("datetime")?.getattr("time")?.call1((self.0, self.1))?.unbind())
    }
}

/// A colour: a name ("accent", "window_background"), a hex string
/// ("#3a7bd5", with opacity "#3a7bd580") or an (r, g, b[, a]) tuple of 0–1.
/// Read back as a hex string.
impl Bridge for fk::Color {
    const NAME: &'static str = "a colour";
    fn from_py(v: &Bound<'_, PyAny>) -> PyResult<Self> {
        color(v)
    }
    fn to_py(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let (r, g, b, a) = self.components().unwrap_or((0.0, 0.0, 0.0, 1.0));
        let byte = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut hex = format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b));
        if a < 1.0 {
            hex.push_str(&format!("{:02x}", byte(a)));
        }
        Ok(PyString::new(py, &hex).into_any().unbind())
    }
}

/// The typed signals made for each Python signal, by type.
pub(crate) type Bridges = RefCell<HashMap<TypeId, Box<dyn Any>>>;

/// Keeps `s` (Python values) and `t` equal both ways: a change to either
/// sets the other. A Python value `from_py` can't take is reported under
/// `place` and leaves `t` as it was.
pub(crate) fn link<T: Clone + PartialEq + 'static>(
    s: fk::Signal<Val>,
    t: fk::Signal<T>,
    place: &'static str,
    from_py: impl Fn(&Bound<'_, PyAny>) -> PyResult<T> + 'static,
    to_py: impl Fn(Python<'_>, &T) -> PyResult<Py<PyAny>> + 'static,
) {
    // The value first, then its conversion: that can run the app's own Python.
    let read = move |v: Val| Python::attach(|py| from_py(v.0.bind(py)).map_err(|e| report(py, place, &e)).ok());
    let read = Rc::new(read);
    let read2 = read.clone();
    let alive = move || s.is_alive() && t.is_alive();
    let to_typed = fk::Effect::new(move || {
        if alive()
            && let Some(now) = read(s.get())
            && !t.with_untracked(|t| same(t, &now))
        {
            t.set(now);
        }
    });
    keep_while(to_typed, alive);
    let to_python = fk::Effect::new(move || {
        if alive() {
            let typed = t.get();
            if fk::untrack(|| read2(s.get())).is_none_or(|now| !same(&now, &typed)) {
                Python::attach(|py| match to_py(py, &typed) {
                    Ok(v) => s.set(Val(v)),
                    Err(e) => report(py, place, &e),
                });
            }
        }
    });
    keep_while(to_python, alive);
}

impl PySignal {
    /// A typed signal kept equal to this one (made once per type): what a
    /// checkbox (`bool`), a slider (`f64`) or a date picker binds to. A
    /// value of the wrong type now raises `TypeError`; one set later is
    /// reported, and the control keeps its value.
    pub(crate) fn typed<T: Bridge>(&self) -> PyResult<fk::Signal<T>> {
        // A typed signal is owned by whatever was being built when it was
        // made (a dynamic branch, a sheet): once that closes it's freed, and
        // the next control bound to this signal gets a new one. (0.17 has no
        // public way to make a signal no view owns.)
        if let Some(t) = self.bridges.borrow().get(&TypeId::of::<T>()) {
            let t = *t.downcast_ref::<fk::Signal<T>>().expect("bridge type");
            if t.is_alive() {
                return Ok(t);
            }
        }
        let initial = Python::attach(|py| {
            self.s.with_untracked(|v| T::from_py(v.0.bind(py))).map_err(|e| {
                let got = v_type(py, &self.s);
                pyo3::exceptions::PyTypeError::new_err(format!("this control needs a Signal holding {}, not {got} ({e})", T::NAME))
            })
        })?;
        let t = fk::Signal::new(initial);
        link(self.s, t, "a signal bound to a control", |v| T::from_py(v), |py, x| x.to_py(py));
        self.bridges.borrow_mut().insert(TypeId::of::<T>(), Box::new(t));
        Ok(t)
    }

    /// A Python signal for a typed one Ferrokit made (`stored`), kept equal
    /// both ways.
    pub(crate) fn wrap<T: Bridge>(t: fk::Signal<T>) -> PyResult<PySignal> {
        let first = Python::attach(|py| fk::untrack(|| t.get()).to_py(py))?;
        let mut p = PySignal::from_val(Val(first));
        link(p.s, t, "a stored value", |v| T::from_py(v), |py, x| x.to_py(py));
        p.bridges.borrow_mut().insert(TypeId::of::<T>(), Box::new(t));
        let s = p.s;
        // (A value of the wrong type is reported by the link.)
        p.push = Some(Rc::new(move || {
            if t.is_alive()
                && let Some(now) = Python::attach(|py| s.with_untracked(|v| T::from_py(v.0.bind(py)).ok()))
                && !t.with_untracked(|t| same(t, &now))
            {
                t.set(now);
            }
        }));
        Ok(p)
    }

    /// An index signal into `options` (Python values, compared with `==`),
    /// for pickers: `options.len()` while the value is none of them.
    pub(crate) fn index_in(&self, options: Vec<Py<PyAny>>) -> fk::Signal<usize> {
        let options = Rc::new(options);
        let find = {
            let options = options.clone();
            move |v: &Bound<'_, PyAny>| -> PyResult<usize> {
                for (i, o) in options.iter().enumerate() {
                    if v.eq(o.bind(v.py()))? {
                        return Ok(i);
                    }
                }
                Ok(options.len())
            }
        };
        let first = Python::attach(|py| self.s.with_untracked(|v| find(v.0.bind(py))).unwrap_or(options.len()));
        let t = fk::Signal::new(first);
        link(self.s, t, "a picker's value", find, move |py, i| match options.get(*i) {
            Some(o) => Ok(o.clone_ref(py)),
            None => Ok(py.None()),
        });
        t
    }
}

fn v_type(py: Python<'_>, s: &fk::Signal<Val>) -> String {
    s.with_untracked(|v| v.0.bind(py).get_type().name().map(|n| n.to_string()).unwrap_or_default())
}

// ---- colours, fonts, names ----

/// A colour: a system colour's name, a hex string, or an (r, g, b[, a])
/// tuple of 0–1 components.
pub(crate) fn color(v: &Bound<'_, PyAny>) -> PyResult<fk::Color> {
    use fk::Color as C;
    if let Ok(t) = v.extract::<(f64, f64, f64, f64)>() {
        return Ok(C::rgba(t.0, t.1, t.2, t.3));
    }
    if let Ok(t) = v.extract::<(f64, f64, f64)>() {
        return Ok(C::rgb(t.0, t.1, t.2));
    }
    // (a colour, an opacity): ("green", 0.18).
    if let Ok(t) = v.cast::<PyTuple>()
        && t.len() == 2
    {
        let alpha: f64 = t.get_item(1)?.extract()?;
        return Ok(color(&t.get_item(0)?)?.opacity(alpha));
    }
    let name: String = v.extract().map_err(|_| PyValueError::new_err("a colour is a name, a hex string or an (r, g, b[, a]) tuple"))?;
    if let Some(digits) = name.strip_prefix('#') {
        if !(digits.len() == 6 || digits.len() == 8) || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(PyValueError::new_err(format!("not a hex colour: {name:?}")));
        }
        return Ok(C::hex(&name));
    }
    Ok(match name.as_str() {
        "primary" => C::Primary,
        "secondary" => C::Secondary,
        "tertiary" => C::Tertiary,
        "quaternary" => C::Quaternary,
        "fill" => C::Fill,
        "secondary_fill" => C::SecondaryFill,
        "tertiary_fill" => C::TertiaryFill,
        "quaternary_fill" => C::QuaternaryFill,
        "accent" => C::Accent,
        "link" => C::Link,
        "red" => C::Red,
        "orange" => C::Orange,
        "yellow" => C::Yellow,
        "green" => C::Green,
        "mint" => C::Mint,
        "teal" => C::Teal,
        "cyan" => C::Cyan,
        "blue" => C::Blue,
        "indigo" => C::Indigo,
        "purple" => C::Purple,
        "pink" => C::Pink,
        "brown" => C::Brown,
        "gray" | "grey" => C::Gray,
        "background" => C::Background,
        "window_background" => C::WindowBackground,
        "control_background" => C::ControlBackground,
        "separator" => C::Separator,
        "clear" => C::Clear,
        _ => return Err(PyValueError::new_err(format!("no colour {name:?}"))),
    })
}

/// A font: a number (the system font at that size), or words: a text style
/// or a size, then any of a weight, "bold", "italic", "monospaced",
/// "digits" (`"headline"`, `"body bold"`, `"13 monospaced"`).
pub(crate) fn font(v: &Bound<'_, PyAny>) -> PyResult<fk::Font> {
    use fk::Font as F;
    if let Ok(size) = v.extract::<f64>() {
        return Ok(F::system(size));
    }
    // A font by family or PostScript name: ("Avenir Next", 14), with words
    // after it as for a style: ("Georgia", 15, "bold italic").
    if let Ok((name, size)) = v.extract::<(String, f64)>() {
        return Ok(F::named(&name, size));
    }
    if let Ok((name, size, words)) = v.extract::<(String, f64, String)>() {
        return font_words(F::named(&name, size), words.split_whitespace());
    }
    let spec: String = v.extract()?;
    let mut words = spec.split_whitespace();
    let first = words.next().ok_or_else(|| PyValueError::new_err("an empty font"))?;
    let rest: Vec<&str> = words.collect();
    let mono = rest.contains(&"monospaced");
    let f = match first {
        "large_title" => F::large_title(),
        "title" => F::title(),
        "title2" => F::title2(),
        "title3" => F::title3(),
        "headline" => F::headline(),
        "subheadline" => F::subheadline(),
        "body" => F::body(),
        "callout" => F::callout(),
        "footnote" => F::footnote(),
        "caption" => F::caption(),
        "caption2" => F::caption2(),
        "monospaced" => F::monospaced(13.0),
        n => match n.parse::<f64>() {
            Ok(size) if mono => F::monospaced(size),
            Ok(size) => F::system(size),
            Err(_) => return Err(PyValueError::new_err(format!("no font style {first:?}"))),
        },
    };
    font_words(f, rest.into_iter())
}

/// `f` with the words after a font: a weight, "bold", "italic", "digits".
fn font_words<'a>(mut f: fk::Font, words: impl Iterator<Item = &'a str>) -> PyResult<fk::Font> {
    for w in words {
        f = match w {
            "bold" => f.bold(),
            "italic" => f.italic(),
            "digits" => f.monospaced_digits(),
            "monospaced" => f,
            w => f.weight(weight(w)?),
        };
    }
    Ok(f)
}

pub(crate) fn weight(name: &str) -> PyResult<fk::Weight> {
    use fk::Weight as W;
    Ok(match name {
        "ultralight" => W::UltraLight,
        "thin" => W::Thin,
        "light" => W::Light,
        "regular" => W::Regular,
        "medium" => W::Medium,
        "semibold" => W::Semibold,
        "bold" => W::Bold,
        "heavy" => W::Heavy,
        "black" => W::Black,
        _ => return Err(PyValueError::new_err(format!("no font weight {name:?}"))),
    })
}

/// One of a fixed set of names: `name(&["a", "b"], v, "a style")` gives
/// the index, or a `ValueError` listing them.
pub(crate) fn choice(names: &[&str], v: &str, what: &str) -> PyResult<usize> {
    names.iter().position(|n| *n == v).ok_or_else(|| PyValueError::new_err(format!("no {what} {v:?} (one of {})", names.join(", "))))
}

pub(crate) fn align(v: &str) -> PyResult<fk::Align> {
    Ok([fk::Align::Start, fk::Align::Center, fk::Align::End][choice(&["start", "center", "end"], v, "alignment")?])
}

pub(crate) fn control_size(v: &str) -> PyResult<fk::ControlSize> {
    use fk::ControlSize as S;
    Ok([S::Mini, S::Small, S::Regular, S::Large][choice(&["mini", "small", "regular", "large"], v, "control size")?])
}

pub(crate) fn button_style(v: &str) -> PyResult<fk::ButtonStyle> {
    use fk::ButtonStyle as B;
    let all = [B::Standard, B::Borderless, B::Inline, B::Recessed, B::Circular, B::Toolbar, B::Glass];
    Ok(all[choice(&["standard", "borderless", "inline", "recessed", "circular", "toolbar", "glass"], v, "button style")?])
}

pub(crate) fn appearance(v: &str) -> PyResult<fk::Appearance> {
    use fk::Appearance as A;
    Ok([A::System, A::Light, A::Dark][choice(&["system", "light", "dark"], v, "appearance")?])
}
