"""`ferrokit`: make, run, check, bundle and notarise a Ferrokit app.

    ferrokit new <name> [--document] [--id ID] [--path DIR]
    ferrokit run [--bundled]
    ferrokit check [--bundled]
    ferrokit bundle [--sign IDENTITY] [--wheel PATH] [--notarize]
    ferrokit bundle --app-store [--build NUMBER] [--dry-run] [--wheel PATH]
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
import threading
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
    if target.exists():
        # A folder that holds only its venv or hidden files (.git, .venv,
        # .python-version) is fine: people often make the venv first.
        others = [f.name for f in target.iterdir()
                  if not f.name.startswith(".") and not (f / "pyvenv.cfg").exists()]
        if others:
            fail(f"{target} already has files in it ({', '.join(sorted(others)[:3])}): "
                 "give a new folder, or an empty one (a venv in it is fine)")
    from . import __version__
    values = {"name": package, "module": module, "display": display, "version": __version__,
              "id": app_id or f"com.example.{package}", "documents": DOCUMENTS if document else ""}

    def fill(text: str) -> str:
        return re.sub(r"\{\{(\w+)\}\}", lambda m: values[m.group(1)], text)

    templates = resources.files("ferrokit") / "templates"
    (target / "src" / module).mkdir(parents=True, exist_ok=True)
    (target / "pyproject.toml").write_text(fill((templates / "pyproject.toml.in").read_text()))
    if not (target / ".gitignore").exists():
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
        self.url_schemes = _url_schemes(self.settings.get("url-schemes", []))
        self.languages = _languages(self.settings.get("languages", []))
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


def _url_schemes(schemes: Any) -> list[str]:
    """`[tool.ferrokit] url-schemes`, checked as `cargo ferrokit` does."""
    if not isinstance(schemes, list) or not all(isinstance(s, str) for s in schemes):
        fail('[tool.ferrokit] `url-schemes` must be a list of names in quotes, such as ["myapp"]')
    for s in schemes:
        # RFC 3986: a letter, then letters, digits, `+`, `-` and `.`.
        if not (s[:1].isascii() and s[:1].isalpha() and all(c.isascii() and (c.isalnum() or c in "+-.") for c in s)):
            fail(f'[tool.ferrokit] `url-schemes`: "{s}" isn\'t a URL scheme (a letter, then letters, digits, +, - or .; '
                 'without "://")')
    return list(schemes)


def _languages(languages: Any) -> list[str]:
    """`[tool.ferrokit] languages`: the languages the app speaks besides
    English (its translations), as `cargo ferrokit` takes them."""
    if not isinstance(languages, list) or not all(isinstance(lang, str) for lang in languages):
        fail('[tool.ferrokit] `languages` must be a list of language codes in quotes, such as ["de", "fr"]')
    for lang in languages:
        if not lang or not all(c.isascii() and (c.isalnum() or c in "-_") for c in lang) or not lang[0].isalpha():
            fail(f'[tool.ferrokit] `languages`: "{lang}" isn\'t a language code (such as "de" or "pt-BR")')
    return [lang for lang in languages if lang != "en"]


def add_languages(app: Path, languages: list[str]) -> None:
    """An .lproj folder per language: how macOS learns the app is localised
    (its language in System Settings, AppKit's own panels and menu items)."""
    for lang in ["en", *languages] if languages else []:
        folder = app / "Contents" / "Resources" / f"{lang}.lproj"
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "InfoPlist.strings").write_text("")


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
    # The app's output is passed through as it comes (the checks report on
    # stderr, beside anything the app prints), so a stuck check shows where.
    proc = subprocess.Popen(command, env=env, cwd=project.root, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE, text=True, bufsize=1)
    seen: list[str] = []

    def relay(pipe: Any, stream: Any) -> None:
        for line in pipe:
            seen.append(line)
            print(line, end="", file=stream, flush=True)

    relays = [threading.Thread(target=relay, args=(proc.stdout, sys.stdout), daemon=True),
              threading.Thread(target=relay, args=(proc.stderr, sys.stderr), daemon=True)]
    for t in relays:
        t.start()
    try:
        returncode = proc.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait()
        for t in relays:
            t.join(2)
        last = [line.rstrip() for line in seen if line.startswith("[check]")][-1:]
        fail(f"the self-checks didn't finish within {timeout:.0f} s"
             + (f" (the last one reported: {last[0]})" if last else "")
             + ": a check waiting for something that never happens, or a step that raised"
               " before calling the next one; every path must reach ferrokit.testing.finish()")
    for t in relays:
        t.join()
    found = CHECK_DONE.search("".join(seen))
    if not found:
        fail(f"the app ended (exit {returncode}) without reporting its checks: "
             "its self-checks end with ferrokit.testing.finish()")
    return 0 if int(found.group(1)) == 0 and returncode == 0 else 1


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


