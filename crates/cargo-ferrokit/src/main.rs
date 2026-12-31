//! `cargo ferrokit`: make, run, bundle, check and notarize native Mac apps
//! built with ferrokit. Settings live in the app's Cargo.toml under
//! `[package.metadata.ferrokit]` (see the template `cargo ferrokit new`
//! writes).

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const USAGE: &str = "\
cargo ferrokit: native Mac apps with ferrokit

USAGE:
    cargo ferrokit new <path> [--document] [--name <app name>] [--id <bundle id>]
                              [--ferrokit-path <dir>]
        Makes a new app: a to-do list, or with --document a text document app.
        --ferrokit-path uses a local checkout of ferrokit instead of crates.io.

    cargo ferrokit run [--release] [--bin <name>] [-- <args>…]
        Builds, bundles (so the app has its name, icon and identity) and runs
        it, with its output in the terminal.

    cargo ferrokit preview [--fresh] [--release] [--bin <name>] [-- <args>…]
        Runs the app like `run`, then rebuilds and restarts it each time you
        save a file in the package. Windows open where you left them, signals
        that hold text, numbers or yes-or-no keep their values (--fresh:
        they start afresh), and the app doesn't take the focus from your
        editor; a build that fails leaves the running app as it was. Quit the
        app and save to start it afresh once. ⌃C stops.

    cargo ferrokit bundle [--debug] [--bin <name>] [--universal] [--sign <identity>]
                          [--zip] [--out <dir>]
        Makes <name>.app (release by default), signed with the hardened
        runtime: ad hoc, or with `sign` from Cargo.toml or --sign.
        --universal builds for Apple silicon and Intel.

    cargo ferrokit bundle --app-store [--build <number>] [--dry-run] [--bin <name>]
        For the Mac App Store: a universal app with the App Sandbox, its
        provisioning profile embedded, signed with `app-store-sign`, in a .pkg
        signed with `installer-sign`, ready to upload (Transporter). --build
        sets the build number (CFBundleVersion; each upload needs a higher
        one). --dry-run signs ad hoc, makes the package unsigned, and prints
        the signing commands.

    cargo ferrokit doctor --app-store [--bin <name>]
        Checks what the Mac App Store needs before you bundle for it: the
        settings, the two certificates in your keychain, the provisioning
        profile (its app, kind, expiry and certificate), the Rust targets
        and Transporter. Says how to set up each thing that's missing.

    cargo ferrokit appcast [--key-file <file>] [--app <path>] [--out <dir>] [--bin <name>]
        For updates through Sparkle: zips the bundled app as \"<name>-<version>.zip\"
        in the updates folder (updates/ by default) and writes the feed there with
        Sparkle's generate_appcast, signing with the key from your keychain (or
        --key-file). Upload the folder's new files where `feed` points.

    cargo ferrokit check [--no-lint] [--timeout <seconds>] [--bin <name>]
        Builds, runs clippy (warnings are errors) and the tests, bundles, then
        runs the app's self-checks (the app with CHECK=all; see the template)
        and verifies the signature.

    cargo ferrokit agents [--force]
        Writes AGENTS.md (and a CLAUDE.md that points to it) into the app's
        folder: what an AI coding assistant needs to write a Ferrokit app,
        as `new` gives every new app. For a project made without `new`, or
        to bring the file up to this version (--force replaces one that
        differs).

    cargo ferrokit notarize [--profile <notary profile>] [--sign <identity>]
                            [--universal] [--dry-run] [--bin <name>]
        Bundles with a Developer ID, sends it to Apple's notary service, waits,
        staples the ticket and zips the app for sharing. --dry-run does
        everything up to the upload and prints the commands it would run.

