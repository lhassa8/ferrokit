//! Q3: the API review's changes, checked. One name per modifier, taking a
//! value or a closure (`text`, `.color`, `.background`, `.opacity`,
//! `.disabled`, `button`, `menu_item`); `font` and `color` after any
//! modifier; truncating text; minimum sizes; button symbols; accessibility
//! values; a lone `for_each` in a stack. 0.13: tooltips and accessibility
//! labels from closures, fixed values for `progress` and `gauge`,
//! `popover_on` on any view, and model ids chosen by Ferrokit. 0.16:
//! wrapping text (`text(..).wrap()`).
//! `cargo run -p ferrokit --example values`; `CHECK=all` runs the checks.

use ferrokit::*;

#[derive(Clone, PartialEq)]
struct Row {
    id: u32,
    name: String,
}

impl Identifiable for Row {
    type Id = u32;
    fn id(&self) -> u32 {
        self.id
    }
}

#[derive(Clone, Copy)]
struct State {
    count: Signal<i32>,
    playing: Signal<bool>,
    rows: Signal<Vec<Row>>,
    popped: Signal<bool>,
}

fn main() {
    let checks = std::env::var("CHECK").is_ok_and(|v| v == "all");
    let s = State {
        count: Signal::new(0),
        playing: Signal::new(false),
        rows: Signal::new((1..=3).map(|id| Row { id, name: format!("Row {id}") }).collect()),
        popped: Signal::new(false),
    };
    if checks {
        self_checks::STATE.with(|c| c.set(Some(s)));
    }
    let count = s.count;
    let view = vstack((
        // Text: fixed, and computed with a computed colour.
        text("Values").font(Font::title2().weight(Weight::Bold)),
        text(move || format!("Count {}", count.get())).color(move || if count.get() < 0 { Color::Red } else { Color::Primary }).accessibility_label("Count"),
        // A background and an opacity from signals.
        text("Card").padding(10.0).background(move || if count.get() > 0 { Color::Green } else { Color::QuaternaryFill }).opacity(move || if count.get() > 1 { 0.5 } else { 1.0 }).accessibility_label("Card"),
        // Font and colour after another modifier.
        text("Styled after padding").padding(4.0).font(Font::headline()).color(Color::Orange),
        // Truncating text in a narrow row.
        hstack((text("A very long name that cannot fit in this narrow row at all").truncate(), text("end"))).width(160.0).accessibility_label("Narrow row"),
        // Two truncating texts sharing a narrow row; the first keeps its minimum.
        hstack((text("Status: 12,909 rows in orders, sorted by total").truncate().min_width(110.0), text("Another long neighbour that wants the room too").truncate())).width(220.0),
        // A row inside a row: the inner one's fixed label keeps its width,
        // and a padded box keeps its text's minimum.
        vstack((
            hstack((hstack((text("Fixed label").width(90.0), text("Inner text that is far too long for here").truncate())), text("Outer text that is far too long as well").truncate())).width(220.0),
            hstack((text("Boxed: a long text in a padded box").truncate().min_width(100.0).background(Color::QuaternaryFill).padding(4.0), text("Beside the box, also much too long").truncate())).width(200.0),
        )),
        // A minimum width.
        text("Min").min_width(120.0).background(Color::QuaternaryFill),
        // A button whose title and symbol follow a signal, and one disabled.
        hstack((
            button(move || if s.playing.get() { "Pause".to_string() } else { "Play".to_string() }, move || s.playing.set(!s.playing.get()))
                .symbol(move || if s.playing.get() { "pause.fill".to_string() } else { "play.fill".to_string() }),
            button("Never", || {}).disabled(true),
            text("Tap me").padding(6.0).background(Color::QuaternaryFill).on_click(move || count.update(|c| *c += 1)).accessibility_value(move || format!("{} taps", count.get())).accessibility_label(move || format!("Tapper {}", count.get())),
        ))
        .spacing(8.0),
        // A lone for_each.
        vstack(for_each(move || s.rows.get(), |r: Row| text(r.name))),
        // 0.13: a tooltip and a VoiceOver name from closures, fixed values
        // where closures were needed, and `popover_on` on a plain view.
        hstack((
            text("Tip").tooltip(move || format!("Count is {}", count.get())).accessibility_label(move || format!("Tip {}", count.get())),
            progress(Some(0.25)).width(80.0),
            gauge(3.0, 5.0).width(80.0),
            text("Pop").popover_on(Edge::Above, &s.popped, || text("Popped")),
        ))
        .spacing(8.0),
    ))
    .spacing(10.0)
    .alignment(Align::Start)
    .padding(20.0);
    App::new("Values")
        .window(Window::new("Values").size(420.0, 680.0).view(view))
        .menu("Count", vec![menu_item(move || format!("Reset {}", count.get()), move || count.set(0)).disabled(move || count.get() == 0).checked(move || count.get() > 0)])
        .on_launch(move || {
            if checks {
                spawn(|| std::thread::sleep(std::time::Duration::from_millis(400)), |()| self_checks::run());
            }
        })
        .run();
}

