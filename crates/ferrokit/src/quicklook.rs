//! Quick Look: the preview panel Finder opens with Space ([`quick_look`]),
//! and file thumbnails ([`thumbnail`]), as Finder draws them.

use ferrokit_core::kept::{UiCell, UiLocal};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObject, NSObjectProtocol};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSImage, NSImageScaling, NSImageView, NSWorkspace};
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSError, NSInteger, NSRect, NSSize, NSString, NSURL};

use crate::signal::{Effect, untrack};
use crate::view::{Cx, Node, Size, View};

#[link(name = "QuickLookUI", kind = "framework")]
unsafe extern "C" {
    #[link_name = "OBJC_CLASS_$_QLPreviewPanel"]
    static PREVIEW_PANEL: AnyClass;
}

#[link(name = "QuickLookThumbnailing", kind = "framework")]
unsafe extern "C" {
    #[link_name = "OBJC_CLASS_$_QLThumbnailGenerator"]
    static GENERATOR: AnyClass;
    #[link_name = "OBJC_CLASS_$_QLThumbnailGenerationRequest"]
    static REQUEST: AnyClass;
}

fn file_url(path: &std::path::Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

// ---- the preview panel ----

define_class!(
    // The preview panel's data source: the files being previewed.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "FerrokitQuickLookSource"]
    #[ivars = RefCell<Vec<Retained<NSURL>>>]
    struct Source;

    unsafe impl NSObjectProtocol for Source {}

    impl Source {
        #[unsafe(method(numberOfPreviewItemsInPreviewPanel:))]
        fn count(&self, _panel: &AnyObject) -> NSInteger {
            crate::failure::guard("Quick Look (count)", 0, || {
                self.ivars().borrow().len() as NSInteger
            })
        }

        // NSURL is a QLPreviewItem.
        #[unsafe(method_id(previewPanel:previewItemAtIndex:))]
        fn item(&self, _panel: &AnyObject, index: NSInteger) -> Option<Retained<NSURL>> {
            crate::failure::guard("Quick Look (item)", None, || {
                usize::try_from(index).ok().and_then(|i| self.ivars().borrow().get(i).cloned())
            })
        }
    }
);

thread_local! {
    static SOURCE: UiCell<Option<Retained<Source>>> = const { UiCell::new(None) };
}

fn panel() -> Retained<AnyObject> {
    // SAFETY: QuickLookUI's shared panel, made on the main thread.
    unsafe { msg_send![&PREVIEW_PANEL, sharedPreviewPanel] }
}

/// The data source, if [`quick_look`] has previewed something (for the app
/// delegate, which takes control of the panel when it opens).
pub(crate) fn source() -> Option<Retained<NSObject>> {
    SOURCE.with_borrow(|s| s.clone().map(Retained::into_super))
}

/// Opens the Quick Look panel on `paths`, at `paths[index]`, as Space does
/// in Finder (or shows them in the panel if it's open): the arrow keys move
/// between them, and the panel offers Open With and Share.
pub fn quick_look(paths: Vec<PathBuf>, index: usize) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    crate::documents::install_delegate();
    let index = index.min(paths.len().saturating_sub(1));
    let urls: Vec<Retained<NSURL>> = paths.iter().map(|p| file_url(p)).collect();
    let source = SOURCE.with_borrow_mut(|s| {
        s.get_or_insert_with(|| {
            let this = Source::alloc(mtm).set_ivars(RefCell::default());
            // SAFETY: NSObject's designated initialiser.
            unsafe { msg_send![super(this), init] }
        })
        .clone()
    });
    source.ivars().replace(urls);
    let panel = panel();
    // SAFETY: QLPreviewPanel's methods, on the main thread; the source is
    // kept above (the panel holds it weakly).
    unsafe {
        let _: () = msg_send![&panel, updateController];
        let _: () = msg_send![&panel, setDataSource: &*source];
        let _: () = msg_send![&panel, reloadData];
        let _: () = msg_send![&panel, setCurrentPreviewItemIndex: index as NSInteger];
        let visible: bool = msg_send![&panel, isVisible];
        if !visible {
            let _: () = msg_send![&panel, makeKeyAndOrderFront: Option::<&AnyObject>::None];
        }
    }
}