Settings, in the app's Cargo.toml:
    [package.metadata.ferrokit]
    name = \"My App\"            # shown in the menu bar, Finder and Dock
    id = \"com.example.myapp\"   # bundle identifier
    icon = \"icon.png\"          # square PNG (1024 px), .icns, or an Icon Composer
                                # .icon (macOS 26's dark, tinted and clear looks; needs Xcode 26)
    min-macos = \"15.0\"
    category = \"public.app-category.productivity\"
    languages = [\"de\", \"fr\"]     # its translations (see ferrokit's App::translations)
    strings = \"src/app.{lang}.strings\"  # each language's .strings, put in the app as
                                # <lang>.lproj/Localizable.strings (Shortcuts reads it)
    url-schemes = [\"myapp\"]      # opens myapp://… links (see ferrokit's App::on_open_url)
    sign = \"Developer ID Application: …\"
    notary-profile = \"…\"       # xcrun notarytool store-credentials …
    sandbox = true              # the App Sandbox (needed for the Mac App Store):
                                # files the user chooses, bookmarks to reopen them
    network = true              # with the sandbox: outgoing connections
    app-store-sign = \"Apple Distribution: …\"           # bundle --app-store
    installer-sign = \"3rd Party Mac Developer Installer: …\"
    provisioning-profile = \"MyApp.provisionprofile\"   # from developer.apple.com
    [[package.metadata.ferrokit.documents]]
    name = \"Text\"
    extensions = [\"txt\", \"md\"]
    role = \"viewer\"          # only reads these (default: editor)
    related = [\"-journal\"]     # files beside a document it opens too (a
                                # database's journal), reached in the sandbox
                                # through ferrokit's related_files
    uti = \"org.example.text\"   # a type for these extensions, declared (imported)
                                # when macOS has none; what an extension previews
    conforms-to = [\"public.data\"]  # the type's parents (default public.data)
    [[package.metadata.ferrokit.extensions]]          # app extensions, in Contents/PlugIns
    kind = \"quick-look-preview\"  # Finder's Space (ferrokit's PreviewExtension)
    bin = \"myapp-preview\"      # the package's binary that runs it
    content-types = [\"org.example.text\"]   # the types it previews
    name = \"My App Preview\"    # (default: the app's name and \"Preview\")
    id = \"com.example.myapp.preview\"  # (default: the app's id and \".preview\")
    provisioning-profile = \"Preview.provisionprofile\"  # for --app-store
    [package.metadata.ferrokit.updates]                # updates through Sparkle 2
    feed = \"https://example.com/myapp/appcast.xml\"
    public-key = \"…\"          # what Sparkle's bin/generate_keys prints
    sparkle = \"~/Developer/Sparkle-2.10.1\"   # Sparkle's release, unpacked
                                # (or FERROKIT_SPARKLE)";

type Result<T> = std::result::Result<T, String>;

/// The paragraphs of the help about `command` (it can have several, as
/// `bundle` does).
fn command_help(command: &str) -> Option<String> {
    let start = format!("    cargo ferrokit {command} ");
    let about: Vec<&str> = USAGE.split("\n\n").map(|p| p.strip_prefix("USAGE:\n").unwrap_or(p)).filter(|p| p.starts_with(&start)).collect();
    (!about.is_empty()).then(|| about.join("\n\n"))
}

/// A kind of file the app opens (`[[package.metadata.ferrokit.documents]]`).
struct DocType {
    name: String,
    extensions: Vec<String>,
    /// Suffixes of files beside a document that it opens too, such as a
    /// database's `-wal` and `-journal`.
    related: Vec<String>,
    /// "Editor" (the default) or "Viewer": an app that only reads these
    /// files (a data file opened as a table) says so.
    role: String,
    /// A type for these files where macOS has none (SQLite's extensions
    /// get only a dynamic one): declared as imported, with its parents.
    uti: Option<String>,
    conforms_to: Vec<String>,
}

/// An app extension (`[[package.metadata.ferrokit.extensions]]`): a binary
/// of the package, bundled as an `.appex` in the app's `Contents/PlugIns`.
#[derive(Debug, Clone, PartialEq)]
struct Extension {
    kind: ExtensionKind,
    bin: String,
    /// Its binary's `required-features`.
    features: Option<String>,
    name: String,
    id: String,
    content_types: Vec<String>,
    /// For `--app-store`: the extension's own profile (its bundle id's).
    provisioning_profile: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExtensionKind {
    /// A Quick Look preview (ferrokit's `PreviewExtension`).
    QuickLookPreview,
}

impl ExtensionKind {
    const NAMES: [&str; 1] = ["quick-look-preview"];

    fn parse(name: &str) -> Option<ExtensionKind> {
        (name == "quick-look-preview").then_some(ExtensionKind::QuickLookPreview)
    }

    /// Its extension point and principal class (ferrokit's).
    fn point_and_class(self) -> (&'static str, &'static str) {
        match self {
            ExtensionKind::QuickLookPreview => ("com.apple.quicklook.preview", "FerrokitPreviewController"),
        }
    }
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // As a cargo subcommand, cargo passes its name first.
    if args.first().map(String::as_str) == Some("ferrokit") {
        args.remove(0);
    }
    let rest = args.get(1..).unwrap_or_default();
    // `cargo ferrokit <command> --help`: that command's part of the help.
    if let Some(command) = args.first().filter(|_| rest.iter().take_while(|a| *a != "--").any(|a| a == "--help" || a == "-h")) {
        return match command_help(command) {
            Some(help) => {
                println!("{help}");
                ExitCode::SUCCESS
            }
            None => {
                eprintln!("cargo ferrokit: no command `{command}` (see cargo ferrokit --help)");
                ExitCode::FAILURE
            }
        };
    }
    let result = match args.first().map(String::as_str) {
        Some("new") => new(rest),
        Some("run") => run(rest),
        Some("preview") => preview(rest),
        Some("bundle") => bundle_command(rest),
        Some("check") => check(rest),
        Some("agents") => agents(rest),
        Some("notarize") => notarize(rest),
        Some("doctor") => doctor(rest),
        Some("appcast") => appcast(rest),
        Some("-V" | "--version") => {
            println!("cargo-ferrokit {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("-h" | "--help" | "help") | None => {
            println!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("no command `{other}` (see cargo ferrokit --help)")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("cargo ferrokit: {e}");
            ExitCode::FAILURE
        }
    }
}

// ---- arguments ----

/// Parsed arguments: flags, options with values, positionals, and what
/// follows `--`.
struct Args {
    flags: Vec<String>,
    values: Vec<(String, String)>,
    positional: Vec<String>,
    rest: Vec<String>,
}

impl Args {
    /// `valued` lists the options that take a value; `allowed` the flags.
    fn parse(args: &[String], valued: &[&str], allowed: &[&str]) -> Result<Args> {
        let mut parsed = Args { flags: Vec::new(), values: Vec::new(), positional: Vec::new(), rest: Vec::new() };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if a == "--" {
                parsed.rest = it.cloned().collect();
                break;
            }
            if let Some((name, value)) = a.split_once('=').filter(|(n, _)| valued.contains(n)) {
                parsed.values.push((name.into(), value.into()));
            } else if valued.contains(&a.as_str()) {
                // Not the next option taken as its value (`--sign --zip`).
                let value = it.next().filter(|v| !v.starts_with("--")).ok_or_else(|| format!("{a} needs a value"))?;
                parsed.values.push((a.clone(), value.clone()));
            } else if allowed.contains(&a.as_str()) {
                parsed.flags.push(a.clone());
            } else if a.starts_with('-') {
                return Err(format!("unknown option {a} (see cargo ferrokit --help)"));
            } else {
                parsed.positional.push(a.clone());
            }
        }
        Ok(parsed)
    }

    /// The same for a command that takes only options: a stray word (an app's
    /// name, say) is an error rather than ignored.
    fn options(args: &[String], valued: &[&str], allowed: &[&str]) -> Result<Args> {
        let parsed = Args::parse(args, valued, allowed)?;
        match parsed.positional.first() {
            Some(word) => Err(format!("unexpected `{word}`: this command takes only options (see cargo ferrokit --help); the app's own arguments go after `--`")),
            None => Ok(parsed),
        }
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.iter().any(|f| f == name)
    }

    fn value(&self, name: &str) -> Option<&str> {
        self.values.iter().rev().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }
}

// ---- running tools ----

/// Runs `program args…`, showing the command; an error if it fails.
fn sh(program: &str, args: &[&str], dir: Option<&Path>) -> Result<()> {
    let shown = Path::new(program).file_name().map_or(program.into(), |n| n.to_string_lossy());
    eprintln!("    \x1b[2m{shown} {}\x1b[0m", args.join(" "));
    let mut cmd = Command::new(program);
    cmd.args(args);
    if let Some(dir) = dir {
        cmd.current_dir(dir);
    }
    let status = cmd.status().map_err(|e| format!("couldn't run {program}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{program} {} failed ({status})", args.first().copied().unwrap_or_default())) }
}

/// Runs `cargo build args…` for the app, compiled and linked for the
/// macOS it says it needs (`min-macos`, as in its Info.plist). Without it,
/// Rust's default for Intel is macOS 10.12, older than Swift in the system:
/// the linker then loads Swift's libraries (CoreMedia's, through
/// AVFoundation) by `@rpath`, and the Intel half of a universal app stops
/// at launch ("Library not loaded: @rpath/libswiftCoreMedia.dylib").
fn cargo_build(p: &Project, args: &[&str]) -> Result<()> {
    eprintln!("    \x1b[2mMACOSX_DEPLOYMENT_TARGET={} cargo {}\x1b[0m", p.min_macos, args.join(" "));
    let status = Command::new(cargo())
        .args(args)
        .current_dir(&p.dir)
        .env("MACOSX_DEPLOYMENT_TARGET", &p.min_macos)
        .status()
        .map_err(|e| format!("couldn't run cargo: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("cargo build failed ({status})")) }
}

/// Runs `program args…` like [`sh`], its output shown with the commands'
/// (on stderr), so stdout keeps only what `cargo ferrokit` prints.
fn sh_quiet(program: &str, args: &[&str]) -> Result<()> {
    eprintln!("    \x1b[2m{program} {}\x1b[0m", args.join(" "));
    let out = output(program, args, None)?;
    if !out.trim().is_empty() {
        eprintln!("{}", out.trim_end());
    }
    Ok(())
}

/// Runs a command and returns its standard output.
fn output(program: &str, args: &[&str], dir: Option<&Path>) -> Result<String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    if let Some(dir) = dir {
        cmd.current_dir(dir);
    }
    let out = cmd.output().map_err(|e| format!("couldn't run {program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program} {} failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn cargo() -> String {
    std::env::var("CARGO").unwrap_or_else(|_| "cargo".into())
}

fn step(title: &str) {
    eprintln!("\x1b[1m{title}\x1b[0m");
}

// ---- the project ----

/// The app being built: its package, binary and bundle settings.
struct Project {
    package: String,
    version: String,
    dir: PathBuf,
    /// The workspace's folder: file names in compiled code start there.
    root: PathBuf,
    target_dir: PathBuf,
    bin: String,
    /// The binary's `required-features` (`a,b`), turned on for every build.
    features: Option<String>,
    display: String,
    id: String,
    icon: Option<PathBuf>,
    min_macos: String,
    category: Option<String>,
    documents: Vec<DocType>,
    extensions: Vec<Extension>,
    /// Languages the app speaks besides English (its translations).
    languages: Vec<String>,
    /// Its translations' `.strings` files, `{lang}` for the language
    /// (`src/app.{lang}.strings`): each goes into the bundle as
    /// `<lang>.lproj/Localizable.strings`, where macOS's own readers of the
    /// app's text (Shortcuts, for its actions) find it.
    strings: Option<String>,
    /// URL schemes the app opens (`myapp` for `myapp://…` links).
    url_schemes: Vec<String>,
    sign: Option<String>,
    notary_profile: Option<String>,
    /// Signed for the App Sandbox (`sandbox = true`), and with outgoing
    /// network access (`network = true`).
    sandbox: bool,
    network: bool,
    /// For `bundle --app-store`: the identities and the profile.
    app_store_sign: Option<String>,
    installer_sign: Option<String>,
    provisioning_profile: Option<PathBuf>,
    /// Updates through Sparkle (`[package.metadata.ferrokit.updates]`).
    updates: Option<Updates>,
    /// More entitlements and Info.plist keys, as written under
    /// `[package.metadata.ferrokit.entitlements]` and `….plist]`.
    entitlements: Vec<(String, Extra)>,
    plist: Vec<(String, Extra)>,
}

/// A value of an extra entitlement or Info.plist key.
#[derive(Debug, Clone, PartialEq)]
enum Extra {
    Bool(bool),
    Text(String),
    List(Vec<String>),
}

impl Extra {
    /// The keys and values of the table `name` in the settings.
    fn table(m: &serde_json::Value, name: &str) -> Result<Vec<(String, Extra)>> {
        let Some(table) = m[name].as_object() else {
            return if m[name].is_null() { Ok(Vec::new()) } else { Err(format!("[package.metadata.ferrokit] `{name}` must be a table of keys and values")) };
        };
        table
            .iter()
            .map(|(k, v)| {
                let list = v.as_array().map(|a| a.iter().map(|e| e.as_str().map(String::from)).collect::<Option<Vec<_>>>());
                let value = match (v.as_bool(), v.as_str(), list) {
                    (Some(b), ..) => Extra::Bool(b),
                    (_, Some(s), _) => Extra::Text(s.into()),
                    (_, _, Some(Some(l))) => Extra::List(l),
                    _ => return Err(format!("[package.metadata.ferrokit.{name}] `{k}` must be true or false, a string, or a list of strings")),
                };
                Ok((k.clone(), value))
            })
            .collect()
    }

    /// As a property list's key and value.
    fn xml(key: &str, value: &Extra) -> String {
        let value = match value {
            Extra::Bool(b) => format!("<{b}/>"),
            Extra::Text(s) => format!("<string>{}</string>", xml(s)),
            Extra::List(l) => format!("<array>{}</array>", l.iter().map(|s| format!("<string>{}</string>", xml(s))).collect::<String>()),
        };
        format!("    <key>{}</key>\n    {value}\n", xml(key))
    }
}

/// Fails on a setting `cargo ferrokit` doesn't know or one of the wrong
/// type: a misspelt `sandbox` would otherwise ship an app without it.
fn check_settings(m: &serde_json::Value) -> Result<()> {
    if m.is_null() {
        return Ok(());
    }
    let Some(table) = m.as_object() else { return Err("[package.metadata.ferrokit] must be a table of settings".into()) };
    const TEXT: [&str; 12] = ["bin", "name", "id", "icon", "min-macos", "category", "sign", "notary-profile", "app-store-sign", "installer-sign", "provisioning-profile", "strings"];
    const BOOL: [&str; 2] = ["sandbox", "network"];
    const OTHER: [&str; 7] = ["documents", "extensions", "languages", "url-schemes", "updates", "entitlements", "plist"];
    let unknown = |section: &str, key: &str, known: &[&str]| format!("[package.metadata.ferrokit{section}] has no setting `{key}` (it has: {})", known.join(", "));
    for (key, value) in table {
        if TEXT.contains(&key.as_str()) {
            if !value.is_string() {
                return Err(format!("[package.metadata.ferrokit] `{key}` must be a string, in quotes"));
            }
        } else if BOOL.contains(&key.as_str()) {
            if !value.is_boolean() {
                return Err(format!("[package.metadata.ferrokit] `{key}` must be true or false, without quotes"));
            }
        } else if !OTHER.contains(&key.as_str()) {
            let known: Vec<&str> = TEXT.iter().chain(&BOOL).chain(&OTHER).copied().collect();
            return Err(unknown("", key, &known));
        }
    }
    if let Some(schemes) = table.get("url-schemes") {
        let Some(list) = schemes.as_array().filter(|l| l.iter().all(serde_json::Value::is_string)) else {
            return Err("[package.metadata.ferrokit] `url-schemes` must be a list of names in quotes, such as [\"myapp\"]".into());
        };
        // RFC 3986: a letter, then letters, digits, `+`, `-` and `.`.
        let valid = |s: &str| s.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
        if let Some(bad) = list.iter().filter_map(serde_json::Value::as_str).find(|s| !valid(s) || s.contains("://")) {
            return Err(format!("[package.metadata.ferrokit] `url-schemes`: \"{bad}\" isn't a URL scheme (a letter, then letters, digits, +, - or .; without \"://\")"));
        }
    }
    // The app's name is its folder's too.
    if let Some(name) = m["name"].as_str()
        && !is_file_name(name)
    {
        return Err(format!("[package.metadata.ferrokit] `name` \"{name}\" can't be a file's name (no / or :, no dot at the start, and not empty)"));
    }
    if !m["languages"].is_null() && !strings(&m["languages"]) {
        return Err("[package.metadata.ferrokit] `languages` must be a list of language codes in quotes, such as [\"de\", \"fr\"]".into());
    }
    for section in ["documents", "extensions"] {
        if !m[section].is_null() && !m[section].as_array().is_some_and(|l| l.iter().all(serde_json::Value::is_object)) {
            return Err(format!("[package.metadata.ferrokit] `{section}` is a list of tables: write [[package.metadata.ferrokit.{section}]], with two brackets"));
        }
    }
    if !m["updates"].is_null() && !m["updates"].is_object() {
        return Err("[package.metadata.ferrokit] `updates` is a table: write [package.metadata.ferrokit.updates]".into());
    }
    for d in m["documents"].as_array().into_iter().flatten() {
        const KEYS: [&str; 6] = ["name", "extensions", "related", "role", "uti", "conforms-to"];
        if let Some(key) = d.as_object().into_iter().flat_map(|o| o.keys()).find(|k| !KEYS.contains(&k.as_str())) {
            return Err(unknown(".documents", key, &KEYS));
        }
        let table = "[[package.metadata.ferrokit.documents]]";
        if let Some(key) = ["name", "role", "uti"].iter().find(|k| !d[**k].is_null() && !d[**k].is_string()) {
            return Err(format!("{table} `{key}` must be a string, in quotes"));
        }
        if let Some(key) = ["extensions", "related", "conforms-to"].iter().find(|k| !d[**k].is_null() && !strings(&d[**k])) {
            return Err(format!("{table} `{key}` must be a list of strings, such as [\"txt\"]"));
        }
        if let Some(role) = d["role"].as_str().filter(|r| !["viewer", "editor"].contains(&r.to_ascii_lowercase().as_str())) {
            return Err(format!("{table} role \"{role}\" isn't one: \"editor\" (the default) or \"viewer\""));
        }
    }
    for e in m["extensions"].as_array().into_iter().flatten() {
        const KEYS: [&str; 6] = ["kind", "bin", "name", "id", "content-types", "provisioning-profile"];
        if let Some(key) = e.as_object().into_iter().flat_map(|o| o.keys()).find(|k| !KEYS.contains(&k.as_str())) {
            return Err(unknown(".extensions", key, &KEYS));
        }
        if let Some(key) = ["name", "id", "provisioning-profile"].iter().find(|k| !e[**k].is_null() && !e[**k].is_string()) {
            return Err(format!("[[package.metadata.ferrokit.extensions]] `{key}` must be a string, in quotes"));
        }
        if let Some(name) = e["name"].as_str().filter(|n| !is_file_name(n)) {
            return Err(format!("[[package.metadata.ferrokit.extensions]] name \"{name}\" can't be a file's name (no / or :, no dot at the start, and not empty)"));
        }
        match e["kind"].as_str() {
            Some(k) if ExtensionKind::parse(k).is_some() => {}
            Some(k) => return Err(format!("[[package.metadata.ferrokit.extensions]] kind \"{k}\" isn't one cargo ferrokit makes (it makes: {})", ExtensionKind::NAMES.join(", "))),
            None => return Err(format!("[[package.metadata.ferrokit.extensions]] needs `kind` (one of: {})", ExtensionKind::NAMES.join(", "))),
        }
        if e["bin"].as_str().is_none() {
            return Err("[[package.metadata.ferrokit.extensions]] needs `bin`: the package's binary that runs the extension".into());
        }
        if !e["content-types"].as_array().is_some_and(|l| !l.is_empty() && l.iter().all(serde_json::Value::is_string)) {
            return Err("[[package.metadata.ferrokit.extensions]] needs `content-types`: the types it previews, such as [\"public.plain-text\"] (a document's `uti`)".into());
        }
    }
    const UPDATES: [&str; 3] = ["feed", "public-key", "sparkle"];
    if let Some(key) = m["updates"].as_object().into_iter().flat_map(|o| o.keys()).find(|k| !UPDATES.contains(&k.as_str())) {
        return Err(unknown(".updates", key, &UPDATES));
    }
    if let Some(key) = UPDATES.iter().find(|k| !m["updates"][**k].is_null() && !m["updates"][**k].is_string()) {
        return Err(format!("[package.metadata.ferrokit.updates] `{key}` must be a string, in quotes"));
    }
    Ok(())
}

/// Whether `v` is a list of strings.
fn strings(v: &serde_json::Value) -> bool {
    v.as_array().is_some_and(|l| l.iter().all(serde_json::Value::is_string))
}

/// Whether `name` can name a file (Finder's `:` is the `/` of paths).
fn is_file_name(name: &str) -> bool {
    !name.trim().is_empty() && !name.starts_with('.') && !name.contains(['/', ':'])
}

/// Where the app's updates come from and the key that checks them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Updates {
    feed: String,
    public_key: String,
    /// Sparkle's unpacked release (`Sparkle.framework`, `bin/`).
    sparkle: Option<PathBuf>,
}

impl Updates {
    fn from_metadata(u: &serde_json::Value, dir: &Path) -> Result<Option<Updates>> {
        if u.is_null() {
            return Ok(None);
        }
        let text = |key: &str| u[key].as_str().map(String::from).filter(|s| !s.trim().is_empty());
        let feed = text("feed").ok_or("[package.metadata.ferrokit.updates] needs `feed`: the appcast's URL, as https://example.com/myapp/appcast.xml")?;
        if !feed.starts_with("https://") && !feed.starts_with("http://127.0.0.1") && !feed.starts_with("http://localhost") {
            return Err(format!("updates: the feed {feed} must be https:// (macOS refuses plain http)"));
        }
        let public_key = text("public-key").ok_or("[package.metadata.ferrokit.updates] needs `public-key`: run Sparkle's bin/generate_keys once and copy the key it prints")?;
        let sparkle = text("sparkle").map(|s| match s.strip_prefix("~/") {
            Some(rest) => std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(rest),
            None => dir.join(s),
        });
        Ok(Some(Updates { feed, public_key, sparkle }))
    }

    /// Sparkle's release folder: `FERROKIT_SPARKLE`, else `sparkle`.
    fn sparkle_dir(&self) -> Result<PathBuf> {
        let dir = std::env::var_os("FERROKIT_SPARKLE").map(PathBuf::from).or_else(|| self.sparkle.clone()).ok_or(
            "updates need Sparkle 2: download it from https://github.com/sparkle-project/Sparkle/releases, unpack it, and set `sparkle = \"<folder>\"` under [package.metadata.ferrokit.updates] (or FERROKIT_SPARKLE)",
        )?;
        if !dir.join("Sparkle.framework").is_dir() {
            return Err(format!("{} has no Sparkle.framework: point `sparkle` at Sparkle's unpacked release", dir.display()));
        }
        Ok(dir)
    }

    /// Where the update files go: the feed's folder.
    fn url_prefix(&self) -> String {
        match self.feed.rsplit_once('/') {
            Some((dir, _)) => format!("{dir}/"),
            None => self.feed.clone(),
        }
    }

    fn feed_name(&self) -> &str {
        self.feed.rsplit('/').next().filter(|n| !n.is_empty()).unwrap_or("appcast.xml")
    }
}

impl Project {
    /// The package's folder and its app name (`name` under
    /// `[package.metadata.ferrokit]`, else the package's), whatever its
    /// binaries: for `agents`, which can run before the app exists.
    fn folder_and_name() -> Result<(PathBuf, String)> {
        let json = output(&cargo(), &["metadata", "--no-deps", "--format-version", "1"], None)?;
        let meta: serde_json::Value = serde_json::from_str(&json).map_err(|e| format!("cargo metadata: {e}"))?;
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?.canonicalize().map_err(|e| e.to_string())?;
        let packages = meta["packages"].as_array().cloned().unwrap_or_default();
        let dir_of = |p: &serde_json::Value| PathBuf::from(p["manifest_path"].as_str().unwrap_or_default()).parent().map(Path::to_path_buf).unwrap_or_default();
        let package = packages
            .iter()
            .find(|p| dir_of(p).canonicalize().is_ok_and(|d| d == cwd))
            .or_else(|| (packages.len() == 1).then(|| &packages[0]))
            .ok_or("run this in a package's folder (where its Cargo.toml is)")?;
        let name = package["metadata"]["ferrokit"]["name"].as_str().or(package["name"].as_str()).unwrap_or("the app").to_string();
        Ok((dir_of(package), name))
    }

    /// `--features a,b` for the binary's `required-features`, or nothing.
    fn feature_args(&self) -> Vec<&str> {
        match self.features.as_deref() {
            Some(f) => vec!["--features", f],
            None => vec![],
        }
    }

    /// The package in the current folder (or the only one in its workspace).
    fn load(bin: Option<&str>) -> Result<Project> {
        let json = output(&cargo(), &["metadata", "--no-deps", "--format-version", "1"], None)?;
        let meta: serde_json::Value = serde_json::from_str(&json).map_err(|e| format!("cargo metadata: {e}"))?;
        let cwd = std::env::current_dir().map_err(|e| e.to_string())?.canonicalize().map_err(|e| e.to_string())?;
        let packages = meta["packages"].as_array().cloned().unwrap_or_default();
        let dir_of = |p: &serde_json::Value| PathBuf::from(p["manifest_path"].as_str().unwrap_or_default()).parent().map(Path::to_path_buf).unwrap_or_default();
        let package = packages
            .iter()
            .find(|p| dir_of(p).canonicalize().is_ok_and(|d| d == cwd))
            .or_else(|| (packages.len() == 1).then(|| &packages[0]))
            .ok_or("run this in an app's folder (where its Cargo.toml is)")?;
        // Each binary with its `required-features` (a GUI beside a CLI is
        // often behind a feature).
        let targets: Vec<(String, Vec<String>)> = package["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| t["kind"].as_array().is_some_and(|k| k.iter().any(|k| k == "bin")))
            .filter_map(|t| {
                let features = t["required-features"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(String::from)).collect();
                t["name"].as_str().map(|n| (n.to_string(), features))
            })
            .collect();
        let bins: Vec<String> = targets.iter().map(|(n, _)| n.clone()).collect();
        let name = package["name"].as_str().unwrap_or_default().to_string();
        let m = &package["metadata"]["ferrokit"];
        check_settings(m)?;
        let bin = match bin.or(m["bin"].as_str()) {
            Some(b) if bins.iter().any(|x| x == b) => b.to_string(),
            Some(b) => return Err(format!("no binary `{b}` (there's {})", bins.join(", "))),
            None if bins.len() == 1 => bins[0].clone(),
            None if bins.is_empty() => return Err("the package has no binary to bundle".into()),
            None => return Err(format!("several binaries ({}): choose the app with --bin, or once with `bin = \"<name>\"` under [package.metadata.ferrokit]", bins.join(", "))),
        };
        let features = targets.iter().find(|(n, _)| *n == bin).map(|(_, f)| f.join(",")).filter(|f| !f.is_empty());
        let text = |key: &str| m[key].as_str().map(String::from);
        let dir = dir_of(package);
        let documents = m["documents"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|d| {
                let list = |key: &str| d[key].as_array().into_iter().flatten().filter_map(|e| e.as_str().map(String::from)).collect();
                DocType {
                    name: d["name"].as_str().unwrap_or("Document").to_string(),
                    extensions: list("extensions"),
                    related: list("related"),
                    role: if d["role"].as_str().is_some_and(|r| r.eq_ignore_ascii_case("viewer")) { "Viewer".into() } else { "Editor".into() },
                    uti: d["uti"].as_str().map(String::from),
                    conforms_to: if d["conforms-to"].is_array() { list("conforms-to") } else { vec!["public.data".into()] },
                }
            })
            .collect();
        let id = text("id").unwrap_or_else(|| format!("com.example.{}", name.replace(['_', ' '], "-")));
        let display = text("name").unwrap_or_else(|| bin.clone());
        let mut extensions = Vec::new();
        for e in m["extensions"].as_array().into_iter().flatten() {
            let ext_bin = e["bin"].as_str().unwrap_or_default().to_string();
            if !bins.contains(&ext_bin) {
                return Err(format!("[[package.metadata.ferrokit.extensions]] bin \"{ext_bin}\": the package has no such binary (it has {}); add src/bin/{ext_bin}.rs", bins.join(", ")));
            }
            if ext_bin == bin {
                return Err(format!("[[package.metadata.ferrokit.extensions]] bin \"{ext_bin}\" is the app's own: an extension needs a binary of its own"));
            }
            let ext_id = e["id"].as_str().map_or_else(|| format!("{id}.preview"), String::from);
            if !ext_id.starts_with(&format!("{id}.")) {
                return Err(format!("[[package.metadata.ferrokit.extensions]] id \"{ext_id}\" must start with the app's, \"{id}.\" (macOS requires it)"));
            }
            let ext_name = e["name"].as_str().map_or_else(|| format!("{display} Preview"), String::from);
            // Each is a folder of its own in the app, and macOS knows it by its id.
            if extensions.iter().any(|x: &Extension| x.id == ext_id || x.name.eq_ignore_ascii_case(&ext_name)) {
                return Err(format!("[[package.metadata.ferrokit.extensions]] two extensions are called \"{ext_name}\" or have the id \"{ext_id}\": give each its own `name` and `id`"));
            }
            extensions.push(Extension {
                kind: ExtensionKind::parse(e["kind"].as_str().unwrap_or_default()).ok_or("an extension's kind")?,
                features: targets.iter().find(|(n, _)| *n == ext_bin).map(|(_, f)| f.join(",")).filter(|f| !f.is_empty()),
                name: ext_name,
                id: ext_id,
                content_types: e["content-types"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect(),
                provisioning_profile: e["provisioning-profile"].as_str().map(|p| dir.join(p)),
                bin: ext_bin,
            });
        }
        let updates = Updates::from_metadata(&m["updates"], &dir)?;
        let languages = m["languages"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).filter(|l| l != "en").collect();
        let url_schemes = m["url-schemes"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(str::to_ascii_lowercase)).collect();
        let strings = text("strings");
        if let Some(pattern) = &strings
            && !pattern.contains("{lang}")
        {
            return Err(format!("[package.metadata.ferrokit] `strings` names a file for each language with {{lang}} in it (\"src/app.{{lang}}.strings\"), not \"{pattern}\""));
        }
        Ok(Project {
            languages,
            strings,
            url_schemes,
            version: package["version"].as_str().unwrap_or("0.1.0").to_string(),
            root: PathBuf::from(meta["workspace_root"].as_str().unwrap_or_default()),
            target_dir: PathBuf::from(meta["target_directory"].as_str().unwrap_or("target")),
            display,
            id,
            icon: text("icon").map(|i| dir.join(i)),
            min_macos: text("min-macos").unwrap_or_else(|| "15.0".into()),
            category: text("category"),
            sign: text("sign"),
            sandbox: m["sandbox"].as_bool().unwrap_or(false),
            network: m["network"].as_bool().unwrap_or(false),
            notary_profile: text("notary-profile"),
            app_store_sign: text("app-store-sign"),
            installer_sign: text("installer-sign"),
            provisioning_profile: text("provisioning-profile").map(|p| dir.join(p)),
            updates,
            documents,
            extensions,
            entitlements: Extra::table(m, "entitlements")?,
            plist: Extra::table(m, "plist")?,
            package: name,
            dir,
            bin,
            features,
        })
    }
}

// ---- new ----

fn new(args: &[String]) -> Result<()> {
    let a = Args::parse(args, &["--name", "--id", "--ferrokit-path"], &["--document"])?;
    let [path] = a.positional.as_slice() else { return Err("usage: cargo ferrokit new <path> [--document]".into()) };
    let path = PathBuf::from(path);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("the path needs a folder name")?;
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') || name.starts_with(|c: char| c.is_ascii_digit()) {
        return Err(format!("`{name}` isn't a valid package name: use letters, digits, - and _"));
    }
    if path.exists() && path.read_dir().map_err(|e| e.to_string())?.next().is_some() {
        return Err(format!("{} already exists and isn't empty", path.display()));
    }
    let display = a.value("--name").map(String::from).unwrap_or_else(|| {
        name.split(['-', '_'])
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut c = w.chars();
                c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" ")
    });
    let id = a.value("--id").map(String::from).unwrap_or_else(|| format!("com.example.{}", name.to_lowercase().replace('_', "-")));
    let dep = match a.value("--ferrokit-path") {
        Some(p) => {
            let p = PathBuf::from(p).canonicalize().map_err(|e| format!("--ferrokit-path {p}: {e}"))?;
            if !p.join("Cargo.toml").exists() {
                return Err(format!("{} has no Cargo.toml (point it at crates/ferrokit)", p.display()));
            }
            format!("{{ path = {:?} }}", p.to_string_lossy())
        }
        None => format!("\"{}\"", FERROKIT_VERSION),
    };
    let document = a.flag("--document");
    let documents = if document {
        "\n# Files the app opens: the Finder offers it for these (Open With, double-click\n# once chosen), and dropping them on its icon opens them.\n[[package.metadata.ferrokit.documents]]\nname = \"Text\"\nextensions = [\"txt\", \"md\"]\n"
    } else {
        ""
    };
    let fill = |t: &str| t.replace("{{name}}", &name).replace("{{display}}", &display).replace("{{id}}", &id).replace("{{dep}}", &dep).replace("{{documents}}", documents);
    let main = if document { include_str!("../templates/document/main.rs") } else { include_str!("../templates/app/main.rs") };
    std::fs::create_dir_all(path.join("src")).map_err(|e| e.to_string())?;
    let write = |file: &str, text: String| std::fs::write(path.join(file), text).map_err(|e| format!("{file}: {e}"));
    let manifest: String = include_str!("../templates/Cargo.toml.in").lines().skip_while(|l| l.starts_with('#')).map(|l| format!("{l}\n")).collect();
    write("Cargo.toml", fill(&manifest).trim_end().to_string() + "\n")?;
    write("src/main.rs", fill(main))?;
    write(".gitignore", "/target\n".into())?;
    // For AI coding assistants: how a Ferrokit app is written, and its traps.
    write("AGENTS.md", agents_md(&display))?;
    write("CLAUDE.md", "@AGENTS.md\n".into())?;
    println!("Made {} ({}) in {}", display, if document { "a document app" } else { "an app" }, path.display());
    println!("Next:\n    cd {}\n    cargo ferrokit run      # run it\n    cargo ferrokit check    # lint, test and run its self-checks\n    cargo ferrokit bundle   # make {display}.app", path.display());
    Ok(())
}

/// `AGENTS.md` for an app called `display`: how a Ferrokit app is written,
/// where the docs are, recipes and traps, for AI coding assistants.
fn agents_md(display: &str) -> String {
    include_str!("../templates/AGENTS.md").replace("{{display}}", display).replace("{{version}}", FERROKIT_VERSION)
}

/// `cargo ferrokit agents`: the `AGENTS.md` a new app gets, for a project
/// that wasn't made with `new` (or was made by an older version).
fn agents(args: &[String]) -> Result<()> {
    let a = Args::options(args, &["--bin"], &["--force"])?;
    // It needs only the folder and the app's name, so it works before the
    // app exists: in a library, or beside a CLI before `bin` is set.
    let (dir, display) = match Project::load(a.value("--bin")) {
        Ok(p) => (p.dir, p.display),
        Err(_) if a.value("--bin").is_none() => Project::folder_and_name()?,
        Err(e) => return Err(e),
    };
    let (file, text) = (dir.join("AGENTS.md"), agents_md(&display));
    match std::fs::read_to_string(&file) {
        Ok(old) if old == text => println!("AGENTS.md is current (ferrokit {FERROKIT_VERSION})"),
        Ok(_) if !a.flag("--force") => {
            return Err("AGENTS.md is there already, with other text: --force replaces it (keep what you added to it first)".into());
        }
        _ => {
            std::fs::write(&file, text).map_err(|e| format!("AGENTS.md: {e}"))?;
            println!("Wrote AGENTS.md (for ferrokit {FERROKIT_VERSION}): how a Ferrokit app is written, where the docs are, recipes and known limits");
        }
    }
    // Claude Code reads CLAUDE.md: point it at the same text.
    let claude = dir.join("CLAUDE.md");
    match std::fs::read_to_string(&claude) {
        Ok(old) if old.contains("AGENTS.md") => {}
        Ok(_) => println!("CLAUDE.md is there already: add a line `@AGENTS.md` to it so Claude Code reads AGENTS.md too"),
        Err(_) => {
            std::fs::write(&claude, "@AGENTS.md\n").map_err(|e| format!("CLAUDE.md: {e}"))?;
            println!("Wrote CLAUDE.md (it points Claude Code at AGENTS.md)");
        }
    }
    Ok(())
}

/// The ferrokit that new apps depend on.
const FERROKIT_VERSION: &str = "0.17";

// ---- bundle ----

struct BundleOptions {
    release: bool,
    universal: bool,
    sign: String,
    out: Option<PathBuf>,
    /// The Mac App Store's additions: a build number, a profile to embed
    /// and entitlements from it; no hardened runtime.
    store: Option<Store>,
}

/// Entitlements as (key, value) strings.
type Strings = Vec<(String, String)>;

#[derive(Default)]
struct Store {
    build: Option<String>,
    profile: Option<PathBuf>,
    entitlements: Vec<(String, String)>,
    /// Each extension's profile and the entitlements from it, by its id.
    extensions: Vec<(String, Option<PathBuf>, Strings)>,
}

fn bundle_command(args: &[String]) -> Result<()> {
    let a = Args::options(args, &["--bin", "--sign", "--out", "--build"], &["--debug", "--universal", "--zip", "--app-store", "--dry-run"])?;
    let project = Project::load(a.value("--bin"))?;
    if a.flag("--app-store") {
        return app_store(&project, a.value("--build"), a.flag("--dry-run"), a.value("--out").map(PathBuf::from));
    }
    if a.flag("--dry-run") || a.value("--build").is_some() {
        return Err("--dry-run and --build go with --app-store".into());
    }
    let sign = a.value("--sign").map(String::from).or_else(|| project.sign.clone()).unwrap_or_else(|| "-".into());
    let app = bundle(&project, &BundleOptions { release: !a.flag("--debug"), universal: a.flag("--universal"), sign, out: a.value("--out").map(PathBuf::from), store: None })?;
    if a.flag("--zip") {
        let zip = zip(&app)?;
        println!("{}", zip.display());
    }
    println!("{}", app.display());
    Ok(())
}

fn native_triple() -> &'static str {
    if cfg!(target_arch = "x86_64") { "x86_64-apple-darwin" } else { "aarch64-apple-darwin" }
}

/// The `.strings` file of language `lang` (`strings` with `{lang}`
/// filled in), for every language but English (whose text is the keys).
fn strings_file(p: &Project, lang: &str) -> Option<PathBuf> {
    let pattern = p.strings.as_ref().filter(|_| lang != "en")?;
    Some(p.dir.join(pattern.replace("{lang}", lang)))
}

/// The Shortcuts actions' metadata (`ferrokit_build::intents`) built with
/// `binary`, if the package has any: `<profile>/ferrokit/<package>/`.
fn intents_metadata(binary: &Path, package: &str) -> Option<PathBuf> {
    let metadata = binary.parent()?.join("ferrokit").join(package).join("Metadata.appintents");
    metadata.join("extract.actionsdata").exists().then_some(metadata)
}

/// Builds the binary and makes the signed .app; its path.
fn bundle(p: &Project, o: &BundleOptions) -> Result<PathBuf> {
    let profile = if o.release { "release" } else { "debug" };
    // Sparkle, unless the App Store does the updating.
    let sparkle = match (&p.updates, &o.store) {
        (Some(u), None) => Some(u.sparkle_dir()?),
        (Some(_), Some(_)) => {
            eprintln!("    note: the Mac App Store updates the app: Sparkle and the feed are left out");
            None
        }
        (None, _) => None,
    };
    let triples: Vec<&str> = if o.universal { vec!["aarch64-apple-darwin", "x86_64-apple-darwin"] } else { vec![] };
    if !triples.is_empty() {
        let installed = output("rustup", &["target", "list", "--installed"], None).unwrap_or_default();
        if let Some(t) = triples.iter().find(|t| !installed.lines().any(|l| l.trim() == **t) && **t != native_triple()) {
            return Err(format!("the Rust target {t} isn't installed: rustup target add {t}"));
        }
    }
    // A binary of the package, for each architecture asked for.
    let build_bin = |bin: &str, features: Option<&str>| -> Result<Vec<PathBuf>> {
        step(&format!("Building {bin} ({profile})"));
        let mut binaries = Vec::new();
        for t in if triples.is_empty() { vec![None] } else { triples.iter().map(|t| Some(*t)).collect() } {
            let mut args = vec!["build", "-p", &p.package, "--bin", bin];
            if let Some(f) = features {
                args.extend(["--features", f]);
            }
            if let Some(t) = t {
                args.extend(["--target", t]);
            }
            if o.release {
                args.push("--release");
            }
            cargo_build(p, &args)?;
            binaries.push(match t {
                Some(t) => p.target_dir.join(t).join(profile).join(bin),
                None => p.target_dir.join(profile).join(bin),
            });
        }
        Ok(binaries)
    };
    let binaries = build_bin(&p.bin, p.features.as_deref())?;
    let ext_binaries: Vec<Vec<PathBuf>> = p.extensions.iter().map(|e| build_bin(&e.bin, e.features.as_deref())).collect::<Result<_>>()?;
    // One file for every architecture.
    let place = |binaries: &[PathBuf], exe: &Path| -> Result<()> {
        if binaries.len() == 1 {
            std::fs::copy(&binaries[0], exe).map(|_| ()).map_err(|e| format!("{}: {e}", binaries[0].display()))
        } else {
            let mut args = vec!["-create".to_string()];
            args.extend(binaries.iter().map(|b| b.to_string_lossy().into_owned()));
            args.extend(["-output".into(), exe.to_string_lossy().into_owned()]);
            sh("lipo", &args.iter().map(String::as_str).collect::<Vec<_>>(), None)
        }
    };

    step(&format!("Bundling {}.app", p.display));
    let out = o.out.clone().unwrap_or_else(|| p.target_dir.join(profile).join("bundle"));
    let app = out.join(format!("{}.app", p.display));
    // Replaced, never updated in place: macOS kills a binary rewritten under
    // a cached signature.
    if app.exists() {
        std::fs::remove_dir_all(&app).map_err(|e| format!("{}: {e}", app.display()))?;
    }
    let (macos, resources) = (app.join("Contents/MacOS"), app.join("Contents/Resources"));
    std::fs::create_dir_all(&macos).and_then(|_| std::fs::create_dir_all(&resources)).map_err(|e| e.to_string())?;
    place(&binaries, &macos.join(&p.bin))?;
    // Shortcuts actions: the metadata ferrokit-build made beside the binary.
    if let Some(metadata) = intents_metadata(&binaries[0], &p.package) {
        sh("ditto", &[&metadata.to_string_lossy(), &resources.join("Metadata.appintents").to_string_lossy()], None)?;
    }
    let icon = match &p.icon {
        Some(icon) => make_icon(icon, &resources)?,
        None => Icon::None,
    };
    let build = o.store.as_ref().and_then(|s| s.build.as_deref());
    std::fs::write(app.join("Contents/Info.plist"), info_plist(p, icon, build, sparkle.is_some())).map_err(|e| e.to_string())?;
    sh("plutil", &["-lint", "-s", &app.join("Contents/Info.plist").to_string_lossy()], None)?;
    std::fs::write(app.join("Contents/PkgInfo"), "APPL????").map_err(|e| e.to_string())?;
    // An .lproj folder per language: how macOS learns the app is localised.
    for lang in std::iter::once("en").chain(p.languages.iter().map(String::as_str)).filter(|_| !p.languages.is_empty()) {
        let dir = resources.join(format!("{lang}.lproj"));
        std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join("InfoPlist.strings"), "")).map_err(|e| e.to_string())?;
        if let Some(file) = strings_file(p, lang) {
            let target = dir.join("Localizable.strings");
            std::fs::copy(&file, &target).map_err(|e| format!("`strings` for {lang}: {}: {e}", file.display()))?;
            sh("plutil", &["-lint", "-s", &target.to_string_lossy()], None)?;
        }
    }
    let framework = app.join("Contents/Frameworks/Sparkle.framework");
    if let Some(dir) = &sparkle {
        std::fs::create_dir_all(app.join("Contents/Frameworks")).map_err(|e| e.to_string())?;
        // ditto keeps the framework's symbolic links.
        sh("ditto", &[&dir.join("Sparkle.framework").to_string_lossy(), &framework.to_string_lossy()], None)?;
    }
    if let Some(profile) = o.store.as_ref().and_then(|s| s.profile.as_ref()) {
        std::fs::copy(profile, app.join("Contents/embedded.provisionprofile")).map_err(|e| format!("{}: {e}", profile.display()))?;
    }
    // Extensions: an .appex each in PlugIns, with its own Info.plist (and
    // its own profile for the App Store).
    let mut appexes = Vec::new();
    for (e, binaries) in p.extensions.iter().zip(&ext_binaries) {
        let appex = app.join("Contents/PlugIns").join(format!("{}.appex", e.name));
        std::fs::create_dir_all(appex.join("Contents/MacOS")).map_err(|e| e.to_string())?;
        place(binaries, &appex.join("Contents/MacOS").join(&e.bin))?;
        let plist = appex.join("Contents/Info.plist");
        std::fs::write(&plist, extension_plist(p, e, build)).map_err(|e| e.to_string())?;
        sh("plutil", &["-lint", "-s", &plist.to_string_lossy()], None)?;
        let store = o.store.as_ref().and_then(|s| s.extensions.iter().find(|(id, _, _)| *id == e.id));
        if let Some(profile) = store.and_then(|(_, p, _)| p.as_ref()) {
            std::fs::copy(profile, appex.join("Contents/embedded.provisionprofile")).map_err(|e| format!("{}: {e}", profile.display()))?;
        }
        appexes.push((appex, store.map(|(_, _, ent)| ent.clone()).unwrap_or_default()));
    }

    step(if o.sign == "-" { "Signing (ad hoc)" } else { "Signing" });
    let app_s = app.to_string_lossy().into_owned();
    // Nothing copied in keeps its extended attributes: a provisioning
    // profile or an icon downloaded with a browser carries a quarantine
    // mark, which the App Store refuses inside an app.
    let _ = Command::new("xattr").args(["-cr", &app_s]).status();
    let entitlements = out.join(format!("{}.entitlements", p.bin));
    let entitlements_s = entitlements.to_string_lossy().into_owned();
    // The hardened runtime is for Developer ID; the App Store's sandbox
    // takes its place there.
    let mut args = if o.store.is_some() { vec!["--force", "--sign", &o.sign] } else { vec!["--force", "--options", "runtime", "--sign", &o.sign] };
    if sparkle.is_some() {
        // Sparkle's own programs first, inside out (as Sparkle's docs sign
        // them), with the app's identity; the app's signature seals them.
        let versions = framework.join("Versions/B");
        let parts = [
            (versions.join("XPCServices/Installer.xpc"), false),
            (versions.join("XPCServices/Downloader.xpc"), true),
            (versions.join("Autoupdate"), false),
            (versions.join("Updater.app"), false),
            (framework.clone(), false),
        ];
        for (part, keep_entitlements) in parts {
            let part = part.to_string_lossy().into_owned();
            let mut a = vec!["--force", "--options", "runtime", "--sign", &o.sign];
            if keep_entitlements {
                a.push("--preserve-metadata=entitlements");
            }
            if o.sign != "-" {
                a.push("--timestamp");
            }
            a.push(&part);
            sh("codesign", &a, None)?;
        }
    }
    // Extensions before the app, whose signature seals them: each in the
    // App Sandbox (as macOS requires), reading the files it's given.
    for (appex, store_ids) in &appexes {
        let name = appex.file_stem().map(|n| n.to_string_lossy().replace(' ', "-")).unwrap_or_default();
        let file = out.join(format!("{name}.entitlements"));
        let strings: Vec<(&str, &str)> = store_ids.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        std::fs::write(&file, entitlements_plist(&["com.apple.security.app-sandbox", "com.apple.security.files.user-selected.read-only"], &strings, &[])).map_err(|e| e.to_string())?;
        let (file_s, appex_s) = (file.to_string_lossy().into_owned(), appex.to_string_lossy().into_owned());
        let mut a = if o.store.is_some() { vec!["--force", "--sign", &o.sign] } else { vec!["--force", "--options", "runtime", "--sign", &o.sign] };
        a.extend(["--entitlements", &file_s]);
        if o.sign != "-" {
            a.push("--timestamp");
        }
        a.push(&appex_s);
        sh("codesign", &a, None)?;
    }
    let mut trues = if p.sandbox { sandbox_entitlements(p.network) } else { vec![] };
    if sparkle.is_some() && o.sign == "-" {
        // Ad hoc code has no team, so library validation (part of the
        // hardened runtime) would refuse Sparkle; signed with a Developer
        // ID, the app and Sparkle share the team and need no exception.
        trues.push("com.apple.security.cs.disable-library-validation");
    }
    if !trues.is_empty() || !p.entitlements.is_empty() {
        let extra: Vec<(&str, &str)> = o.store.iter().flat_map(|s| s.entitlements.iter().map(|(k, v)| (k.as_str(), v.as_str()))).collect();
        // A sandboxed app reaches Sparkle's installer through these services.
        let services: Vec<String> = if sparkle.is_some() && p.sandbox { vec![format!("{}-spks", p.id), format!("{}-spki", p.id)] } else { vec![] };
        let arrays: Vec<(&str, &[String])> = if services.is_empty() { vec![] } else { vec![("com.apple.security.temporary-exception.mach-lookup.global-name", &services)] };
        // The app's own entitlements last (printing, a usage it declares).
        let own: String = p.entitlements.iter().map(|(k, v)| Extra::xml(k, v)).collect();
        let file = entitlements_plist(&trues, &extra, &arrays).replace("</dict>\n</plist>\n", &format!("{own}</dict>\n</plist>\n"));
        std::fs::write(&entitlements, file).map_err(|e| e.to_string())?;
        args.extend(["--entitlements", &entitlements_s]);
    }
    if o.sign != "-" {
        args.push("--timestamp");
    }
    args.push(&app_s);
    sh("codesign", &args, None)?;
    sh("codesign", &["--verify", "--strict", "--deep", &app_s], None)?;
    Ok(app)
}

/// The App Sandbox's entitlements: files the user chooses (open and save
/// panels, dropped files), app-scoped security bookmarks so Open Recent and
/// reopening at launch reach them again, and outgoing network if asked.
fn sandbox_entitlements(network: bool) -> Vec<&'static str> {
    let mut keys = vec!["com.apple.security.app-sandbox", "com.apple.security.files.user-selected.read-write", "com.apple.security.files.bookmarks.app-scope"];
    if network {
        keys.push("com.apple.security.network.client");
    }
    keys
}

/// An entitlements file: `trues` set to true, then strings and arrays.
fn entitlements_plist(trues: &[&str], strings: &[(&str, &str)], arrays: &[(&str, &[String])]) -> String {
    let mut body: String = trues.iter().map(|k| format!("    <key>{k}</key>\n    <true/>\n")).collect();
    body.extend(strings.iter().map(|(k, v)| format!("    <key>{}</key>\n    <string>{}</string>\n", xml(k), xml(v))));
    body.extend(arrays.iter().map(|(k, vs)| {
        let items: String = vs.iter().map(|v| format!("        <string>{}</string>\n", xml(v))).collect();
        format!("    <key>{}</key>\n    <array>\n{items}    </array>\n", xml(k))
    }));
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n{body}</dict>\n</plist>\n")
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn info_plist(p: &Project, icon: Icon, build: Option<&str>, sparkle: bool) -> String {
    let key = |k: &str, v: &str| format!("  <key>{k}</key><string>{}</string>\n", xml(v));
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n",
    );
    s += &key("CFBundleDevelopmentRegion", "en");
    s += &key("CFBundleIdentifier", &p.id);
    s += &key("CFBundleName", &p.display);
    s += &key("CFBundleDisplayName", &p.display);
    s += &key("CFBundleExecutable", &p.bin);
    s += &key("CFBundleInfoDictionaryVersion", "6.0");
    s += &key("CFBundlePackageType", "APPL");
    s += &key("CFBundleShortVersionString", &p.version);
    s += &key("CFBundleVersion", build.unwrap_or(&p.version));
    s += &key("LSMinimumSystemVersion", &p.min_macos);
    s += &key("NSPrincipalClass", "NSApplication");
    s += "  <key>NSHighResolutionCapable</key><true/>\n  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>\n";
    if icon != Icon::None {
        s += &key("CFBundleIconFile", "AppIcon");
    }
    if icon == Icon::Catalog {
        // macOS 26 takes the icon (with its dark, tinted and clear looks)
        // from Assets.car; earlier systems from AppIcon.icns.
        s += &key("CFBundleIconName", "AppIcon");
    }
    if let Some(c) = &p.category {
        s += &key("LSApplicationCategoryType", c);
    }
    if let Some(u) = p.updates.as_ref().filter(|_| sparkle) {
        // Sparkle's settings: where to look, and the key updates are signed with.
        s += &key("SUFeedURL", &u.feed);
        s += &key("SUPublicEDKey", &u.public_key);
        if p.sandbox {
            // Sandboxed, Sparkle installs (and downloads, without network
            // access) through its XPC services.
            s += "  <key>SUEnableInstallerLauncherService</key><true/>\n";
            if !p.network {
                s += "  <key>SUEnableDownloaderService</key><true/>\n";
            }
        }
    }
    if !p.languages.is_empty() {
        // Its languages, so macOS shows it (and AppKit's own panels and
        // menu items) in the user's language when it has it.
        let langs: String = std::iter::once("en").chain(p.languages.iter().map(String::as_str)).map(|l| format!("<string>{}</string>", xml(l))).collect();
        s += &format!("  <key>CFBundleLocalizations</key><array>{langs}</array>\n");
    }
    if !p.url_schemes.is_empty() {
        // Its URL schemes: macOS opens `scheme://…` links with the app
        // (ferrokit's App::on_open_url gets them).
        let schemes: String = p.url_schemes.iter().map(|s| format!("<string>{}</string>", xml(s))).collect();
        s += &format!(
            "  <key>CFBundleURLTypes</key><array><dict><key>CFBundleURLName</key><string>{}</string><key>CFBundleURLSchemes</key><array>{schemes}</array></dict></array>\n",
            xml(&p.id)
        );
    }
    if !p.documents.is_empty() {
        // Editor role, Alternate rank: offered for these files, never made
        // their default without the user choosing it.
        s += "  <key>CFBundleDocumentTypes</key><array>\n";
        for d in &p.documents {
            let exts: String = d.extensions.iter().map(|e| format!("<string>{}</string>", xml(e))).collect();
            let types = d.uti.as_ref().map_or(String::new(), |u| format!("<key>LSItemContentTypes</key><array><string>{}</string></array>", xml(u)));
            s += &format!(
                "    <dict><key>CFBundleTypeName</key><string>{}</string><key>CFBundleTypeRole</key><string>{}</string><key>LSHandlerRank</key><string>Alternate</string>{types}<key>CFBundleTypeExtensions</key><array>{exts}</array></dict>\n",
                xml(&d.name),
                xml(&d.role)
            );
            // Files beside a document that the app may open with it (a
            // database's journal): the sandbox lets the app reach them
            // through a file presenter (ferrokit's `related_files`).
            if !d.related.is_empty() {
                let exts: String = d.extensions.iter().flat_map(|e| d.related.iter().map(move |r| format!("<string>{}{}</string>", xml(e), xml(r)))).collect();
                s += &format!(
                    "    <dict><key>CFBundleTypeName</key><string>{} (related)</string><key>CFBundleTypeRole</key><string>Editor</string><key>LSHandlerRank</key><string>None</string><key>NSIsRelatedItemType</key><true/><key>CFBundleTypeExtensions</key><array>{exts}</array></dict>\n",
                    xml(&d.name)
                );
            }
        }
        s += "  </array>\n";
    }
    let declared: Vec<&DocType> = p.documents.iter().filter(|d| d.uti.is_some()).collect();
    if !declared.is_empty() {
        // Imported, not exported: the app reads a kind of file others own
        // too; an app that exports the type wins over this.
        s += "  <key>UTImportedTypeDeclarations</key><array>\n";
        for d in declared {
            let exts: String = d.extensions.iter().map(|e| format!("<string>{}</string>", xml(e))).collect();
            let parents: String = d.conforms_to.iter().map(|c| format!("<string>{}</string>", xml(c))).collect();
            s += &format!(
                "    <dict><key>UTTypeIdentifier</key><string>{}</string><key>UTTypeDescription</key><string>{}</string><key>UTTypeConformsTo</key><array>{parents}</array><key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array>{exts}</array></dict></dict>\n",
                xml(d.uti.as_deref().unwrap_or_default()),
                xml(&d.name)
            );
        }
        s += "  </array>\n";
    }
    // The app's own keys last (a usage description, export compliance).
    for (k, v) in &p.plist {
        s += &Extra::xml(k, v);
    }
    s += "</dict></plist>\n";
    s
}

/// An extension's Info.plist: its identity (versioned with the app), and
/// what it extends.
fn extension_plist(p: &Project, e: &Extension, build: Option<&str>) -> String {
    let key = |k: &str, v: &str| format!("  <key>{k}</key><string>{}</string>\n", xml(v));
    let mut s = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n",
    );
    s += &key("CFBundleDevelopmentRegion", "en");
    s += &key("CFBundleIdentifier", &e.id);
    s += &key("CFBundleName", &e.name);
    s += &key("CFBundleDisplayName", &e.name);
    s += &key("CFBundleExecutable", &e.bin);
    s += &key("CFBundleInfoDictionaryVersion", "6.0");
    // An extension is an XPC service's kind of bundle.
    s += &key("CFBundlePackageType", "XPC!");
    s += &key("CFBundleShortVersionString", &p.version);
    s += &key("CFBundleVersion", build.unwrap_or(&p.version));
    s += &key("LSMinimumSystemVersion", &p.min_macos);
    if !p.languages.is_empty() {
        let langs: String = std::iter::once("en").chain(p.languages.iter().map(String::as_str)).map(|l| format!("<string>{}</string>", xml(l))).collect();
        s += &format!("  <key>CFBundleLocalizations</key><array>{langs}</array>\n");
    }
    let (point, class) = e.kind.point_and_class();
    let types: String = e.content_types.iter().map(|t| format!("<string>{}</string>", xml(t))).collect();
    let attributes = match e.kind {
        ExtensionKind::QuickLookPreview => format!("<key>QLSupportedContentTypes</key><array>{types}</array><key>QLSupportsSearchableItems</key><false/>"),
    };
    s += &format!(
        "  <key>NSExtension</key><dict><key>NSExtensionAttributes</key><dict>{attributes}</dict><key>NSExtensionPointIdentifier</key><string>{point}</string><key>NSExtensionPrincipalClass</key><string>{class}</string></dict>\n"
    );
    s += "</dict></plist>\n";
    s
}

/// What the bundle's icon is made of.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Icon {
    None,
    /// `AppIcon.icns` alone.
    File,
    /// `Assets.car` (from an Icon Composer document) and `AppIcon.icns`.
    Catalog,
}

/// The icon in `resources`: an .icns from a square PNG (or a copy of an
/// .icns), or an Icon Composer document compiled by Xcode's `actool`.
fn make_icon(icon: &Path, resources: &Path) -> Result<Icon> {
    let out = resources.join("AppIcon.icns");
    match icon.extension().and_then(|e| e.to_str()) {
        Some("icon") => {
            if !icon.join("icon.json").is_file() {
                return Err(format!("{} isn't an Icon Composer document (no icon.json)", icon.display()));
            }
            // actool names the icon after the document: copy it in as AppIcon.icon.
            let tmp = std::env::temp_dir().join(format!("cargo-ferrokit-{}", std::process::id()));
            let doc = tmp.join("AppIcon.icon");
            let _ = std::fs::remove_dir_all(&doc);
            std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
            sh("ditto", &[&icon.to_string_lossy(), &doc.to_string_lossy()], None)?;
            let plist = tmp.join("partial.plist");
            let args = [
                "actool",
                &*doc.to_string_lossy(),
                "--compile",
                &*resources.to_string_lossy(),
                "--platform",
                "macosx",
                "--minimum-deployment-target",
                "15.0",
                "--app-icon",
                "AppIcon",
                "--output-partial-info-plist",
                &*plist.to_string_lossy(),
                "--errors",
                "--warnings",
                "--output-format",
                "human-readable-text",
            ]
            .map(String::from);
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let Some((mut cmd, version)) = actool() else {
                let _ = std::fs::remove_dir_all(&tmp);
                return Err(format!("{} needs Xcode's actool (install Xcode, or use a PNG icon)", icon.display()));
            };
            if version < 26 {
                // Older actools know no Icon Composer documents: they succeed and write nothing.
                let _ = std::fs::remove_dir_all(&tmp);
                return Err(format!("{} needs Xcode 26 or later to compile (its actool is {version}); or use a PNG icon", icon.display()));
            }
            eprintln!("    \x1b[2mxcrun {}\x1b[0m", args.join(" "));
            let result = cmd.args(&args).output().map_err(|e| format!("couldn't run actool: {e}"));
            let _ = std::fs::remove_dir_all(&tmp);
            let result = result?;
            let text = String::from_utf8_lossy(&result.stdout).into_owned() + &String::from_utf8_lossy(&result.stderr);
            if !result.status.success() || text.contains(": error:") || !resources.join("Assets.car").is_file() || !out.is_file() {
                return Err(format!("actool couldn't compile {}:\n{}", icon.display(), text.trim_end()));
            }
            Ok(Icon::Catalog)
        }
        Some("icns") => std::fs::copy(icon, &out).map(|_| Icon::File).map_err(|e| format!("{}: {e}", icon.display())),
        Some("png") => {
            let set = std::env::temp_dir().join(format!("cargo-ferrokit-{}", std::process::id())).join("AppIcon.iconset");
            std::fs::create_dir_all(&set).map_err(|e| e.to_string())?;
            let src = icon.to_string_lossy().into_owned();
            let sizes = || -> Result<()> {
                for size in [16, 32, 128, 256, 512] {
                    for (scale, suffix) in [(1, ""), (2, "@2x")] {
                        let px = (size * scale).to_string();
                        let dst = set.join(format!("icon_{size}x{size}{suffix}.png"));
                        output("sips", &["-z", &px, &px, &src, "--out", &dst.to_string_lossy()], None)?;
                    }
                }
                sh("iconutil", &["-c", "icns", &set.to_string_lossy(), "-o", &out.to_string_lossy()], None)
            };
            let result = sizes();
            let _ = std::fs::remove_dir_all(set.parent().unwrap());
            result.map(|_| Icon::File)
        }
        _ => Err(format!("the icon {} must be a .png, .icns or .icon", icon.display())),
    }
}

/// Xcode's actool, ready to run, and its major version. It comes with Xcode,
/// not the command line tools: the Xcode in /Applications is used when
/// xcode-select points at those.
fn actool() -> Option<(Command, u32)> {
    let xcode = Path::new("/Applications/Xcode.app/Contents/Developer");
    let own = output("xcrun", &["--find", "actool"], None).is_ok();
    if !own && !xcode.exists() {
        return None;
    }
    let mut cmd = Command::new("xcrun");
    if !own {
        cmd.env("DEVELOPER_DIR", xcode);
    }
    let mut probe = Command::new("xcrun");
    if !own {
        probe.env("DEVELOPER_DIR", xcode);
    }
    let text = String::from_utf8(probe.args(["actool", "--version"]).output().ok()?.stdout).ok()?;
    // <key>short-bundle-version</key> <string>26.1</string>
    let after = text.split("short-bundle-version").nth(1)?;
    let version = after.split("<string>").nth(1)?.split(['.', '<']).next()?.trim().parse().ok()?;
    Some((cmd, version))
}

/// `<app>.zip` next to the app (ditto, as the Finder's Compress does).
fn zip(app: &Path) -> Result<PathBuf> {
    let zip = app.with_extension("zip");
    let _ = std::fs::remove_file(&zip);
    sh("ditto", &["-c", "-k", "--sequesterRsrc", "--keepParent", &app.to_string_lossy(), &zip.to_string_lossy()], None)?;
    Ok(zip)
}

// ---- the Mac App Store ----

/// What an App Store provisioning profile says: (application identifier,
/// team identifier), from its entitlements as JSON.
fn profile_ids(entitlement: impl Fn(&str) -> Option<String>) -> Result<(String, String)> {
    let get = |keys: &[&str]| keys.iter().find_map(|k| entitlement(k));
    let app = get(&["com.apple.application-identifier", "application-identifier"]).ok_or("the profile names no application identifier")?;
    let team = get(&["com.apple.developer.team-identifier"]).or_else(|| app.split_once('.').map(|(t, _)| t.to_string())).ok_or("the profile names no team")?;
    Ok((app, team))
}

/// Reads a provisioning profile's identifiers (decoding it doesn't need
/// the keychain) and checks it's for this app.
fn read_profile(path: &Path, bundle_id: &str) -> Result<(String, String)> {
    let Profile { app, team, platforms, .. } = decode_profile(path)?;
    if !platforms.is_empty() && !platforms.iter().any(|p| p == "OSX") {
        return Err(format!("{} is a profile for {}, not macOS: make a Mac App Store profile at developer.apple.com", path.display(), platforms.join(", ")));
    }
    if app != format!("{team}.{bundle_id}") {
        return Err(format!("{} is for {app}, but this app is {team}.{bundle_id}: make a profile for this bundle id (or fix `id`)", path.display()));
    }
    Ok((app, team))
}

/// What kind of distribution a provisioning profile is for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ProfileKind {
    AppStore,
    /// Lists the Macs it runs on.
    Development,
    /// Runs on every Mac (Developer ID).
    DeveloperId,
}

/// A provisioning profile, as `doctor` and `bundle --app-store` read it.
#[derive(Debug, Clone, PartialEq)]
struct Profile {
    name: String,
    /// The application identifier, `TEAM.bundle.id`.
    app: String,
    team: String,
    /// "OSX", "iOS"…
    platforms: Vec<String>,
    kind: ProfileKind,
    /// When it expires, as `2027-11-08T18:03:49Z`.
    expires: String,
    /// The SHA-1 of each certificate it allows to sign (upper case, as the
    /// keychain lists them).
    certificates: Vec<String>,
}

/// Decodes a provisioning profile (doesn't need the keychain) and reads it.
fn decode_profile(path: &Path) -> Result<Profile> {
    let decoded = output("security", &["cms", "-D", "-i", &path.to_string_lossy()], None).map_err(|e| format!("{} isn't a provisioning profile: {e}", path.display()))?;
    let tmp = temp_path("profile", "plist");
    std::fs::write(&tmp, decoded).map_err(|e| e.to_string())?;
    let profile = profile_from_plist(&tmp);
    let _ = std::fs::remove_file(&tmp);
    profile
}

/// A unique file in the temporary folder.
fn temp_path(what: &str, extension: &str) -> PathBuf {
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("cargo-ferrokit-{what}-{}-{n}.{extension}", std::process::id()))
}

