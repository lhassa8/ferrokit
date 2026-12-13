//! Translations and the user's locale: `t`, `t_plural`, the app's language,
//! numbers and dates as the user's region writes them.

use std::collections::HashMap;

use pyo3::exceptions::{PyOSError, PyTypeError, PyValueError};

use crate::prelude::*;

/// The app's translation tables from `tables`: a mapping of language
/// (`"de"`, `"pt-BR"`) to a `.strings` table's text, or a folder holding
/// `<language>.strings` files.
pub(crate) fn tables(tables: &Bound<'_, PyAny>) -> PyResult<Vec<(String, String)>> {
    if let Ok(map) = tables.extract::<HashMap<String, String>>() {
        let mut out: Vec<(String, String)> = map.into_iter().collect();
        out.sort();
        return Ok(out);
    }
    let folder: std::path::PathBuf = tables
        .extract()
        .map_err(|_| PyTypeError::new_err("translations takes {language: .strings text} or a folder of <language>.strings files"))?;
    let entries = std::fs::read_dir(&folder).map_err(|e| PyOSError::new_err(format!("{}: {e}", folder.display())))?;
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "strings")
            && let Some(lang) = path.file_stem().and_then(|s| s.to_str())
        {
            let text = std::fs::read_to_string(&path).map_err(|e| PyOSError::new_err(format!("{}: {e}", path.display())))?;
            out.push((lang.to_string(), text));
        }
    }
    if out.is_empty() {
        return Err(PyValueError::new_err(format!("no <language>.strings files in {}", folder.display())));
    }
    out.sort();
    Ok(out)
}

/// Adds the tables now, so `t` translates before `run()` too (window titles).
pub(crate) fn add(name: &str, tables: &[(String, String)]) {
    let refs: Vec<(&str, &str)> = tables.iter().map(|(l, t)| (l.as_str(), t.as_str())).collect();
    // App::translations adds to the app-wide tables at once; this App is
    // only the way in and is dropped.
    let _ = fk::App::new(name).translations(&refs);
}

/// `key` translated into the app's language, or `key` itself. Keys are the
/// English text. `{name}` placeholders are filled from the keyword
/// arguments (`t("Open “{file}”", file=name)`), in whatever order the
/// translation puts them.
#[pyfunction]
#[pyo3(signature = (key, **args))]
fn t(key: &str, args: Option<&Bound<'_, pyo3::types::PyDict>>) -> PyResult<String> {
    let Some(args) = args.filter(|a| !a.is_empty()) else { return Ok(fk::t(key)) };
    let mut values: Vec<(String, String)> = Vec::new();
    for (k, v) in args.iter() {
        values.push((k.extract()?, v.str()?.to_string()));
    }
    let pairs: Vec<(&str, &dyn std::fmt::Display)> = values.iter().map(|(k, v)| (k.as_str(), v as &dyn std::fmt::Display)).collect();
    Ok(fk::t_with(key, &pairs))
}

/// A count in the app's language: `t_plural(n, "{n} row", "{n} rows")`. A
/// table keys every form by the English plural: `"{n} rows#one"`,
/// `"{n} rows#few"`, `"{n} rows#many"`, and `"{n} rows"` (or
/// `"{n} rows#other"`) for the rest. `{n}` is the number as the user's
/// region writes it.
#[pyfunction]
fn t_plural(n: i64, one: &str, other: &str) -> String {
    fk::t_plural(n, one, other)
}

/// The language the app's strings are in: `"de"`, `"pt-BR"`…, or `"en"`.
#[pyfunction]
fn language() -> String {
    fk::language()
}

/// Whether the app lays out right to left: its language is Arabic, Hebrew,
/// Persian or Urdu (or the `NSForceRightToLeftWritingDirection` default is
/// set). Ferrokit mirrors its layout then, as AppKit mirrors its own.
#[pyfunction]
fn is_right_to_left() -> bool {
    fk::right_to_left()
}

