//! Shortcuts actions (App Intents) described in Rust: the Swift that
//! declares them, written for the app.

use std::fmt::Write as _;

/// One of the app's Shortcuts actions (an App Intent), for
/// [`intents`](fn@crate::intents) or [`Swift::intents`](crate::Swift::intents).
/// What it does is set in the app with `ferrokit::intents::on(name, …)`.
///
/// ```
/// use ferrokit_build::{Intent, Param, Returns};
///
/// let count = Intent::new("RowCount", "Row Count")
///     .description("Counts the rows of a table in a SQLite database.")
///     .param(Param::file("database", "Database"))
///     .param(Param::text("table", "Table"))
///     .summary("Count the rows of {table} in {database}")
///     .returns(Returns::Number);
/// ```
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct Intent {
    name: String,
    title: String,
    description: String,
    params: Vec<Param>,
    summary: Option<String>,
    returns: Returns,
    opens_app: bool,
    shortcut: Option<AppShortcut>,
}

#[derive(Debug, Clone, PartialEq)]
struct AppShortcut {
    phrases: Vec<String>,
    short_title: String,
    symbol: String,
}

/// What an action passes on to the next one in a shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Returns {
    /// Nothing (the default).
    #[default]
    Nothing,
    /// Text.
    Text,
    /// A whole number.
    Number,
    /// A decimal number.
    Decimal,
    /// Yes or no.
    Boolean,
}

/// A parameter's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Number,
    Decimal,
    Boolean,
    File,
}

/// One of an action's parameters, which the person fills in Shortcuts.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct Param {
    name: String,
    title: String,
    kind: Kind,
    optional: bool,
    multiline: bool,
}

impl Param {
    fn new(name: &str, title: &str, kind: Kind) -> Self {
        Self { name: name.into(), title: title.into(), kind, optional: false, multiline: false }
    }

    /// Text; the app reads it with `args.text(name)`.
    pub fn text(name: &str, title: &str) -> Self {
        Self::new(name, title, Kind::Text)
    }

    /// A whole number (`args.number(name)`).
    pub fn number(name: &str, title: &str) -> Self {
        Self::new(name, title, Kind::Number)
    }

    /// A decimal number (`args.decimal(name)`).
    pub fn decimal(name: &str, title: &str) -> Self {
        Self::new(name, title, Kind::Decimal)
    }

    /// Yes or no (`args.boolean(name)`).
    pub fn boolean(name: &str, title: &str) -> Self {
        Self::new(name, title, Kind::Boolean)
    }

    /// A file (`args.file(name)`, its path).
    pub fn file(name: &str, title: &str) -> Self {
        Self::new(name, title, Kind::File)
    }

    /// The person may leave it empty (then the app doesn't get it).
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }

    /// For text: several lines (a query, a note).
    pub fn multiline(mut self) -> Self {
        self.multiline = true;
        self
    }
}

impl Intent {
    /// An action named `name` (a Swift type name: letters and digits,
    /// starting with a capital; the app's handler uses it too), shown in
    /// Shortcuts as `title`.
    pub fn new(name: &str, title: &str) -> Self {
        Self { name: name.into(), title: title.into(), description: String::new(), params: Vec::new(), summary: None, returns: Returns::Nothing, opens_app: false, shortcut: None }
    }

    /// What it does, under its title in Shortcuts.
    pub fn description(mut self, text: &str) -> Self {
        self.description = text.into();
        self
    }

    /// A parameter, in the order shown.
    pub fn param(mut self, param: Param) -> Self {
        self.params.push(param);
        self
    }

    /// How the action reads in a shortcut, its parameters as `{name}`:
    /// `"Count the rows of {table} in {database}"`. Every required
    /// parameter must be in it (the optional ones show under it).
    pub fn summary(mut self, text: &str) -> Self {
        self.summary = Some(text.into());
        self
    }

    /// What it passes on.
    pub fn returns(mut self, returns: Returns) -> Self {
        self.returns = returns;
        self
    }

    /// Brings the app to the front when it runs (an action that shows
    /// something, such as opening a document). Others run with the app in
    /// the background.
    pub fn opens_app(mut self) -> Self {
        self.opens_app = true;
        self
    }

    /// Also an App Shortcut: ready in Shortcuts, Spotlight and Siri
    /// without being added to a shortcut. Each phrase names the app as
    /// `{app}` (`"Count rows in {app}"`); `symbol` is an SF Symbol's name.
    /// An app has at most ten.
    pub fn app_shortcut(mut self, phrases: &[&str], short_title: &str, symbol: &str) -> Self {
        self.shortcut = Some(AppShortcut { phrases: phrases.iter().map(|p| p.to_string()).collect(), short_title: short_title.into(), symbol: symbol.into() });
        self
    }