/// Closes the Quick Look panel, if it's open.
pub fn close_quick_look() {
    if !is_quick_look_open() {
        return;
    }
    // SAFETY: as in `quick_look`.
    unsafe {
        let _: () = msg_send![&panel(), orderOut: Option::<&AnyObject>::None];
    }
}

/// Whether the Quick Look panel is open.
pub fn is_quick_look_open() -> bool {
    // SAFETY: as in `quick_look`.
    unsafe {
        let exists: bool = msg_send![&PREVIEW_PANEL, sharedPreviewPanelExists];
        exists && msg_send![&panel(), isVisible]
    }
}

/// What the Quick Look panel shows: its files and the one shown (for checks).
pub(crate) fn quick_look_state() -> (Vec<PathBuf>, Option<usize>) {
    let files = SOURCE.with_borrow(|s| s.as_ref().map(|s| s.ivars().borrow().iter().filter_map(|u| u.path()).map(|p| PathBuf::from(p.to_string())).collect()).unwrap_or_default());
    if !is_quick_look_open() {
        return (files, None);
    }
    // SAFETY: as in `quick_look`.
    let index: NSInteger = unsafe { msg_send![&panel(), currentPreviewItemIndex] };
    (files, usize::try_from(index).ok())
}

// ---- thumbnails ----

thread_local! {
    pub(crate) static THUMBNAILS: Cell<usize> = const { Cell::new(0) };
}

/// A thumbnail as a Core Graphics image, sent from Quick Look's queue.
struct Picture(objc2_core_foundation::CFRetained<CGImage>);
// SAFETY: CGImage is immutable and documented as safe to use from any thread.
unsafe impl Send for Picture {}

/// Asks Quick Look for a thumbnail of `path` at `size` points (`scale`
/// pixels per point), waiting up to 10 seconds; on a worker thread.
fn generate(path: PathBuf, size: (f64, f64), scale: f64) -> Option<Picture> {
    let (tx, rx) = std::sync::mpsc::channel::<Option<Picture>>();
    let block = RcBlock::new(move |rep: *mut AnyObject, _error: *mut NSError| {
        // SAFETY: a QLThumbnailRepresentation or nil; its CGImage lives as
        // long as it does, so it's retained before the block returns.
        let picture = unsafe { rep.as_ref() }.and_then(|rep| {
            let image: *mut CGImage = unsafe { msg_send![rep, CGImage] };
            std::ptr::NonNull::new(image).map(|i| Picture(unsafe { objc2_core_foundation::CFRetained::retain(i) }))
        });
        let _ = tx.send(picture);
    });
    // SAFETY: QuickLookThumbnailing's documented API; it's thread-safe.
    unsafe {
        let request: Retained<AnyObject> = msg_send![msg_send![&REQUEST, alloc], initWithFileAtURL: &*file_url(&path), size: NSSize::new(size.0, size.1), scale: scale, representationTypes: usize::MAX];
        let generator: Retained<AnyObject> = msg_send![&GENERATOR, sharedGenerator];
        let _: () = msg_send![&generator, generateBestRepresentationForRequest: &*request, completionHandler: &*block];
    }
    rx.recv_timeout(std::time::Duration::from_secs(10)).ok().flatten()
}

/// A file's thumbnail (see [`thumbnail`]).
pub struct Thumbnail {
    path: Box<dyn Fn() -> Option<PathBuf>>,
    size: (f64, f64),
}

impl Thumbnail {
    /// Its size in points (64 × 64 unless set); the picture keeps its
    /// proportions within it.
    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.size = (width, height);
        self
    }
}

