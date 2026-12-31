//! G1 exit check: a plain-text document app. New, Open…, Open Recent,
//! Save, Save As… and Revert to Saved; the edited dot; a save prompt when
//! closing or quitting with changes. Each window is one file.
//! `cargo run --release -p ferrokit --example notes`; `CHECK=all` runs its
//! self-checks.

use ferrokit::*;

fn text_document() -> DocumentType<String> {
    DocumentType::new(&["txt", "md"], String::new, |doc: &Document<String>| {
        let model = TextModel::new(&doc.content().get_untracked());
        let words = *doc.content();
        vstack((
            text_editor(&model).bind(doc.content()).accessibility_label("Text"),
            text(move || format!("{} words", words.with(|t| t.split_whitespace().count()))).padding(6.0),
        ))
    })
    .read(|path| std::fs::read_to_string(path))
    .write(|text, path| std::fs::write(path, text))
    .size(600.0, 420.0)
}

fn main() {
    let check = std::env::var("CHECK").unwrap_or_default();
    let checks = check == "all";
    App::new("Notes")
        .documents(text_document())
        .on_launch(move || {
            if checks {
                self_checks::run();
            } else if check == "opened" {
                // Launched with files (from the Finder or `open`): report the
                // windows once they're open, then quit.
                spawn(|| std::thread::sleep(std::time::Duration::from_millis(1500)), |()| {
                    let titles: Vec<String> = windows().iter().filter(|w| w.ns().isVisible()).map(|w| w.title().to_string()).collect();
                    eprintln!("[opened] {titles:?}");
                    for w in windows().iter().filter(|w| w.ns().isVisible()) {
                        let f = w.ns().frame();
                        eprintln!("[frame] {} {:.0},{:.0} {:.0}x{:.0}", w.title(), f.origin.x, f.origin.y, f.size.width, f.size.height);
                    }
                    std::process::exit(0);
                });
            }
        })
        .run();
}

// ---- self-checks (not part of the app code count) ----

mod self_checks {
    use std::cell::Cell;
    use std::path::{Path, PathBuf};

