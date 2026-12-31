//! What `cargo ferrokit preview` keeps when it restarts an app after a save:
//! the values its signals had.
//!
//! The tool listens on a socket (`FERROKIT_PREVIEW_STATE`). A new run reads
//! the last run's values from it before its first signal is made, and is
//! asked for its own just before it's replaced. Nothing is written to disk,
//! and an app that quits or crashes starts afresh.
//!
//! A signal is found again by the text of the line that makes it, so lines
//! may move. It keeps its value only if its line and first value are as they
//! were: change `Signal::new(12)` to `Signal::new(14)` and it's 14.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::panic::Location;
use std::path::PathBuf;
use std::rc::Rc;

use ferrokit_core::kept::{UiCell, UiLocal};

/// A value that can be written as text and read back.
trait Plain: Sized + 'static {
    fn put(&self, out: &mut String);
    fn take(from: &mut &str) -> Option<Self>;
}

/// Writes `text` so that [`next`] finds its end: "5:hello".
fn put(text: &str, out: &mut String) {
    out.push_str(&text.len().to_string());
    out.push(':');
    out.push_str(text);
}

fn next<'a>(from: &mut &'a str) -> Option<&'a str> {
    let (length, rest) = from.split_once(':')?;
    let length = length.parse().ok()?;
    let text = rest.get(..length)?;
    *from = &rest[length..];
    Some(text)
}

macro_rules! plain {
    ($($t:ty),*) => {$(
        impl Plain for $t {
            fn put(&self, out: &mut String) {
                put(&self.to_string(), out);
            }
            fn take(from: &mut &str) -> Option<Self> {
                next(from)?.parse().ok()
            }
        }
    )*};
}
// (Rust writes a float so that reading it gives the same one.)
plain!(bool, char, String, f32, f64, i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);

impl<T: Plain> Plain for Option<T> {
    fn put(&self, out: &mut String) {
        put(if self.is_some() { "some" } else { "none" }, out);
        if let Some(value) = self {
            value.put(out);
        }
    }
    fn take(from: &mut &str) -> Option<Self> {
        match next(from)? {
            "some" => T::take(from).map(Some),
            "none" => Some(None),
            _ => None,
        }
    }
}

impl<T: Plain> Plain for Vec<T> {
    fn put(&self, out: &mut String) {
        put(&self.len().to_string(), out);
        self.iter().for_each(|value| value.put(out));
    }
    fn take(from: &mut &str) -> Option<Self> {
        let count: usize = next(from)?.parse().ok()?;
        (0..count).map(|_| T::take(from)).collect()
    }
}

/// Runs `$with!(type)` for each type that's kept.
macro_rules! each_kept {
    ($with:ident: $($t:ty),*) => {$(
        $with!($t);
        $with!(Option<$t>);
        $with!(Vec<$t>);
    )*};
}

/// `value` as text, if it's of a type that's kept.
fn encoded<T: 'static>(value: &T) -> Option<String> {
    let value: &dyn Any = value;
    macro_rules! with {
        ($t:ty) => {
            if let Some(value) = value.downcast_ref::<$t>() {
                let mut out = String::new();
                value.put(&mut out);
                return Some(out);
            }
        };
    }
    each_kept!(with: bool, char, String, f32, f64, i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
    None
}

fn decoded<T: 'static>(mut text: &str) -> Option<T> {
    macro_rules! with {
        ($t:ty) => {
            if TypeId::of::<T>() == TypeId::of::<$t>() {
                let value = <$t as Plain>::take(&mut text).filter(|_| text.is_empty())?;
                return (Box::new(value) as Box<dyn Any>).downcast::<T>().ok().map(|v| *v);
            }
        };
    }
    each_kept!(with: bool, char, String, f32, f64, i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);
    None
}

/// Which signal, over a restart: the file, the text of its line, which of the
/// file's lines with that text it is, and the column; then its type.
type Place = Rc<str>;

/// One signal's value in the last run.
struct Saved {
    first: String,
    value: String,
}

/// A signal of this run.
struct Kept {
    place: Place,
    /// What it's made with, as text.
    first: String,
    /// Its value now; None once it's freed.
    now: Box<dyn Fn() -> Option<String>>,
}

struct State {
    /// The folder file names in the app's code start from (the workspace's),
    /// and the app's package: only signals made there are kept.
    root: PathBuf,
    package: PathBuf,
    /// The files read so far, by lines.
    files: HashMap<&'static str, Option<Vec<String>>>,
    /// The last run's values, the first made first. Empty once the app has
    /// started: a form opened later is a new one.
    saved: HashMap<Place, std::collections::VecDeque<Saved>>,
    kept: Vec<Kept>,
    /// How many are kept when the freed ones are next dropped.
    sweep_at: usize,
    app: Option<UnixStream>,
}

