"""`ferrokit`: make, run, check, bundle and notarise a Ferrokit app.

    ferrokit new <name> [--document] [--id ID] [--path DIR]
    ferrokit run [--bundled]
    ferrokit check [--bundled]
    ferrokit bundle [--sign IDENTITY] [--wheel PATH] [--notarize]
    ferrokit notarize
    ferrokit appcast [--key-file FILE] [--out DIR]

The app's settings are `[tool.ferrokit]` in its `pyproject.toml`.
`bundle` makes the app through Briefcase (`pip install briefcase`), from a
Briefcase project it writes under `build/ferrokit`: apps never configure
Briefcase themselves.
"""
from __future__ import annotations

import argparse
import os
import re
import shutil
import subprocess
import sys
import tomllib
from importlib import resources
from pathlib import Path
from typing import Any, NoReturn

CHECK_DONE = re.compile(r"^\[check\] done, (\d+) failed", re.M)


class Fail(Exception):
    """A problem to report in one line, without a traceback."""


def fail(message: str) -> NoReturn:
    raise Fail(message)


# ---- new ----

def _words(name: str) -> list[str]:
    return [w for w in re.split(r"[^A-Za-z0-9]+", name) if w]


DOCUMENTS = """
# Files the app opens: the Finder offers it for these (Open With, and a
# double-click once chosen), and dropping them on its icon opens them.
[[tool.ferrokit.documents]]
name = "Text"
extensions = ["txt", "md"]
"""


def new(name: str, app_id: str | None, path: str | None, document: bool = False) -> Path:
    words = _words(name)
    if not words or not words[0][0].isalpha():
        fail(f"{name!r}: a name starts with a letter (\"todo\", \"My Notes\")")
    package = "-".join(w.lower() for w in words)
    module = package.replace("-", "_")
    display = name if " " in name or name[:1].isupper() else " ".join(w.capitalize() for w in words)
    target = Path(path or package)
    if target.exists() and any(target.iterdir()):
        fail(f"{target} already exists and isn't empty")
    values = {"name": package, "module": module, "display": display,
              "id": app_id or f"com.example.{package}", "documents": DOCUMENTS if document else ""}

    def fill(text: str) -> str:
        return re.sub(r"\{\{(\w+)\}\}", lambda m: values[m.group(1)], text)

    templates = resources.files("ferrokit") / "templates"
    (target / "src" / module).mkdir(parents=True, exist_ok=True)
    (target / "pyproject.toml").write_text(fill((templates / "pyproject.toml.in").read_text()))
    (target / ".gitignore").write_text((templates / "gitignore.in").read_text())
    # For coding agents: how a Ferrokit app is written (CLAUDE.md points there).
    (target / "AGENTS.md").write_text(fill((templates / "AGENTS.md").read_text()))
    (target / "CLAUDE.md").write_text("@AGENTS.md\n")
    for file in (templates / "app").iterdir():
        if file.name.endswith(".py"):
            (target / "src" / module / file.name).write_text(fill(file.read_text()))
    if document:
        (target / "src" / module / "app.py").write_text(fill((templates / "document" / "app.py").read_text()))
    kind = "a document app" if document else "an app"
    print(f"Made {target}/ ({kind}): `cd {target}`, then `ferrokit run`.")
    return target


# ---- the project ----

class Project:
    def __init__(self, root: Path):
        file = root / "pyproject.toml"
        if not file.exists():
            fail(f"no pyproject.toml in {root}: run this in an app's folder (`ferrokit new` makes one)")
        data = tomllib.loads(file.read_text())
        self.root = root
        self.project: dict[str, Any] = data.get("project", {})
        self.settings: dict[str, Any] = data.get("tool", {}).get("ferrokit", {})
        if not self.settings:
            fail("pyproject.toml has no [tool.ferrokit] table")
        for key in ("name", "id", "module"):
            if not self.settings.get(key):
                fail(f"[tool.ferrokit] needs `{key}`")
        self.name: str = self.settings["name"]
        self.id: str = self.settings["id"]
        self.module: str = self.settings["module"]
        if "." not in self.id:
            fail(f"[tool.ferrokit] id {self.id!r}: reverse DNS, like com.example.app")
        self.documents = [_document_type(d) for d in self.settings.get("documents", [])]
        self.updates = _updates(self.settings.get("updates"), root)
        self.source = root / "src" / self.module
        if not (self.source / "__main__.py").exists():
            fail(f"no src/{self.module}/__main__.py: the module `{self.module}` runs as the app")

    @property
    def app(self) -> Path:
        return self.root / "dist" / f"{self.name}.app"

    def binary(self) -> Path:
        binary = self.app / "Contents" / "MacOS" / self.name
        if not binary.exists():
            fail(f"no {self.app.relative_to(self.root)}: run `ferrokit bundle` first")
        return binary