impl View for Thumbnail {
    fn build(self, cx: &mut Cx) -> Node {
        let mtm = cx.mtm;
        let (w, h) = self.size;
        let view = NSImageView::initWithFrame(NSImageView::alloc(mtm), NSRect::new(objc2_foundation::NSPoint::ZERO, NSSize::new(w, h)));
        view.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        let (mut node, _) = Node::leaf(cx, Retained::into_super(Retained::into_super(view.clone())), (false, false), Size { w, h });
        // A newer path's thumbnail wins over an older one still coming.
        let made = Rc::new(Cell::new(0u64));
        let scale = view.window().map_or(2.0, |win| win.backingScaleFactor());
        let path = self.path;
        node.own(Effect::new(move || {
            let p = path();
            untrack(|| {
                let n = made.get() + 1;
                made.set(n);
                let Some(p) = p else {
                    view.setImage(None);
                    objc2_app_kit::NSAccessibility::setAccessibilityLabel(&*view, None);
                    return;
                };
                // The file's icon at once, then its thumbnail when it's made.
                view.setImage(Some(&NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(&p.to_string_lossy()))));
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                objc2_app_kit::NSAccessibility::setAccessibilityLabel(&*view, Some(&NSString::from_str(&name)));
                let (v, made) = (view.clone(), made.clone());
                crate::spawn(
                    move || generate(p, (w, h), scale),
                    move |picture| {
                        let Some(Picture(cg)) = picture.filter(|_| made.get() == n) else { return };
                        // Its own proportions (a page, a wide frame), in points.
                        let size = NSSize::new(CGImage::width(Some(&cg)) as f64 / scale, CGImage::height(Some(&cg)) as f64 / scale);
                        let image = NSImage::initWithCGImage_size(NSImage::alloc(), &cg, size);
                        v.setImage(Some(&image));
                        THUMBNAILS.with(|t| t.set(t.get() + 1));
                    },
                );
            });
        }));
        node
    }
}

/// A file's thumbnail, as Finder and the Open panel draw it: a page of a
/// PDF, a frame of a video, a picture, a document's first page. Its icon
/// shows until the thumbnail is made (on a worker thread); it follows
/// `path()`'s signals, and VoiceOver reads the file's name.
///
/// ```no_run
/// use ferrokit::*;
///
/// let file = Signal::new(Some(std::path::PathBuf::from("/Library/Desktop Pictures")));
/// let picture = thumbnail(move || file.get()).size(96.0, 96.0);
/// # let _ = picture;
/// ```
pub fn thumbnail(path: impl Fn() -> Option<PathBuf> + 'static) -> Thumbnail {
    Thumbnail { path: Box::new(path), size: (64.0, 64.0) }
}

// ---- a preview extension ----

/// What a [`PreviewExtension`] shows for a file: its views, or why not.
type MakePreview = dyn Fn(&std::path::Path) -> Result<crate::view::AnyView, String>;

/// The extension's preview maker and its first size.
type Installed = (Rc<MakePreview>, (f64, f64));

thread_local! {
    static PREVIEW: UiCell<Option<Installed>> = const { UiCell::new(None) };
    /// The previews shown, each with its controller: dropped once Quick
    /// Look lets the controller go.
    static PREVIEWS: UiCell<Vec<(objc2::rc::Weak<PreviewController>, crate::Embedded)>> = const { UiCell::new(Vec::new()) };
}

unsafe extern "C" {
    // Foundation's entry point for an app extension: connects to the host
    // (Finder's Quick Look) and runs the main run loop. Never returns.
    fn NSExtensionMain(argc: std::ffi::c_int, argv: *mut *mut std::ffi::c_char) -> std::ffi::c_int;
    fn class_addProtocol(class: *const AnyClass, protocol: *const objc2::runtime::AnyProtocol) -> objc2::runtime::Bool;
}