impl State {
    /// None if no preview asks for it, or it can't be reached (from a
    /// sandbox).
    fn new() -> Option<State> {
        let folder = |name| std::env::var_os(name).map(PathBuf::from);
        let mut app = UnixStream::connect(folder("FERROKIT_PREVIEW_STATE")?).ok()?;
        let saved = read_message(&mut app).ok()?;
        Some(State { root: folder("FERROKIT_PREVIEW_ROOT")?, package: folder("FERROKIT_PREVIEW_PACKAGE")?, files: HashMap::new(), saved: read_saved(&saved), kept: Vec::new(), sweep_at: 256, app: Some(app) })
    }

    fn place(&mut self, at: &'static Location<'static>, of: &str) -> Option<Place> {
        let (root, package) = (&self.root, &self.package);
        let lines = self.files.entry(at.file()).or_insert_with(|| {
            let path = root.join(at.file());
            let text = path.starts_with(package).then(|| std::fs::read_to_string(path).ok()).flatten()?;
            Some(text.lines().map(|l| l.trim().to_string()).collect())
        });
        let lines = lines.as_ref()?;
        let line = at.line() as usize - 1;
        let text = lines.get(line)?;
        let same = lines[..line].iter().filter(|l| *l == text).count();
        // (The column without the indentation, which `trim` took.)
        Some(format!("{}\n{text}\n{same}\n{}\n{of}", at.file(), at.column()).into())
    }

    /// The last run's value for the next signal made at `place`.
    fn saved(&mut self, place: &Place, first: &str) -> Option<String> {
        let saved = self.saved.get_mut(place)?.pop_front()?;
        (saved.first == first).then_some(saved.value)
    }

    fn keep(&mut self, kept: Kept) {
        if self.kept.len() >= self.sweep_at {
            self.kept.retain(|k| (k.now)().is_some());
            self.sweep_at = (self.kept.len() * 2).max(256);
        }
        self.kept.push(kept);
    }

    /// This run's values as text. Each signal is there, changed or not, as
    /// those of one line are told apart by their order.
    fn all(&self) -> String {
        let mut out = String::new();
        for k in &self.kept {
            if let Some(value) = (k.now)() {
                [&*k.place, &k.first, &value].iter().for_each(|t| put(t, &mut out));
            }
        }
        out
    }
}

fn read_saved(mut text: &str) -> HashMap<Place, std::collections::VecDeque<Saved>> {
    let mut saved: HashMap<Place, std::collections::VecDeque<Saved>> = HashMap::new();
    while let (Some(place), Some(first), Some(value)) = (next(&mut text), next(&mut text), next(&mut text)) {
        saved.entry(place.into()).or_default().push_back(Saved { first: first.into(), value: value.into() });
    }
    saved
}

/// A message's length (4 bytes, the lowest first), then its text.
fn read_message(from: &mut UnixStream) -> std::io::Result<String> {
    let mut length = [0; 4];
    from.read_exact(&mut length)?;
    let mut text = vec![0; u32::from_le_bytes(length) as usize];
    from.read_exact(&mut text)?;
    String::from_utf8(text).map_err(std::io::Error::other)
}

fn write_message(to: &mut UnixStream, text: &str) -> std::io::Result<()> {
    to.write_all(&(text.len() as u32).to_le_bytes())?;
    to.write_all(text.as_bytes())
}

thread_local! {
    /// None until the first signal of a preview is made.
    static STATE: UiCell<Option<Option<State>>> = const { UiCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> Option<R>) -> Option<R> {
    STATE.with_borrow_mut(|s| f(s.get_or_insert_with(State::new).as_mut()?))
}

/// A signal being made, until it's there to read.
pub(crate) struct Making {
    place: Place,
    first: String,
}

/// Puts the last run's value in place of `value`, if this signal had one.
/// None if its values aren't kept.
#[cold]
pub(crate) fn making<T: 'static>(value: &mut T, at: &'static Location<'static>) -> Option<Making> {
    let first = encoded(value)?;
    let (place, saved) = with_state(|s| {
        let place = s.place(at, std::any::type_name::<T>())?;
        let saved = s.saved(&place, &first);
        Some((place, saved))
    })?;
    if let Some(last) = saved.and_then(|text| decoded(&text)) {
        *value = last;
    }
    Some(Making { place, first })
}

