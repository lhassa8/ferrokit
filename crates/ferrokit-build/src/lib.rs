//! Compiles a Mac app's Swift code from `build.rs` and links it into the
//! app, so Rust can call Swift (and SwiftUI) through `@_cdecl` functions.
//!
//! ```no_run
//! // build.rs
//! fn main() {
//!     ferrokit_build::swift("swift").compile();
//! }
//! ```
//!
//! ```toml
//! # Cargo.toml
//! [build-dependencies]
//! ferrokit-build = "0.16"
//! ```
//!
//! Every `.swift` file under the folder (here `swift/`, next to
//! `Cargo.toml`) is compiled by `swiftc` into one static library, which is
//! linked into the package's binaries. The Swift runtime, SwiftUI and the
//! rest of Apple's frameworks come with macOS, so nothing is copied into the
//! app; the frameworks the Swift code imports are linked automatically.
//! `swiftc` comes with the Command Line Tools (`xcode-select --install`),
//! which a Rust build on a Mac needs anyway. SwiftUI's macros (`@State`,
//! `@Entry`, `#Preview`: macros since the macOS 27 SDK) need Xcode, whose
//! plugin expands them: when the Command Line Tools are selected and an
//! Xcode is in `/Applications`, it's used for the Swift (with a warning).
//! Setting `DEVELOPER_DIR` picks the toolchain yourself, and turns that
//! fallback off.
//!
//! On the Swift side, export functions with C names; on the Rust side,
//! declare them in an `extern "C"` block:
//!
//! ```swift
//! // swift/Greeting.swift
//! @_cdecl("greeting_length")
//! public func greetingLength(_ name: UnsafePointer<CChar>) -> Int {
//!     "Hello, \(String(cString: name))!".count
//! }
//! ```
//!
//! ```no_run
//! unsafe extern "C" {
//!     fn greeting_length(name: *const std::ffi::c_char) -> isize;
//! }
//! // SAFETY: a NUL-terminated string.
//! let n = unsafe { greeting_length(c"Ferrokit".as_ptr()) };
//! ```
//!
//! A SwiftUI view goes into a Ferrokit window through `ferrokit::native`: a
//! Swift function returns an `NSHostingView` (`Unmanaged.passRetained(view)
//! .toOpaque()`), and `native(|_| unsafe { Retained::from_raw(ptr.cast()) }
//! .unwrap())` wraps it. Ferrokit's guide, chapter 14, has the whole recipe.
//!
//! The settings follow the build: the target's architecture (so universal
//! builds work), optimisation and debug info from the Cargo profile, and the
//! minimum macOS from `MACOSX_DEPLOYMENT_TARGET`, else 15.0.
//!
//! Put the Swift code in the package that builds the app (its binary or
//! example): the link settings Cargo passes from a build script reach that
//! package's own binaries only.

#![warn(missing_docs)]
// The examples are build scripts, where `fn main` is the point.
#![allow(clippy::needless_doctest_main)]

use std::env;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

mod intents;
pub use intents::{Intent, Param, Returns};

/// Swift code to compile: the `.swift` files under `dir` (relative to the
/// package's `Cargo.toml`). Set options, then call
/// [`compile`](Swift::compile).
pub fn swift(dir: impl AsRef<Path>) -> Swift {
    Swift { dir: dir.as_ref().to_path_buf(), module: None, min_macos: None, swift_version: None, flags: Vec::new(), intents: Vec::new(), app_intents: false }
}

/// The app's Shortcuts actions (App Intents), described in Rust: their
/// Swift is written and compiled, with the `.swift` files under `swift/`
/// if there are any, and the metadata Shortcuts reads is made with
/// Xcode's tool (Xcode must be installed; the Command Line Tools don't
/// have it). `cargo ferrokit bundle` puts it in the app. What each action
/// does is the app's `ferrokit::intents::on(name, …)`.
///
/// ```no_run
/// // build.rs
/// use ferrokit_build::{Intent, Param, Returns};
///
/// fn main() {
///     ferrokit_build::intents(vec![
///         Intent::new("RowCount", "Row Count")
///             .param(Param::file("database", "Database"))
///             .param(Param::text("table", "Table"))
///             .summary("Count the rows of {table} in {database}")
///             .returns(Returns::Number),
///     ])
///     .compile();
/// }
/// ```
///
/// Shortcuts finds the actions once the app is in a folder of
/// applications (`/Applications`, `~/Applications`) and has run or been
/// registered there; apps elsewhere (a build folder) aren't looked at.
///
/// New in the release after 0.16: this and `ferrokit::intents` may still
/// change before 1.0.
pub fn intents(list: Vec<Intent>) -> Swift {
    swift("swift").intents(list)
}