/// Reads a decoded profile's plist.
fn profile_from_plist(plist: &Path) -> Result<Profile> {
    // PlistBuddy reads the same on every macOS (plutil's `-extract … json`
    // fails on macOS 15). Data prints as its bytes, dates in the local
    // format, so those come as XML (`-x`).
    let file = plist.to_string_lossy();
    let get = |path: &str, xml: bool| -> Option<Vec<u8>> {
        let command = format!("Print :{path}");
        let mut args = vec!["-c", &command, &*file];
        if xml {
            args.insert(0, "-x");
        }
        let out = std::process::Command::new("/usr/libexec/PlistBuddy").args(&args).output().ok()?;
        let mut bytes = out.stdout;
        // PlistBuddy ends what it prints with a newline.
        if bytes.last() == Some(&b'\n') {
            bytes.pop();
        }
        out.status.success().then_some(bytes)
    };
    let text = |path: &str| get(path, false).map(|b| String::from_utf8_lossy(&b).trim().to_string());
    let (app, team) = profile_ids(|key| text(&format!("Entitlements:{key}")))?;
    let platforms = (0..).map_while(|i| text(&format!("Platform:{i}"))).collect();
    let kind = if get("ProvisionedDevices", false).is_some() {
        ProfileKind::Development
    } else if text("ProvisionsAllDevices").is_some_and(|v| v == "true") {
        ProfileKind::DeveloperId
    } else {
        ProfileKind::AppStore
    };
    let certificates = (0..).map_while(|i| get(&format!("DeveloperCertificates:{i}"), false)).map(|der| sha1(&der)).collect::<Result<_>>()?;
    let expires = get("ExpirationDate", true)
        .and_then(|xml| {
            let xml = String::from_utf8_lossy(&xml).into_owned();
            Some(xml.split_once("<date>")?.1.split_once("</date>")?.0.to_string())
        })
        .unwrap_or_default();
    Ok(Profile { name: text("Name").unwrap_or_default(), app, team, platforms, kind, expires, certificates })
}