    use ferrokit::testing::{ax_audit, menu_key};
    use ferrokit::*;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSApplication, NSButton, NSTextView, NSView};
    use objc2_foundation::NSString;

    thread_local! {
        static FAILED: Cell<u32> = const { Cell::new(0) };
    }

    fn check(name: &str, pass: bool, note: String) {
        eprintln!("[check] {name} {} {note}", if pass { "PASS" } else { "FAIL" });
        if !pass {
            FAILED.with(|f| f.set(f.get() + 1));
        }
    }

    fn views(v: &NSView, out: &mut Vec<Retained<NSView>>) {
        for s in v.subviews().iter() {
            out.push(s.clone());
            views(&s, out);
        }
    }

    fn text_view(w: &objc2_app_kit::NSWindow) -> Retained<NSTextView> {
        let mut all = Vec::new();
        views(&w.contentView().unwrap(), &mut all);
        all.into_iter().find_map(|v| v.downcast::<NSTextView>().ok()).unwrap()
    }

    /// Types `text` at the end, as one undoable step.
    fn type_text(w: &objc2_app_kit::NSWindow, text: &str) {
        let tv = text_view(w);
        let um = tv.undoManager().unwrap();
        um.setGroupsByEvent(false);
        um.beginUndoGrouping();
        let end = tv.string().length();
        unsafe { objc2::msg_send![&*tv, insertText: &*NSString::from_str(text), replacementRange: objc2_foundation::NSRange::new(end, 0)] }
        um.endUndoGrouping();
    }

    /// The sheet's button titles, sorted (the views' order isn't the order
    /// they were added in).
    fn sheet_titles(w: &objc2_app_kit::NSWindow) -> Vec<String> {
        let mut t: Vec<String> = sheet_buttons(w).iter().map(|b| b.title().to_string()).collect();
        t.sort();
        t
    }

    fn sheet_buttons(w: &objc2_app_kit::NSWindow) -> Vec<Retained<NSButton>> {
        let Some(sheet) = w.attachedSheet() else { return Vec::new() };
        let mut all = Vec::new();
        views(&sheet.contentView().unwrap(), &mut all);
        all.into_iter().filter_map(|v| v.downcast::<NSButton>().ok()).filter(|b| !b.title().to_string().is_empty()).collect()
    }

    fn press(w: &objc2_app_kit::NSWindow, title: &str) -> bool {
        match sheet_buttons(w).into_iter().find(|b| b.title().to_string() == title) {
            Some(b) => {
                unsafe { b.performClick(None) };
                true
            }
            None => false,
        }
    }

    fn titles() -> Vec<String> {
        windows().iter().map(|w| w.title().to_string()).collect()
    }

    fn find(title: &str) -> Option<WindowRef> {
        windows().into_iter().find(|w| w.title() == title)
    }

    /// Runs `f` after the run loop has handled pending work (model events,
    /// teardown, sheet completions).
    fn then(f: impl FnOnce() + 'static) {
        spawn(|| std::thread::sleep(std::time::Duration::from_millis(150)), move |()| f());
    }

    fn read(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap_or_default()
    }

    pub fn run() {
        let dir = std::env::temp_dir().join(format!("ferrokit-notes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let w1 = windows()[0].clone();
        check(
            "untitled-at-launch",
            titles() == ["Untitled"] && !document_edited(&w1),
            format!("windows {:?}; edited {}", titles(), document_edited(&w1)),
        );
        let menu = menu_titles();
        check(
            "file-menu",
            // AppKit adds Close All (the ⌥ alternate) after Close.
            menu == ["New", "Open…", "Open Recent", "", "Close", "Close All", "Save", "Save As…", "Revert to Saved"].map(String::from),
            format!("{menu:?}"),
        );
        let fired = menu_key("n", &[ferrokit::Modifier::Command]);
        check("new-document", fired && titles() == ["Untitled", "Untitled 2"], format!("⌘N → {:?}", titles()));
        let problems = ax_audit(&w1);
        check("accessibility-audit", problems.is_empty(), format!("{problems:?}"));

        type_text(w1.ns(), "Hello there");
        then(move || {
            let edited = document_edited(&w1) && w1.ns().isDocumentEdited();
            text_view(w1.ns()).undoManager().unwrap().undo();
            then(move || {
                let back = !document_edited(&w1) && !w1.ns().isDocumentEdited() && text_view(w1.ns()).string().length() == 0;
                check("edited-and-undo", edited && back, format!("typing marks it edited (and the dot): {edited}; undoing back to the saved text clears both: {back}"));
                save_checks(w1, dir);
            });
        });
    }

    fn menu_titles() -> Vec<String> {
        let app = NSApplication::sharedApplication(objc2::MainThreadMarker::new().unwrap());
        let file = app.mainMenu().unwrap().itemWithTitle(&NSString::from_str("File")).unwrap().submenu().unwrap();
        (0..file.numberOfItems()).map(|i| file.itemAtIndex(i).unwrap().title().to_string()).collect()
    }

    fn save_checks(w1: WindowRef, dir: PathBuf) {
        let a = dir.join("a.txt");
        type_text(w1.ns(), "First draft");
        then(move || {
            let saved = save_document_as(&w1, &a).is_ok();
            then(move || {
                let url = w1.ns().representedURL().and_then(|u| u.path()).map(|p| p.to_string());
                check(
                    "save-as",
                    saved && read(&a) == "First draft" && w1.title() == "a.txt" && !document_edited(&w1) && url.is_some_and(|u| u.ends_with("a.txt")),
                    format!("file {:?}; title {:?}; edited {}; proxy icon for a.txt: {}", read(&a), w1.title(), document_edited(&w1), w1.ns().representedURL().is_some()),
                );
                type_text(w1.ns(), ", revised");
                then(move || {
                    let edited = document_edited(&w1);
                    let ok = save_document(&w1).is_ok();
                    check("save", edited && ok && read(&a) == "First draft, revised" && !document_edited(&w1), format!("edited {edited} → saved: file {:?}", read(&a)));
                    type_text(w1.ns(), " THROW AWAY");
                    then(move || {
                        let ok = revert_document(&w1).is_ok();
                        then(move || {
                            let text = text_view(w1.ns()).string().to_string();
                            check("revert", ok && text == "First draft, revised" && !document_edited(&w1), format!("after revert the editor shows {text:?}; edited {}", document_edited(&w1)));
                            open_checks(w1, dir, a);
                        });
                    });
                });
            });
        });
    }

    fn open_checks(w1: WindowRef, dir: PathBuf, a: PathBuf) {
        let before = windows().len();
        let again = open_document(&a).map(|w| w == w1).unwrap_or(false);
        check("open-already-open", again && windows().len() == before, format!("opening a.txt again brings its window: {again}; windows {} → {}", before, windows().len()));
        let b = dir.join("b.md");
        std::fs::write(&b, "# Notes\nfrom elsewhere").unwrap();
        let opened = open_document(&b);
        let shows = opened.as_ref().map(|w| text_view(w.ns()).string().to_string()).unwrap_or_default();
        check("open-file", opened.is_ok() && shows == "# Notes\nfrom elsewhere" && find("b.md").is_some(), format!("b.md opens in a window showing {shows:?}"));
        let bad = dir.join("binary.txt");
        std::fs::write(&bad, [0xff, 0xfe, 0x00, 0x80]).unwrap();
        let err = open_document(&bad).err().map(|e| e.to_string());
        check("open-unreadable", err.is_some() && find("binary.txt").is_none(), format!("not UTF-8 → {err:?}, no window"));

        // Open Recent: rebuilt when the menu opens.
        let recent = recent_documents();
        let app = NSApplication::sharedApplication(objc2::MainThreadMarker::new().unwrap());
        let file = app.mainMenu().unwrap().itemWithTitle(&NSString::from_str("File")).unwrap().submenu().unwrap();
        let sub = file.itemWithTitle(&NSString::from_str("Open Recent")).unwrap().submenu().unwrap();
        if let Some(d) = sub.delegate() {
            let () = unsafe { objc2::msg_send![&*d, menuNeedsUpdate: &*sub] };
        }
        let items: Vec<String> = (0..sub.numberOfItems()).map(|i| sub.itemAtIndex(i).unwrap().title().to_string()).collect();
        let canon = |p: &Path| p.canonicalize().unwrap();
        check(
            "open-recent",
            recent.first() == Some(&canon(&b)) && recent.get(1) == Some(&canon(&a)) && items.starts_with(&["b.md".to_string(), "a.txt".to_string()]) && items.last().map(String::as_str) == Some("Clear Menu"),
            format!("recents {:?}; menu {items:?}", recent.iter().take(2).map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>()),
        );
        // An app's own list: one file left out, the order kept, then put back.
        ferrokit::set_recent_documents(&[a.clone(), dir.join("gone.txt")]);
        let set = recent_documents();
        ferrokit::set_recent_documents(&recent);
        let back = recent_documents();
        check("set-recent", set == vec![canon(&a)] && back == recent, format!("set to a.txt and a missing file → {set:?}; put back: {}", back == recent));
        // A folder the user chose, kept for later launches (sandboxed: a
        // security-scoped bookmark, resolved and reached again).
        ferrokit::remember_access(&dir);
        let kept = ferrokit::regain_access(&dir);
        let sandboxed = std::env::var_os("APP_SANDBOX_CONTAINER_ID").is_some();
        let never = ferrokit::regain_access(&dir.join("never-chosen"));
        check("folder-access", kept && never != sandboxed, format!("sandboxed {sandboxed}: kept folder reached {kept}; a folder never kept reached {never}"));
        // The same file by another path is the same document.
        let link = dir.join("link.txt");
        let linked = std::os::unix::fs::symlink(&a, &link).is_ok();
        let count = windows().len();
        let same = open_document(&link).map(|w| w == w1).unwrap_or(false);
        check("open-through-a-link", linked && same && windows().len() == count, format!("a link to a.txt brings its window: {same}; windows {count} → {}", windows().len()));
        changed_outside_check(w1, a);
    }

    /// A file another app has changed isn't replaced without a question.
    fn changed_outside_check(w1: WindowRef, a: PathBuf) {
        w1.ns().makeKeyAndOrderFront(None);
        std::fs::write(&a, "theirs, by another app").unwrap();
        type_text(w1.ns(), " mine");
        let save = || {
            let app = NSApplication::sharedApplication(objc2::MainThreadMarker::new().unwrap());
            let file = app.mainMenu().unwrap().itemWithTitle(&NSString::from_str("File")).unwrap().submenu().unwrap();
            let item = (0..file.numberOfItems()).find(|i| file.itemAtIndex(*i).unwrap().title().to_string().starts_with("Save") && !file.itemAtIndex(*i).unwrap().title().to_string().starts_with("Save As"));
            file.performActionForItemAtIndex(item.unwrap());
        };
        then(move || {
            save();
            then(move || {
                let buttons = sheet_titles(w1.ns());
                let cancelled = press(w1.ns(), "Cancel");
                then(move || {
                    let kept = read(&a) == "theirs, by another app" && document_edited(&w1);
                    save();
                    then(move || {
                        let anyway = press(w1.ns(), "Save Anyway");
                        then(move || {
                            let ours = read(&a);
                            check(
                                "save-over-another-apps-change",
                                buttons == ["Cancel", "Save Anyway"] && cancelled && kept && anyway && ours == "First draft, revised mine",
                                format!("a sheet with {buttons:?}; Cancel leaves their file: {kept}; Save Anyway writes {ours:?}"),
                            );
                            // As the next checks expect it.
                            std::fs::write(&a, "First draft, revised").unwrap();
                            let _ = revert_document(&w1);
                            then(move || close_checks(w1, a));
                        });
                    });
                });
            });
        });
    }

    fn close_checks(w1: WindowRef, a: PathBuf) {
        let wb = find("b.md").unwrap();
        type_text(wb.ns(), "\nmore");
        then(move || {
            wb.ns().performClose(None);
            let buttons = sheet_titles(wb.ns());
            let cancelled = press(wb.ns(), "Cancel");
            then(move || {
                let still = find("b.md").is_some() && document_edited(&wb);
                check(
                    "close-asks-cancel",
                    buttons == ["Cancel", "Don't Save", "Save"] && cancelled && still,
                    format!("close with changes → a sheet with {buttons:?}; Cancel keeps it open and edited: {still}"),
                );
                wb.ns().performClose(None);
                let pressed = press(wb.ns(), "Don't Save");
                then(move || {
                    let gone = find("b.md").is_none() && !wb.ns().isVisible();
                    let file = std::fs::read_to_string(wb_path()).unwrap_or_default();
                    check("close-dont-save", pressed && gone && file == "# Notes\nfrom elsewhere", format!("Don't Save closes it: {gone}; the file is unchanged: {:?}", file));
                    type_text(w1.ns(), "!");
                    then(move || {
                        w1.ns().performClose(None);
                        let pressed = press(w1.ns(), "Save");
                        then(move || {
                            let gone = find("a.txt").is_none();
                            check("close-save", pressed && gone && read(&a) == "First draft, revised!", format!("Save writes and closes: file {:?}, closed {gone}", read(&a)));
                            quit_check();
                        });
                    });
                });
            });
        });
    }

    fn wb_path() -> PathBuf {
        std::env::temp_dir().join(format!("ferrokit-notes-{}", std::process::id())).join("b.md")
    }

    /// R6: the documents open at quit come back at the next launch, each
    /// where its window was, when the user keeps windows (System Settings,
    /// "Close windows when quitting an application" off: here a launch
    /// argument, for that run only); otherwise an untitled one starts.
    fn restore_check() {
        let dir = wb_path().parent().unwrap().to_path_buf();
        let (c, d) = (dir.join("c.txt"), dir.join("d.txt"));
        std::fs::write(&c, "see").unwrap();
        std::fs::write(&d, "dee").unwrap();
        let (wc, _) = (open_document(&c).unwrap(), open_document(&d).unwrap());
        // Somewhere it wouldn't open by itself.
        wc.ns().setFrame_display(objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(137.0, 211.0), objc2_foundation::NSSize::new(520.0, 333.0)), true);
        ferrokit::testing::probes::remember_open_documents();
        let launch = |keep: &str| {
            let out = std::process::Command::new(std::env::current_exe().unwrap()).env("CHECK", "opened").args(["-NSQuitAlwaysKeepsWindows", keep]).output();
            // (A crash at exit counts: it once aborted there, unseen.)
            match out {
                Ok(o) => (String::from_utf8_lossy(&o.stderr).to_string(), o.status.success(), format!("{}", o.status)),
                Err(e) => (String::new(), false, e.to_string()),
            }
        };
        let (kept, kept_ok, kept_status) = launch("YES");
        let (closed, closed_ok, closed_status) = launch("NO");
        let titles = |out: &str| out.lines().find_map(|l| l.strip_prefix("[opened] ")).unwrap_or("").to_string();
        let detail = format!("relaunches: {kept_status}, {closed_status}");
        // On GitHub's macOS 15 runner the sandboxed app's copies of itself
        // died before printing anything (the status says how). The same
        // check without the sandbox covers restoration there.
        if std::env::var_os("APP_SANDBOX_CONTAINER_ID").is_some() && kept.is_empty() && closed.is_empty() && !kept_ok && !closed_ok {
            eprintln!("[check] restore-documents SKIP a sandboxed app couldn't relaunch itself here ({detail})");
            return;
        }
        let frame_of_c = kept.lines().find_map(|l| l.strip_prefix("[frame] c.txt ")).unwrap_or("").to_string();
        let reopened = titles(&kept).contains("\"c.txt\"") && titles(&kept).contains("\"d.txt\"") && !titles(&kept).contains("Untitled");
        check(
            "restore-documents",
            reopened && frame_of_c == "137,211 520x333" && titles(&closed) == "[\"Untitled\"]" && kept_ok && closed_ok,
            format!("keeping windows, the next launch opens {} with c.txt at {frame_of_c:?}; not keeping them, {}; both exited cleanly {}; {detail}", titles(&kept), titles(&closed), kept_ok && closed_ok),
        );
    }

    /// Quitting with an edited document asks; Cancel keeps the app running.
    fn quit_check() {
        let w2 = find("Untitled 2").unwrap();
        type_text(w2.ns(), "unsaved");
        then(move || {
            // quit() starts on the next pass; AppKit then waits for the
            // review's answers in a nested run loop, where this runs.
            quit();
            then(move || {
                let buttons = sheet_titles(w2.ns());
                let cancelled = press(w2.ns(), "Cancel");
                then(move || {
                    let alive = find("Untitled 2").is_some() && document_edited(&w2);
                    check(
                        "quit-review-cancel",
                        buttons == ["Cancel", "Don't Save", "Save"] && cancelled && alive,
                        format!("quitting with changes → {buttons:?}; Cancel: still running with the document edited: {alive}"),
                    );
                    restore_check();
                    quit_under_sheet_check(w2);
                });
            });
        });
    }

    /// ⌘Q while a document's "save the changes?" sheet is up (from ⌘W):
    /// AppKit doesn't start a quit under a sheet, so nothing is asked
    /// twice and the app isn't left waiting on one. After Cancel, a quit
    /// asks as usual.
    fn quit_under_sheet_check(w2: WindowRef) {
        w2.ns().performClose(None);
        then(move || {
            quit();
            then(move || {
                let cancelled = press(w2.ns(), "Cancel");
                then(move || {
                    let again = w2.ns().attachedSheet().is_some();
                    if again {
                        press(w2.ns(), "Cancel");
                    }
                    quit();
                    then(move || {
                        let asks = sheet_titles(w2.ns());
                        press(w2.ns(), "Cancel");
                        then(move || {
                            let alive = find("Untitled 2").is_some() && document_edited(&w2);
                            check(
                                "quit-under-sheet",
                                cancelled && !again && asks == ["Cancel", "Don't Save", "Save"] && alive,
                                format!("⌘W then quit, Cancel pressed {cancelled}: asked a second time {again}; a quit afterwards asks {asks:?}; still running with the document edited: {alive}"),
                            );
                            let _ = std::fs::remove_dir_all(wb_path().parent().unwrap());
                            let failed = FAILED.with(Cell::get);
                            eprintln!("[check] done, {failed} failed");
                            std::process::exit(if failed == 0 { 0 } else { 1 });
                        });
                    });
                });
            });
        });
    }
}