/// Swift code to compile into the package (see [`swift`]).
#[derive(Debug, Clone)]
pub struct Swift {
    dir: PathBuf,
    module: Option<String>,
    min_macos: Option<String>,
    swift_version: Option<String>,
    flags: Vec<String>,
    intents: Vec<Intent>,
    app_intents: bool,
}

/// Why the Swift code couldn't be compiled.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// Not building for macOS.
    NotMacos(String),
    /// The folder has no `.swift` files (or doesn't exist).
    NoSources(PathBuf),
    /// `xcrun` or `swiftc` couldn't be run.
    NoToolchain(String),
    /// `swiftc` reported errors (they're above, in the build output).
    Compile,
    /// The Swift uses SwiftUI's macros (`@State`, `@Entry`, `#Preview`),
    /// which need Xcode: the Command Line Tools don't have their plugin.
    NeedsXcode,
    /// A Cargo variable a build script gets is missing (not run by Cargo).
    NotInBuildScript(&'static str),
    /// App Intents' metadata needs Xcode's tool, and no Xcode was found.
    IntentsNeedXcode,
    /// The intents described can't be (why).
    Intents(String),
    /// Xcode's metadata tool failed or wrote nothing (its output is above).
    IntentsMetadata,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotMacos(os) => write!(f, "ferrokit-build compiles Swift for macOS only (the target's OS is {os})"),
            Error::NoSources(dir) => write!(f, "no .swift files in {}", dir.display()),
            Error::NoToolchain(why) => write!(f, "couldn't run swiftc ({why}); install the Command Line Tools with `xcode-select --install`, or Xcode"),
            Error::Compile => write!(f, "swiftc failed; its errors are above"),
            Error::NeedsXcode => write!(f, "this Swift uses SwiftUI's macros (@State, @Entry, #Preview), which the Command Line Tools can't expand: install Xcode (it's found in /Applications), or set DEVELOPER_DIR to one"),
            Error::NotInBuildScript(var) => write!(f, "{var} isn't set: call ferrokit-build from a build script (build.rs)"),
            Error::IntentsNeedXcode => write!(f, "Shortcuts actions (App Intents) need Xcode's appintentsmetadataprocessor, which the Command Line Tools don't have: install Xcode (it's found in /Applications), or set DEVELOPER_DIR to one"),
            Error::Intents(why) => write!(f, "{why}"),
            Error::IntentsMetadata => write!(f, "Xcode's appintentsmetadataprocessor wrote no metadata for the app's intents; its output is above"),
        }
    }
}

impl std::error::Error for Error {}

impl Swift {
    /// The Swift module's name, which Swift code in other modules would
    /// `import`. By default the package's name in UpperCamelCase
    /// (`my-app` → `MyApp`).
    pub fn module(mut self, name: &str) -> Self {
        self.module = Some(name.to_string());
        self
    }

    /// The oldest macOS the Swift code is compiled for, such as `"15.0"`.
    /// By default `MACOSX_DEPLOYMENT_TARGET`, else 15.0 (Ferrokit's
    /// minimum).
    pub fn min_macos(mut self, version: &str) -> Self {
        self.min_macos = Some(version.to_string());
        self
    }

    /// The Swift language mode (`"5"` or `"6"`); by default `swiftc`'s
    /// own.
    pub fn swift_version(mut self, version: &str) -> Self {
        self.swift_version = Some(version.to_string());
        self
    }

    /// Passes `flag` to `swiftc` as it is (`"-warnings-as-errors"`, `"-D"`
    /// and `"FEATURE"` as two flags…).
    pub fn flag(mut self, flag: &str) -> Self {
        self.flags.push(flag.to_string());
        self
    }

    /// Also the app's Shortcuts actions described in Rust (see
    /// [`intents`](fn@intents)).
    pub fn intents(mut self, list: Vec<Intent>) -> Self {
        self.intents.extend(list);
        self
    }

    /// The Swift under the folder declares App Intents itself
    /// (`struct … : AppIntent`): their metadata is made as with
    /// [`intents`](fn@intents) (Xcode needed). Not needed with [`intents`](Self::intents).
    pub fn app_intents(mut self) -> Self {
        self.app_intents = true;
        self
    }