/// The SHA-1 of `bytes`, in upper-case hex (as `security find-identity` shows).
fn sha1(bytes: &[u8]) -> Result<String> {
    let tmp = temp_path("certificate", "der");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    let out = output("shasum", &["-a", "1", &tmp.to_string_lossy()], None);
    let _ = std::fs::remove_file(&tmp);
    Ok(out?.split_whitespace().next().unwrap_or_default().to_ascii_uppercase())
}

/// `bundle --app-store`: a universal, sandboxed app with its profile, then
/// a signed installer package for App Store Connect.
fn app_store(p: &Project, build: Option<&str>, dry_run: bool, out: Option<PathBuf>) -> Result<()> {
    if !p.sandbox {
        return Err("the Mac App Store needs the App Sandbox: set `sandbox = true` in [package.metadata.ferrokit]".into());
    }
    if p.category.is_none() {
        return Err("the Mac App Store needs a category: set `category = \"public.app-category.…\"` in [package.metadata.ferrokit]".into());
    }
    if let Some(b) = build.filter(|b| b.is_empty() || !b.split('.').all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))) {
        return Err(format!("--build {b}: numbers and dots, as 42 or 1.2.42"));
    }
    let missing = |what: &str, key: &str| format!("the Mac App Store needs {what}: set `{key}` in [package.metadata.ferrokit] (`cargo ferrokit doctor --app-store` lists all that's missing, and how to set it up)");
    let mut notes = Vec::new();
    let sign = match (&p.app_store_sign, dry_run) {
        (Some(s), false) => s.clone(),
        (None, false) => return Err(missing("an Apple Distribution identity", "app-store-sign")),
        (s, true) => {
            if s.is_none() {
                notes.push(missing("an Apple Distribution identity", "app-store-sign"));
            }
            "-".into()
        }
    };
    let installer = match (&p.installer_sign, dry_run) {
        (Some(s), _) => s.clone(),
        (None, false) => return Err(missing("an installer identity", "installer-sign")),
        (None, true) => {
            notes.push(missing("an installer identity", "installer-sign"));
            "<installer-sign>".into()
        }
    };
    let mut store = Store { build: build.map(String::from), ..Store::default() };
    match &p.provisioning_profile {
        Some(path) => {
            let (app, team) = read_profile(path, &p.id)?;
            store.entitlements = vec![("com.apple.application-identifier".into(), app), ("com.apple.developer.team-identifier".into(), team)];
            store.profile = Some(path.clone());
        }
        None if dry_run => notes.push(missing("a provisioning profile", "provisioning-profile")),
        None => return Err(missing("a provisioning profile", "provisioning-profile")),
    }
    for e in &p.extensions {
        let missing = format!("the Mac App Store needs a provisioning profile for the extension {} ({}): set `provisioning-profile` in its [[package.metadata.ferrokit.extensions]]", e.name, e.id);
        match &e.provisioning_profile {
            Some(path) => {
                let (app, team) = read_profile(path, &e.id)?;
                let ids = vec![("com.apple.application-identifier".into(), app), ("com.apple.developer.team-identifier".into(), team)];
                store.extensions.push((e.id.clone(), Some(path.clone()), ids));
            }
            None if dry_run => notes.push(missing),
            None => return Err(missing),
        }
    }
    let app = bundle(p, &BundleOptions { release: true, universal: true, sign: sign.clone(), out, store: Some(store) })?;
    let pkg = app.with_extension("pkg");
    let (app_s, pkg_s) = (app.to_string_lossy().into_owned(), pkg.to_string_lossy().into_owned());
    let productbuild = ["--component", app_s.as_str(), "/Applications", "--sign", installer.as_str(), pkg_s.as_str()];
    if dry_run {
        // The package itself, unsigned: what packaging would make.
        let _ = std::fs::remove_file(&pkg);
        sh_quiet("productbuild", &["--component", &app_s, "/Applications", &pkg_s])?;
        step("Dry run: signed ad hoc, package unsigned; with your identities it would run");
        eprintln!("    codesign --force --sign {:?} --entitlements … --timestamp {app_s:?}", p.app_store_sign.as_deref().unwrap_or("<app-store-sign>"));
        eprintln!("    productbuild {}", productbuild.map(|a| format!("{a:?}")).join(" "));
        for n in &notes {
            eprintln!("    note: {n}");
        }
        println!("{}", pkg.display());
        return Ok(());
    }
    step("Packaging for App Store Connect");
    let _ = std::fs::remove_file(&pkg);
    sh_quiet("productbuild", &productbuild)?;
    eprintln!("    upload it with Transporter (from the Mac App Store), or: xcrun altool --upload-package {pkg_s:?} …");
    println!("{}", pkg.display());
    Ok(())
}