    /// Its name.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// A Swift string literal's contents.
fn lit(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn is_identifier(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Swift's keywords a parameter can't be called (without backquotes).
const KEYWORDS: [&str; 51] = ["as", "associatedtype", "break", "case", "catch", "class", "continue", "default", "defer", "deinit", "do", "else", "enum", "extension", "fallthrough", "false", "fileprivate", "for", "func", "guard", "if", "import", "in", "init", "inout", "internal", "is", "let", "nil", "operator", "perform", "private", "protocol", "public", "repeat", "rethrows", "return", "self", "static", "struct", "subscript", "super", "switch", "throw", "throws", "true", "try", "typealias", "var", "where", "while"];

/// `text` with each `{name}` replaced by `f(name)`, after escaping; the
/// names in it, in order.
fn interpolate(text: &str, f: impl Fn(&str) -> String) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else { break };
        out.push_str(&lit(&rest[..open]));
        let name = &rest[open + 1..open + close];
        out.push_str(&f(name));
        names.push(name.to_string());
        rest = &rest[open + close + 1..];
    }
    out.push_str(&lit(rest));
    (out, names)
}

impl Intent {
    fn check(&self) -> Result<(), String> {
        let who = format!("the intent \"{}\"", self.name);
        if !is_identifier(&self.name) || !self.name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Err(format!("{who}: its name must be a Swift type name (letters and digits, starting with a capital)"));
        }
        if self.title.trim().is_empty() {
            return Err(format!("{who} needs a title"));
        }
        for (i, p) in self.params.iter().enumerate() {
            if !is_identifier(&p.name) || p.name.starts_with(|c: char| c.is_ascii_uppercase()) || KEYWORDS.contains(&p.name.as_str()) {
                return Err(format!("{who}: the parameter \"{}\" needs a lowercase Swift name (letters and digits)", p.name));
            }
            if self.params[..i].iter().any(|q| q.name == p.name) {
                return Err(format!("{who} has two parameters called \"{}\"", p.name));
            }
            if p.multiline && p.kind != Kind::Text {
                return Err(format!("{who}: only text parameters can be multiline (\"{}\")", p.name));
            }
        }
        if let Some(summary) = &self.summary {
            let (_, names) = interpolate(summary, |_| String::new());
            if let Some(unknown) = names.iter().find(|n| !self.params.iter().any(|p| &p.name == *n)) {
                return Err(format!("{who}: its summary names {{{unknown}}}, which isn't one of its parameters"));
            }
            if let Some(left) = self.params.iter().find(|p| !p.optional && !names.contains(&p.name)) {
                return Err(format!("{who}: its summary must name every required parameter (it leaves out {{{}}})", left.name));
            }
        }
        if let Some(s) = &self.shortcut {
            if s.phrases.is_empty() {
                return Err(format!("{who}: an App Shortcut needs at least one phrase"));
            }
            if let Some(p) = s.phrases.iter().find(|p| !p.contains("{app}")) {
                return Err(format!("{who}: the App Shortcut phrase \"{p}\" must name the app as {{app}}"));
            }
            if let Some(p) = s.phrases.iter().find(|p| interpolate(p, |_| String::new()).1.iter().any(|n| n != "app")) {
                return Err(format!("{who}: the App Shortcut phrase \"{p}\" can name only {{app}}"));
            }
        }
        Ok(())
    }

