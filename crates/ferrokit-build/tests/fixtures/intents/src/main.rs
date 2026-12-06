use std::ffi::{CStr, c_char, c_void};

use ferrokit::*;

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn fixture_run_echo();
}

/// The metadata and linking, checked before the app runs.
fn built() -> String {
    let metadata = std::path::Path::new(env!("FERROKIT_APP_INTENTS"));
    let actions = std::fs::read_to_string(metadata.join("extract.actionsdata")).unwrap_or_default();
    let found = ["\"RowCount\"", "\"OpenThing\"", "Count rows in", "\"openAppWhenRun\":true"].into_iter().filter(|w| actions.contains(w)).count();
    // Beside the binary, where `cargo ferrokit bundle` looks.
    let exe = std::env::current_exe().unwrap();
    let kept = exe.parent().unwrap().join("ferrokit/intents-fixture/Metadata.appintents/extract.actionsdata").exists();
    // RTLD_DEFAULT is -2: the generated Swift was linked in.
    let linked = !unsafe { dlsym(-2isize as *mut c_void, c"ferrokit_intents_linked".as_ptr()) }.is_null();
    format!("found {found} kept {kept} linked {linked}")
}

/// The Swift's answer (on its own thread): printed, and the run ends.
#[unsafe(no_mangle)]
extern "C" fn fixture_answer(kind: u8, value: *const c_char) {
    // SAFETY: a NUL-terminated string from Swift.
    let value = unsafe { CStr::from_ptr(value) }.to_string_lossy();
    println!("{} answer {kind} {value}", built());
    std::process::exit(0);
}

fn main() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(30));
        println!("{} answer none", built());
        std::process::exit(1);
    });
    App::new("Intents Fixture")
        .on_launch(|| {
            ferrokit::intents::on("Echo", |args, reply| reply.text(format!("echo {}", args.text("q").unwrap_or_default())));
            // SAFETY: a Swift function without arguments.
            unsafe { fixture_run_echo() };
        })
        .run();
}