// ---- doctor ----

/// A signing identity in the keychain (`security find-identity`).
#[derive(Debug, Clone, PartialEq)]
struct Identity {
    sha1: String,
    name: String,
    /// Not expired, revoked or untrusted.
    valid: bool,
}

impl Identity {
    /// The team in the name's last parentheses (`… (2L8KW7JVKW)`).
    fn team(&self) -> Option<&str> {
        let open = self.name.rfind('(')?;
        self.name[open + 1..].strip_suffix(')')
    }
}

/// The identities in `security find-identity`'s output, each once. Without
/// `-v` it lists the invalid ones too, with the reason after the name.
fn parse_identities(text: &str) -> Vec<Identity> {
    let mut found: Vec<Identity> = Vec::new();
    for line in text.lines() {
        let Some((_, rest)) = line.trim_start().split_once(") ") else { continue };
        let Some((sha1, rest)) = rest.split_once(' ') else { continue };
        let Some((name, after)) = rest.strip_prefix('"').and_then(|r| r.rsplit_once('"')) else { continue };
        if sha1.len() != 40 || !sha1.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let valid = after.trim().is_empty();
        match found.iter_mut().find(|i| i.sha1 == sha1) {
            Some(seen) => seen.valid &= valid,
            None => found.push(Identity { sha1: sha1.to_ascii_uppercase(), name: name.into(), valid }),
        }
    }
    found
}

/// The two certificates the Mac App Store needs.
#[derive(Debug, Clone, Copy, PartialEq)]
enum CertKind {
    /// Signs the app.
    Distribution,
    /// Signs the installer package.
    Installer,
}

impl CertKind {
    fn is(self, i: &Identity) -> bool {
        let prefixes: &[&str] = match self {
            CertKind::Distribution => &["Apple Distribution:", "3rd Party Mac Developer Application:"],
            CertKind::Installer => &["3rd Party Mac Developer Installer:", "Mac Installer Distribution:"],
        };
        prefixes.iter().any(|p| i.name.starts_with(p))
    }

    fn key(self) -> &'static str {
        match self {
            CertKind::Distribution => "app-store-sign",
            CertKind::Installer => "installer-sign",
        }
    }

    /// Its name in Xcode's Manage Certificates and on developer.apple.com.
    fn title(self) -> &'static str {
        match self {
            CertKind::Distribution => "Apple Distribution",
            CertKind::Installer => "Mac Installer Distribution",
        }
    }

    fn how_to_make(self) -> String {
        format!(
            "make one in Xcode ▸ Settings ▸ Accounts ▸ your team ▸ Manage Certificates ▸ + ▸ {}, or at https://developer.apple.com/account/resources/certificates/add (both need a paid Apple Developer Program membership: https://developer.apple.com/programs/)",
            self.title()
        )
    }
}

/// One line of the report: fine, to fix, or for your information.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark {
    Ok,
    Fix,
    Note,
}

/// What `doctor` found outside the project.
struct Found {
    identities: Vec<Identity>,
    /// Each profile the project names, read (or why it couldn't be).
    profiles: Vec<(PathBuf, std::result::Result<Profile, String>)>,
    /// The width of the icon, when it's a PNG.
    icon_width: Option<u32>,
    /// The Rust targets a universal build needs that aren't installed.
    missing_targets: Vec<String>,
    transporter: bool,
    /// Now, as profiles write dates (`2026-12-12T10:00:00Z`).
    now: String,
}

type Section = (String, Vec<(Mark, String)>);

/// The identity a setting names, the way codesign finds it (a SHA-1 or a
/// part of the name), checked for its kind; or, with no setting, the one
/// to set.
fn certificate_line<'a>(kind: CertKind, wanted: Option<&str>, ids: &'a [Identity]) -> ((Mark, String), Option<&'a Identity>) {
    let key = kind.key();
    let Some(wanted) = wanted else {
        let have: Vec<&Identity> = ids.iter().filter(|i| i.valid && kind.is(i)).collect();
        let line = match have.as_slice() {
            [] => {
                // A first-timer's keychain often has the other kinds: say what they're for.
                let mut others: Vec<&str> = ids.iter().filter(|i| i.valid).filter_map(|i| i.name.split_once(':').map(|(k, _)| k)).collect();
                others.dedup();
                let aside = match others.split_last() {
                    None => String::new(),
                    Some((last, [])) => format!(" (the {last} one you have doesn't work for the store)"),
                    Some((last, rest)) => format!(" (the {} and {last} ones you have don't work for the store)", rest.join(", ")),
                };
                (Mark::Fix, format!("no {} certificate in your keychain{aside}: {}; then set `{key}` to its name", kind.title(), kind.how_to_make()))
            }
            [one] => (Mark::Fix, format!("`{key}` isn't set: your keychain has \"{}\", so set {key} = \"{}\"", one.name, one.name)),
            more => (Mark::Fix, format!("`{key}` isn't set: set it to one of {}", more.iter().map(|i| format!("\"{}\"", i.name)).collect::<Vec<_>>().join(", "))),
        };
        return (line, None);
    };
    let matches: Vec<&Identity> = ids.iter().filter(|i| i.sha1.eq_ignore_ascii_case(wanted) || i.name.contains(wanted)).collect();
    let valid: Vec<&Identity> = matches.iter().copied().filter(|i| i.valid).collect();
    match (valid.as_slice(), matches.first()) {
        ([one], _) if kind.is(one) => ((Mark::Ok, format!("{key}: \"{}\"", one.name)), Some(one)),
        ([one], _) => (
            (Mark::Fix, format!("{key} is \"{}\", which isn't a Mac App Store certificate: it needs an {} one; {}", one.name, kind.title(), kind.how_to_make())),
            None,
        ),
        ([], Some(old)) => ((Mark::Fix, format!("{key}: \"{}\" is in your keychain but has expired or was revoked: {}", old.name, kind.how_to_make())), None),
        ([], None) => {
            let have: Vec<String> = ids.iter().filter(|i| i.valid && kind.is(i)).map(|i| format!("\"{}\"", i.name)).collect();
            let instead = if have.is_empty() { kind.how_to_make() } else { format!("your keychain has {}", have.join(", ")) };
            ((Mark::Fix, format!("{key}: no certificate \"{wanted}\" in your keychain; {instead}")), None)
        }
        (more, _) => ((Mark::Fix, format!("{key} \"{wanted}\" matches {} certificates: give one's full name", more.len())), None),
    }
}

/// The lines about one provisioning profile: the app's or an extension's.
/// `place` says where the setting goes when it isn't the main table.
fn profile_lines(bundle_id: &str, place: &str, path: Option<&Path>, f: &Found, signer: Option<&Identity>) -> Vec<(Mark, String)> {
    let Some(path) = path else {
        return vec![(
            Mark::Fix,
            format!(
                "`provisioning-profile` isn't set{place}: register the bundle id {bundle_id} (https://developer.apple.com/account/resources/identifiers/add/bundleId), make a profile for it (https://developer.apple.com/account/resources/profiles/add ▸ Distribution ▸ Mac App Store Connect), download it next to Cargo.toml and set provisioning-profile = \"<its file>.provisionprofile\""
            ),
        )];
    };
    let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let profile = match f.profiles.iter().find(|(p, _)| p == path).map(|(_, r)| r) {
        Some(Ok(p)) => p,
        Some(Err(e)) => return vec![(Mark::Fix, e.clone())],
        None => return vec![(Mark::Fix, format!("{} isn't there", path.display()))],
    };
    let mut lines = Vec::new();
    let expired = !profile.expires.is_empty() && profile.expires.as_str() <= f.now.as_str();
    let day = profile.expires.get(..10).unwrap_or(&profile.expires);
    if expired {
        lines.push((Mark::Fix, format!("{file} (\"{}\") expired on {day}: make a new one at https://developer.apple.com/account/resources/profiles/list", profile.name)));
    } else {
        lines.push((Mark::Ok, format!("{file}: \"{}\", for {}, until {day}", profile.name, profile.app)));
    }
    if !profile.platforms.is_empty() && !profile.platforms.iter().any(|p| p == "OSX") {
        lines.push((Mark::Fix, format!("it's a profile for {}, not macOS: make a Mac one", profile.platforms.join(", "))));
    }
    match profile.kind {
        ProfileKind::AppStore => {}
        ProfileKind::Development => lines.push((Mark::Fix, "it's a development profile: the store needs a Distribution ▸ Mac App Store Connect one".into())),
        ProfileKind::DeveloperId => lines.push((Mark::Fix, "it's a Developer ID profile (for apps you share yourself): the store needs a Distribution ▸ Mac App Store Connect one".into())),
    }
    let expected = format!("{}.{bundle_id}", profile.team);
    if profile.app != expected {
        lines.push((Mark::Fix, format!("it's for {}, but this app is {expected}: make a profile for {bundle_id} (or fix `id`)", profile.app)));
    }
    match signer {
        Some(s) if profile.certificates.contains(&s.sha1) => lines.push((Mark::Ok, format!("it lets \"{}\" sign", s.name))),
        Some(s) => lines.push((
            Mark::Fix,
            format!("it doesn't list the certificate \"{}\": edit the profile at https://developer.apple.com/account/resources/profiles/list, tick that certificate, and download it again", s.name),
        )),
        None => lines.push((Mark::Note, "which certificate it allows is checked once app-store-sign is found".into())),
    }
    lines
}

/// The whole report, from the project's settings and what was found.
fn doctor_report(p: &Project, f: &Found) -> Vec<Section> {
    let mut settings = Vec::new();
    settings.push(if p.sandbox {
        (Mark::Ok, "the App Sandbox is on".into())
    } else {
        (Mark::Fix, "the App Sandbox is off: set `sandbox = true` (the store takes only sandboxed apps), then run the app and check that opening and saving files still works".into())
    });
    settings.push(match &p.category {
        Some(c) => (Mark::Ok, format!("category {c}")),
        None => (
            Mark::Fix,
            "no category: set `category = \"public.app-category.…\"` (the list: https://developer.apple.com/documentation/bundleresources/information-property-list/lsapplicationcategorytype)".into(),
        ),
    });
    settings.push(if p.id.starts_with("com.example.") {
        (Mark::Fix, format!("the bundle id {} is the template's: set `id` to your own (com.yourname.app); it can't change after the first upload", p.id))
    } else {
        (Mark::Ok, format!("bundle id {}", p.id))
    });
    let numbers = p.version.split('.').count() <= 3 && p.version.split('.').all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    settings.push(if numbers {
        (Mark::Ok, format!("version {}", p.version))
    } else {
        (Mark::Fix, format!("version {}: the store takes one to three numbers (1.0 or 1.2.3), with no pre-release part: change `version` in [package]", p.version))
    });
    settings.push(match (&p.icon, f.icon_width) {
        (None, _) => (Mark::Fix, "no icon: set `icon` (a 1024-pixel PNG, an .icns or an Icon Composer .icon); the store needs one".into()),
        (Some(i), _) if !i.exists() => (Mark::Fix, format!("the icon {} isn't there", i.display())),
        (Some(i), Some(w)) if w < 1024 => (Mark::Fix, format!("the icon {} is {w} pixels wide: the store needs 1024", i.display())),
        (Some(i), _) => (Mark::Ok, format!("icon {}", i.file_name().unwrap_or_default().to_string_lossy())),
    });
    settings.push(match p.plist.iter().find(|(k, _)| k == "ITSAppUsesNonExemptEncryption") {
        Some((_, v)) => (Mark::Ok, format!("ITSAppUsesNonExemptEncryption is {}", if *v == Extra::Bool(false) { "false" } else { "set" })),
        None => (
            Mark::Note,
            "App Store Connect will ask about encryption for each build. If the app uses none beyond Apple's own (HTTPS included), answer it once: ITSAppUsesNonExemptEncryption = false under [package.metadata.ferrokit.plist]".into(),
        ),
    });

    let (dist_line, signer) = certificate_line(CertKind::Distribution, p.app_store_sign.as_deref(), &f.identities);
    let (installer_line, installer) = certificate_line(CertKind::Installer, p.installer_sign.as_deref(), &f.identities);
    let mut certificates = vec![dist_line, installer_line];
    if let (Some(a), Some(b)) = (signer.and_then(Identity::team), installer.and_then(Identity::team))
        && a != b
    {
        certificates.push((Mark::Fix, format!("the two certificates are for different teams ({a} and {b}): use the same team's")));
    }

    let mut sections: Vec<Section> = vec![
        ("Settings ([package.metadata.ferrokit] in Cargo.toml)".into(), settings),
        ("Certificates (in your keychain)".into(), certificates),
        ("Provisioning profile".into(), profile_lines(&p.id, "", p.provisioning_profile.as_deref(), f, signer)),
    ];
    for e in &p.extensions {
        sections.push((
            format!("The extension {} ({})", e.name, e.id),
            profile_lines(&e.id, " in its [[package.metadata.ferrokit.extensions]]", e.provisioning_profile.as_deref(), f, signer),
        ));
    }
    let mut tools: Vec<(Mark, String)> = f.missing_targets.iter().map(|t| (Mark::Fix, format!("the Rust target {t} isn't installed (the store's build is universal): rustup target add {t}"))).collect();
    if f.missing_targets.is_empty() {
        tools.push((Mark::Ok, "Rust targets for Apple silicon and Intel".into()));
    }
    tools.push(if f.transporter {
        (Mark::Ok, "Transporter, to upload the package".into())
    } else {
        (Mark::Note, "Transporter uploads the package: get it from the Mac App Store (https://apps.apple.com/app/transporter/id1450874784)".into())
    });
    sections.push(("Tools".into(), tools));
    sections.push((
        "In App Store Connect (not checked from here)".into(),
        vec![
            (Mark::Note, format!("the app's record, with the bundle id {}: https://appstoreconnect.apple.com/apps ▸ + ▸ New App", p.id)),
            (Mark::Note, "each upload needs a higher build number: cargo ferrokit bundle --app-store --build <number>".into()),
        ],
    ));
    sections
}