    fn swift(&self, out: &mut String) {
        let n = &self.name;
        let _ = writeln!(out, "struct {n}: AppIntent {{");
        let _ = writeln!(out, "    static let title: LocalizedStringResource = \"{}\"", lit(&self.title));
        if !self.description.is_empty() {
            let _ = writeln!(out, "    static let description = IntentDescription(\"{}\")", lit(&self.description));
        }
        if self.opens_app {
            let _ = writeln!(out, "    static let openAppWhenRun: Bool = true");
        }
        for p in &self.params {
            let ty = match p.kind {
                Kind::Text => "String",
                Kind::Number => "Int",
                Kind::Decimal => "Double",
                Kind::Boolean => "Bool",
                Kind::File => "IntentFile",
            };
            let extra = if p.multiline { ", inputOptions: String.IntentInputOptions(multiline: true)" } else { "" };
            let _ = writeln!(out, "\n    @Parameter(title: \"{}\"{extra})\n    var {}: {ty}{}", lit(&p.title), p.name, if p.optional { "?" } else { "" });
        }
        if let Some(summary) = &self.summary {
            let (text, _) = interpolate(summary, |name| format!("\\(\\.${name})"));
            let _ = writeln!(out, "\n    static var parameterSummary: some ParameterSummary {{\n        Summary(\"{text}\")\n    }}");
        }
        let result = match self.returns {
            Returns::Nothing => "some IntentResult",
            Returns::Text => "some IntentResult & ReturnsValue<String>",
            Returns::Number => "some IntentResult & ReturnsValue<Int>",
            Returns::Decimal => "some IntentResult & ReturnsValue<Double>",
            Returns::Boolean => "some IntentResult & ReturnsValue<Bool>",
        };
        let _ = writeln!(out, "\n    func perform() async throws -> {result} {{");
        let _ = writeln!(out, "        var args: [(String, String)] = []");
        if self.params.iter().any(|p| p.kind == Kind::File) {
            let _ = writeln!(out, "        var scoped: [URL] = []\n        defer {{ for url in scoped {{ url.stopAccessingSecurityScopedResource() }} }}");
        }
        for p in &self.params {
            let name = &p.name;
            let (value, bind) = if p.optional { ("value".to_string(), true) } else { (name.clone(), false) };
            let text = match p.kind {
                Kind::Text => value.clone(),
                Kind::Number | Kind::Decimal => format!("String({value})"),
                Kind::Boolean => format!("({value} ? \"1\" : \"0\")"),
                Kind::File => String::new(),
            };
            let line = if p.kind == Kind::File {
                format!("let (path, url) = try ferrokitFile({value}); if let url {{ scoped.append(url) }}; args.append((\"{name}\", path))")
            } else {
                format!("args.append((\"{name}\", {text}))")
            };
            if bind {
                let _ = writeln!(out, "        if let value = {name} {{ {line} }}");
            } else if p.kind == Kind::File {
                let _ = writeln!(out, "        do {{ {line} }}");
            } else {
                let _ = writeln!(out, "        {line}");
            }
        }
        let _ = writeln!(out, "        let (kind, value) = await ferrokitRun(\"{n}\", args)");
        let _ = writeln!(out, "        if kind == 0 {{ throw FerrokitIntentFailure(message: value) }}");
        let ret = match self.returns {
            Returns::Nothing => "        return .result()",
            Returns::Text => "        return .result(value: value)",
            Returns::Number => "        return .result(value: Int(value) ?? 0)",
            Returns::Decimal => "        return .result(value: Double(value) ?? 0)",
            Returns::Boolean => "        return .result(value: value == \"1\")",
        };
        let _ = writeln!(out, "{ret}\n    }}\n}}\n");
    }
}

/// The shared part: the call into the app (`ferrokit::intents`), its
/// answer, failures and files.
const PRELUDE: &str = r#"// Written by ferrokit-build from build.rs: the app's Shortcuts actions.
// What each one does is the app's `ferrokit::intents::on(name, …)`.
import AppIntents
import Foundation

/// Keeps this file's object in the app (build.rs asks the linker for it).
@_cdecl("ferrokit_intents_linked")
public func ferrokitIntentsLinked() -> Int { 1 }

struct FerrokitIntentFailure: Error, CustomLocalizedStringResourceConvertible {
    let message: String
    var localizedStringResource: LocalizedStringResource { "\(message)" }
}

/// Runs the action `name` in the app (on its main thread, through the class
/// `ferrokit::intents` registers at launch) and waits for its answer.
func ferrokitRun(_ name: String, _ args: [(String, String)]) async -> (UInt8, String) {
    let encoded = args.map { "\($0.0)\u{1f}\($0.1)" }.joined(separator: "\u{1e}")
    guard let host = NSClassFromString("FerrokitIntentsHost") as? NSObject.Type else {
        return (0, "This app doesn't answer its Shortcuts actions (no ferrokit::intents).")
    }
    return await withCheckedContinuation { continuation in
        let reply: @convention(block) (UInt8, NSString) -> Void = { kind, value in
            continuation.resume(returning: (kind, value as String))
        }
        _ = (host as AnyObject).perform(NSSelectorFromString("ferrokitPerform:reply:"), with: [name, encoded] as NSArray, with: reply as AnyObject)
    }
}

/// A file parameter's path, and its URL when its access must be ended. A
/// file without a URL (made by an earlier action) is written to a temporary folder.
func ferrokitFile(_ file: IntentFile) throws -> (String, URL?) {
    if let url = file.fileURL {
        return (url.path, url.startAccessingSecurityScopedResource() ? url : nil)
    }
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    let url = dir.appendingPathComponent(file.filename.isEmpty ? "file" : file.filename.replacingOccurrences(of: "/", with: ":"))
    try file.data.write(to: url)
    return (url.path, nil)
}