mod self_checks {
    use std::cell::Cell;

    use ferrokit::*;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSView, NSWindow};

    use super::State;

    thread_local! {
        pub static STATE: Cell<Option<State>> = const { Cell::new(None) };
    }

    fn views(w: &NSWindow) -> Vec<Retained<NSView>> {
        fn all(v: &NSView, out: &mut Vec<Retained<NSView>>) {
            for s in v.subviews().iter() {
                out.push(s.clone());
                all(&s, out);
            }
        }
        let mut out = Vec::new();
        all(&w.contentView().unwrap(), &mut out);
        out
    }

    fn field(w: &NSWindow, text: &str) -> Option<Retained<objc2_app_kit::NSTextField>> {
        views(w).into_iter().filter_map(|v| v.downcast::<objc2_app_kit::NSTextField>().ok()).find(|f| f.stringValue().to_string().starts_with(text))
    }

    fn surface_behind(w: &NSWindow, v: &NSView) -> Option<Retained<NSView>> {
        let f = v.frame();
        views(w).into_iter().find(|s| s.class().name().to_string_lossy() == "FerrokitSurface" && s.frame().origin.x <= f.origin.x && s.frame().origin.y <= f.origin.y && s.frame().size.width >= f.size.width)
    }

    fn later(ms: u64, f: impl FnOnce() + 'static) {
        spawn(move || std::thread::sleep(std::time::Duration::from_millis(ms)), move |()| f());
    }

    fn check(failed: &Cell<u32>, name: &str, pass: bool, note: String) {
        eprintln!("[check] {name} {} {note}", if pass { "PASS" } else { "FAIL" });
        failed.set(failed.get() + u32::from(!pass));
    }

    pub fn run() {
        let w = windows().into_iter().find(|w| w.title() == "Values").unwrap();
        let s = STATE.with(Cell::get).unwrap();
        let failed = std::rc::Rc::new(Cell::new(0));
        let f = failed.clone();
        let c = move |n: &str, p: bool, note: String| check(&f, n, p, note);
        let c = std::rc::Rc::new(c);
        // Before.
        let count = field(w.ns(), "Count").unwrap();
        let card = field(w.ns(), "Card").unwrap();
        let card_bg = surface_behind(w.ns(), &card).and_then(|v| v.layer()).and_then(|l| l.backgroundColor()).map(|c| objc2_core_graphics::CGColor::alpha(Some(&c)));
        c("text-fixed-and-computed", count.stringValue().to_string() == "Count 0" && field(w.ns(), "Values").is_some(), format!("{:?}", count.stringValue()));
        let styled = field(w.ns(), "Styled after padding").unwrap();
        let font = styled.font().map(|f| (f.pointSize(), f.fontDescriptor().symbolicTraits().contains(objc2_app_kit::NSFontDescriptorSymbolicTraits::TraitBold)));
        let color = styled.textColor().and_then(|c| Color::from_ns(&c));
        c("font-and-color-after-modifier", font.is_some_and(|(_, bold)| bold) && color == Some(Color::Orange), format!("font {font:?}, colour {color:?}"));
        let long = field(w.ns(), "A very long name").unwrap();
        let end = field(w.ns(), "end").unwrap();
        let fits = long.frame().size.width + end.frame().size.width <= 161.0 && long.lineBreakMode() == objc2_app_kit::NSLineBreakMode::ByTruncatingTail;
        c("truncate", fits, format!("long {:.0} + end {:.0} in 160", long.frame().size.width, end.frame().size.width));
        let status = field(w.ns(), "Status: 12,909").unwrap().frame().size.width;
        let other = field(w.ns(), "Another long neighbour").unwrap().frame().size.width;
        c("truncate-min-width", (110.0..=111.0).contains(&status) && other > 50.0 && status + other <= 221.0, format!("status {status:.0} (minimum 110), neighbour {other:.0}, in 220"));
        let (label, inner, outer) = (field(w.ns(), "Fixed label").unwrap().frame(), field(w.ns(), "Inner text").unwrap().frame(), field(w.ns(), "Outer text").unwrap().frame());
        let boxed = field(w.ns(), "Boxed:").unwrap().frame().size.width;
        c(
            "truncate-nested-floors",
            (label.size.width - 90.0).abs() < 1.0 && inner.origin.x >= label.origin.x + 89.0 && outer.origin.x >= inner.origin.x + inner.size.width - 0.5 && outer.size.width > 20.0 && (100.0..=101.0).contains(&boxed),
            format!("label {:.0} wide; inner at {:.0}, {:.0} wide; outer at {:.0}, {:.0} wide; the boxed text {boxed:.0} (minimum 100)", label.size.width, inner.origin.x, inner.size.width, outer.origin.x, outer.size.width),
        );
        let min = field(w.ns(), "Min").unwrap();
        let min_bg = surface_behind(w.ns(), &min).map(|v| v.frame().size.width);
        c("min-width", min_bg.is_some_and(|wd| wd >= 119.5), format!("{min_bg:?}"));
        let tip = field(w.ns(), "Tip").unwrap();
        let tip_now = |tip: &objc2_app_kit::NSTextField| {
            let shown = tip.toolTip().map(|t| t.to_string());
            let named = objc2_app_kit::NSAccessibility::accessibilityLabel(tip).map(|l| l.to_string());
            (shown, named)
        };
        let before = tip_now(&tip);
        c("tooltip-and-label-from-closures", before == (Some("Count is 0".into()), Some("Tip 0".into())), format!("{before:?}"));
        let bar = views(w.ns()).into_iter().find_map(|v| v.downcast::<objc2_app_kit::NSProgressIndicator>().ok()).map(|b| b.doubleValue());
        let level = views(w.ns()).into_iter().find_map(|v| v.downcast::<objc2_app_kit::NSLevelIndicator>().ok()).map(|g| g.doubleValue());
        c("progress-and-gauge-fixed", bar == Some(0.25) && level == Some(3.0), format!("progress {bar:?}, gauge {level:?}"));
        let (a, b) = (TableModel::<String>::new(Vec::new()), TextModel::new(""));
        let (ia, ib) = (format!("{a:?}"), format!("{b:?}"));
        c("model-ids-chosen", ia != ib && !ia.contains("ViewId(1)") && !ib.contains("ViewId(1)"), format!("{ia}, {ib}"));
        // A window handle: the same window compares equal however it was
        // reached; title and size read and set; closed, it's no longer open.
        let other = open(Window::new("Handle").size(300.0, 200.0).view(text("A second window")));
        let listed = windows().into_iter().find(|x| x.title() == "Handle");
        other.set_title("Handle 2");
        let size0 = other.size();
        other.set_size(320.0, 180.0);
        let size1 = other.size();
        let distinct: std::collections::HashSet<WindowRef> = [w.clone(), other.clone(), WindowRef::from_ns(other.ns())].into_iter().collect();
        let debug = format!("{other:?}");
        let open_before = other.is_open();
        other.close();
        let closed = !other.is_open() && !windows().contains(&other) && w.is_open();
        w.bring_to_front();
        c(
            "window-handle",
            listed.as_ref() == Some(&other) && other.title() == "Handle 2" && size0 == (300.0, 200.0) && size1 == (320.0, 180.0) && distinct.len() == 2 && debug.contains("Handle 2") && open_before && closed,
            format!("listed {}; size {size0:?} → {size1:?}; {} distinct of 3 handles; {debug}; open {open_before}, after close: {closed}", listed.is_some(), distinct.len()),
        );
        s.popped.set(true);
        let rows = (1..=3).all(|i| field(w.ns(), &format!("Row {i}")).is_some());
        c("lone-for-each", rows, "three rows from vstack(for_each(..))".into());
        let buttons: Vec<Retained<objc2_app_kit::NSButton>> = views(w.ns()).into_iter().filter_map(|v| v.downcast::<objc2_app_kit::NSButton>().ok()).collect();
        let play = buttons.iter().find(|b| b.title().to_string() == "Play").cloned();
        let never = buttons.iter().find(|b| b.title().to_string() == "Never").cloned();
        c("button-disabled-fixed", never.as_ref().is_some_and(|b| !b.isEnabled()), String::new());
        let had_image = play.as_ref().is_some_and(|b| b.image().is_some());
        // Change the signals: everything follows.
        s.count.set(2);
        s.playing.set(true);
        let c2 = c.clone();
        let failed2 = failed.clone();
        later(300, move || {
            let red = count.textColor().and_then(|c| Color::from_ns(&c));
            let after = tip_now(&tip);
            c2("tooltip-and-label-follow", after == (Some("Count is 2".into()), Some("Tip 2".into())), format!("{after:?}"));
            let popped = field(w.ns(), "Popped").is_some() || objc2_app_kit::NSApplication::sharedApplication(objc2::MainThreadMarker::new().unwrap()).windows().iter().any(|win| win.contentView().is_some_and(|v| {
                fn has(v: &NSView) -> bool {
                    v.downcast_ref::<objc2_app_kit::NSTextField>().is_some_and(|f| f.stringValue().to_string() == "Popped") || v.subviews().iter().any(|s| has(&s))
                }
                has(&v)
            }));
            c2("popover-on-any-view", popped, String::new());
            c2("text-follows", count.stringValue().to_string() == "Count 2" && red == Some(Color::Primary), format!("{:?}, {red:?}", count.stringValue()));
            let bg = surface_behind(w.ns(), &card).and_then(|v| v.layer()).and_then(|l| l.backgroundColor()).map(|c| objc2_core_graphics::CGColor::alpha(Some(&c)));
            let faded = card.alphaValue();
            c2("background-and-opacity-follow", bg.is_some() && bg != card_bg && (faded - 0.5).abs() < 0.01, format!("background alpha {card_bg:?} → {bg:?}; opacity {faded}"));
            let titled = play.as_ref().map(|b| b.title().to_string());
            c2("button-title-and-symbol", had_image && titled.as_deref() == Some("Pause") && play.as_ref().is_some_and(|b| b.image().is_some()), format!("{titled:?}"));
            // The menu item's title, check and enabled state, as the menu opens.
            let app = objc2_app_kit::NSApplication::sharedApplication(objc2::MainThreadMarker::new().unwrap());
            let menu = app.mainMenu().unwrap().itemWithTitle(&objc2_foundation::NSString::from_str("Count")).unwrap().submenu().unwrap();
            menu.update();
            let item = menu.itemAtIndex(0).unwrap();
            c2(
                "menu-item-values",
                item.title().to_string() == "Reset 2" && item.isEnabled() && item.state() == objc2_app_kit::NSControlStateValueOn,
                format!("{:?}, enabled {}, state {}", item.title(), item.isEnabled(), item.state()),
            );
            // The clickable view's accessibility value.
            let tap = views(w.ns()).into_iter().find(|v| v.class().name().to_string_lossy() == "FerrokitInteraction");
            let value = tap.as_ref().and_then(|v| objc2_app_kit::NSAccessibility::accessibilityValue(&**v)).map(|v| unsafe { objc2::msg_send![&*v, description] }).map(|d: Retained<objc2_foundation::NSString>| d.to_string());
            c2("accessibility-value", value.as_deref() == Some("2 taps"), format!("{value:?}"));
            let named = tap.as_ref().and_then(|v| objc2_app_kit::NSAccessibility::accessibilityLabel(&**v)).map(|l| l.to_string());
            c2("clickable-label-follows", named.as_deref() == Some("Tapper 2"), format!("{named:?}"));
            wrap_checks(c2.clone(), failed2.clone());
        });
    }

    /// Records a check: its name, whether it passed, and what it saw.
    type Check = std::rc::Rc<dyn Fn(&str, bool, String)>;

    /// Every text field in any of the app's windows (popovers included).
    fn any_field(text: &str) -> Option<Retained<objc2_app_kit::NSTextField>> {
        let app = objc2_app_kit::NSApplication::sharedApplication(objc2::MainThreadMarker::new().unwrap());
        fn all(v: &NSView, out: &mut Vec<Retained<NSView>>) {
            for s in v.subviews().iter() {
                out.push(s.clone());
                all(&s, out);
            }
        }
        app.windows().iter().find_map(|win| {
            let mut out = Vec::new();
            let content: Retained<NSView> = win.contentView()?;
            all(&content, &mut out);
            out.into_iter().filter_map(|v| v.downcast::<objc2_app_kit::NSTextField>().ok()).find(|f| f.stringValue().to_string().starts_with(text))
        })
    }

    /// `text(..).wrap()`: wrapping text in a column, in a row beside a
    /// label, in a scroll view and in a popover, as tall as its lines need at
    /// the width it's given; narrower or wider, or with new text, the views
    /// below follow.
    fn wrap_checks(c: Check, failed: std::rc::Rc<Cell<u32>>) {
        const PARA: &str = "Wrapping text: a paragraph long enough to need several lines in a window three hundred points wide.";
        let words = Signal::new(PARA.to_string());
        let popped = Signal::new(false);
        let win = open(Window::new("Wrap").size(300.0, 460.0).view(
            vstack((
                text(move || words.get()).wrap(),
                text("Below the paragraph"),
                hstack((text("Key:"), text("Beside a key, this text wraps in the room the row leaves it.").wrap())).alignment(Align::Start).spacing(8.0),
                scroll(vstack(text("In a scroll view, wrapping text makes the document as tall as all of its lines need, so none of them is cut off.").wrap()).padding(4.0)).height(50.0),
                text("Pop").popover_on(Edge::Below, &popped, || vstack(text("In a popover of a fixed width, wrapping text sets its height.").wrap()).width(160.0).padding(8.0)),
            ))
            .spacing(8.0)
            .padding(16.0),
        ));
        later(300, move || {
            let w = win.ns();
            let line = field(w, "Key:").unwrap().frame().size.height;
            let para = field(w, "Wrapping text").unwrap().frame();
            let below = field(w, "Below the paragraph").unwrap().frame();
            c(
                "wrap-column",
                para.size.width <= 268.5 && para.size.height >= 2.5 * line && below.origin.y >= para.origin.y + para.size.height,
                format!("{:.0} × {:.0} in 268 (a line is {line:.0}); the next view at {:.0}, the paragraph ends at {:.0}", para.size.width, para.size.height, below.origin.y, para.origin.y + para.size.height),
            );
            let (key, beside) = (field(w, "Key:").unwrap().frame(), field(w, "Beside a key").unwrap().frame());
            c(
                "wrap-row",
                beside.origin.x >= key.origin.x + key.size.width + 7.5 && beside.origin.x + beside.size.width <= 284.5 && beside.size.height >= 1.5 * line,
                format!("key ends at {:.0}; the text at {:.0}, {:.0} × {:.0}", key.origin.x + key.size.width, beside.origin.x, beside.size.width, beside.size.height),
            );
            let scrolled = field(w, "In a scroll view").unwrap();
            // SAFETY: reading a view's superview on the main thread.
            let doc = unsafe { scrolled.superview() }.map(|d| d.frame().size.height).unwrap_or(0.0);
            let bottom = scrolled.frame().origin.y + scrolled.frame().size.height;
            c("wrap-scroll", scrolled.frame().size.height >= 1.5 * line && doc >= bottom, format!("text {:.0} tall, ends at {bottom:.0}; document {doc:.0} tall", scrolled.frame().size.height));
            popped.set(true);
            later(400, move || {
                let pop = any_field("In a popover");
                let fits = pop.as_ref().map(|f| (f.frame(), unsafe { f.superview() }.map(|r| r.frame().size.height).unwrap_or(0.0)));
                c(
                    "wrap-popover",
                    fits.is_some_and(|(f, root)| f.size.height >= 1.5 * line && root >= f.origin.y + f.size.height),
                    format!("{:?}", fits.map(|(f, root)| (f.size.width, f.size.height, root))),
                );
                popped.set(false);
                win.set_size(500.0, 460.0);
                later(300, move || {
                    let (para2, below2) = (field(w_of(&win), "Wrapping text").unwrap().frame(), field(w_of(&win), "Below the paragraph").unwrap().frame());
                    c(
                        "wrap-resize",
                        para2.size.width > 400.0 && para2.size.height < para.size.height && (below2.origin.y - (para2.origin.y + para2.size.height + 8.0)).abs() < 1.0,
                        format!("500 wide: {:.0} × {:.0} (was {:.0} tall); the next view at {:.0}", para2.size.width, para2.size.height, para.size.height, below2.origin.y),
                    );
                    words.set("Wrapping text, now short.".into());
                    later(300, move || {
                        let (para3, below3) = (field(w_of(&win), "Wrapping text").unwrap().frame(), field(w_of(&win), "Below the paragraph").unwrap().frame());
                        c(
                            "wrap-follows-text",
                            (para3.size.height - line).abs() < 1.0 && (below3.origin.y - (para3.origin.y + para3.size.height + 8.0)).abs() < 1.0,
                            format!("one line: {:.0} tall; the next view at {:.0}", para3.size.height, below3.origin.y),
                        );
                        win.close();
                        form_wrap_checks(c.clone(), failed.clone());
                    });
                });
            });
        });
    }

    /// Forms' help and footers wrap within the form's width, in both
    /// styles, and the rows after them move down to make room.
    fn form_wrap_checks(c: Check, failed: std::rc::Rc<Cell<u32>>) {
        const HELP: &str = "Help: a long explanation under a row that needs more than one line in a narrow window.";
        const FOOTER: &str = "Footer: what this section's settings do, explained at a length that cannot fit on one line here.";
        let flag = Signal::new(true);
        let make = |tag: &'static str| {
            form(vec![
                section("One", vec![form_row(&format!("{tag} row"), toggle("", &flag)).help(&format!("{tag} {HELP}")), form_row(&format!("{tag} short"), toggle("", &flag)).help(&format!("{tag} short help."))])
                    .footer(&format!("{tag} {FOOTER}")),
                section("Two", vec![form_row(&format!("{tag} next"), toggle("", &flag))]),
            ])
        };
        let win = open(Window::new("Form wrap").size(320.0, 700.0).view(vstack((make("Grouped"), make("Columns").style(FormStyle::Columns))).spacing(20.0).padding(16.0)));
        later(300, move || {
            let w = w_of(&win);
            for (tag, name) in [("Grouped", "form-wrap-grouped"), ("Columns", "form-wrap-columns")] {
                let line = field(w, &format!("{tag} short help")).unwrap().frame().size.height;
                let help = field(w, &format!("{tag} Help:")).unwrap().frame();
                let footer = field(w, &format!("{tag} Footer:")).unwrap().frame();
                let next_row = field(w, &format!("{tag} short")).unwrap().frame();
                let next_section = field(w, &format!("{tag} next")).unwrap().frame();
                let inside = |r: objc2_foundation::NSRect| r.origin.x + r.size.width <= 304.5;
                c(
                    name,
                    help.size.height >= 1.8 * line && footer.size.height >= 1.8 * line && inside(help) && inside(footer)
                        && next_row.origin.y >= help.origin.y + help.size.height && next_section.origin.y >= footer.origin.y + footer.size.height,
                    format!(
                        "a line {line:.0}; help {:.0} × {:.0} ends at x {:.0}, the next row at y {:.0} (help ends {:.0}); footer {:.0} × {:.0} ends at x {:.0}, the next section at y {:.0} (footer ends {:.0})",
                        help.size.width, help.size.height, help.origin.x + help.size.width, next_row.origin.y, help.origin.y + help.size.height,
                        footer.size.width, footer.size.height, footer.origin.x + footer.size.width, next_section.origin.y, footer.origin.y + footer.size.height
                    ),
                );
            }
            win.close();
            eprintln!("[check] done, {} failed", failed.get());
            std::process::exit(if failed.get() == 0 { 0 } else { 1 });
        });
    }

    fn w_of(w: &WindowRef) -> &NSWindow {
        w.ns()
    }
}