/// `doctor --app-store`: checks what the Mac App Store needs, and says how
/// to set up what's missing.
fn doctor(args: &[String]) -> Result<()> {
    let a = Args::options(args, &["--bin"], &["--app-store"])?;
    if !a.flag("--app-store") {
        return Err("doctor checks one way of shipping so far: cargo ferrokit doctor --app-store".into());
    }
    let p = Project::load(a.value("--bin"))?;
    let mut paths: Vec<&Path> = p.provisioning_profile.iter().map(PathBuf::as_path).collect();
    paths.extend(p.extensions.iter().filter_map(|e| e.provisioning_profile.as_deref()));
    let profiles = paths.into_iter().filter(|path| path.exists()).map(|path| (path.to_path_buf(), decode_profile(path))).collect();
    let icon_width = p.icon.as_ref().filter(|i| i.extension().is_some_and(|e| e == "png")).and_then(|i| {
        let out = output("sips", &["-g", "pixelWidth", &i.to_string_lossy()], None).ok()?;
        out.split_whitespace().last()?.parse().ok()
    });
    let installed = output("rustup", &["target", "list", "--installed"], None).unwrap_or_default();
    let found = Found {
        identities: parse_identities(&output("security", &["find-identity", "-p", "basic"], None).unwrap_or_default()),
        profiles,
        icon_width,
        missing_targets: ["aarch64-apple-darwin", "x86_64-apple-darwin"].iter().filter(|t| !installed.lines().any(|l| l.trim() == **t)).map(|t| t.to_string()).collect(),
        transporter: Path::new("/Applications/Transporter.app").exists(),
        now: output("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"], None).unwrap_or_default().trim().into(),
    };
    let sections = doctor_report(&p, &found);
    print!("{}", report_text(&format!("The Mac App Store setup for {} ({})", p.display, p.id), &sections));
    match sections.iter().flat_map(|(_, l)| l).filter(|(m, _)| *m == Mark::Fix).count() {
        0 => {
            println!("\nReady: cargo ferrokit bundle --app-store --build <number>");
            Ok(())
        }
        n => Err(format!("{n} thing{} to fix before `cargo ferrokit bundle --app-store`", if n == 1 { "" } else { "s" })),
    }
}

/// The report as text: a heading, then each section's lines marked
/// ✓ (fine), ✗ (to fix) or · (to know).
fn report_text(title: &str, sections: &[Section]) -> String {
    let mut s = format!("{title}\n");
    for (heading, lines) in sections {
        s += &format!("\n{heading}\n");
        for (mark, text) in lines {
            let m = match mark {
                Mark::Ok => "✓",
                Mark::Fix => "✗",
                Mark::Note => "·",
            };
            s += &wrap(&format!("  {m} "), text, 4, 92);
        }
    }
    s
}

/// `lead` then `text`, wrapped at spaces to `width` columns, the later
/// lines indented to `indent` (a long URL stays whole).
fn wrap(lead: &str, text: &str, indent: usize, width: usize) -> String {
    let mut out = String::new();
    let mut line = lead.to_string();
    let mut fresh = true;
    for word in text.split_whitespace() {
        let len = line.chars().count();
        if !fresh && len + 1 + word.chars().count() > width {
            out += &line;
            out.push('\n');
            line = " ".repeat(indent);
            fresh = true;
        }
        if !fresh {
            line.push(' ');
        }
        line += word;
        fresh = false;
    }
    out + &line + "\n"
}

// ---- run ----

fn run(args: &[String]) -> Result<()> {
    let a = Args::options(args, &["--bin"], &["--release"])?;
    let project = Project::load(a.value("--bin"))?;
    let app = bundle(&project, &BundleOptions { release: a.flag("--release"), universal: false, sign: "-".into(), out: None, store: None })?;
    step(&format!("Running {}", project.display));
    // The bundle's own binary: macOS sees the app's name, icon and identity,
    // and its output stays in this terminal.
    let status = Command::new(app.join("Contents/MacOS").join(&project.bin)).args(&a.rest).status().map_err(|e| e.to_string())?;
    if status.success() { Ok(()) } else { Err(format!("{} exited with {status}", project.display)) }
}

// ---- preview ----

fn preview(args: &[String]) -> Result<()> {
    let a = Args::options(args, &["--bin"], &["--fresh", "--release"])?;
    let project = Project::load(a.value("--bin"))?;
    let options = BundleOptions { release: a.flag("--release"), universal: false, sign: "-".into(), out: None, store: None };
    let state = if a.flag("--fresh") {
        None
    } else {
        PreviewState::new().map_err(|e| eprintln!("signals will start afresh at each restart: {e}")).ok()
    };
    // FERROKIT_PREVIEW: windows keep their frames across restarts, and the
    // app doesn't take the focus at launch.
    let launch = |app: &Path| {
        let mut c = Command::new(app.join("Contents/MacOS").join(&project.bin));
        c.args(&a.rest).env("FERROKIT_PREVIEW", "1");
        if let Some(state) = &state {
            c.env("FERROKIT_PREVIEW_STATE", &state.path).env("FERROKIT_PREVIEW_ROOT", &project.root).env("FERROKIT_PREVIEW_PACKAGE", &project.dir);
        }
        c.spawn().map_err(|e| e.to_string())
    };
    let mut told = false;
    // Before the first build, which can take minutes: a file saved while it
    // runs is built next.
    let mut seen = sources(&project);
    let mut child = Some(launch(&bundle(&project, &options)?)?);
    step(&format!("Previewing {} (pid {}): save a file to rebuild and restart it; ⌃C stops", project.display, child.as_ref().map_or(0, |c| c.id())));
    built_lock(&project, &mut seen);
    loop {
        std::thread::sleep(Duration::from_millis(300));
        if let Some(c) = child.as_mut()
            && let Ok(Some(status)) = c.try_wait()
        {
            eprintln!("{} quit ({status}); save a file to start it again", project.display);
            child = None;
            if let Some(state) = &state {
                state.forget();
            }
        }
        if sources(&project) == seen {
            continue;
        }
        // An editor can write a save in steps: let it finish.
        std::thread::sleep(Duration::from_millis(200));
        seen = sources(&project);
        step("Rebuilding");
        let built = bundle(&project, &options);
        built_lock(&project, &mut seen);
        match built {
            Err(e) => eprintln!("\x1b[31mbuild failed\x1b[0m: {e}\n{} keeps running; fix it and save again", project.display),
            Ok(app) => {
                if let Some(mut old) = child.take() {
                    if let Some(state) = &state
                        && !state.ask()
                        && !std::mem::replace(&mut told, true)
                    {
                        eprintln!("{} didn't say what its signals hold, so they start afresh (it's busy, sandboxed, or built with a ferrokit before 0.18)", project.display);
                    }
                    let _ = old.kill();
                    let _ = old.wait();
                }
                match launch(&app) {
                    Ok(c) => {
                        step(&format!("Restarted {} (pid {})", project.display, c.id()));
                        child = Some(c);
                    }
                    Err(e) => eprintln!("couldn't start {}: {e}", project.display),
                }
            }
        }
    }
}

/// Takes the build's own write (Cargo.lock, after a dependency change) into
/// `seen`: it isn't a save. Anything else that changed meanwhile still is.
fn built_lock(project: &Project, seen: &mut std::collections::BTreeMap<PathBuf, std::time::SystemTime>) {
    let lock = project.dir.join("Cargo.lock");
    match sources(project).remove(&lock) {
        Some(written) => seen.insert(lock, written),
        None => seen.remove(&lock),
    };
}

/// What a previewed app's signals hold, taken from it before it's replaced and
/// given to the next run, through a socket. (`ferrokit`'s `preview.rs` is
/// the other side.)
struct PreviewState {
    path: PathBuf,
    /// For the next run, as the last one wrote it.
    values: Arc<Mutex<Vec<u8>>>,
    /// The running app, once it has asked for them.
    app: Arc<Mutex<Option<UnixStream>>>,
}

impl PreviewState {
    fn new() -> std::io::Result<PreviewState> {
        let path = std::env::temp_dir().join(format!("ferrokit-preview-{}.sock", std::process::id()));
        // (Left by an older process with the same number.)
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path)?;
        let state = PreviewState { path, values: Arc::default(), app: Arc::default() };
        let (values, app) = (state.values.clone(), state.app.clone());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let values = values.lock().unwrap().clone();
                if stream.write_all(&(values.len() as u32).to_le_bytes()).and_then(|()| stream.write_all(&values)).is_ok() {
                    *app.lock().unwrap() = Some(stream);
                }
            }
        });
        Ok(state)
    }

    /// Asks the running app for its values. False if it didn't answer.
    fn ask(&self) -> bool {
        let answer = self.app.lock().unwrap().take().and_then(|mut app| {
            // (Its main thread answers: a busy one isn't waited for long.)
            app.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
            app.write_all(&[1]).ok()?;
            let mut length = [0; 4];
            app.read_exact(&mut length).ok()?;
            let mut values = vec![0; u32::from_le_bytes(length) as usize];
            app.read_exact(&mut values).ok()?;
            Some(values)
        });
        let answered = answer.is_some();
        *self.values.lock().unwrap() = answer.unwrap_or_default();
        answered
    }

    fn forget(&self) {
        self.values.lock().unwrap().clear();
        *self.app.lock().unwrap() = None;
    }
}