"#;

/// The Swift for `intents`, or why they can't be.
pub(crate) fn swift_source(intents: &[Intent]) -> Result<String, String> {
    for (i, intent) in intents.iter().enumerate() {
        intent.check()?;
        if intents[..i].iter().any(|o| o.name == intent.name) {
            return Err(format!("two intents are called \"{}\"", intent.name));
        }
    }
    let shortcuts: Vec<&Intent> = intents.iter().filter(|i| i.shortcut.is_some()).collect();
    if shortcuts.len() > 10 {
        return Err(format!("an app has at most ten App Shortcuts ({} asked for)", shortcuts.len()));
    }
    let mut out = String::from(PRELUDE);
    for intent in intents {
        intent.swift(&mut out);
    }
    if !shortcuts.is_empty() {
        out.push_str("struct FerrokitAppShortcuts: AppShortcutsProvider {\n    static var appShortcuts: [AppShortcut] {\n");
        for intent in shortcuts {
            let s = intent.shortcut.as_ref().expect("filtered");
            let phrases: Vec<String> = s.phrases.iter().map(|p| format!("\"{}\"", interpolate(p, |_| "\\(.applicationName)".into()).0)).collect();
            let _ = writeln!(out, "        AppShortcut(intent: {}(), phrases: [{}], shortTitle: \"{}\", systemImageName: \"{}\")", intent.name, phrases.join(", "), lit(&s.short_title), lit(&s.symbol));
        }
        out.push_str("    }\n}\n");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count() -> Intent {
        Intent::new("RowCount", "Row Count")
            .description("Counts \"rows\".")
            .param(Param::file("database", "Database"))
            .param(Param::text("table", "Table"))
            .param(Param::number("limit", "Limit").optional())
            .summary("Count the rows of {table} in {database}")
            .returns(Returns::Number)
            .app_shortcut(&["Count rows in {app}"], "Row Count", "number")
    }

    #[test]
    fn the_swift_declares_parameters_summary_and_shortcut() {
        let s = swift_source(&[count(), Intent::new("Open", "Open").opens_app()]).unwrap();
        assert!(s.contains("struct RowCount: AppIntent {"), "{s}");
        assert!(s.contains("static let description = IntentDescription(\"Counts \\\"rows\\\".\")"), "{s}");
        assert!(s.contains("@Parameter(title: \"Database\")\n    var database: IntentFile\n"), "{s}");
        assert!(s.contains("var limit: Int?\n"), "{s}");
        assert!(s.contains("Summary(\"Count the rows of \\(\\.$table) in \\(\\.$database)\")"), "{s}");
        assert!(s.contains("some IntentResult & ReturnsValue<Int>"), "{s}");
        assert!(s.contains("if let value = limit { args.append((\"limit\", String(value))) }"), "{s}");
        assert!(s.contains("ferrokitRun(\"RowCount\", args)"), "{s}");
        assert!(s.contains("AppShortcut(intent: RowCount(), phrases: [\"Count rows in \\(.applicationName)\"], shortTitle: \"Row Count\", systemImageName: \"number\")"), "{s}");
        assert!(s.contains("struct Open: AppIntent {\n    static let title: LocalizedStringResource = \"Open\"\n    static let openAppWhenRun: Bool = true"), "{s}");
    }

    #[test]
    fn mistakes_are_named() {
        let err = |i: Intent| swift_source(&[i]).unwrap_err();
        assert!(err(Intent::new("row count", "x")).contains("Swift type name"));
        assert!(err(Intent::new("A", "x").param(Param::text("in", "In"))).contains("lowercase Swift name"));
        assert!(err(Intent::new("A", "x").param(Param::text("t", "T")).summary("Use {q}")).contains("{q}"));
        assert!(err(Intent::new("A", "x").param(Param::text("t", "T")).summary("Use it")).contains("leaves out {t}"));
        assert!(err(Intent::new("A", "x").app_shortcut(&["Go"], "Go", "star")).contains("{app}"));
        assert!(err(Intent::new("A", "x").param(Param::number("n", "N").multiline())).contains("multiline"));
        assert!(swift_source(&[Intent::new("A", "x"), Intent::new("A", "y")]).unwrap_err().contains("two intents"));
        // Optional parameters may stay out of the summary.
        assert!(swift_source(&[Intent::new("A", "x").param(Param::text("t", "T").optional()).summary("Do it")]).is_ok());
    }
}
