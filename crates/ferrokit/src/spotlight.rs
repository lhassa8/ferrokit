//! Spotlight: the app's own things (a document, a table in it, a note)
//! found from Spotlight's search, and opened in the app when chosen.
//!
//! Through Core Spotlight: the items go into the app's own index (the
//! system keeps it, across launches, until the app removes them), and a
//! chosen one comes back to the app through [`on_open`] with its id.
//! Behind the `spotlight` feature.
//!
//! ```no_run
//! use ferrokit::spotlight::{self, SearchItem};
//!
//! spotlight::on_open(|id| println!("open {id}"));
//! spotlight::index(
//!     vec![SearchItem::new("table:/Users/me/shop.sqlite:orders", "orders")
//!         .description("Table in shop.sqlite")
//!         .group("/Users/me/shop.sqlite")],
//!     |result| {
//!         if let Err(e) = result {
//!             eprintln!("not indexed: {e}");
//!         }
//!     },
//! );
//! ```
//!
//! The index belongs to the app's bundle: a bare binary (`cargo run`)
//! has none, and indexing then fails with the system's message. Items are
//! found in Spotlight a few seconds after indexing.

use ferrokit_core::kept::{UiCell, UiLocal};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_core_spotlight::{CSSearchableIndex, CSSearchableItem, CSSearchableItemActionType, CSSearchableItemActivityIdentifier, CSSearchableItemAttributeSet};
use objc2_foundation::{NSArray, NSError, NSString, NSUserActivity};
use objc2_uniform_type_identifiers::UTType;

use crate::platform::{Native, Platform};

/// Something of the app's for Spotlight to find (see [`index`]).
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct SearchItem {
    id: String,
    title: String,
    description: String,
    keywords: Vec<String>,
    content_type: String,
    group: Option<String>,
}

impl SearchItem {
    /// An item with the app's own `id` (what [`on_open`] gets back when
    /// it's chosen; indexing the same id again replaces it), shown in
    /// Spotlight as `title`.
    pub fn new(id: &str, title: &str) -> Self {
        Self { id: id.into(), title: title.into(), description: String::new(), keywords: Vec::new(), content_type: "public.item".into(), group: None }
    }

    /// The line under the title (where it is, what it holds).
    pub fn description(mut self, text: &str) -> Self {
        self.description = text.into();
        self
    }

    /// More words it's found by.
    pub fn keywords(mut self, words: &[&str]) -> Self {
        self.keywords = words.iter().map(|w| w.to_string()).collect();
        self
    }

    /// Its kind, a Uniform Type Identifier (`"public.database"`); Spotlight
    /// shows the kind's icon. Default `"public.item"`.
    pub fn content_type(mut self, uti: &str) -> Self {
        self.content_type = uti.into();
        self
    }

    /// The group it belongs to (a document's path, say), so all of a
    /// group's items can be removed at once ([`remove_groups`]).
    pub fn group(mut self, group: &str) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Its id.
    pub fn id(&self) -> &str {
        &self.id
    }
}

/// What the app does with a chosen item's id.
type OpenItem = Rc<dyn Fn(&str)>;

/// What a finished index change reports: `Err` with the system's message.
type Done = Box<dyn FnOnce(Result<(), String>)>;

thread_local! {
    /// What runs when each pending index change finishes, by number.
    static PENDING: UiCell<HashMap<u64, Done>> = UiCell::new(HashMap::new());
    static NEXT: Cell<u64> = const { Cell::new(0) };
    /// [`on_open`]'s handler.
    static OPEN: UiCell<Option<OpenItem>> = const { UiCell::new(None) };
}

/// The completion block for an index change: back on the main thread,
/// `done` runs with the outcome.
fn completion(done: impl FnOnce(Result<(), String>) + 'static) -> RcBlock<dyn Fn(*mut NSError)> {
    let n = NEXT.with(|n| n.replace(n.get() + 1));
    PENDING.with_borrow_mut(|p| p.insert(n, Box::new(done)));
    RcBlock::new(move |error: *mut NSError| {
        // SAFETY: Core Spotlight passes a valid NSError or null.
        let outcome = match unsafe { error.as_ref() } {
            Some(e) => Err(e.localizedDescription().to_string()),
            None => Ok(()),
        };
        Native::on_main(Box::new(move || {
            if let Some(done) = PENDING.with_borrow_mut(|p| p.remove(&n)) {
                crate::batch(|| done(outcome));
            }
        }));
    })
}

fn index_store() -> Retained<CSSearchableIndex> {
    // SAFETY: the app's default index; usable from any thread.
    unsafe { CSSearchableIndex::defaultSearchableIndex() }
}

fn strings(list: &[&str]) -> Retained<NSArray<NSString>> {
    NSArray::from_retained_slice(&list.iter().map(|s| NSString::from_str(s)).collect::<Vec<_>>())
}

/// Whether this Mac indexes apps' items (it may be turned off).
pub fn available() -> bool {
    // SAFETY: a class method without arguments.
    unsafe { CSSearchableIndex::isIndexingAvailable() }
}