/// The package's files and when each last changed, leaving out hidden
/// files and folders (version control), the build output and the
/// package's own `target` and `updates` folders (what `appcast` writes). A
/// folder of those names deeper in, such as `src/updates`, is watched.
fn sources(project: &Project) -> std::collections::BTreeMap<PathBuf, std::time::SystemTime> {
    fn walk(dir: &Path, skip: &[PathBuf], out: &mut std::collections::BTreeMap<PathBuf, std::time::SystemTime>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let hidden = name.to_string_lossy().starts_with('.');
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                if !hidden && !skip.contains(&path) {
                    walk(&path, skip, out);
                }
            } else if !hidden && let Ok(modified) = meta.modified() {
                out.insert(path, modified);
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(&project.dir, &[project.target_dir.clone(), project.dir.join("target"), project.dir.join("updates")], &mut out);
    out
}

// ---- check ----

fn check(args: &[String]) -> Result<()> {
    let a = Args::options(args, &["--bin", "--timeout"], &["--no-lint"])?;
    let project = Project::load(a.value("--bin"))?;
    let timeout = a.value("--timeout").map(|t| t.parse::<u64>().map_err(|_| format!("--timeout {t}: seconds"))).transpose()?.unwrap_or(180);
    let mut summary: Vec<(String, std::result::Result<String, String>)> = Vec::new();
    let mut record = |name: &str, r: std::result::Result<String, String>| {
        eprintln!("{} {name}{}", if r.is_ok() { "\x1b[32mok\x1b[0m  " } else { "\x1b[31mFAIL\x1b[0m" }, r.as_ref().map_or_else(|e| format!(": {e}"), |n| if n.is_empty() { String::new() } else { format!(": {n}") }));
        summary.push((name.into(), r));
    };
    let pkg = project.package.clone();
    if !a.flag("--no-lint") {
        step("Lint (clippy, warnings are errors)");
        // With the app's features, so a feature-gated app is linted and tested too.
        let mut clippy = vec!["clippy", "-p", &pkg, "--all-targets"];
        clippy.extend(project.feature_args());
        clippy.extend(["--", "-D", "warnings"]);
        record("clippy", sh(&cargo(), &clippy, Some(&project.dir)).map(|_| String::new()));
        step("Tests");
        let mut test = vec!["test", "-p", &pkg];
        test.extend(project.feature_args());
        record("tests", sh(&cargo(), &test, Some(&project.dir)).map(|_| String::new()));
    }
    let app = bundle(&project, &BundleOptions { release: false, universal: false, sign: "-".into(), out: None, store: None });
    match app {
        Err(e) => record("bundle", Err(e)),
        Ok(app) => {
            record("bundle", Ok(app.display().to_string()));
            step("Self-checks (CHECK=all)");
            record("self-checks", self_checks(&app.join("Contents/MacOS").join(&project.bin), Duration::from_secs(timeout)));
        }
    }
    let failed = summary.iter().filter(|(_, r)| r.is_err()).count();
    if failed == 0 {
        eprintln!("\x1b[1mall passed\x1b[0m");
        Ok(())
    } else {
        Err(format!("{failed} failed (the output of each is above): {}", summary.iter().filter(|(_, r)| r.is_err()).map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ")))
    }
}

/// What a self-check run reported on stderr.
#[derive(Default)]
struct Seen {
    pass: usize,
    skip: usize,
    fail: Vec<String>,
    done: bool,
    failure: Option<String>,
    last: Option<Instant>,
}

impl Seen {
    /// Takes one line of the app's stderr; true if it was a check's or a
    /// caught failure's line.
    fn read(&mut self, line: &str) -> bool {
        if line.starts_with("ferrokit: a panic in") || line.starts_with("ferrokit: an Objective-C exception in") || line.contains("panicked at") {
            // Ferrokit's own line says where; the panic's own line only
            // stands in until it comes.
            if line.starts_with("ferrokit:") || self.failure.is_none() {
                self.failure = Some(line.to_string());
            }
            self.last = Some(Instant::now());
            return true;
        }
        let Some(rest) = line.strip_prefix("[check] ") else { return false };
        self.last = Some(Instant::now());
        if rest.starts_with("done") {
            self.done = true;
            return true;
        }
        let words: Vec<&str> = rest.split_whitespace().collect();
        match words.iter().position(|w| matches!(*w, "PASS" | "FAIL" | "SKIP")) {
            Some(i) if words[i] == "PASS" => self.pass += 1,
            Some(i) if words[i] == "SKIP" => self.skip += 1,
            Some(i) => self.fail.push(words[..i].join(" ")),
            None => {}
        }
        true
    }
}

/// How a self-check run ended.
enum Ended {
    /// The app exited: whether with success, and the status as text.
    Exited(bool, String),
    /// Killed: no check line for 15 s after a caught failure.
    Stalled,
    /// Killed at the timeout.
    TimedOut(Duration),
}

/// The verdict on a run. It passes only if the app exited with success,
/// at least one check passed, none failed, and no panic or exception was
/// caught on the way (the app goes on after one, so its exit status and
/// its check lines alone don't show it).
fn verdict(ended: Ended, s: &Seen) -> std::result::Result<String, String> {
    let (pass, fail) = (s.pass, &s.fail);
    let skipped = if s.skip > 0 { format!(", {} skipped", s.skip) } else { String::new() };
    let failure = s.failure.as_ref().map(|f| format!("; it hit {f}")).unwrap_or_default();
    match ended {
        Ended::Stalled => Err(format!("stopped reporting checks after a failure ({pass} passed, {} failed so far){failure}", fail.len())),
        Ended::TimedOut(t) if pass + fail.len() == 0 => {
            Err(format!("the app ran {}s without reporting checks: run them when CHECK=all and exit (see the template's self_checks){failure}", t.as_secs()))
        }
        Ended::TimedOut(t) => Err(format!("timed out after {}s ({pass} passed so far){failure}", t.as_secs())),
        Ended::Exited(_, st) if !fail.is_empty() => Err(format!("{} of {} failed: {} ({st})", fail.len(), pass + fail.len(), fail.join(", "))),
        Ended::Exited(false, st) => Err(format!("{pass} passed, but the app exited with {st}{}{failure}", if s.done { "" } else { " before finishing" })),
        Ended::Exited(true, _) if s.failure.is_some() => Err(format!("{pass} passed{skipped}, but a panic or exception was caught on the way{failure}")),
        Ended::Exited(true, _) if pass == 0 => Err(format!(
            "the app exited without a passing check{skipped}: print `[check] <name> PASS` lines to stderr when CHECK=all (see the template's self_checks)"
        )),
        Ended::Exited(true, _) => Ok(format!("{pass} passed{skipped}")),
    }
}

/// Runs the app with CHECK=all and reads its `[check] name PASS|FAIL|SKIP
/// note` lines (a name may have spaces), until it exits or `timeout`. A
/// caught panic or exception followed by 15 s without a check line ends it
/// early: the app goes on after one, so it would otherwise wait out the
/// timeout.
fn self_checks(exe: &Path, timeout: Duration) -> std::result::Result<String, String> {
    let mut child = Command::new(exe).env("CHECK", "all").stderr(Stdio::piped()).stdout(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let stderr = child.stderr.take().expect("piped");
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Seen::default()));
    let s2 = seen.clone();
    let reader = std::thread::spawn(move || {
        // By bytes: a line that isn't UTF-8 mustn't end the reading (the app
        // would stop at a full pipe).
        for line in BufReader::new(stderr).split(b'\n').map_while(std::result::Result::ok) {
            let line = String::from_utf8_lossy(&line);
            let line = line.trim_end_matches('\r');
            if s2.lock().unwrap().read(line) {
                eprintln!("    {line}");
            }
        }
    });
    let start = Instant::now();
    let ended = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break Ended::Exited(status.success(), status.to_string());
        }
        let quiet = {
            let s = seen.lock().unwrap();
            s.failure.is_some() && s.last.is_some_and(|t| t.elapsed() > Duration::from_secs(15))
        };
        if quiet || start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            break if quiet { Ended::Stalled } else { Ended::TimedOut(timeout) };
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    // The app's last lines, but not for longer than the timeout allows: a
    // helper the app started can hold its stderr open after it is gone.
    let drain = Instant::now() + timeout.saturating_sub(start.elapsed()).min(Duration::from_secs(2));
    while !reader.is_finished() && Instant::now() < drain {
        std::thread::sleep(Duration::from_millis(20));
    }
    let s = std::mem::take(&mut *seen.lock().unwrap());
    verdict(ended, &s)
}

// ---- appcast ----

/// The update's file name: no spaces, since hosts rename them (GitHub
/// Releases turns a space into a dot) and the feed's link would break.
fn update_zip_name(display: &str, version: &str) -> String {
    let name: String = display.split_whitespace().collect::<Vec<_>>().join("-");
    format!("{name}-{version}.zip")
}

/// `appcast`: the bundled app zipped into the updates folder, and the feed
/// written (or brought up to date) there by Sparkle's generate_appcast,
/// which signs each update with the private key.
fn appcast(args: &[String]) -> Result<()> {
    let a = Args::options(args, &["--bin", "--key-file", "--app", "--out"], &[])?;
    let p = Project::load(a.value("--bin"))?;
    let u = p.updates.as_ref().ok_or("no updates set up: add [package.metadata.ferrokit.updates] with `feed`, `public-key` and `sparkle` (see cargo ferrokit --help)")?;
    let sparkle = u.sparkle_dir()?;
    let app = a.value("--app").map(PathBuf::from).unwrap_or_else(|| p.target_dir.join("release/bundle").join(format!("{}.app", p.display)));
    if !app.is_dir() {
        return Err(format!("{} isn't there: make it first (cargo ferrokit notarize, or bundle)", app.display()));
    }
    let plist = app.join("Contents/Info.plist").to_string_lossy().into_owned();
    let read = |key: &str| output("plutil", &["-extract", key, "raw", "-o", "-", &plist], None).map(|s| s.trim().to_string());
    let key = read("SUPublicEDKey").map_err(|_| format!("{} has no update settings: bundle it again (the updates settings are new)", app.display()))?;
    if key != u.public_key {
        return Err(format!("{} was bundled with another public key: bundle it again", app.display()));
    }
    if !app.join("Contents/Frameworks/Sparkle.framework").is_dir() {
        return Err(format!("{} has no Sparkle.framework: bundle it again", app.display()));
    }
    let version = read("CFBundleShortVersionString")?;
    let out = a.value("--out").map(PathBuf::from).unwrap_or_else(|| p.dir.join("updates"));
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let zip_name = update_zip_name(&p.display, &version);
    let zip = out.join(&zip_name);
    if zip.exists() {
        return Err(format!("{} is already there: each update needs a higher version (`version` in Cargo.toml)", zip.display()));
    }
    let app_s = app.to_string_lossy().into_owned();
    let signature = Command::new("codesign").args(["-dv", &app_s]).output().map(|o| String::from_utf8_lossy(&o.stderr).into_owned()).unwrap_or_default();
    if signature.contains("Signature=adhoc") {
        eprintln!("    note: {} is signed ad hoc: other Macs refuse it; release with `cargo ferrokit notarize`", app.display());
    }

    step(&format!("Zipping {} {version}", p.display));
    sh("ditto", &["-c", "-k", "--sequesterRsrc", "--keepParent", &app_s, &zip.to_string_lossy()], None)?;

    step("Writing the feed");
    let feed = out.join(u.feed_name());
    let (prefix, feed_s, out_s) = (u.url_prefix(), feed.to_string_lossy().into_owned(), out.to_string_lossy().into_owned());
    let mut gen_args: Vec<&str> = Vec::new();
    if let Some(k) = a.value("--key-file") {
        gen_args.extend(["--ed-key-file", k]);
    }
    gen_args.extend(["--download-url-prefix", &prefix, "-o", &feed_s, &out_s]);
    if let Err(e) = sh(&sparkle.join("bin/generate_appcast").to_string_lossy(), &gen_args, None) {
        // A zip without a feed entry would be skipped next time: take it back.
        let _ = std::fs::remove_file(&zip);
        return Err(e);
    }
    eprintln!("    upload the new files in {} ({zip_name}, {} and any .delta files) to {prefix}", out.display(), u.feed_name());
    println!("{}", feed.display());
    Ok(())
}

// ---- notarize ----

fn notarize(args: &[String]) -> Result<()> {
    let a = Args::options(args, &["--bin", "--profile", "--sign"], &["--dry-run", "--universal"])?;
    let project = Project::load(a.value("--bin"))?;
    let sign = a.value("--sign").map(String::from).or_else(|| project.sign.clone()).filter(|s| s != "-").ok_or(
        "notarizing needs a Developer ID: set `sign = \"Developer ID Application: …\"` in [package.metadata.ferrokit] or pass --sign",
    )?;
    let profile = a.value("--profile").map(String::from).or_else(|| project.notary_profile.clone()).ok_or(
        "notarizing needs a notary profile: make one with `xcrun notarytool store-credentials <name> --apple-id … --team-id …`, then set notary-profile in Cargo.toml or pass --profile",
    )?;
    let app = bundle(&project, &BundleOptions { release: true, universal: a.flag("--universal"), sign, out: None, store: None })?;
    let zip_path = zip(&app)?;
    let (zip_s, app_s) = (zip_path.to_string_lossy().into_owned(), app.to_string_lossy().into_owned());
    let submit = ["notarytool", "submit", &zip_s, "--keychain-profile", &profile, "--wait"];
    if a.flag("--dry-run") {
        step("Dry run: would now run");
        eprintln!("    xcrun {}\n    xcrun stapler staple {app_s}\n    ditto -c -k --sequesterRsrc --keepParent {app_s} {zip_s}\n    spctl -a -vv {app_s}", submit.join(" "));
        println!("{}", zip_path.display());
        return Ok(());
    }
    step("Notarizing (uploads to Apple and waits)");
    let result = output("xcrun", &submit, None)?;
    eprintln!("{}", result.lines().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n"));
    if !result.contains("status: Accepted") {
        return Err(format!("not accepted; see: xcrun notarytool log <id> --keychain-profile {profile}"));
    }
    step("Stapling");
    sh("xcrun", &["stapler", "staple", &app_s], None)?;
    let zip_path = zip(&app)?;
    sh("spctl", &["-a", "-vv", &app_s], None)?;
    println!("{}", zip_path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An Icon Composer document becomes Assets.car and AppIcon.icns (with
    /// Xcode's actool; skipped without Xcode).
    #[test]
    fn icon_composer_document() {
        match actool() {
            Some((_, version)) if version >= 26 => {}
            found => {
                // Without Xcode 26 the document is refused with a clear message.
                let version = found.map(|f| f.1);
                eprintln!("SKIP: no Xcode 26 for actool ({version:?})");
                if version.is_some() {
                    let dir = std::env::temp_dir().join(format!("cargo-ferrokit-icon-old-{}", std::process::id()));
                    std::fs::create_dir_all(dir.join("Old.icon")).unwrap();
                    std::fs::write(dir.join("Old.icon/icon.json"), "{}").unwrap();
                    let err = make_icon(&dir.join("Old.icon"), &dir).unwrap_err();
                    assert!(err.contains("needs Xcode 26 or later"), "{err}");
                    let _ = std::fs::remove_dir_all(&dir);
                }
                return;
            }
        }
        let dir = std::env::temp_dir().join(format!("cargo-ferrokit-icon-test-{}", std::process::id()));
        let doc = dir.join("Mine.icon");
        std::fs::create_dir_all(doc.join("Assets")).unwrap();
        let png = dir.join("layer.png");
        // A 1024-pixel layer: the system's generic app icon, as a PNG.
        output("sips", &["-s", "format", "png", "-z", "1024", "1024", "/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/GenericApplicationIcon.icns", "--out", &png.to_string_lossy()], None).unwrap();
        std::fs::copy(&png, doc.join("Assets/layer.png")).unwrap();
        std::fs::write(
            doc.join("icon.json"),
            r#"{"fill":{"automatic-gradient":"srgb:0.1,0.4,0.7,1.0"},"groups":[{"layers":[{"image-name":"layer.png","name":"layer"}]}],"supported-platforms":{"squares":["macOS"]}}"#,
        )
        .unwrap();
        let resources = dir.join("Resources");
        std::fs::create_dir_all(&resources).unwrap();
        assert_eq!(make_icon(&doc, &resources), Ok(Icon::Catalog));
        assert!(resources.join("Assets.car").is_file() && resources.join("AppIcon.icns").is_file());
        // Not a document: a clear error.
        let err = make_icon(&dir.join("Missing.icon"), &resources).unwrap_err();
        assert!(err.contains("isn't an Icon Composer document"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    fn seen(lines: &[&str]) -> Seen {
        let mut s = Seen::default();
        lines.iter().for_each(|l| {
            s.read(l);
        });
        s
    }

    #[test]
    fn a_run_without_a_passing_check_fails() {
        let ok = || Ended::Exited(true, "exit status: 0".into());
        assert!(verdict(ok(), &seen(&[])).is_err());
        assert!(verdict(ok(), &seen(&["[check] input SKIP no trust", "[check] done, 0 failed"])).is_err());
        assert_eq!(verdict(ok(), &seen(&["[check] adds a task PASS", "[check] input SKIP no trust"])), Ok("1 passed, 1 skipped".into()));
        assert!(verdict(ok(), &seen(&["[check] a PASS", "[check] b c FAIL why"])).unwrap_err().contains("b c"));
        assert!(verdict(Ended::Exited(false, "signal: 6".into()), &seen(&["[check] a PASS"])).is_err());
    }

    #[test]
    fn a_caught_panic_fails_a_run_that_exits_cleanly() {
        let s = seen(&["[check] a PASS", "ferrokit: a panic in a control's action: boom", "[check] done, 0 failed"]);
        let e = verdict(Ended::Exited(true, "exit status: 0".into()), &s).unwrap_err();
        assert!(e.contains("a panic in a control's action"), "{e}");
        let s = seen(&["[check] a PASS", "ferrokit: an Objective-C exception in a timer: NSRangeException"]);
        assert!(verdict(Ended::Exited(true, "exit status: 0".into()), &s).is_err());
    }

    /// A helper the app started keeps its stderr open: the run still ends
    /// within the timeout.
    #[test]
    fn a_helper_holding_stderr_does_not_outlast_the_timeout() {
        use std::os::unix::fs::PermissionsExt;
        let exe = std::env::temp_dir().join(format!("cargo-ferrokit-test-{}.sh", std::process::id()));
        std::fs::write(&exe, "#!/bin/sh\nsleep 5 &\necho '[check] a PASS' >&2\n").unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let start = Instant::now();
        let r = self_checks(&exe, Duration::from_millis(500));
        let took = start.elapsed();
        let _ = std::fs::remove_file(&exe);
        assert!(took < Duration::from_secs(3), "took {took:?}");
        assert_eq!(r, Ok("1 passed".into()));
    }

    #[test]
    fn arguments() {
        let a = Args::parse(&s(&["app", "--bin", "x", "--zip", "--out=dist", "--", "-v"]), &["--bin", "--out"], &["--zip"]).unwrap();
        assert_eq!((a.positional.clone(), a.value("--bin"), a.value("--out"), a.flag("--zip"), a.rest.clone()), (s(&["app"]), Some("x"), Some("dist"), true, s(&["-v"])));
        assert!(Args::parse(&s(&["--nope"]), &[], &[]).is_err());
        assert!(Args::options(&s(&["app"]), &[], &[]).is_err(), "a stray word");
        assert!(Args::options(&s(&["--", "app"]), &[], &[]).is_ok());
        assert!(Args::parse(&s(&["--bin"]), &["--bin"], &[]).is_err());
    }

    #[test]
    fn each_command_has_its_help() {
        for command in ["new", "run", "preview", "bundle", "appcast", "check", "agents", "notarize", "doctor"] {
            let help = command_help(command).unwrap_or_default();
            assert!(help.starts_with(&format!("    cargo ferrokit {command} ")), "{command}: {help:?}");
        }
        assert_eq!(command_help("bundle").unwrap().matches("cargo ferrokit bundle").count(), 2);
        assert!(command_help("nothing").is_none());
    }

    #[test]
    fn agents_md_is_filled_in() {
        let text = agents_md("My App");
        assert!(text.starts_with("# Working on My App\n"));
        assert!(!text.contains("{{"), "a placeholder is left in AGENTS.md");
        assert!(text.contains(&format!("ferrokit-{FERROKIT_VERSION}.")));
    }

    #[test]
    fn settings_are_checked() {
        let ok = serde_json::json!({ "name": "A", "sandbox": true, "documents": [{ "name": "Text", "extensions": ["txt"] }], "updates": { "feed": "https://x", "public-key": "k" }, "plist": { "ITSAppUsesNonExemptEncryption": false, "LSUIElement": true, "CFBundleURLSchemes": ["a"] } });
        assert_eq!(check_settings(&ok), Ok(()));
        assert_eq!(Extra::table(&ok, "plist").unwrap().len(), 3);
        assert!(Extra::table(&ok, "entitlements").unwrap().is_empty());
        // A quoted true, another spelling, a key in the wrong table.
        for wrong in [serde_json::json!({ "sandbox": "true" }), serde_json::json!({ "Sandbox": true }), serde_json::json!({ "min_macos": "15.0" }), serde_json::json!({ "documents": [{ "name": "Text", "sandbox": true }] }), serde_json::json!({ "updates": { "feed": "https://x", "public-key": "k", "sandbox": true } }), serde_json::json!({ "url-schemes": "myapp" }), serde_json::json!({ "url-schemes": ["myapp://"] }), serde_json::json!({ "url-schemes": ["1app"] }), serde_json::json!({ "url-schemes": ["my app"] })] {
            assert!(check_settings(&wrong).is_err(), "{wrong}");
        }
        assert!(check_settings(&serde_json::json!({ "url-schemes": ["myapp", "x-my.app+2"] })).is_ok());
        for wrong in [
            serde_json::json!({ "languages": "de" }),
            serde_json::json!({ "languages": [1] }),
            serde_json::json!({ "documents": { "name": "D" } }),
            serde_json::json!({ "documents": [{ "extensions": "txt" }] }),
            serde_json::json!({ "documents": [{ "role": "reader" }] }),
            serde_json::json!({ "extensions": { "kind": "quick-look-preview" } }),
            serde_json::json!({ "updates": "https://a.example" }),
            serde_json::json!({ "updates": { "feed": 1 } }),
            serde_json::json!({ "name": "In/Out" }),
            serde_json::json!({ "name": "" }),
            serde_json::json!("My App"),
        ] {
            assert!(check_settings(&wrong).is_err(), "{wrong}");
        }
        assert!(Extra::table(&serde_json::json!({ "plist": { "a": 3 } }), "plist").is_err());
        assert!(Args::parse(&s(&["--sign", "--zip"]), &["--sign"], &["--zip"]).is_err(), "an option isn't a value");
        assert!(Args::parse(&s(&["--sign", "-"]), &["--sign"], &[]).is_ok(), "ad hoc is");
    }

    /// The project the plist tests start from.
    fn project() -> Project {
        Project {
        package: "notes".into(),
        version: "1.2.0".into(),
        dir: PathBuf::new(),
        root: PathBuf::new(),
        target_dir: PathBuf::new(),
        bin: "notes".into(),
        features: None,
        display: "Notes & More".into(),
        id: "com.example.notes".into(),
        icon: None,
        min_macos: "15.0".into(),
        category: None,
        extensions: vec![],
        documents: vec![DocType { name: "Text".into(), extensions: vec!["txt".into(), "md".into()], related: vec![], role: "Editor".into(), uti: None, conforms_to: vec![] }],
        languages: vec!["de".into()],
        strings: None,
        url_schemes: vec![],
        sign: None,
        notary_profile: None,
        sandbox: false,
        network: false,
        app_store_sign: None,
        installer_sign: None,
        provisioning_profile: None,
        updates: None,
        entitlements: vec![("com.apple.security.print".into(), Extra::Bool(true))],
        plist: vec![("ITSAppUsesNonExemptEncryption".into(), Extra::Bool(false)), ("NSHumanReadableCopyright".into(), Extra::Text("© 2026 A & B".into()))],
    }
    }

    #[test]
    fn plist() {
        let p = project();
        let plist = info_plist(&p, Icon::File, None, false);
        assert!(info_plist(&p, Icon::File, Some("42"), false).contains("<key>CFBundleVersion</key><string>42</string>"));
        assert!(plist.contains("<key>CFBundleName</key><string>Notes &amp; More</string>"));
        assert!(plist.contains("<key>CFBundleShortVersionString</key><string>1.2.0</string>"));
        assert!(plist.contains("<array><string>txt</string><string>md</string></array>"));
        assert!(plist.contains("<key>CFBundleIconFile</key><string>AppIcon</string>"));
        assert!(!plist.contains("CFBundleIconName"), "an .icns alone has no asset catalog");
        let catalog = info_plist(&p, Icon::Catalog, None, false);
        assert!(catalog.contains("<key>CFBundleIconFile</key><string>AppIcon</string>") && catalog.contains("<key>CFBundleIconName</key><string>AppIcon</string>"));
        assert!(!info_plist(&p, Icon::None, None, false).contains("CFBundleIcon"));
        assert!(plist.contains("<key>CFBundleLocalizations</key><array><string>en</string><string>de</string></array>"));
        assert!(!plist.contains("NSIsRelatedItemType"), "no related files declared");
        assert!(!plist.contains("CFBundleURLTypes"), "no URL schemes declared");
        // The app's own keys, by type.
        assert!(plist.contains("<key>ITSAppUsesNonExemptEncryption</key>\n    <false/>"), "{plist}");
        assert!(plist.contains("<key>NSHumanReadableCopyright</key>\n    <string>© 2026 A &amp; B</string>"));
        assert_eq!(Extra::xml("com.apple.security.print", &p.entitlements[0].1), "    <key>com.apple.security.print</key>\n    <true/>\n");
        // URL schemes, under the app's identifier.
        let mut p = p;
        p.url_schemes = vec!["notes".into(), "notes-beta".into()];
        assert!(info_plist(&p, Icon::File, None, false).contains("<key>CFBundleURLTypes</key><array><dict><key>CFBundleURLName</key><string>com.example.notes</string><key>CFBundleURLSchemes</key><array><string>notes</string><string>notes-beta</string></array></dict></array>"));
        // Related files: their extensions, declared as related items.
        p.documents = vec![
            DocType { name: "Database".into(), extensions: vec!["sqlite".into(), "db".into()], related: vec!["-wal".into(), "-journal".into()], role: "Editor".into(), uti: None, conforms_to: vec![] },
            DocType { name: "Data File".into(), extensions: vec!["csv".into()], related: vec![], role: "Viewer".into(), uti: None, conforms_to: vec![] },
        ];
        let plist = info_plist(&p, Icon::File, None, false);
        assert!(plist.contains("<key>CFBundleTypeName</key><string>Database (related)</string>"), "{plist}");
        // A viewer's role.
        assert!(plist.contains("<key>CFBundleTypeName</key><string>Data File</string><key>CFBundleTypeRole</key><string>Viewer</string>"), "{plist}");
        assert!(plist.contains("<key>NSIsRelatedItemType</key><true/><key>CFBundleTypeExtensions</key><array><string>sqlite-wal</string><string>sqlite-journal</string><string>db-wal</string><string>db-journal</string></array>"), "{plist}");
    }

    #[test]
    fn extensions_and_types() {
        let mut p = project();
        p.id = "com.example.rowboat".into();
        p.version = "1.2.0".into();
        p.documents = vec![DocType {
            name: "SQLite Database".into(),
            extensions: vec!["sqlite".into(), "db".into()],
            related: vec![],
            role: "Editor".into(),
            uti: Some("org.sqlite.sqlite3".into()),
            conforms_to: vec!["public.data".into(), "public.database".into()],
        }];
        let plist = info_plist(&p, Icon::None, None, false);
        assert!(plist.contains("<key>LSItemContentTypes</key><array><string>org.sqlite.sqlite3</string></array>"), "{plist}");
        assert!(plist.contains("<key>UTImportedTypeDeclarations</key><array>\n    <dict><key>UTTypeIdentifier</key><string>org.sqlite.sqlite3</string><key>UTTypeDescription</key><string>SQLite Database</string><key>UTTypeConformsTo</key><array><string>public.data</string><string>public.database</string></array><key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>sqlite</string><string>db</string></array></dict></dict>"), "{plist}");
        let e = Extension {
            kind: ExtensionKind::QuickLookPreview,
            bin: "rowboat-preview".into(),
            features: None,
            name: "Rowboat Preview".into(),
            id: "com.example.rowboat.preview".into(),
            content_types: vec!["org.sqlite.sqlite3".into()],
            provisioning_profile: None,
        };
        let x = extension_plist(&p, &e, Some("7"));
        assert!(x.contains("<key>CFBundlePackageType</key><string>XPC!</string>"));
        assert!(x.contains("<key>CFBundleExecutable</key><string>rowboat-preview</string>"));
        assert!(x.contains("<key>CFBundleVersion</key><string>7</string>") && x.contains("<key>CFBundleShortVersionString</key><string>1.2.0</string>"));
        assert!(x.contains("<key>NSExtensionAttributes</key><dict><key>QLSupportedContentTypes</key><array><string>org.sqlite.sqlite3</string></array><key>QLSupportsSearchableItems</key><false/></dict><key>NSExtensionPointIdentifier</key><string>com.apple.quicklook.preview</string><key>NSExtensionPrincipalClass</key><string>FerrokitPreviewController</string>"), "{x}");
        // Checked settings: an unknown kind, a missing bin or types.
        let bad = |e: serde_json::Value| check_settings(&serde_json::json!({ "extensions": [e] })).unwrap_err();
        assert!(bad(serde_json::json!({"kind": "share", "bin": "a", "content-types": ["x"]})).contains("quick-look-preview"));
        assert!(bad(serde_json::json!({"kind": "quick-look-preview", "content-types": ["x"]})).contains("needs `bin`"));
        assert!(bad(serde_json::json!({"kind": "quick-look-preview", "bin": "a"})).contains("needs `content-types`"));
        assert!(bad(serde_json::json!({"kind": "quick-look-preview", "bin": "a", "content-types": ["x"], "icon": "y"})).contains("no setting `icon`"));
        assert!(check_settings(&serde_json::json!({ "extensions": [{"kind": "quick-look-preview", "bin": "a", "content-types": ["x"]}], "documents": [{"name": "D", "uti": "x", "conforms-to": ["public.data"]}] })).is_ok());
    }

    #[test]
    fn entitlement_files() {
        let plain = entitlements_plist(&sandbox_entitlements(false), &[], &[]);
        assert!(plain.contains("<key>com.apple.security.app-sandbox</key>\n    <true/>"));
        assert!(plain.contains("com.apple.security.files.bookmarks.app-scope") && !plain.contains("network.client"));
        assert!(entitlements_plist(&sandbox_entitlements(true), &[], &[]).contains("<key>com.apple.security.network.client</key>"));
        let store = entitlements_plist(&sandbox_entitlements(false), &[("com.apple.application-identifier", "TEAM.com.example.a")], &[]);
        assert!(store.contains("<key>com.apple.application-identifier</key>\n    <string>TEAM.com.example.a</string>"));
    }

    #[test]
    fn profile_identifiers() {
        let mac = r#"{"com.apple.application-identifier":"ABCDE12345.com.example.notes","com.apple.developer.team-identifier":"ABCDE12345","keychain-access-groups":["ABCDE12345.*"]}"#;
        let ids = |json: &str| {
            let v: serde_json::Value = serde_json::from_str(json).unwrap();
            profile_ids(|k| v[k].as_str().map(String::from))
        };
        assert_eq!(ids(mac).unwrap(), ("ABCDE12345.com.example.notes".into(), "ABCDE12345".into()));
        let ios = r#"{"application-identifier":"ABCDE12345.com.example.notes"}"#;
        assert_eq!(ids(ios).unwrap().1, "ABCDE12345");
        assert!(ids("{}").is_err());
    }

    #[test]
    fn strings_files_per_language() {
        let mut p = project();
        assert_eq!(strings_file(&p, "de"), None);
        p.strings = Some("src/app.{lang}.strings".into());
        assert_eq!(strings_file(&p, "de"), Some(p.dir.join("src/app.de.strings")));
        assert_eq!(strings_file(&p, "en"), None, "English's text is the keys");
    }

    #[test]
    fn intents_metadata_is_found_beside_the_binary() {
        let dir = std::env::temp_dir().join(format!("ferrokit-intents-test-{}", std::process::id()));
        let metadata = dir.join("release/ferrokit/my-app/Metadata.appintents");
        std::fs::create_dir_all(&metadata).unwrap();
        let binary = dir.join("release/my-app");
        assert_eq!(intents_metadata(&binary, "my-app"), None, "an empty folder isn't metadata");
        std::fs::write(metadata.join("extract.actionsdata"), "{}").unwrap();
        assert_eq!(intents_metadata(&binary, "my-app"), Some(metadata));
        assert_eq!(intents_metadata(&binary, "other"), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn update_zip_names() {
        assert_eq!(update_zip_name("My App", "1.1.0"), "My-App-1.1.0.zip");
        assert_eq!(update_zip_name("Rowboat", "1.2.0"), "Rowboat-1.2.0.zip");
    }

    const DIST: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA1";
    const INST: &str = "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB2";

    fn keychain() -> Vec<Identity> {
        parse_identities(&format!(
            "\nPolicy: Basic X.509\n  Matching identities\n  1) {DIST} \"Apple Distribution: Ann Lee (TEAM123456)\"\n  2) {INST} \"3rd Party Mac Developer Installer: Ann Lee (TEAM123456)\"\n  3) CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC3 \"Apple Distribution: Ann Lee (TEAM123456)\" (CSSMERR_TP_CERT_EXPIRED)\n  4) DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD4 \"Developer ID Application: Ann Lee (TEAM123456)\"\n     4 identities found\n\n  Valid identities only\n  1) {DIST} \"Apple Distribution: Ann Lee (TEAM123456)\"\n  2) {INST} \"3rd Party Mac Developer Installer: Ann Lee (TEAM123456)\"\n  3) DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD4 \"Developer ID Application: Ann Lee (TEAM123456)\"\n     3 valid identities found\n"
        ))
    }

    fn store_profile() -> Profile {
        Profile {
            name: "Notes Mac App Store".into(),
            app: "TEAM123456.com.ann.notes".into(),
            team: "TEAM123456".into(),
            platforms: vec!["OSX".into()],
            kind: ProfileKind::AppStore,
            expires: "2027-11-08T18:03:49Z".into(),
            certificates: vec![DIST.into()],
        }
    }

    /// A project set up for the store, and a keychain and profile that fit it.
    fn ready() -> (Project, Found) {
        let mut p = project();
        p.id = "com.ann.notes".into();
        p.sandbox = true;
        p.category = Some("public.app-category.productivity".into());
        p.icon = Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"));
        p.app_store_sign = Some("Apple Distribution: Ann Lee".into());
        p.installer_sign = Some(INST.into());
        p.provisioning_profile = Some(PathBuf::from("/x/Notes.provisionprofile"));
        let found = Found {
            identities: keychain(),
            profiles: vec![(PathBuf::from("/x/Notes.provisionprofile"), Ok(store_profile()))],
            icon_width: None,
            missing_targets: vec![],
            transporter: true,
            now: "2026-12-12T10:00:00Z".into(),
        };
        (p, found)
    }

    fn fixes(sections: &[Section]) -> Vec<String> {
        sections.iter().flat_map(|(_, l)| l).filter(|(m, _)| *m == Mark::Fix).map(|(_, t)| t.clone()).collect()
    }

    #[test]
    fn identities_from_the_keychain() {
        let ids = keychain();
        assert_eq!(ids.len(), 4, "{ids:?}");
        assert!(ids[0].valid && ids[1].valid && !ids[2].valid && ids[3].valid, "{ids:?}");
        assert_eq!(ids[0].team(), Some("TEAM123456"));
        assert!(CertKind::Distribution.is(&ids[0]) && CertKind::Installer.is(&ids[1]) && !CertKind::Distribution.is(&ids[3]));
    }

    #[test]
    fn certificates_named_found_or_explained() {
        let ids = keychain();
        let line = |kind, wanted: Option<&str>| certificate_line(kind, wanted, &ids).0;
        assert_eq!(line(CertKind::Distribution, Some("Apple Distribution: Ann Lee")).0, Mark::Ok, "the expired twin doesn't count");
        assert_eq!(line(CertKind::Installer, Some(INST)).0, Mark::Ok, "by SHA-1");
        let wrong = line(CertKind::Distribution, Some("Developer ID Application"));
        assert!(wrong.0 == Mark::Fix && wrong.1.contains("isn't a Mac App Store certificate"), "{wrong:?}");
        let none = line(CertKind::Distribution, Some("Apple Distribution: Bob"));
        assert!(none.1.contains("no certificate") && none.1.contains("your keychain has \"Apple Distribution: Ann Lee"), "{none:?}");
        let unset = line(CertKind::Installer, None);
        assert!(unset.0 == Mark::Fix && unset.1.contains("installer-sign = \"3rd Party Mac Developer Installer: Ann Lee (TEAM123456)\""), "{unset:?}");
        let ambiguous = line(CertKind::Distribution, Some("Ann Lee"));
        assert!(ambiguous.1.contains("matches 3 certificates"), "{ambiguous:?}");
        // An expired one alone.
        let old: Vec<Identity> = ids.iter().filter(|i| !i.valid).cloned().collect();
        let expired = certificate_line(CertKind::Distribution, Some("Apple Distribution"), &old).0;
        assert!(expired.1.contains("has expired or was revoked"), "{expired:?}");
        // None of the store's kind: how to make one, and what the others are for.
        let other: Vec<Identity> = ids.iter().filter(|i| i.name.starts_with("Developer ID")).cloned().collect();
        let make = certificate_line(CertKind::Distribution, None, &other).0;
        assert!(make.1.contains("Manage Certificates ▸ + ▸ Apple Distribution") && make.1.contains("the Developer ID Application one you have"), "{make:?}");
    }

    #[test]
    fn doctor_passes_a_ready_project() {
        let (p, f) = ready();
        let sections = doctor_report(&p, &f);
        assert!(fixes(&sections).is_empty(), "{:?}", fixes(&sections));
        let text = report_text("T", &sections);
        assert!(text.contains("✓ it lets \"Apple Distribution: Ann Lee (TEAM123456)\" sign"), "{text}");
        assert!(text.contains("✓ ITSAppUsesNonExemptEncryption is false"), "{text}");
        let (mut p, f) = ready();
        p.plist.clear();
        assert!(report_text("T", &doctor_report(&p, &f)).contains("· App Store Connect will ask about encryption"));
    }

    #[test]
    fn doctor_names_what_to_fix() {
        let (mut p, mut f) = ready();
        p.sandbox = false;
        p.category = None;
        p.id = "com.example.notes".into();
        p.version = "0.1.0-alpha.1".into();
        f.icon_width = Some(512);
        f.missing_targets = vec!["x86_64-apple-darwin".into()];
        let all = fixes(&doctor_report(&p, &f)).join("\n");
        for expected in ["App Sandbox is off", "no category", "the template's", "one to three numbers", "512 pixels wide", "rustup target add x86_64-apple-darwin", "it's for TEAM123456.com.ann.notes, but this app is TEAM123456.com.example.notes"] {
            assert!(all.contains(expected), "{expected}: {all}");
        }
        // The profile: expired, a development one, without the certificate.
        let (p, mut f) = ready();
        let profile = Profile { kind: ProfileKind::Development, expires: "2026-01-01T00:00:00Z".into(), certificates: vec![], ..store_profile() };
        f.profiles[0].1 = Ok(profile);
        let all = fixes(&doctor_report(&p, &f)).join("\n");
        for expected in ["expired on 2026-01-01", "a development profile", "doesn't list the certificate \"Apple Distribution: Ann Lee (TEAM123456)\""] {
            assert!(all.contains(expected), "{expected}: {all}");
        }
        // No profile, and an extension without one.
        let (mut p, f) = ready();
        p.provisioning_profile = None;
        p.extensions = vec![Extension { kind: ExtensionKind::QuickLookPreview, bin: "notes-preview".into(), features: None, name: "Notes Preview".into(), id: "com.ann.notes.preview".into(), content_types: vec![], provisioning_profile: None }];
        let all = fixes(&doctor_report(&p, &f)).join("\n");
        assert!(all.contains("`provisioning-profile` isn't set: register the bundle id com.ann.notes"), "{all}");
        assert!(all.contains("isn't set in its [[package.metadata.ferrokit.extensions]]: register the bundle id com.ann.notes.preview"), "{all}");
        // Certificates of two teams.
        let (mut p, mut f) = ready();
        f.identities.push(Identity { sha1: "E".repeat(40), name: "Mac Installer Distribution: Bo (OTHERTEAM1)".into(), valid: true });
        p.installer_sign = Some("Bo".into());
        assert!(fixes(&doctor_report(&p, &f)).join("\n").contains("different teams (TEAM123456 and OTHERTEAM1)"));
    }

    #[test]
    fn profiles_read_from_their_plist() {
        let plist = |extra: &str| {
            format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\n<key>Name</key><string>Notes Store</string>\n<key>ExpirationDate</key><date>2027-11-08T18:03:49Z</date>\n<key>Platform</key><array><string>OSX</string></array>\n<key>DeveloperCertificates</key><array><data>aGVsbG8=</data></array>\n<key>Entitlements</key><dict><key>com.apple.application-identifier</key><string>TEAM123456.com.ann.notes</string><key>com.apple.developer.team-identifier</key><string>TEAM123456</string></dict>\n{extra}</dict></plist>\n"
            )
        };
        let read = |extra: &str| {
            let file = temp_path("test-profile", "plist");
            std::fs::write(&file, plist(extra)).unwrap();
            let p = profile_from_plist(&file);
            let _ = std::fs::remove_file(&file);
            p.unwrap()
        };
        let p = read("");
        assert_eq!(p, Profile { certificates: vec!["AAF4C61DDCC5E8A2DABEDE0F3B482CD9AEA9434D".into()], name: "Notes Store".into(), ..store_profile() });
        assert_eq!(read("<key>ProvisionedDevices</key><array><string>X</string></array>").kind, ProfileKind::Development);
        assert_eq!(read("<key>ProvisionsAllDevices</key><true/>").kind, ProfileKind::DeveloperId);
    }

    #[test]
    fn report_lines_wrap() {
        let text = wrap("  ✓ ", &"word ".repeat(30), 4, 40);
        assert!(text.lines().all(|l| l.chars().count() <= 40), "{text}");
        assert!(text.lines().skip(1).all(|l| l.starts_with("    word")), "{text}");
        assert_eq!(wrap("  · ", "see https://example.com/a/very/long/path/that/is/longer/than/the/width", 4, 20), "  · see\n    https://example.com/a/very/long/path/that/is/longer/than/the/width\n");
    }
}
