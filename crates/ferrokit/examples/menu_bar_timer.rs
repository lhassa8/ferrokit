//! A focus timer that lives only in the menu bar: no Dock icon, no windows.
//! The time left shows beside its icon; clicking it opens a panel to pick a
//! length, start, pause and reset.
//! `cargo run --release -p ferrokit --example menu_bar_timer`
//! (`CHECK=all` runs its self-checks and exits.)

use std::time::{Duration, Instant};

use ferrokit::*;

fn mm_ss(secs: u64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn main() {
    let minutes = Signal::new(25u64);
    // Running: when it ends. Paused: the seconds left. Neither: idle.
    let ends: Signal<Option<Instant>> = Signal::new(None);
    let paused: Signal<Option<u64>> = Signal::new(None);
    let done = Signal::new(false);
    // Moved on by the ticker while running, so what reads it updates.
    let now = Signal::new(Instant::now());

    let left = move || match (ends.get(), paused.get()) {
        (Some(end), _) => end.saturating_duration_since(now.get()).as_secs_f64().ceil() as u64,
        (None, Some(secs)) => secs,
        (None, None) => minutes.get() * 60,
    };
    let idle = move || ends.get().is_none() && paused.get().is_none();
    let start_pause = move || match (ends.get(), paused.get()) {
        (Some(_), _) => {
            paused.set(Some(left()));
            ends.set(None);
        }
        (None, p) => {
            let secs = p.unwrap_or(minutes.get() * 60);
            now.set(Instant::now());
            ends.set(Some(Instant::now() + Duration::from_secs(secs)));
            paused.set(None);
            done.set(false);
        }
    };
    let reset = move || batch(|| {
        ends.set(None);
        paused.set(None);
        done.set(false);
    });

    // One tick a quarter second while running; the time comes from the
    // clock, not from counting ticks, so a late tick doesn't drift.
    spawn_local(async move {
        loop {
            sleep(Duration::from_millis(250)).await;
            if let Some(end) = ends.get() {
                let t = Instant::now();
                now.set(t);
                if t >= end {
                    batch(|| {
                        ends.set(None);
                        done.set(true);
                    });
                }
            }
        }
    })
    .detach();

    let panel = vstack((
        text(move || if done.get() { "Done".to_string() } else { mm_ss(left()) }).font(Font::large_title().monospaced_digits()),
        segmented(&minutes, vec![("Focus 25", 25), ("Short 5", 5), ("Long 15", 15)]).disabled(move || !idle()),
        hstack((
            button(move || if ends.get().is_some() { "Pause" } else if paused.get().is_some() { "Resume" } else { "Start" }.to_string(), start_pause),
            button("Reset", reset).disabled(idle),
            spacer(),
            button("Quit", quit),
        )),
    ))
    .padding(14.0);

    App::new("Timer")
        .menu_bar_only()
        .menu_bar_extra(
            MenuBarExtra::new("timer")
                .accessibility_label("Focus timer")
                .title(move || if done.get() { "Done".to_string() } else if idle() { String::new() } else { mm_ss(left()) })
                .panel(panel),
        )
        .on_launch(move || {
            if std::env::var("CHECK").is_ok_and(|c| c == "all") {
                checks::run(ends);
            }
        })
        .run();
}

mod checks {
    use std::time::{Duration, Instant};

    use ferrokit::*;
    use objc2::rc::Retained;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSButton, NSTextField, NSView};

    fn all(v: &NSView, out: &mut Vec<Retained<NSView>>) {
        for s in v.subviews().iter() {
            out.push(s.clone());
            all(&s, out);
        }
    }

    /// The menu bar title, the panel's text fields and its buttons' titles.
    fn look() -> (String, Vec<String>, Vec<Retained<NSButton>>) {
        let mtm = MainThreadMarker::new().unwrap();
        let (item, popover) = testing::menu_bar_extras()[0].clone();
        let title = item.button(mtm).map(|b| b.title().to_string()).unwrap_or_default();
        let mut views = Vec::new();
        if let Some(c) = popover.and_then(|p| p.contentViewController()) {
            all(&c.view(), &mut views);
        }
        let texts = views.iter().filter_map(|v| v.clone().downcast::<NSTextField>().ok()).map(|f| f.stringValue().to_string()).collect();
        let buttons = views.into_iter().filter_map(|v| v.downcast::<NSButton>().ok()).collect();
        (title, texts, buttons)
    }

    fn click(title: &str) {
        let (_, _, buttons) = look();
        if let Some(b) = buttons.iter().find(|b| b.title().to_string() == title) {
            // SAFETY: clicking a button on the main thread.
            unsafe { b.performClick(None) };
        }
    }

    fn report(name: &str, ok: bool, detail: String) -> u32 {
        eprintln!("[check] {name} {} {detail}", if ok { "PASS" } else { "FAIL" });
        u32::from(!ok)
    }

    async fn wait(ms: u64) {
        sleep(Duration::from_millis(ms)).await;
    }

    pub fn run(ends: Signal<Option<Instant>>) {
        spawn_local(async move {
            let mtm = MainThreadMarker::new().unwrap();
            let mut failed = 0;
            let policy = NSApplication::sharedApplication(mtm).activationPolicy();
            let extras = testing::menu_bar_extras();
            failed += report(
                "menu-bar-only",
                policy == NSApplicationActivationPolicy::Accessory && windows().is_empty() && extras.len() == 1,
                format!("policy {policy:?}, {} windows, {} extras", windows().len(), extras.len()),
            );
            let (item, popover) = extras[0].clone();
            let label = item.button(mtm).and_then(|b| objc2_app_kit::NSAccessibility::accessibilityLabel(&*b)).map(|l| l.to_string());
            let (title, _, _) = look();
            failed += report("idle", title.is_empty() && label.as_deref() == Some("Focus timer"), format!("title {title:?}, VoiceOver {label:?}"));

            // Open the panel and start 25 minutes, once the menu bar has
            // placed the item (at launch its window has no height yet).
            let placed = move || item.button(mtm).and_then(|b| b.window()).is_some_and(|w| w.frame().size.height > 0.0);
            for _ in 0..30 {
                if placed() {
                    break;
                }
                wait(100).await;
            }
            let item = extras[0].0.clone();
            if let Some(b) = item.button(mtm) {
                // SAFETY: clicking a button on the main thread.
                unsafe { b.performClick(None) };
            }
            wait(300).await;
            let (_, texts, _) = look();
            let shown = popover.as_ref().is_some_and(|p| p.isShown());
            failed += report("panel", shown && texts.contains(&"25:00".to_string()), format!("shown {shown}, text {texts:?}"));
            click("Start");
            wait(1300).await;
            let (title, texts, buttons) = look();
            let running = [" 24:59", " 24:58"].contains(&title.as_str());
            let names: Vec<String> = buttons.iter().map(|b| b.title().to_string()).collect();
            failed += report("counts-down", running && texts.contains(&title[1..].to_string()) && names.contains(&"Pause".to_string()), format!("title {title:?}, panel {texts:?}, buttons {names:?}"));

            // Pause: the time stays put.
            click("Pause");
            wait(1200).await;
            let (paused, _, buttons) = look();
            let names: Vec<String> = buttons.iter().map(|b| b.title().to_string()).collect();
            failed += report("pause", paused == title && names.contains(&"Resume".to_string()), format!("{title:?} then {paused:?}, buttons {names:?}"));

            // Reset: back to idle, the title gone.
            click("Reset");
            wait(200).await;
            let (title, texts, _) = look();
            failed += report("reset", title.is_empty() && texts.contains(&"25:00".to_string()), format!("title {title:?}, panel {texts:?}"));

            // Running out (a timer with a second left): "Done".
            click("Start");
            ends.set(Some(Instant::now() + Duration::from_secs(1)));
            wait(1600).await;
            let (title, texts, _) = look();
            failed += report("runs-out", title == " Done" && texts.contains(&"Done".to_string()), format!("title {title:?}, panel {texts:?}"));

            if let Some(p) = &popover {
                p.close();
            }
            eprintln!("[check] done, {failed} failed");
            std::process::exit(i32::from(failed > 0));
        })
        .detach();
    }
}