/// Adds `items` to the app's Spotlight index, or updates those already
/// there (by id). `done` runs on the main thread when the system has them.
pub fn index(items: Vec<SearchItem>, done: impl FnOnce(Result<(), String>) + 'static) {
    let items: Vec<Retained<CSSearchableItem>> = items
        .iter()
        .map(|item| {
            let kind = UTType::typeWithIdentifier(&NSString::from_str(&item.content_type)).unwrap_or_else(|| UTType::typeWithIdentifier(&NSString::from_str("public.item")).expect("public.item"));
            // SAFETY: a fresh attribute set and item, set before they're shared.
            unsafe {
                let attributes = CSSearchableItemAttributeSet::initWithContentType(CSSearchableItemAttributeSet::alloc(), &kind);
                attributes.setTitle(Some(&NSString::from_str(&item.title)));
                attributes.setDisplayName(Some(&NSString::from_str(&item.title)));
                if !item.description.is_empty() {
                    attributes.setContentDescription(Some(&NSString::from_str(&item.description)));
                }
                if !item.keywords.is_empty() {
                    attributes.setKeywords(Some(&strings(&item.keywords.iter().map(String::as_str).collect::<Vec<_>>())));
                }
                let group = item.group.as_deref().map(NSString::from_str);
                CSSearchableItem::initWithUniqueIdentifier_domainIdentifier_attributeSet(CSSearchableItem::alloc(), Some(&NSString::from_str(&item.id)), group.as_deref(), &attributes)
            }
        })
        .collect();
    let block = completion(done);
    // SAFETY: an array of items and a completion block that may run on any thread.
    unsafe { index_store().indexSearchableItems_completionHandler(&NSArray::from_retained_slice(&items), Some(&block)) };
}

/// Removes the items with these ids from the index.
pub fn remove(ids: &[&str], done: impl FnOnce(Result<(), String>) + 'static) {
    let block = completion(done);
    // SAFETY: as in `index`.
    unsafe { index_store().deleteSearchableItemsWithIdentifiers_completionHandler(&strings(ids), Some(&block)) };
}

/// Removes every item in these groups ([`SearchItem::group`]): a
/// document's items when it's deleted or forgotten.
pub fn remove_groups(groups: &[&str], done: impl FnOnce(Result<(), String>) + 'static) {
    let block = completion(done);
    // SAFETY: as in `index`.
    unsafe { index_store().deleteSearchableItemsWithDomainIdentifiers_completionHandler(&strings(groups), Some(&block)) };
}

/// Removes all the app's items.
pub fn remove_all(done: impl FnOnce(Result<(), String>) + 'static) {
    let block = completion(done);
    // SAFETY: as in `index`.
    unsafe { index_store().deleteAllSearchableItemsWithCompletionHandler(Some(&block)) };
}

/// What the app does when one of its items is chosen in Spotlight: `open`
/// gets the item's id, at launch or later (the app is brought to the front
/// first). Installs the app delegate that receives it.
pub fn on_open(open: impl Fn(&str) + 'static) {
    OPEN.with_borrow_mut(|o| *o = Some(Rc::new(open)));
    crate::documents::install_delegate();
}

/// The id of the Spotlight item `activity` stands for, if it's one.
fn item_id(activity: &NSUserActivity) -> Option<String> {
    // SAFETY: Core Spotlight's constant strings.
    let (kind, key) = unsafe { (CSSearchableItemActionType, CSSearchableItemActivityIdentifier) };
    if &*activity.activityType() != kind {
        return None;
    }
    let info = activity.userInfo()?;
    let value = info.objectForKey(key)?;
    value.downcast::<NSString>().ok().map(|s| s.to_string())
}

/// From the app delegate's `application:continueUserActivity:…`: whether
/// the activity was a Spotlight item (then handed to [`on_open`]'s handler
/// after the current pass).
pub(crate) fn continue_activity(activity: &NSUserActivity) -> bool {
    let Some(id) = item_id(activity) else { return false };
    crate::later(move || match OPEN.with_borrow(Clone::clone) {
        Some(open) => crate::batch(|| open(&id)),
        None => eprintln!("ferrokit: Spotlight item {id} chosen, but the app has no spotlight::on_open"),
    });
    true
}

/// For checks: the user activity Spotlight sends when the item `id` is
/// chosen, handed to the app delegate as Spotlight would.
pub(crate) fn simulate_open(id: &str) -> bool {
    use objc2::msg_send;
    use objc2_app_kit::NSApplication;
    let mtm = objc2::MainThreadMarker::new().expect("main thread");
    // SAFETY: Core Spotlight's constant strings; a plain user activity
    // with a dictionary of property-list values.
    let activity = unsafe {
        let activity = NSUserActivity::initWithActivityType(NSUserActivity::alloc(), CSSearchableItemActionType);
        let info = objc2_foundation::NSDictionary::<NSString, objc2::runtime::AnyObject>::from_retained_objects(&[CSSearchableItemActivityIdentifier], &[Retained::into_super(Retained::into_super(NSString::from_str(id)))]);
        activity.setUserInfo(Some(&*(Retained::as_ptr(&info) as *const objc2_foundation::NSDictionary)));
        activity
    };
    let app = NSApplication::sharedApplication(mtm);
    let Some(delegate) = app.delegate() else { return false };
    let handler: Option<&block2::DynBlock<dyn Fn(*mut objc2::runtime::AnyObject)>> = None;
    // SAFETY: NSApplicationDelegate's method; a nil restoration handler.
    let handled: bool = unsafe { msg_send![&*delegate, application: &*app, continueUserActivity: &*activity, restorationHandler: handler] };
    handled
}