    /// Compiles the Swift code and links it into the package, or stops the
    /// build with what went wrong (`swiftc`'s errors are in the build
    /// output).
    pub fn compile(self) {
        if let Err(e) = self.try_compile() {
            panic!("{e}");
        }
    }

    /// [`compile`](Self::compile), returning the error instead of stopping
    /// the build. On success, the static library's path.
    pub fn try_compile(self) -> Result<PathBuf, Error> {
        let var = |name: &'static str| env::var(name).map_err(|_| Error::NotInBuildScript(name));
        let os = var("CARGO_CFG_TARGET_OS")?;
        if os != "macos" {
            return Err(Error::NotMacos(os));
        }
        let manifest = PathBuf::from(var("CARGO_MANIFEST_DIR")?);
        let out = PathBuf::from(var("OUT_DIR")?);
        let dir = manifest.join(&self.dir);
        let mut sources = sources(&dir);
        // Watched before anything can fail, so adding the first file reruns.
        println!("cargo:rerun-if-changed={}", dir.display());
        for s in &sources {
            println!("cargo:rerun-if-changed={}", s.display());
        }
        println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
        println!("cargo:rerun-if-env-changed=DEVELOPER_DIR");
        let generated = !self.intents.is_empty();
        let with_intents = generated || self.app_intents;
        if generated {
            let file = out.join("FerrokitIntents.swift");
            let source = intents::swift_source(&self.intents).map_err(Error::Intents)?;
            std::fs::write(&file, source).map_err(|e| Error::Intents(format!("{}: {e}", file.display())))?;
            sources.push(file);
        }
        if sources.is_empty() {
            return Err(Error::NoSources(dir));
        }

        let arch = match var("CARGO_CFG_TARGET_ARCH")?.as_str() {
            "aarch64" => "arm64".to_string(),
            other => other.to_string(),
        };
        let min = self.min_macos.clone().or_else(|| env::var("MACOSX_DEPLOYMENT_TARGET").ok()).unwrap_or_else(|| "15.0".into());
        let module = self.module.clone().unwrap_or_else(|| module_name(&env::var("CARGO_PKG_NAME").unwrap_or_default()));
        let lib = out.join("libferrokit_swift.a");
        let opt = env::var("OPT_LEVEL").unwrap_or_default();
        let debug_info = !matches!(env::var("DEBUG").as_deref(), Ok("false" | "0" | "none") | Err(_));
        // App Intents: Xcode's toolchain (its metadata tool, and the list of
        // protocols whose constant values swiftc records for it).
        let intents_developer = if with_intents { Some(intents_developer()?) } else { None };
        let mut extra: Vec<std::ffi::OsString> = Vec::new();
        let consts = out.join("ferrokit.swiftconstvalues");
        if let Some(developer) = &intents_developer {
            let toolchain = toolchain(developer.as_deref())?;
            let list = out.join("const-gather-protocols.json");
            std::fs::write(&list, const_protocols(&toolchain)).map_err(|e| Error::Intents(format!("{}: {e}", list.display())))?;
            extra.extend(["-wmo".into(), "-emit-const-values-path".into(), consts.clone().into_os_string(), "-Xfrontend".into(), "-const-gather-protocols-file".into(), "-Xfrontend".into(), list.into_os_string()]);
        }
        let compile = |developer: Option<&Path>| -> Result<(String, PathBuf, std::process::Output), Error> {
            let sdk = xcrun(developer, &["--sdk", "macosx", "--show-sdk-path"])?;
            let swiftc = PathBuf::from(xcrun(developer, &["--find", "swiftc"])?);
            let mut cmd = Command::new(&swiftc);
            if let Some(d) = developer {
                cmd.env("DEVELOPER_DIR", d);
            }
            cmd.args(["-emit-library", "-static", "-parse-as-library"])
                .args(["-module-name", &module])
                .args(["-target", &format!("{arch}-apple-macos{min}")])
                .arg("-sdk")
                .arg(&sdk)
                .arg("-module-cache-path")
                .arg(out.join("swift-module-cache"))
                .arg(if opt == "0" { "-Onone" } else { "-O" });
            if debug_info {
                cmd.arg("-g");
            }
            if let Some(v) = &self.swift_version {
                cmd.args(["-swift-version", v]);
            }
            cmd.args(&extra).args(&self.flags).arg("-o").arg(&lib).args(&sources);
            let output = cmd.output().map_err(|e| Error::NoToolchain(format!("{}: {e}", swiftc.display())))?;
            Ok((sdk, swiftc, output))
        };

        let first = intents_developer.clone().flatten();
        let (mut sdk, mut swiftc, mut output) = compile(first.as_deref())?;
        // The Command Line Tools have no SwiftUI macro plugin, and in the
        // macOS 27 SDK `@State`, `@Entry` and `#Preview` are macros: use an
        // installed Xcode for them (unless DEVELOPER_DIR chose a toolchain).
        if !output.status.success() && needs_macro_plugin(&output.stderr) && env::var_os("DEVELOPER_DIR").is_none() && first.is_none() {
            match installed_xcode() {
                Some(xcode) => {
                    println!("cargo:warning=the selected developer tools can't expand SwiftUI's macros (@State…); compiling the Swift with {}", xcode.display());
                    (sdk, swiftc, output) = compile(Some(&xcode))?;
                }
                None => {
                    eprint!("{}", String::from_utf8_lossy(&output.stderr));
                    return Err(Error::NeedsXcode);
                }
            }
        }
        if !output.status.success() {
            eprint!("{}", String::from_utf8_lossy(&output.stderr));
            return Err(Error::Compile);
        }
        // Swift's warnings, shown by Cargo (a build script's own output is
        // shown only when it fails).
        for line in String::from_utf8_lossy(&output.stderr).lines().filter(|l| l.contains(": warning: ")) {
            println!("cargo:warning={line}");
        }

        println!("cargo:rustc-link-search=native={}", out.display());
        println!("cargo:rustc-link-lib=static=ferrokit_swift");
        // The runtime's link stubs; the libraries themselves are in the OS.
        println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
        // Compatibility libraries for older targets, in the toolchain.
        if let Some(toolchain) = swiftc.parent().and_then(Path::parent) {
            println!("cargo:rustc-link-search=native={}", toolchain.join("lib/swift/macosx").display());
        }
        // Some runtime libraries (Swift Concurrency) are linked by @rpath.
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");

        // Where `cargo ferrokit bundle` finds the intents' metadata: beside
        // the package's binaries, in the profile's folder.
        let package = env::var("CARGO_PKG_NAME").unwrap_or_default();
        let kept = profile_dir(&out).map(|profile| profile.join("ferrokit").join(&package).join("Metadata.appintents"));
        if let Some(kept) = &kept {
            let _ = std::fs::remove_dir_all(kept);
        }
        if let Some(developer) = &intents_developer {
            if generated {
                // Nothing in Rust calls the generated Swift: keep its object.
                println!("cargo:rustc-link-arg=-Wl,-u,_ferrokit_intents_linked");
            }
            let metadata = intents_metadata(developer.as_deref(), &swiftc, &sdk, &module, &arch, &min, &sources, &consts, &out)?;
            match metadata {
                Some(metadata) => {
                    if let Some(kept) = &kept {
                        copy_dir(&metadata, kept).map_err(|e| Error::Intents(format!("{}: {e}", kept.display())))?;
                    }
                    println!("cargo:rustc-env=FERROKIT_APP_INTENTS={}", metadata.display());
                }
                None if generated => return Err(Error::IntentsMetadata),
                None => println!("cargo:warning=app_intents: the Swift declares no App Intents, so there's no metadata"),
            }
        }
        Ok(lib)
    }
}