impl Making {
    /// The signal is made: `now` reads it, and gives None once it's freed.
    #[cold]
    pub(crate) fn made<T: 'static>(self, now: impl Fn(&mut dyn FnMut(&T)) + 'static) {
        let now = Box::new(move || {
            let mut text = None;
            now(&mut |value: &T| text = encoded(value));
            text
        });
        with_state(|s| {
            s.keep(Kept { place: self.place, first: self.first, now });
            Some(())
        });
    }
}

/// The app is up: signals made from now on start with their own values, and
/// the tool can ask for all of them.
pub(crate) fn started() {
    let Some(mut app) = with_state(|s| {
        s.saved.clear();
        s.app.take()
    }) else {
        return;
    };
    crate::spawn(
        move || app.read_exact(&mut [0]).is_ok().then_some(app),
        |app| {
            if let Some(mut app) = app {
                // (Taken out to read the signals.)
                let all = with_state(|s| Some(s.all())).unwrap_or_default();
                // Not sent: the tool says that nothing was kept.
                let _ = write_message(&mut app, &all);
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_come_back_as_they_were() {
        fn same<T: PartialEq + std::fmt::Debug + 'static>(value: T) {
            let text = encoded(&value).expect("a type that's kept");
            assert_eq!(decoded::<T>(&text).as_ref(), Some(&value), "{text}");
        }
        same(true);
        same(String::from("3:a\nü:"));
        same(String::new());
        same(0.1 + 0.2);
        same(f64::MIN_POSITIVE);
        same(f64::NEG_INFINITY);
        same(-0.6_f32);
        same(i64::MIN);
        same('ü');
        same(None::<usize>);
        same(Some(7_usize));
        same(Some(String::from("none")));
        same(Vec::<String>::new());
        same(vec![String::from("a"), String::new(), String::from("1:")]);
        struct Own;
        assert!(encoded(&Own).is_none() && encoded(&vec![Own]).is_none());
        // Another type's text, or one cut short, isn't taken.
        assert_eq!(decoded::<i32>(&encoded(&String::from("x")).unwrap()), None);
        assert_eq!(decoded::<Vec<i32>>("1:3" ), None);
        assert_eq!(decoded::<i32>("1:34:rest"), None);
    }

    /// A state that reads `text` as the package's `src/main.rs`, with what
    /// the last run left.
    fn state(folder: &std::path::Path, text: &str, last: &str) -> State {
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("src/main.rs"), text).unwrap();
        State { root: folder.into(), package: folder.into(), files: HashMap::new(), saved: read_saved(last), kept: Vec::new(), sweep_at: 256, app: None }
    }

    #[test]
    fn a_signal_is_found_again_by_its_line() {
        // Real places in this file, read as another file's lines.
        fn here() -> &'static Location<'static> {
            #[track_caller]
            fn at() -> &'static Location<'static> {
                Location::caller()
            }
            at()
        }
        let folder = std::env::temp_dir().join(format!("ferrokit-preview-test-{}", std::process::id()));
        let at = here();
        let file = folder.join(at.file());
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let lines = |before: usize, line: &str| format!("{}let n = Signal::new(1);\n{line}\n", "\n".repeat(before));
        let write = |line: &str| std::fs::write(&file, lines(at.line() as usize - 2, line)).unwrap();
        let mut s = state(&folder, "", "");
        write("    let n = Signal::new(1);");
        let place = s.place(at, "i32").unwrap();
        // The second line with that text.
        assert!(place.contains("\nlet n = Signal::new(1);\n1\n"), "{place}");
        s.keep(Kept { place: place.clone(), first: "1:1".into(), now: Box::new(|| Some("1:5".into())) });
        s.keep(Kept { place: place.clone(), first: "1:1".into(), now: Box::new(|| None) });
        s.keep(Kept { place: place.clone(), first: "1:1".into(), now: Box::new(|| Some("1:6".into())) });
        let all = s.all();
        // The next run: both that lived, in order, and no third.
        let mut again = state(&folder, "", &all);
        let place = again.place(at, "i32").unwrap();
        assert_eq!([again.saved(&place, "1:1"), again.saved(&place, "1:1"), again.saved(&place, "1:1")], [Some("1:5".into()), Some("1:6".into()), None]);
        // Another first value, type or line starts afresh.
        let mut other = state(&folder, "", &all);
        assert_eq!(other.saved(&place, "1:2"), None);
        let float = other.place(at, "f64").unwrap();
        assert_eq!(other.saved(&float, "1:1"), None);
        write("    let m = Signal::new(1);");
        let mut edited = state(&folder, "", &all);
        let place = edited.place(at, "i32").unwrap();
        assert_eq!(edited.saved(&place, "1:1"), None);
        // Code of other packages isn't kept.
        let mut outside = state(&folder, "", &all);
        outside.package = folder.join("other");
        assert!(outside.place(at, "i32").is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