def _installed_ferrokit() -> str:
    """What the bundle installs for `ferrokit` when no wheel is given: the
    wheel file this ferrokit was installed from, or its release on PyPI."""
    import json
    from importlib.metadata import PackageNotFoundError, distribution
    try:
        dist = distribution("ferrokit")
    except PackageNotFoundError:
        dist = None
    origin = json.loads(dist.read_text("direct_url.json") or "{}") if dist else {}
    url = str(origin.get("url", ""))
    if url.startswith("file://") and url.endswith(".whl") and Path(url[7:]).exists():
        return url[7:]
    if dist is None or origin:
        # Not installed, or from a source tree (maturin develop, pip install -e).
        fail("this ferrokit wasn't installed from PyPI or a wheel file: give the wheel to bundle "
             "(`ferrokit-wheel` in [tool.ferrokit], --wheel, or FERROKIT_WHEEL)")
    return f"ferrokit=={dist.version}"


def _requires(project: Project, wheel: str | None, universal: bool = False) -> list[str]:
    wheel = wheel or project.settings.get("ferrokit-wheel") or os.environ.get("FERROKIT_WHEEL")
    out = []
    for dep in project.project.get("dependencies", []):
        name = re.split(r"[\s<>=!~;\[]", dep, maxsplit=1)[0].lower()
        if name == "ferrokit" and not wheel:
            # The ferrokit this command belongs to: the bundle runs what
            # `ferrokit run` ran.
            installed = _installed_ferrokit()
            if not installed.endswith(".whl"):
                out.append(installed)
                continue
            wheel = installed
        if name == "ferrokit" and wheel:
            path = (project.root / wheel).resolve()
            if not path.exists():
                fail(f"the ferrokit wheel {path} doesn't exist")
            if universal and "universal2" not in path.name:
                fail(f"a universal app needs a universal2 ferrokit wheel; {path.name} is for one architecture "
                     "(maturin build --target universal2-apple-darwin)")
            out.append(str(path))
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


def sandbox_entitlements(network: bool) -> dict[str, Any]:
    """The App Sandbox, as cargo ferrokit sets it: files the user chooses,
    bookmarks to reopen them, and outgoing connections with `network`."""
    keys = {"com.apple.security.app-sandbox": True, "com.apple.security.files.user-selected.read-write": True,
            "com.apple.security.files.bookmarks.app-scope": True}
    if network:
        keys["com.apple.security.network.client"] = True
    return keys


class Store:
    """`bundle --app-store`: the Mac App Store's identities and profile
    (all optional in a dry run, which signs ad hoc)."""

    def __init__(self, project: Project, build: str | None, dry_run: bool):
        s = project.settings
        self.dry_run = dry_run
        self.notes: list[str] = []
        if not s.get("sandbox"):
            fail("the Mac App Store needs the App Sandbox: set `sandbox = true` in [tool.ferrokit]")
        if not s.get("category"):
            fail("the Mac App Store needs a category: set `category = \"public.app-category.…\"` in [tool.ferrokit]")
        if build is not None and not re.fullmatch(r"\d+(\.\d+)*", build):
            fail(f"--build {build}: numbers and dots, as 42 or 1.2.42")
        self.build = build

        def needed(what: str, key: str) -> str | None:
            value = s.get(key)
            if value:
                return str(value)
            message = f"the Mac App Store needs {what}: set `{key}` in [tool.ferrokit]"
            if not dry_run:
                fail(message)
            self.notes.append(message)
            return None
        self.sign = needed("an Apple Distribution identity", "app-store-sign")
        self.installer = needed("an installer identity", "installer-sign")
        path = needed("a provisioning profile", "provisioning-profile")
        self.profile = (project.root / path).expanduser() if path else None
        self.ids: dict[str, str] = {}
        if self.profile:
            app, team = read_profile(self.profile, project.id)
            self.ids = {"com.apple.application-identifier": app, "com.apple.developer.team-identifier": team}

    @property
    def identity(self) -> str | None:
        """What signs the app: the Apple Distribution identity, or ad hoc in
        a dry run (None)."""
        return None if self.dry_run else self.sign