define_class!(
    // The extension's principal class (`NSExtensionPrincipalClass`): Quick
    // Look makes one per preview and asks it to prepare the file.
    #[unsafe(super(objc2_app_kit::NSViewController, objc2_app_kit::NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "FerrokitPreviewController"]
    pub(crate) struct PreviewController;

    impl PreviewController {
        // No nib: a plain view, which the preview fills.
        #[unsafe(method(loadView))]
        fn load_view(&self) {
            crate::failure::guard("a Quick Look preview (load_view)", (), || {
                let mtm = self.mtm();
                let size = PREVIEW.with_borrow(|p| p.as_ref().map_or((800.0, 600.0), |(_, s)| *s));
                let view = objc2_app_kit::NSView::initWithFrame(objc2_app_kit::NSView::alloc(mtm), objc2_foundation::NSRect::new(objc2_foundation::NSPoint::ZERO, NSSize::new(size.0, size.1)));
                self.setView(&view);
                self.setPreferredContentSize(NSSize::new(size.0, size.1));
            })
        }

        // QLPreviewingController's (view-based previews).
        #[unsafe(method(preparePreviewOfFileAtURL:completionHandler:))]
        fn prepare(&self, url: &NSURL, handler: &block2::DynBlock<dyn Fn(*mut NSError)>) {
            let outcome = crate::failure::guard("a Quick Look preview", Err("the preview failed".to_string()), || self.show(url));
            match outcome {
                Ok(()) => handler.call((std::ptr::null_mut(),)),
                Err(why) => {
                    let error = preview_error(&why);
                    handler.call((Retained::as_ptr(&error) as *mut NSError,));
                }
            }
        }
    }
);

impl PreviewController {
    fn show(&self, url: &NSURL) -> Result<(), String> {
        let path = url.to_file_path().ok_or("not a file")?;
        let make = PREVIEW.with_borrow(|p| p.as_ref().map(|(m, _)| m.clone())).ok_or("no preview set up (PreviewExtension::run)")?;
        let view = make(&path)?;
        let embedded = crate::embed(view);
        let content = self.view();
        let root = embedded.ns_view();
        root.setFrame(content.bounds());
        root.setAutoresizingMask(objc2_app_kit::NSAutoresizingMaskOptions::ViewWidthSizable | objc2_app_kit::NSAutoresizingMaskOptions::ViewHeightSizable);
        content.addSubview(&root);
        PREVIEWS.with_borrow_mut(|p| {
            // Quick Look keeps one controller per file shown; those it let
            // go take their views with them.
            p.retain(|(c, _)| c.load().is_some());
            p.push((objc2::rc::Weak::from(self), embedded));
        });
        Ok(())
    }
}

fn preview_error(why: &str) -> Retained<NSError> {
    // SAFETY: Foundation's user-info key, with a string.
    let key = unsafe { objc2_foundation::NSLocalizedDescriptionKey };
    let info = objc2_foundation::NSDictionary::from_retained_objects(&[key], &[Retained::into_super(Retained::into_super(NSString::from_str(why)))]);
    // SAFETY: a domain string and a dictionary of string keys.
    unsafe { NSError::errorWithDomain_code_userInfo(&NSString::from_str("Ferrokit"), 1, Some(&info)) }
}

/// A Quick Look preview extension: what Finder shows when the user presses
/// Space on a file of the kinds it declares, in views of your own.
///
/// The extension is a binary of its own in the app's package, declared
/// under `[[package.metadata.ferrokit.extensions]]` (`kind =
/// "quick-look-preview"`, the `bin`, and the `content-types` it previews);
/// `cargo ferrokit bundle` builds it into the app's `Contents/PlugIns` as
/// an `.appex`, sandboxed and signed with the app. Its `main` only runs
/// the extension (this is the whole of it):
///
/// ```no_run
/// use ferrokit::*;
///
/// PreviewExtension::new(|path| {
///     let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
///     Ok(vstack((text(format!("{size} bytes")).font(Font::title()), spacer())).padding(20.0))
/// })
/// .size(640.0, 480.0)
/// .run()
/// ```
///
/// Quick Look runs it in its own sandbox, with read access to the file
/// shown (open it read-only), and calls `make` on the main thread for each
/// preview: return quickly. An `Err` (or a panic) leaves the file to Quick
/// Look's plain preview.
pub struct PreviewExtension {
    make: Rc<MakePreview>,
    size: (f64, f64),
}