/// Uses `language` instead of the user's choice, or the user's again with
/// `None`: for checks and in-app language pickers. Strings already shown
/// stay as they are.
#[pyfunction]
#[pyo3(signature = (language=None))]
fn set_language(language: Option<&str>) {
    fk::set_language(language)
}

/// The plural category of `n` in `language`: "one", "few", "many" or "other".
#[pyfunction]
fn plural_category(language: &str, n: i64) -> &'static str {
    fk::plural_category(language, n)
}

/// Parses a `.strings` table (`"key" = "value";`) into a dict.
#[pyfunction]
fn parse_strings(text: &str) -> HashMap<String, String> {
    fk::parse_strings(text)
}

/// `value` with `decimals` decimals, grouped and pointed as the user's
/// region writes numbers (1,234.5; 1.234,5 in Germany), or as `locale`
/// (`"de_DE"`) does.
#[pyfunction]
#[pyo3(signature = (value, decimals=0, locale=None))]
fn format_number(value: f64, decimals: usize, locale: Option<&str>) -> String {
    match locale {
        Some(l) => fk::format_number_for(value, decimals, l),
        None => fk::format_number(value, decimals),
    }
}

/// A moment as seconds since 1970: a number as it is, or a `datetime`
/// (a naive one is local time, as `datetime.timestamp` reads it).
fn seconds_of(when: &Bound<'_, PyAny>) -> PyResult<f64> {
    if let Ok(s) = when.extract::<f64>() {
        return Ok(s);
    }
    let datetime = when.py().import("datetime")?.getattr("datetime")?;
    if when.is_instance(&datetime)? {
        return when.call_method0("timestamp")?.extract();
    }
    Err(pyo3::exceptions::PyTypeError::new_err(format!(
        "expected a datetime or seconds since 1970 (a number), got {}",
        when.get_type().name()?
    )))
}

/// `when` (a `datetime`, or seconds since 1970) as the user's locale writes
/// the date format `template`: "EEEEdMMMM" is "Friday, 31 October" in
/// English and "Freitag, 31. Oktober" in German; also "MMMd", "yMMM",
/// "EEE", "jm".
#[pyfunction]
fn format_date(when: &Bound<'_, PyAny>, template: &str) -> PyResult<String> {
    Ok(fk::format_date(seconds_of(when)?, template))
}

/// The calendar day `when` (a `datetime`, or seconds since 1970) falls on
/// in the user's time zone, in days from 1 January 1970: a key for "done
/// today" and streaks that stays right through daylight saving.
#[pyfunction]
fn local_day(when: &Bound<'_, PyAny>) -> PyResult<i64> {
    Ok(fk::local_day(seconds_of(when)?))
}

/// Local midnight at the start of `day` (a `local_day`), in seconds since 1970.
#[pyfunction]
fn local_day_start(day: i64) -> f64 {
    fk::local_day_start(day)
}

/// Today, as a `local_day`.
#[pyfunction]
fn today() -> i64 {
    fk::today()
}

/// The weekday of a `local_day`: 0 for Monday to 6 for Sunday.
#[pyfunction]
fn weekday(day: i64) -> u32 {
    fk::weekday(day)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(t, m)?)?;
    m.add_function(wrap_pyfunction!(t_plural, m)?)?;
    m.add_function(wrap_pyfunction!(language, m)?)?;
    m.add_function(wrap_pyfunction!(is_right_to_left, m)?)?;
    m.add_function(wrap_pyfunction!(set_language, m)?)?;
    m.add_function(wrap_pyfunction!(plural_category, m)?)?;
    m.add_function(wrap_pyfunction!(parse_strings, m)?)?;
    m.add_function(wrap_pyfunction!(format_number, m)?)?;
    m.add_function(wrap_pyfunction!(format_date, m)?)?;
    m.add_function(wrap_pyfunction!(local_day, m)?)?;
    m.add_function(wrap_pyfunction!(local_day_start, m)?)?;
    m.add_function(wrap_pyfunction!(today, m)?)?;
    m.add_function(wrap_pyfunction!(weekday, m)?)?;
    Ok(())
}