/// The developer folder for App Intents: `DEVELOPER_DIR`'s or the selected
/// one if its toolchain has the metadata tool (`None`: as selected), else
/// an installed Xcode's.
fn intents_developer() -> Result<Option<PathBuf>, Error> {
    if xcrun(None, &["--find", "appintentsmetadataprocessor"]).is_ok() {
        return Ok(None);
    }
    if env::var_os("DEVELOPER_DIR").is_some() {
        return Err(Error::IntentsNeedXcode);
    }
    let xcode = installed_xcodes().into_iter().find(|dev| dev.join("Toolchains/XcodeDefault.xctoolchain/usr/bin/appintentsmetadataprocessor").exists()).ok_or(Error::IntentsNeedXcode)?;
    println!("cargo:warning=the selected developer tools have no App Intents metadata tool; compiling the Swift with {}", xcode.display());
    Ok(Some(xcode))
}

/// The toolchain folder (`…/XcodeDefault.xctoolchain`) of a developer folder.
fn toolchain(developer: Option<&Path>) -> Result<PathBuf, Error> {
    let swiftc = PathBuf::from(xcrun(developer, &["--find", "swiftc"])?);
    swiftc.parent().and_then(Path::parent).and_then(Path::parent).map(Path::to_path_buf).ok_or_else(|| Error::NoToolchain(format!("no toolchain around {}", swiftc.display())))
}