impl PreviewExtension {
    /// The extension, showing `make`'s views for each file.
    pub fn new<V: View>(make: impl Fn(&std::path::Path) -> Result<V, String> + 'static) -> Self {
        PreviewExtension { make: Rc::new(move |path: &std::path::Path| make(path).map(crate::view::AnyView::new)), size: (800.0, 600.0) }
    }

    /// The extension's translations, as [`App::translations`](crate::App::translations)
    /// gives an app its own (the extension runs without an `App`).
    pub fn translations(self, tables: &[(&str, &str)]) -> Self {
        crate::l10n::add_translations(tables);
        self
    }

    /// The preview's size in points when Quick Look first shows it
    /// (800 × 600 unless set); the user can resize it.
    pub fn size(mut self, width: f64, height: f64) -> Self {
        self.size = (width, height);
        self
    }

    fn install(self) -> &'static AnyClass {
        PREVIEW.with_borrow_mut(|p| *p = Some((self.make, self.size)));
        let class = <PreviewController as objc2::ClassType>::class();
        // Quick Look looks for the protocol (from QuickLookUI, linked above).
        if let Some(protocol) = objc2::runtime::AnyProtocol::get(c"QLPreviewingController") {
            // SAFETY: the class implements the protocol's one method.
            unsafe { class_addProtocol(class, protocol) };
        }
        class
    }

    /// Runs this program as the extension (from its `main`): never returns.
    pub fn run(self) -> ! {
        self.install();
        let args: Vec<std::ffi::CString> = std::env::args_os().filter_map(|a| std::ffi::CString::new(a.into_encoded_bytes()).ok()).collect();
        let mut argv: Vec<*mut std::ffi::c_char> = args.iter().map(|a| a.as_ptr().cast_mut()).collect();
        argv.push(std::ptr::null_mut());
        // SAFETY: argv is a null-terminated array of C strings that live
        // for the call, which doesn't return.
        let code = unsafe { NSExtensionMain(args.len() as std::ffi::c_int, argv.as_mut_ptr()) };
        std::process::exit(code)
    }

    /// Does what Quick Look does with `path`, in this process: makes the
    /// extension's controller (as the principal class) and asks it to
    /// prepare the preview. The controller (its `view()` holds the
    /// preview), or the error Quick Look would get. For checks; the
    /// extension made this way serves later calls too.
    pub fn prepare(self, path: &std::path::Path) -> Result<Retained<objc2_app_kit::NSViewController>, String> {
        let class = self.install();
        MainThreadMarker::new().ok_or("not on the main thread")?;
        // SAFETY: the class is an NSViewController subclass; `new` inits it.
        let controller: Retained<objc2_app_kit::NSViewController> = unsafe { msg_send![class, new] };
        let outcome: Rc<RefCell<Option<Result<(), String>>>> = Rc::new(RefCell::new(None));
        let o = outcome.clone();
        let handler = RcBlock::new(move |error: *mut NSError| {
            // SAFETY: nil, or an NSError the controller made.
            let error = unsafe { error.as_ref() };
            *o.borrow_mut() = Some(error.map_or(Ok(()), |e| Err(e.localizedDescription().to_string())));
        });
        // Loads the view first, as Quick Look does before preparing.
        let _ = controller.view();
        let () = unsafe { msg_send![&*controller, preparePreviewOfFileAtURL: &*file_url(path), completionHandler: &*handler] };
        let result = outcome.borrow_mut().take().unwrap_or_else(|| Err("the controller didn't answer".into()));
        result.map(|()| controller)
    }
}

impl std::fmt::Debug for PreviewExtension {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreviewExtension").field("size", &self.size).finish_non_exhaustive()
    }
}