def read_profile(path: Path, bundle_id: str) -> tuple[str, str]:
    """A Mac App Store provisioning profile's application identifier and
    team, checked against the app's id."""
    import plistlib
    decoded = subprocess.run(["security", "cms", "-D", "-i", str(path)], capture_output=True)
    if decoded.returncode != 0:
        fail(f"{path} isn't a provisioning profile")
    profile = plistlib.loads(decoded.stdout)
    entitlements = profile.get("Entitlements", {})
    app = entitlements.get("com.apple.application-identifier") or entitlements.get("application-identifier", "")
    team = entitlements.get("com.apple.developer.team-identifier", "")
    platforms = profile.get("Platform", [])
    if platforms and "OSX" not in platforms:
        fail(f"{path} is a profile for {', '.join(platforms)}, not macOS: make a Mac App Store profile "
             "at developer.apple.com")
    if app != f"{team}.{bundle_id}":
        fail(f"{path} is for {app}, but this app is {team}.{bundle_id}: make a profile for this bundle id (or fix `id`)")
    return app, team


def briefcase_project(project: Project, wheel: str | None, store: Store | None = None) -> Path:
    """Writes the Briefcase project for the app under build/ferrokit (its
    sources copied in) and returns its folder."""
    s = project.settings
    universal = bool(store) or bool(s.get("universal", False))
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
        f"build = {_toml((store and store.build) or project.project.get('version', '0.1.0'))}",
        f"license = {_toml(_license(project))}",
        "",
        f"[tool.briefcase.app.{app_key}]",
        f"formal_name = {_toml(project.name)}",
        f"description = {_toml(project.project.get('description') or project.name)}",
        f"sources = {_toml(['src/' + project.module])}",
        f"requires = {_toml(_requires(project, wheel, universal))}",
    ]
    if s.get("icon"):
        icon = (project.root / s["icon"]).resolve()
        lines.append(f"icon = {_toml(str(icon.with_suffix('')))}")
    lines += [
        "",
        f"[tool.briefcase.app.{app_key}.macOS]",
        # The App Store takes universal apps only.
        f"universal_build = {_toml(universal)}",
        f"min_os_version = {_toml(str(s.get('min-macos', '15.0')))}",
        # Briefcase names the bundle `<bundle>.<app>`; the id given wins.
        f'info."CFBundleIdentifier" = {_toml(project.id)}',
    ]
    info = document_info(project.documents)
    if project.languages:
        # Its languages, so macOS shows it (and AppKit's own panels and menu
        # items) in the user's language when it has it.
        info["CFBundleLocalizations"] = ["en", *project.languages]
    if project.url_schemes:
        # Links in these schemes open the app (App.on_open_url), under its id.
        info["CFBundleURLTypes"] = [{"CFBundleURLName": _xml(project.id),
                                     "CFBundleURLSchemes": [_xml(s) for s in project.url_schemes]}]
    if s.get("category"):
        info["LSApplicationCategoryType"] = _xml(str(s["category"]))
    entitlements: dict[str, Any] = sandbox_entitlements(bool(s.get("network"))) if s.get("sandbox") else {}
    if project.updates and not store:
        # Sparkle's settings: where to look, and the key updates are signed with.
        info |= {"SUFeedURL": _xml(project.updates.feed), "SUPublicEDKey": _xml(project.updates.public_key)}
        if s.get("sandbox"):
            # Sandboxed, Sparkle installs (and downloads, without network
            # access) through its XPC services, which the app reaches by name.
            info["SUEnableInstallerLauncherService"] = True
            if not s.get("network"):
                info["SUEnableDownloaderService"] = True
            entitlements["com.apple.security.temporary-exception.mach-lookup.global-name"] = [
                f"{project.id}-spks", f"{project.id}-spki"]
    if store:
        entitlements |= store.ids
    lines += [f"info.{_toml(k)} = {_toml(v)}" for k, v in info.items()]
    lines += [f"entitlement.{_toml(k)} = {_toml(v)}" for k, v in entitlements.items()]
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
# Also left out: the framework's own interpreters (bin/python3.*) and the
# Python.app they launch. A bundled app runs Python in its own executable
# (sys.executable is the app, for multiprocessing and fk.show too).
# Briefcase signs them with the app's entitlements, application identifier
# included, and App Store Connect then keeps the build out of TestFlight
# (a nested executable with an application identifier and no provisioning
# profile, 90885).
UNUSED_STDLIB = ("test", "idlelib", "turtledemo", "tkinter", "turtle.py", "ensurepip")


