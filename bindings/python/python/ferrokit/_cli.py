"""`ferrokit`: make, run, check, bundle and notarise a Ferrokit app.

    ferrokit new <name> [--id ID] [--path DIR]
    ferrokit run [--bundled]
    ferrokit check [--bundled]
    ferrokit bundle [--sign IDENTITY] [--wheel PATH]
    ferrokit notarize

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


def new(name: str, app_id: str | None, path: str | None) -> Path:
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
              "id": app_id or f"com.example.{package}"}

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
    print(f"Made {target}/: `cd {target}`, then `ferrokit run`.")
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
    raise TypeError(value)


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
        f"project_name = {_toml(project.name)}",
        f"bundle = {_toml(bundle)}",
        f"version = {_toml(project.project.get('version', '0.1.0'))}",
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
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "pyproject.toml").write_text("\n".join(lines) + "\n")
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


def _briefcase() -> list[str]:
    try:
        import briefcase  # noqa: F401
    except ImportError:
        fail("bundling needs Briefcase: `pip install briefcase`")
    return [sys.executable, "-m", "briefcase"]


def bundle(project: Project, sign: str | None, wheel: str | None) -> Path:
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
    identity = sign or project.settings.get("sign")
    step("package", "macOS", "app", "-p", "zip",
         *(["--identity", identity, "--no-notarize"] if identity else ["--adhoc-sign"]))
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


# ---- the command line ----

def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(prog="ferrokit", description="Make, run, check and ship a Ferrokit app.")
    commands = parser.add_subparsers(dest="command", required=True)
    p = commands.add_parser("new", help="make an app from the template")
    p.add_argument("name")
    p.add_argument("--id", help="the bundle identifier (com.example.<name> by default)")
    p.add_argument("--path", help="the folder to make (by default the name in lower case, words joined by -)")
    for command, help in (("run", "run the app"), ("check", "run the app's self-checks")):
        p = commands.add_parser(command, help=help)
        p.add_argument("--bundled", action="store_true", help="the bundled app in dist/, not the sources")
    p = commands.add_parser("bundle", help="make dist/<Name>.app")
    p.add_argument("--sign", help="a signing identity (ad hoc without one)")
    p.add_argument("--wheel", help="the ferrokit wheel to bundle")
    commands.add_parser("notarize", help="notarise and staple dist/<Name>.app")
    args = parser.parse_args(argv)
    try:
        if args.command == "new":
            new(args.name, args.id, args.path)
            return
        project = Project(Path.cwd())
        if args.command == "run":
            sys.exit(run(project, args.bundled))
        if args.command == "check":
            sys.exit(check(project, args.bundled))
        if args.command == "bundle":
            bundle(project, args.sign, args.wheel)
        elif args.command == "notarize":
            notarize(project)
    except Fail as e:
        print(f"ferrokit: {e}", file=sys.stderr)
        sys.exit(2)