DOCUMENT_KEYS = {"name", "extensions", "role", "uti", "conforms-to", "related"}


def _document_type(d: Any) -> dict[str, Any]:
    """One `[[tool.ferrokit.documents]]` entry, checked."""
    where = "[[tool.ferrokit.documents]]"
    if not isinstance(d, dict):
        fail(f"{where}: each is a table (name, extensions…)")
    unknown = set(d) - DOCUMENT_KEYS
    if unknown:
        fail(f"{where}: unknown {', '.join(sorted(unknown))} (known: {', '.join(sorted(DOCUMENT_KEYS))})")
    extensions = d.get("extensions")
    if not extensions or not all(isinstance(e, str) and e and not e.startswith(".") for e in extensions):
        fail(f"{where} needs `extensions`, without dots: [\"txt\", \"md\"]")
    role = d.get("role", "editor")
    if role not in ("editor", "viewer"):
        fail(f"{where}: role is \"editor\" (the default) or \"viewer\" (only reads these files)")
    return {"name": str(d.get("name", "Document")), "extensions": list(extensions), "role": role.capitalize(),
            "uti": d.get("uti"), "conforms-to": list(d.get("conforms-to", ["public.data"])),
            "related": list(d.get("related", []))}


class Updates:
    """`[tool.ferrokit.updates]`: updates through Sparkle 2."""

    def __init__(self, feed: str, public_key: str, sparkle: Path | None):
        self.feed, self.public_key, self._sparkle = feed, public_key, sparkle

    def sparkle(self) -> Path:
        """Sparkle's unpacked release: FERROKIT_SPARKLE, else `sparkle`."""
        given = os.environ.get("FERROKIT_SPARKLE")
        folder = Path(given) if given else self._sparkle
        if folder is None:
            fail("updates need Sparkle 2: download it from https://github.com/sparkle-project/Sparkle/releases, "
                 "unpack it, and set `sparkle = \"<folder>\"` under [tool.ferrokit.updates] (or FERROKIT_SPARKLE)")
        if not (folder / "Sparkle.framework").is_dir():
            fail(f"{folder} has no Sparkle.framework: point `sparkle` at Sparkle's unpacked release")
        return folder

    @property
    def url_prefix(self) -> str:
        """Where the update files go: the feed's folder."""
        return self.feed.rsplit("/", 1)[0] + "/"

    @property
    def feed_name(self) -> str:
        return self.feed.rsplit("/", 1)[-1] or "appcast.xml"


UPDATE_KEYS = {"feed", "public-key", "sparkle"}


def _updates(u: Any, root: Path) -> Updates | None:
    if u is None:
        return None
    where = "[tool.ferrokit.updates]"
    if not isinstance(u, dict):
        fail(f"{where} is a table (feed, public-key, sparkle)")
    unknown = set(u) - UPDATE_KEYS
    if unknown:
        fail(f"{where}: unknown {', '.join(sorted(unknown))} (known: {', '.join(sorted(UPDATE_KEYS))})")
    feed = str(u.get("feed", "")).strip()
    if not feed:
        fail(f"{where} needs `feed`: the appcast's URL, as https://example.com/myapp/appcast.xml")
    if not feed.startswith(("https://", "http://127.0.0.1", "http://localhost")):
        fail(f"updates: the feed {feed} must be https:// (macOS refuses plain http)")
    key = str(u.get("public-key", "")).strip()
    if not key:
        fail(f"{where} needs `public-key`: run Sparkle's bin/generate_keys once and copy the key it prints")
    sparkle = u.get("sparkle")
    folder = (Path(sparkle).expanduser() if sparkle.startswith("~") else root / sparkle) if sparkle else None
    return Updates(feed, key, folder)


