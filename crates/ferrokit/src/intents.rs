//! Shortcuts actions (App Intents): what the app does when one of its
//! actions runs in Shortcuts, Spotlight or Siri.
//!
//! The actions themselves are described in the app's `build.rs` with
//! `ferrokit-build` (`ferrokit_build::intents`), which writes their Swift
//! and the metadata Shortcuts reads (it needs Xcode). Here the app says
//! what each one does, by name:
//!
//! ```no_run
//! use ferrokit::intents;
//!
//! intents::on("RowCount", |args, reply| {
//!     let Some(table) = args.text("table") else { return reply.fail("Which table?") };
//!     reply.number(table.len() as i64);
//! });
//! ```
//!
//! A handler runs on the main thread, in a signal batch, like any other
//! Ferrokit callback; it can answer later (after a [`spawn`](crate::spawn),
//! say) by keeping the [`Reply`]. A reply dropped without an answer fails
//! the action, so Shortcuts never waits forever. An action that comes in
//! before its handler is set (the app was launched for it) waits for
//! [`on`] for up to ten seconds.
//!
//! New in the release after 0.16, and not yet used beyond one app
//! (Rowboat): this module and `ferrokit_build::intents` may still change
//! before 1.0.

use ferrokit_core::kept::{UiCell, UiLocal};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use block2::{DynBlock, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{ClassType, define_class};
use objc2_foundation::{NSArray, NSString};

use crate::platform::{Native, Platform};

/// Separates an action's arguments, in what the generated Swift sends.
const RECORD: char = '\u{1e}';
/// Separates an argument's name from its value.
const UNIT: char = '\u{1f}';

/// How long an action waits for its handler ([`on`]) before failing.
const WAIT_FOR_HANDLER: Duration = Duration::from_secs(10);

/// An action's arguments, by the names `build.rs` gave its parameters.
/// An optional parameter left empty isn't there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IntentArgs {
    values: HashMap<String, String>,
}

impl IntentArgs {
    /// Arguments from `(name, value)` pairs (for checks: values as
    /// Shortcuts sends them, numbers and booleans written out, `"1"` or
    /// `"0"` for a boolean, a file's path).
    pub fn new(pairs: &[(&str, &str)]) -> Self {
        Self { values: pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
    }

    fn decode(s: &str) -> Self {
        let values = s.split(RECORD).filter(|r| !r.is_empty()).filter_map(|r| r.split_once(UNIT)).map(|(k, v)| (k.to_string(), v.to_string())).collect();
        Self { values }
    }

    /// A text parameter.
    pub fn text(&self, name: &str) -> Option<String> {
        self.values.get(name).cloned()
    }

    /// A whole-number parameter.
    pub fn number(&self, name: &str) -> Option<i64> {
        self.values.get(name)?.parse().ok()
    }

    /// A decimal parameter.
    pub fn decimal(&self, name: &str) -> Option<f64> {
        self.values.get(name)?.parse().ok()
    }

    /// A yes-or-no parameter.
    pub fn boolean(&self, name: &str) -> Option<bool> {
        Some(self.values.get(name)? == "1")
    }

    /// A file parameter: its path, readable while the handler's [`Reply`]
    /// is unanswered (in a sandboxed app, the access Shortcuts gave ends
    /// with the reply). A file Shortcuts made itself (from an earlier
    /// action's output) is a copy in a temporary folder.
    pub fn file(&self, name: &str) -> Option<PathBuf> {
        self.values.get(name).map(PathBuf::from)
    }
}

/// What an action answered (see [`Reply`]).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum IntentOutcome {
    /// Text, for the next action or to show.
    Text(String),
    /// A whole number.
    Number(i64),
    /// A decimal number.
    Decimal(f64),
    /// Yes or no.
    Boolean(bool),
    /// Done, with nothing to pass on.
    Done,
    /// It failed: Shortcuts shows the message.
    Failed(String),
}

impl IntentOutcome {
    /// The kind and value the generated Swift reads.
    fn encode(&self) -> (u8, String) {
        match self {
            IntentOutcome::Failed(m) => (0, m.clone()),
            IntentOutcome::Text(t) => (1, t.clone()),
            IntentOutcome::Number(n) => (2, n.to_string()),
            IntentOutcome::Boolean(b) => (3, if *b { "1".into() } else { "0".into() }),
            IntentOutcome::Done => (4, String::new()),
            IntentOutcome::Decimal(d) => (5, d.to_string()),
        }
    }
}