/// The protocols whose conformances swiftc records constant values of,
/// as the JSON array `-const-gather-protocols-file` takes: Xcode's list
/// (in a newer format, an object, that swiftc doesn't read), else the
/// App Intents ones known when this was written.
fn const_protocols(toolchain: &Path) -> String {
    let known = r#"["AppEntity","AppEnum","AppIntent","AppIntentsPackage","AppShortcutProviding","AppShortcutsProvider","AnyResolverProviding","DynamicOptionsProvider","EntityQuery","IntentValueQuery","Resolver","TransientEntity","TransientAppEntity","AppUnionValue","AppUnionValueCasesProviding","_IntentValueRepresentable","_AssistantIntentsProvider","_GenerativeFunctionExtractable","DynamicMigration_v1","StaticMigration_v1"]"#;
    let Ok(text) = std::fs::read_to_string(toolchain.join("usr/share/swift/SwiftConstantValues/AppIntents.json")) else { return known.into() };
    let Some(key) = text.find("\"constValueProtocols\"") else { return known.into() };
    match (text[key..].find('['), text[key..].find(']')) {
        (Some(open), Some(close)) if open < close => text[key + open..=key + close].to_string(),
        _ => known.into(),
    }
}

/// Runs Xcode's metadata tool on the constant values swiftc recorded: the
/// `Metadata.appintents` folder it wrote, if the Swift declares intents.
#[allow(clippy::too_many_arguments)]
fn intents_metadata(developer: Option<&Path>, swiftc: &Path, sdk: &str, module: &str, arch: &str, min: &str, sources: &[PathBuf], consts: &Path, out: &Path) -> Result<Option<PathBuf>, Error> {
    let toolchain = swiftc.parent().and_then(Path::parent).and_then(Path::parent).ok_or(Error::IntentsNeedXcode)?;
    let tool = toolchain.join("usr/bin/appintentsmetadataprocessor");
    let list = |name: &str, items: &[PathBuf]| -> Result<PathBuf, Error> {
        let file = out.join(name);
        let text: Vec<String> = items.iter().map(|p| p.display().to_string()).collect();
        std::fs::write(&file, text.join("\n")).map_err(|e| Error::Intents(format!("{}: {e}", file.display())))?;
        Ok(file)
    };
    let source_list = list("intents-sources.txt", sources)?;
    let const_list = list("intents-consts.txt", &[consts.to_path_buf()])?;
    let metadata = out.join("Metadata.appintents");
    let _ = std::fs::remove_dir_all(&metadata);
    // Xcode's build number, which the metadata records.
    let mut version = Command::new("xcodebuild");
    if let Some(d) = developer {
        version.env("DEVELOPER_DIR", d);
    }
    let xcode_version = version
        .arg("-version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).lines().find_map(|l| l.strip_prefix("Build version ").map(str::to_string)))
        .unwrap_or_else(|| "0".into());
    let output = Command::new(&tool)
        .args(["--toolchain-dir"])
        .arg(toolchain)
        .args(["--module-name", module, "--sdk-root", sdk, "--xcode-version", &xcode_version, "--platform-family", "macOS", "--deployment-target", min])
        .args(["--target-triple", &format!("{arch}-apple-macos{min}"), "--force"])
        .arg("--source-file-list")
        .arg(&source_list)
        .arg("--swift-const-vals-list")
        .arg(&const_list)
        .arg("--output")
        .arg(out)
        .output()
        .map_err(|e| Error::NoToolchain(format!("{}: {e}", tool.display())))?;
    if !output.status.success() {
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        return Err(Error::IntentsMetadata);
    }
    for line in String::from_utf8_lossy(&output.stderr).lines().filter(|l| l.contains("warning:") || l.contains("error:")) {
        println!("cargo:warning={line}");
    }
    Ok(metadata.join("extract.actionsdata").exists().then_some(metadata))
}

/// Copies the folder `from` to `to` (replaced).
/// The profile's folder (`target/debug`), where the package's binaries go,
/// from a build script's `OUT_DIR`. Cargo's layout changed in Rust 1.97:
/// `<profile>/build/<pkg>/<hash>/out` now, `<profile>/build/<pkg>-<hash>/out`
/// before. (With `build.build-dir` set apart from the target folder, this
/// is the build folder's profile, not the binaries'.)
fn profile_dir(out: &Path) -> Option<&Path> {
    let named_build = |n: usize| out.ancestors().nth(n).and_then(Path::file_name).is_some_and(|f| f == "build");
    let depth = if named_build(3) { 4 } else if named_build(2) { 3 } else { return None };
    out.ancestors().nth(depth)
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    let _ = std::fs::remove_dir_all(to);
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// `.swift` files under `dir`, sorted (so builds are repeatable).
fn sources(dir: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "swift") {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, &mut out);
    out.sort();
    out
}

fn xcrun(developer: Option<&Path>, args: &[&str]) -> Result<String, Error> {
    let mut cmd = Command::new("xcrun");
    if let Some(d) = developer {
        cmd.env("DEVELOPER_DIR", d);
    }
    let o = cmd.args(args).output().map_err(|e| Error::NoToolchain(format!("xcrun: {e}")))?;
    if !o.status.success() {
        return Err(Error::NoToolchain(format!("xcrun {}: {}", args.join(" "), String::from_utf8_lossy(&o.stderr).trim())));
    }
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// Whether `swiftc` failed for want of a macro plugin (SwiftUI's, with
/// the Command Line Tools).
fn needs_macro_plugin(stderr: &[u8]) -> bool {
    let text = String::from_utf8_lossy(stderr);
    text.contains("plugin for module") && text.contains("not found")
}

/// An installed Xcode's developer folder, if it has SwiftUI's macro plugin.
fn installed_xcode() -> Option<PathBuf> {
    installed_xcodes().into_iter().find(|dev| dev.join("Platforms/MacOSX.platform/Developer/usr/lib/swift/host/plugins/libSwiftUIMacros.dylib").exists())
}

/// The developer folders of the Xcodes in /Applications, Xcode.app first.
fn installed_xcodes() -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir("/Applications") else { return Vec::new() };
    let mut apps: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("Xcode") && n.ends_with(".app")))
        .collect();
    // Xcode.app first, then the others by name.
    apps.sort_by_key(|p| (p.file_name().is_none_or(|n| n != "Xcode.app"), p.clone()));
    apps.into_iter().map(|app| app.join("Contents/Developer")).collect()
}