def _source_env(project: Project) -> dict[str, str]:
    paths = [str(project.root / "src"), *filter(None, [os.environ.get("PYTHONPATH")])]
    return {**os.environ, "PYTHONPATH": os.pathsep.join(paths)}


def run(project: Project, bundled: bool) -> int:
    if bundled:
        return subprocess.call([str(project.binary())])
    return subprocess.call([sys.executable, "-m", project.module], env=_source_env(project), cwd=project.root)


def check(project: Project, bundled: bool, timeout: float = 300) -> int:
    """Runs the app's self-checks (`CHECK=all`); fails unless they report
    `[check] done, 0 failed`."""
    command = [str(project.binary())] if bundled else [sys.executable, "-m", project.module]
    env = {**(_source_env(project) if not bundled else os.environ), "CHECK": "all"}
    try:
        proc = subprocess.run(command, env=env, cwd=project.root, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired as e:
        for out, stream in ((e.stdout, sys.stdout), (e.stderr, sys.stderr)):
            print(out.decode() if isinstance(out, bytes) else (out or ""), end="", file=stream)
        fail(f"the self-checks didn't finish within {timeout:.0f} s")
    # The checks report on stderr, beside anything the app prints.
    print(proc.stdout, end="")
    print(proc.stderr, end="", file=sys.stderr)
    found = CHECK_DONE.search(proc.stderr) or CHECK_DONE.search(proc.stdout)
    if not found:
        fail(f"the app ended (exit {proc.returncode}) without reporting its checks: "
             "its self-checks end with ferrokit.testing.finish()")
    return 0 if int(found.group(1)) == 0 and proc.returncode == 0 else 1


# ---- bundle ----

def _toml(value: Any) -> str:
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, str):
        return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'
    if isinstance(value, list):
        return "[" + ", ".join(_toml(v) for v in value) + "]"
    if isinstance(value, dict):
        return "{" + ", ".join(f"{_toml(k)} = {_toml(v)}" for k, v in value.items()) + "}"
    raise TypeError(value)


def _xml(text: str) -> str:
    # Briefcase writes Info.plist values as they are, unescaped.
    return text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def document_info(documents: list[dict[str, Any]]) -> dict[str, Any]:
    """Info.plist's keys for the app's document types, as `cargo ferrokit`
    writes them: the Editor (or Viewer) role at the Alternate rank, so the
    app is offered for these files but never made their default unasked."""
    if not documents:
        return {}
    types: list[dict[str, Any]] = []
    for d in documents:
        entry: dict[str, Any] = {"CFBundleTypeName": _xml(d["name"]), "CFBundleTypeRole": d["role"],
                                 "LSHandlerRank": "Alternate"}
        if d["uti"]:
            entry["LSItemContentTypes"] = [_xml(d["uti"])]
        entry["CFBundleTypeExtensions"] = [_xml(e) for e in d["extensions"]]
        types.append(entry)
        if d["related"]:
            # Files beside a document that it opens too (a database's journal).
            types.append({"CFBundleTypeName": _xml(d["name"] + " (related)"), "CFBundleTypeRole": "Editor",
                          "LSHandlerRank": "None", "NSIsRelatedItemType": True,
                          "CFBundleTypeExtensions": [_xml(e + r) for e in d["extensions"] for r in d["related"]]})
    info: dict[str, Any] = {"CFBundleDocumentTypes": types}
    declared = [d for d in documents if d["uti"]]
    if declared:
        # Imported, not exported: a kind of file others may own too.
        info["UTImportedTypeDeclarations"] = [
            {"UTTypeIdentifier": _xml(d["uti"]), "UTTypeDescription": _xml(d["name"]),
             "UTTypeConformsTo": [_xml(c) for c in d["conforms-to"]],
             "UTTypeTagSpecification": {"public.filename-extension": [_xml(e) for e in d["extensions"]]}}
            for d in declared]
    return info