/// The generated Swift's answer: the outcome's kind and value.
type SwiftReply = DynBlock<dyn Fn(u8, *mut NSString)>;

/// A copied block, called on the main thread once its action is done.
struct SendBlock(RcBlock<dyn Fn(u8, *mut NSString)>);
// SAFETY: a heap block Swift made (it captures a continuation, which is
// Sendable); called once, from the main thread.
unsafe impl Send for SendBlock {}

/// The answer to one run of an action: call one of its methods once.
/// Dropped unanswered, the action fails ("The app didn't answer").
#[must_use = "a dropped reply fails the action"]
pub struct Reply {
    to: Option<Box<dyn FnOnce(IntentOutcome)>>,
}

impl std::fmt::Debug for Reply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reply").field("answered", &self.to.is_none()).finish()
    }
}

impl Reply {
    fn swift(block: SendBlock) -> Self {
        Self::to(move |outcome| {
            let (kind, value) = outcome.encode();
            let value = NSString::from_str(&value);
            block.0.call((kind, Retained::as_ptr(&value).cast_mut()));
        })
    }

    fn to(f: impl FnOnce(IntentOutcome) + 'static) -> Self {
        Self { to: Some(Box::new(f)) }
    }

    /// Answers with `outcome`.
    pub fn send(mut self, outcome: IntentOutcome) {
        if let Some(to) = self.to.take() {
            to(outcome);
        }
    }

    /// Answers with text.
    pub fn text(self, text: impl Into<String>) {
        self.send(IntentOutcome::Text(text.into()));
    }

    /// Answers with a whole number.
    pub fn number(self, n: i64) {
        self.send(IntentOutcome::Number(n));
    }

    /// Answers with a decimal number.
    pub fn decimal(self, d: f64) {
        self.send(IntentOutcome::Decimal(d));
    }

    /// Answers yes or no.
    pub fn boolean(self, b: bool) {
        self.send(IntentOutcome::Boolean(b));
    }

    /// Done, with nothing to pass on.
    pub fn done(self) {
        self.send(IntentOutcome::Done);
    }

    /// Fails the action; Shortcuts shows `message`.
    pub fn fail(self, message: impl Into<String>) {
        self.send(IntentOutcome::Failed(message.into()));
    }
}

impl Drop for Reply {
    fn drop(&mut self) {
        if let Some(to) = self.to.take() {
            to(IntentOutcome::Failed(crate::t("The app didn't answer.")));
        }
    }
}

/// What the app does for an action.
type Handler = Rc<dyn Fn(IntentArgs, Reply)>;

thread_local! {
    static HANDLERS: UiCell<HashMap<String, Handler>> = UiCell::new(HashMap::new());
    /// Actions that came before their handler, by name.
    static WAITING: UiCell<HashMap<String, Vec<(IntentArgs, Reply)>>> = UiCell::new(HashMap::new());
}

/// What the app does when its action `name` (as `build.rs` named it) runs:
/// `handle` gets the arguments and a [`Reply`] to answer with. Setting it
/// again replaces it.
pub fn on(name: &str, handle: impl Fn(IntentArgs, Reply) + 'static) {
    let handle: Handler = Rc::new(handle);
    HANDLERS.with_borrow_mut(|h| h.insert(name.to_string(), handle.clone()));
    let waiting = WAITING.with_borrow_mut(|w| w.remove(name)).unwrap_or_default();
    for (args, reply) in waiting {
        run(&handle, args, reply);
    }
}

fn run(handle: &Handler, args: IntentArgs, reply: Reply) {
    let handle = handle.clone();
    // A panicking handler drops the reply, which fails the action.
    crate::failure::guard("an intent's handler", (), move || crate::batch(|| handle(args, reply)));
}