/// A package name as a Swift module name: `my-app` → `MyApp`, `2d_tools` →
/// `_2dTools`.
fn module_name(package: &str) -> String {
    let mut name: String = package
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut cs = p.chars();
            cs.next().map(|c| c.to_ascii_uppercase().to_string() + cs.as_str()).unwrap_or_default()
        })
        .collect();
    if name.is_empty() {
        name = "App".into();
    }
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert(0, '_');
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_names() {
        assert_eq!(module_name("my-app"), "MyApp");
        assert_eq!(module_name("sql_browser"), "SqlBrowser");
        assert_eq!(module_name("2d-tools"), "_2dTools");
        assert_eq!(module_name("habits"), "Habits");
        assert_eq!(module_name(""), "App");
    }

    #[test]
    fn sources_are_found_in_subfolders_and_sorted() {
        let dir = env::temp_dir().join(format!("ferrokit-build-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("views")).unwrap();
        for f in ["b.swift", "a.swift", "notes.txt", "views/c.swift"] {
            std::fs::write(dir.join(f), "").unwrap();
        }
        let names: Vec<String> = sources(&dir).iter().map(|p| p.strip_prefix(&dir).unwrap().display().to_string()).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(names, ["a.swift", "b.swift", "views/c.swift"]);
    }

    #[test]
    fn outside_a_build_script_it_says_so() {
        // Cargo sets this for build scripts only.
        if env::var("CARGO_CFG_TARGET_OS").is_err() {
            assert!(matches!(swift("swift").try_compile(), Err(Error::NotInBuildScript(_))));
        }
    }

    #[test]
    fn profile_dir_in_both_layouts() {
        let new = Path::new("/t/target/debug/build/my-app/0123abcd/out");
        let old = Path::new("/t/target/debug/build/my-app-0123abcd/out");
        assert_eq!(profile_dir(new), Some(Path::new("/t/target/debug")));
        assert_eq!(profile_dir(old), Some(Path::new("/t/target/debug")));
        assert_eq!(profile_dir(Path::new("/elsewhere/out")), None);
    }
}