def _requires(project: Project, wheel: str | None) -> list[str]:
    wheel = wheel or project.settings.get("ferrokit-wheel") or os.environ.get("FERROKIT_WHEEL")
    out = []
    for dep in project.project.get("dependencies", []):
        name = re.split(r"[\s<>=!~;\[]", dep, maxsplit=1)[0].lower()
        if name == "ferrokit" and wheel:
            path = (project.root / wheel).resolve()
            if not path.exists():
                fail(f"the ferrokit wheel {path} doesn't exist")
            out.append(str(path))
        elif name == "ferrokit":
            fail("ferrokit isn't on PyPI yet: give its wheel (`ferrokit-wheel` in [tool.ferrokit], "
                 "--wheel, or FERROKIT_WHEEL)")
        else:
            out.append(dep)
    return out


def _license(project: Project) -> str:
    """The app's licence as an SPDX expression (Briefcase wants one)."""
    given = project.project.get("license")
    if isinstance(given, str) and given:
        return given
    if isinstance(given, dict) and given.get("text"):
        return str(given["text"])
    return "LicenseRef-Proprietary"


def briefcase_project(project: Project, wheel: str | None) -> Path:
    """Writes the Briefcase project for the app under build/ferrokit (its
    sources copied in) and returns its folder."""
    s = project.settings
    bundle = project.id.rsplit(".", 1)[0]
    app_key = project.module
    folder = project.root / "build" / "ferrokit"
    sources = folder / "src" / project.module
    if sources.exists():
        shutil.rmtree(sources)
    shutil.copytree(project.source, sources, ignore=shutil.ignore_patterns("__pycache__"))
    lines = [
        "# Written by `ferrokit bundle` from pyproject.toml's [tool.ferrokit]; don't edit.",
        "[tool.briefcase]",
        # A PEP 621 name (Briefcase warns at "My App"); formal_name names the app.
        f"project_name = {_toml(project.project.get('name') or project.module.replace('_', '-'))}",
        f"bundle = {_toml(bundle)}",
        f"version = {_toml(project.project.get('version', '0.1.0'))}",
        # CFBundleVersion: the version, as cargo ferrokit sets it (Briefcase's
        # default, 1, would keep Sparkle from seeing any update as newer).
        f"build = {_toml(project.project.get('version', '0.1.0'))}",
        f"license = {_toml(_license(project))}",
        "",
        f"[tool.briefcase.app.{app_key}]",
        f"formal_name = {_toml(project.name)}",
        f"description = {_toml(project.project.get('description') or project.name)}",
        f"sources = {_toml(['src/' + project.module])}",
        f"requires = {_toml(_requires(project, wheel))}",
    ]
    if s.get("icon"):
        icon = (project.root / s["icon"]).resolve()
        lines.append(f"icon = {_toml(str(icon.with_suffix('')))}")
    lines += [
        "",
        f"[tool.briefcase.app.{app_key}.macOS]",
        f"universal_build = {_toml(bool(s.get('universal', False)))}",
        f"min_os_version = {_toml(str(s.get('min-macos', '15.0')))}",
        # Briefcase names the bundle `<bundle>.<app>`; the id given wins.
        f'info."CFBundleIdentifier" = {_toml(project.id)}',
    ]
    info = document_info(project.documents)
    if project.updates:
        # Sparkle's settings: where to look, and the key updates are signed with.
        info |= {"SUFeedURL": _xml(project.updates.feed), "SUPublicEDKey": _xml(project.updates.public_key)}
    lines += [f"info.{_toml(k)} = {_toml(v)}" for k, v in info.items()]
    folder.mkdir(parents=True, exist_ok=True)
    config, text = folder / "pyproject.toml", "\n".join(lines) + "\n"
    if config.exists() and config.read_text() != text:
        # `briefcase update` leaves Info.plist as `create` wrote it (the
        # version, the document types, the feed): settings changed, so the
        # app is made afresh.
        shutil.rmtree(folder / "build" / app_key, ignore_errors=True)
    config.write_text(text)
    return folder