/// Runs the action `name` with `args` on the main thread.
pub(crate) fn perform(name: &str, args: IntentArgs, reply: Reply) {
    let handle = HANDLERS.with_borrow(|h| h.get(name).cloned());
    match handle {
        Some(handle) => run(&handle, args, reply),
        None => {
            WAITING.with_borrow_mut(|w| w.entry(name.to_string()).or_default().push((args, reply)));
            let name = name.to_string();
            crate::task::spawn_local(async move {
                crate::task::sleep(WAIT_FOR_HANDLER).await;
                let late = WAITING.with_borrow_mut(|w| w.remove(&name)).unwrap_or_default();
                for (_, reply) in late {
                    eprintln!("ferrokit: the action {name} ran, but the app has no intents::on(\"{name}\", …)");
                    reply.fail(crate::t("The app can't do this action."));
                }
            })
            .detach();
        }
    }
}

/// For checks: runs the action `name` as Shortcuts would (through the
/// main thread's queue, so after this pass), and hands its outcome to
/// `done`.
pub(crate) fn simulate(name: &str, args: IntentArgs, done: impl FnOnce(IntentOutcome) + 'static) {
    let name = name.to_string();
    let once = std::cell::Cell::new(Some((args, Reply::to(done))));
    crate::later(move || {
        if let Some((args, reply)) = once.take() {
            perform(&name, args, reply);
        }
    });
}

define_class!(
    // What the generated Swift calls, found by its name at run time (so
    // neither side needs the other to link): `+ferrokitPerform:reply:`
    // with the action's name and arguments, and a block for the answer.
    #[unsafe(super(NSObject))]
    #[name = "FerrokitIntentsHost"]
    struct IntentsHost;

    impl IntentsHost {
        #[unsafe(method(ferrokitPerform:reply:))]
        fn ferrokit_perform(payload: &NSArray<NSString>, reply: &SwiftReply) {
            let name = payload.iter().next().map(|s| s.to_string()).unwrap_or_default();
            let args = payload.iter().nth(1).map(|s| s.to_string()).unwrap_or_default();
            let block = SendBlock(reply.copy());
            Native::on_main(Box::new(move || perform(&name, IntentArgs::decode(&args), Reply::swift(block))));
        }
    }
);

/// Registers the class the generated Swift calls (at launch: an action
/// can come before the app's handlers are set).
pub(crate) fn register() {
    let _ = IntentsHost::class();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn arguments_decode_by_name_and_kind() {
        let args = IntentArgs::decode("table\u{1f}order items\u{1e}limit\u{1f}25\u{1e}ratio\u{1f}0.5\u{1e}raw\u{1f}1\u{1e}db\u{1f}/tmp/a b.sqlite\u{1e}");
        assert_eq!(args.text("table").as_deref(), Some("order items"));
        assert_eq!(args.number("limit"), Some(25));
        assert_eq!(args.decimal("ratio"), Some(0.5));
        assert_eq!(args.boolean("raw"), Some(true));
        assert_eq!(args.file("db"), Some(PathBuf::from("/tmp/a b.sqlite")));
        assert_eq!(args.text("missing"), None);
        assert_eq!(args.number("table"), None);
        assert_eq!(IntentArgs::decode(""), IntentArgs::default());
        assert_eq!(IntentArgs::decode("q\u{1f}a\u{1f}b"), IntentArgs::new(&[("q", "a\u{1f}b")]));
    }

    #[test]
    fn outcomes_encode_for_swift() {
        assert_eq!(IntentOutcome::Number(-3).encode(), (2, "-3".into()));
        assert_eq!(IntentOutcome::Boolean(false).encode(), (3, "0".into()));
        assert_eq!(IntentOutcome::Done.encode(), (4, String::new()));
        assert_eq!(IntentOutcome::Failed("no".into()).encode(), (0, "no".into()));
    }

    #[test]
    fn a_dropped_reply_fails() {
        let got = Rc::new(RefCell::new(None));
        let g = got.clone();
        drop(Reply::to(move |o| *g.borrow_mut() = Some(o)));
        assert!(matches!(&*got.borrow(), Some(IntentOutcome::Failed(_))));
        let g = got.clone();
        Reply::to(move |o| *g.borrow_mut() = Some(o)).number(7);
        assert_eq!(*got.borrow(), Some(IntentOutcome::Number(7)));
    }
}