def trim_stdlib(app: Path, keep: set[str]) -> list[str]:
    removed = []
    versions = app / "Contents" / "Frameworks" / "Python.framework" / "Versions"
    for launcher in versions.glob("*/Resources/Python.app"):
        if not launcher.is_symlink():
            shutil.rmtree(launcher)
            removed.append("Python.app")
    for bin in versions.glob("*/bin"):
        if not bin.is_symlink() and any(bin.iterdir()):
            shutil.rmtree(bin)
            removed.append("bin/python3")
    for lib in versions.glob("*/lib/python3.*"):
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


def bundle(project: Project, sign: str | None, wheel: str | None, notarizing: bool = False,
           store: Store | None = None) -> Path:
    identity = store.identity if store else sign or project.settings.get("sign")
    if notarizing:
        # Fail before the build, not after it.
        if not identity or not identity.startswith("Developer ID Application"):
            fail("--notarize needs a Developer ID: `sign = \"Developer ID Application: …\"` in [tool.ferrokit], or --sign")
        if not project.settings.get("notary-profile"):
            fail("--notarize needs `notary-profile` in [tool.ferrokit] (made once: xcrun notarytool store-credentials …)")
    folder = briefcase_project(project, wheel, store)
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
    if not store and not project.settings.get("universal", False):
        saved = thin(built, _machine())
        if saved:
            print(f"· thinned to {_machine()}: {saved / 1e6:.0f} MB less", flush=True)
    add_languages(built, project.languages)
    if store and store.profile:
        shutil.copy(store.profile, built / "Contents" / "embedded.provisionprofile")
    step("package", "macOS", "app", "-p", "zip",
         *(["--identity", identity, "--no-notarize"] if identity else ["--adhoc-sign"]))
    if project.updates and store:
        print("· the Mac App Store updates the app: Sparkle and the feed are left out", flush=True)
    elif project.updates:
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
    if store:
        package(project, dist, store)
    return dist


def package(project: Project, app: Path, store: Store) -> Path:
    """The installer package App Store Connect takes, signed with the
    installer identity (unsigned in a dry run)."""
    pkg = app.with_suffix(".pkg")
    pkg.unlink(missing_ok=True)
    sign = [] if store.dry_run or not store.installer else ["--sign", store.installer]
    if subprocess.call(["productbuild", "--component", str(app), "/Applications", *sign, str(pkg)],
                       stdout=subprocess.DEVNULL) != 0:
        fail("productbuild failed")
    if store.dry_run:
        print("· dry run: the app is signed ad hoc and the package unsigned; with your identities they'd be "
              f"signed by {store.sign or '<app-store-sign>'} and {store.installer or '<installer-sign>'}")
        for note in store.notes:
            print(f"· note: {note}")
    else:
        print("· upload it with Transporter (from the Mac App Store), or `xcrun altool --upload-package …`")
    print(f"Made {pkg.relative_to(project.root)}.")
    return pkg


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
    p.add_argument("--app-store", action="store_true",
                   help="for the Mac App Store: universal, sandboxed, with its profile, in a signed .pkg")
    p.add_argument("--build", help="with --app-store: the build number (each upload needs a higher one)")
    p.add_argument("--dry-run", action="store_true",
                   help="with --app-store: sign ad hoc and leave the package unsigned")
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
            if (args.build or args.dry_run) and not args.app_store:
                fail("--build and --dry-run go with --app-store")
            if args.app_store and (args.notarize or args.sign):
                fail("--app-store signs with `app-store-sign`; it doesn't take --sign or --notarize")
            store = Store(project, args.build, args.dry_run) if args.app_store else None
            bundle(project, args.sign, args.wheel, args.notarize, store)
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