# Parts of Python's library an app doesn't run: its own tests, the IDLE
# and Tk GUI, pip's installer. `keep-stdlib` in [tool.ferrokit] keeps any.
UNUSED_STDLIB = ("test", "idlelib", "turtledemo", "tkinter", "turtle.py", "ensurepip")


def trim_stdlib(app: Path, keep: set[str]) -> list[str]:
    removed = []
    for lib in (app / "Contents" / "Frameworks" / "Python.framework" / "Versions").glob("*/lib/python3.*"):
        if lib.is_symlink():
            continue
        for name in UNUSED_STDLIB:
            target = lib / name
            if name.removesuffix(".py") in keep or not target.exists():
                continue
            shutil.rmtree(target) if target.is_dir() else target.unlink()
            removed.append(name.removesuffix(".py"))
        if "tkinter" not in keep:
            for ext in (lib / "lib-dynload").glob("_tkinter*.so"):
                ext.unlink()
    return removed


FAT_MAGIC = (b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf")


def _machine() -> str:
    return "arm64" if os.uname().machine == "arm64" else "x86_64"


def thin(app: Path, arch: str) -> int:
    """Keeps one architecture of every universal binary in `app` (Python's
    framework ships universal); returns the bytes saved. Signing comes
    after, in `briefcase package`."""
    saved = 0
    for path in app.rglob("*"):
        if path.is_symlink() or not path.is_file():
            continue
        with path.open("rb") as f:
            if f.read(4) not in FAT_MAGIC:
                continue
        archs = subprocess.run(["lipo", "-archs", str(path)], capture_output=True, text=True).stdout.split()
        if arch not in archs or len(archs) < 2:
            continue
        before = path.stat().st_size
        thinned = path.with_name(path.name + ".thin")
        subprocess.check_call(["lipo", str(path), "-thin", arch, "-output", str(thinned)])
        thinned.chmod(path.stat().st_mode)
        thinned.replace(path)
        saved += before - path.stat().st_size
    return saved


def add_sparkle(app: Path, sparkle: Path, identity: str, entitlements: Path) -> None:
    """Puts Sparkle.framework into the packaged `app` and signs it as
    Sparkle's docs do: its own programs first, inside out, the Downloader
    keeping its entitlements; then the app again, which seals them.
    (Briefcase would sign them all with the app's entitlements.)"""
    framework = app / "Contents" / "Frameworks" / "Sparkle.framework"
    if framework.exists():
        shutil.rmtree(framework)
    subprocess.check_call(["ditto", str(sparkle / "Sparkle.framework"), str(framework)])
    adhoc = identity == "-"
    base = ["codesign", "--force", "--sign", identity, *([] if adhoc else ["--options", "runtime", "--timestamp"])]
    versions = framework / "Versions" / "B"
    for part, keep in ((versions / "XPCServices" / "Installer.xpc", False),
                       (versions / "XPCServices" / "Downloader.xpc", True),
                       (versions / "Autoupdate", False), (versions / "Updater.app", False), (framework, False)):
        subprocess.check_call([*base, *(["--preserve-metadata=entitlements"] if keep else []), str(part)],
                              stderr=subprocess.DEVNULL)
    subprocess.check_call([*base, "--entitlements", str(entitlements), str(app)], stderr=subprocess.DEVNULL)


def _briefcase() -> list[str]:
    try:
        import briefcase  # noqa: F401
    except ImportError:
        fail("bundling needs Briefcase: `pip install briefcase`")
    return [sys.executable, "-m", "briefcase"]


def bundle(project: Project, sign: str | None, wheel: str | None, notarizing: bool = False) -> Path:
    identity = sign or project.settings.get("sign")
    if notarizing:
        # Fail before the build, not after it.
        if not identity or not identity.startswith("Developer ID Application"):
            fail("--notarize needs a Developer ID: `sign = \"Developer ID Application: …\"` in [tool.ferrokit], or --sign")
        if not project.settings.get("notary-profile"):
            fail("--notarize needs `notary-profile` in [tool.ferrokit] (made once: xcrun notarytool store-credentials …)")
    folder = briefcase_project(project, wheel)
    tool = _briefcase()

    def step(*args: str) -> None:
        print("·", "briefcase", " ".join(args), flush=True)
        if subprocess.call([*tool, *args, "--no-input"], cwd=folder) != 0:
            fail(f"briefcase {args[0]} failed (its log: build/ferrokit/logs with --log)")

    built = folder / "build" / project.module / "macos" / "app" / f"{project.name}.app"
    if not built.exists():
        step("create", "macOS", "app")
    else:
        step("update", "macOS", "app", "--update-requirements", "--update-resources")
    step("build", "macOS", "app")
    trimmed = trim_stdlib(built, set(project.settings.get("keep-stdlib", [])))
    print(f"· left out of Python's library: {', '.join(trimmed) or 'nothing'}", flush=True)
    if not project.settings.get("universal", False):
        saved = thin(built, _machine())
        if saved:
            print(f"· thinned to {_machine()}: {saved / 1e6:.0f} MB less", flush=True)
    step("package", "macOS", "app", "-p", "zip",
         *(["--identity", identity, "--no-notarize"] if identity else ["--adhoc-sign"]))
    if project.updates:
        sparkle = project.updates.sparkle()
        add_sparkle(built, sparkle, identity or "-", built.parent / "Entitlements.plist")
        print(f"· added Sparkle from {sparkle}", flush=True)
    # Briefcase's own zip of the app isn't needed: dist/ gets the app itself.
    shutil.rmtree(folder / "dist", ignore_errors=True)
    dist = project.app
    if dist.exists():
        shutil.rmtree(dist)
    dist.parent.mkdir(exist_ok=True)
    # ditto keeps the signature's extended attributes and symbolic links.
    subprocess.check_call(["ditto", str(built), str(dist)])
    print(f"Made {dist.relative_to(project.root)} ({'signed by ' + identity if identity else 'ad hoc signed'}).")
    return dist


# ---- notarize ----

def notarize(project: Project) -> None:
    app = project.app
    project.binary()
    profile = project.settings.get("notary-profile")
    if not profile:
        fail("[tool.ferrokit] needs `notary-profile` (made once: xcrun notarytool store-credentials …)")
    signature = subprocess.run(["codesign", "-dv", "--verbose=2", str(app)], capture_output=True, text=True).stderr
    if "Authority=Developer ID Application" not in signature:
        fail("the app isn't signed with a Developer ID: set `sign` and run `ferrokit bundle` again")
    archive = app.with_suffix(".zip")
    subprocess.check_call(["ditto", "-c", "-k", "--keepParent", str(app), str(archive)])
    print("· submitting to Apple's notary service (a few minutes)", flush=True)
    if subprocess.call(["xcrun", "notarytool", "submit", str(archive), "--keychain-profile", profile, "--wait"]) != 0:
        fail("notarisation failed: `xcrun notarytool log <id> --keychain-profile …` says why")
    subprocess.check_call(["xcrun", "stapler", "staple", str(app)])
    archive.unlink()
    subprocess.check_call(["ditto", "-c", "-k", "--keepParent", str(app), str(archive)])
    print(f"Notarised and stapled: {app.relative_to(project.root)}, zipped as {archive.relative_to(project.root)}.")


# ---- appcast ----

def _plist(app: Path, key: str) -> str | None:
    out = subprocess.run(["plutil", "-extract", key, "raw", "-o", "-", str(app / "Contents" / "Info.plist")],
                         capture_output=True, text=True)
    return out.stdout.strip() if out.returncode == 0 else None


def appcast(project: Project, key_file: str | None, out: str | None) -> Path:
    """Zips the bundled app into the updates folder and writes (or brings up
    to date) the feed there with Sparkle's generate_appcast, which signs
    each update with the private key (from the keychain, or `key_file`)."""
    u = project.updates
    if u is None:
        fail("no updates set up: add [tool.ferrokit.updates] with `feed`, `public-key` and `sparkle`")
    sparkle = u.sparkle()
    app = project.app
    project.binary()
    key = _plist(app, "SUPublicEDKey")
    if key is None:
        fail(f"{app.name} has no update settings: run `ferrokit bundle` again")
    if key != u.public_key:
        fail(f"{app.name} was bundled with another public key: run `ferrokit bundle` again")
    if not (app / "Contents" / "Frameworks" / "Sparkle.framework").is_dir():
        fail(f"{app.name} has no Sparkle.framework: run `ferrokit bundle` again")
    version = _plist(app, "CFBundleShortVersionString") or "0"
    folder = Path(out) if out else project.root / "updates"
    folder.mkdir(parents=True, exist_ok=True)
    archive = folder / f"{'-'.join(project.name.split())}-{version}.zip"
    if archive.exists():
        fail(f"{archive} is already there: each update needs a higher version (`version` in [project])")
    signature = subprocess.run(["codesign", "-dv", str(app)], capture_output=True, text=True).stderr
    if "Signature=adhoc" in signature:
        print(f"· note: {app.name} is signed ad hoc: other Macs refuse it; release with `ferrokit bundle --notarize`",
              file=sys.stderr)
    subprocess.check_call(["ditto", "-c", "-k", "--sequesterRsrc", "--keepParent", str(app), str(archive)])
    feed = folder / u.feed_name
    command = [str(sparkle / "bin" / "generate_appcast"), *(["--ed-key-file", key_file] if key_file else []),
               "--download-url-prefix", u.url_prefix, "-o", str(feed), str(folder)]
    if subprocess.call(command) != 0:
        # A zip without a feed entry would be skipped next time: take it back.
        archive.unlink()
        fail("Sparkle's generate_appcast failed")
    print(f"Wrote {feed}: upload the new files in {folder} ({archive.name}, {feed.name} and any .delta files) "
          f"to {u.url_prefix}")
    return feed


# ---- the command line ----

def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(prog="ferrokit", description="Make, run, check and ship a Ferrokit app.")
    commands = parser.add_subparsers(dest="command", required=True)
    p = commands.add_parser("new", help="make an app from the template")
    p.add_argument("name")
    p.add_argument("--id", help="the bundle identifier (com.example.<name> by default)")
    p.add_argument("--path", help="the folder to make (by default the name in lower case, words joined by -)")
    p.add_argument("--document", action="store_true", help="a document app (each window a text file)")
    for command, help in (("run", "run the app"), ("check", "run the app's self-checks")):
        p = commands.add_parser(command, help=help)
        p.add_argument("--bundled", action="store_true", help="the bundled app in dist/, not the sources")
    p = commands.add_parser("bundle", help="make dist/<Name>.app")
    p.add_argument("--sign", help="a signing identity (ad hoc without one)")
    p.add_argument("--wheel", help="the ferrokit wheel to bundle")
    p.add_argument("--notarize", action="store_true",
                   help="then run the bundled self-checks, and notarise and staple the app if they pass")
    commands.add_parser("notarize", help="notarise and staple dist/<Name>.app")
    p = commands.add_parser("appcast", help="add dist/<Name>.app to the Sparkle feed in updates/")
    p.add_argument("--key-file", help="the private key's file (by default the keychain's, from generate_keys)")
    p.add_argument("--out", help="the updates folder (updates/ by default)")
    args = parser.parse_args(argv)
    try:
        if args.command == "new":
            new(args.name, args.id, args.path, args.document)
            return
        project = Project(Path.cwd())
        if args.command == "run":
            sys.exit(run(project, args.bundled))
        if args.command == "check":
            sys.exit(check(project, args.bundled))
        if args.command == "bundle":
            bundle(project, args.sign, args.wheel, args.notarize)
            if args.notarize:
                # Apple keeps what it notarises: send only an app that works.
                print("· running the bundled app's self-checks", flush=True)
                if check(project, bundled=True) != 0:
                    fail("the bundled app's self-checks failed: not sent for notarisation")
                notarize(project)
        elif args.command == "notarize":
            notarize(project)
        elif args.command == "appcast":
            appcast(project, args.key_file, args.out)
    except Fail as e:
        print(f"ferrokit: {e}", file=sys.stderr)
        sys.exit(2)
