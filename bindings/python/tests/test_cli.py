"""`ferrokit` the command (Py7): new, check, the Briefcase project bundle
writes, and a full bundle when a wheel is at hand (FERROKIT_WHEEL)."""
import os
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

import pytest

from ferrokit import _cli


def cli(*args: str, cwd: Path, env: dict | None = None) -> subprocess.CompletedProcess:
    return subprocess.run([sys.executable, "-m", "ferrokit", *args], cwd=cwd, capture_output=True, text=True,
                          env={**os.environ, **(env or {})}, timeout=600)


def test_new_makes_an_app_whose_self_checks_pass(tmp_path):
    made = cli("new", "Shopping List", "--id", "dev.example.shopping", cwd=tmp_path)
    assert made.returncode == 0, made.stderr
    app = tmp_path / "shopping-list"
    assert sorted(p.relative_to(app).as_posix() for p in app.rglob("*") if p.is_file()) == [
        ".gitignore", "AGENTS.md", "CLAUDE.md", "pyproject.toml", "src/shopping_list/__init__.py",
        "src/shopping_list/__main__.py", "src/shopping_list/app.py"]
    settings = tomllib.loads((app / "pyproject.toml").read_text())
    assert settings["project"]["name"] == "shopping-list"
    assert settings["tool"]["ferrokit"] == {"name": "Shopping List", "id": "dev.example.shopping",
                                            "module": "shopping_list", "min-macos": "15.0"}
    assert "{{" not in (app / "src/shopping_list/app.py").read_text()
    agents = (app / "AGENTS.md").read_text()
    assert "{{" not in agents and agents.startswith("# Working on Shopping List")
    assert "python -m shopping_list" in agents
    checked = cli("check", cwd=app)
    assert checked.returncode == 0, checked.stdout + checked.stderr
    assert "[check] done, 0 failed" in checked.stderr
    assert checked.stderr.count(" PASS") == 4


def test_check_fails_when_a_self_check_fails_or_none_report(tmp_path):
    cli("new", "todo", cwd=tmp_path)
    app = tmp_path / "todo"
    code = app / "src/todo/app.py"
    code.write_text(code.read_text().replace('== "Ship it" and', '== "Something else" and'))
    failed = cli("check", cwd=app)
    assert failed.returncode == 1 and "add-task FAIL" in failed.stderr
    code.write_text(code.read_text().replace("testing.finish()", "fk.quit()"))
    silent = cli("check", cwd=app)
    assert silent.returncode == 2 and "without reporting its checks" in silent.stderr


def test_new_goes_into_a_folder_holding_only_its_venv(tmp_path):
    # People (and coding agents) often make the venv first, then the app.
    (tmp_path / ".venv").mkdir()
    (tmp_path / ".venv/pyvenv.cfg").write_text("home = /usr/bin\n")
    (tmp_path / "venv").mkdir()
    (tmp_path / "venv/pyvenv.cfg").write_text("home = /usr/bin\n")
    (tmp_path / ".gitignore").write_text("mine\n")
    made = cli("new", "Reading List", "--path", ".", cwd=tmp_path)
    assert made.returncode == 0, made.stderr
    assert (tmp_path / "src/reading_list/app.py").exists() and (tmp_path / "AGENTS.md").exists()
    assert (tmp_path / ".gitignore").read_text() == "mine\n", "an existing .gitignore is kept"


def test_check_names_the_last_check_when_the_checks_hang(tmp_path):
    cli("new", "todo", cwd=tmp_path)
    app = tmp_path / "todo"
    code = app / "src/todo/app.py"
    code.write_text(code.read_text().replace("testing.finish()", "pass"))
    proc = subprocess.run([sys.executable, "-c",
                           "import sys; from pathlib import Path; from ferrokit import _cli; "
                           "sys.exit(_cli.check(_cli.Project(Path('.')), False, timeout=20))"],
                          cwd=app, capture_output=True, text=True, timeout=120)
    assert proc.returncode != 0
    assert "didn't finish within 20 s (the last one reported: [check] " in proc.stderr
    assert " PASS" in proc.stderr, "the checks' lines came through before the timeout"


def test_commands_say_what_is_missing(tmp_path):
    assert "no pyproject.toml" in cli("check", cwd=tmp_path).stderr
    assert "starts with a letter" in cli("new", "1st", cwd=tmp_path).stderr
    cli("new", "todo", cwd=tmp_path)
    app = tmp_path / "todo"
    assert "already has files in it" in cli("new", "todo", cwd=tmp_path).stderr
    assert "run `ferrokit bundle` first" in cli("check", "--bundled", cwd=app).stderr
    (app / "dist/Todo.app/Contents/MacOS").mkdir(parents=True)
    (app / "dist/Todo.app/Contents/MacOS/Todo").write_text("")
    assert "needs `notary-profile`" in cli("notarize", cwd=app).stderr


def test_the_briefcase_project_carries_the_settings(tmp_path):
    cli("new", "Todo", "--id", "dev.example.todo", cwd=tmp_path)
    app = tmp_path / "todo"
    wheel = tmp_path / "ferrokit-0.0.1-cp311-abi3-macosx_15_0_arm64.whl"
    wheel.write_bytes(b"")
    folder = _cli.briefcase_project(_cli.Project(app), str(wheel))
    config = tomllib.loads((folder / "pyproject.toml").read_text())["tool"]["briefcase"]
    assert config["bundle"] == "dev.example" and config["license"] == "LicenseRef-Proprietary"
    assert config["project_name"] == "todo" and config["build"] == config["version"] == "0.1.0"
    todo = config["app"]["todo"]
    assert todo["formal_name"] == "Todo" and todo["requires"] == [str(wheel)]
    assert todo["sources"] == ["src/todo"] and (folder / "src/todo/app.py").exists()
    built = folder / "build/todo/macos/app"
    built.mkdir(parents=True)
    _cli.briefcase_project(_cli.Project(app), str(wheel))
    assert built.exists(), "the same settings keep the built app"
    config = app / "pyproject.toml"
    config.write_text(config.read_text().replace('version = "0.1.0"', 'version = "0.2.0"'))
    _cli.briefcase_project(_cli.Project(app), str(wheel))
    assert not built.exists(), "changed settings make the app afresh (Info.plist)"
    assert todo["macOS"] == {"universal_build": False, "min_os_version": "15.0",
                             "info": {"CFBundleIdentifier": "dev.example.todo"}}


def _png(path, colour):
    """A 64-pixel square PNG of one colour, written without Pillow."""
    import struct
    import zlib

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    rows = b"".join(b"\0" + bytes(colour) * 64 for _ in range(64))
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 64, 64, 8, 2, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def test_a_png_icon_is_made_into_an_icns(tmp_path):
    # Briefcase looks only for `<icon>.icns`: a PNG was passed on as is, and
    # the app quietly got Briefcase's own icon.
    cli("new", "Todo", cwd=tmp_path)
    app = tmp_path / "todo"
    config = app / "pyproject.toml"
    config.write_text(config.read_text().replace('# icon = "icon.png"', 'icon = "icon.png"'))
    wheel = tmp_path / "ferrokit.whl"
    wheel.write_bytes(b"")
    with pytest.raises(_cli.Fail, match="isn't there"):
        _cli.briefcase_project(_cli.Project(app), str(wheel))
    _png(app / "icon.png", (40, 110, 200))
    folder = _cli.briefcase_project(_cli.Project(app), str(wheel))
    icon = Path(tomllib.loads((folder / "pyproject.toml").read_text())["tool"]["briefcase"]["app"]["todo"]["icon"])
    icns = icon.with_suffix(".icns")
    assert icns.read_bytes()[:4] == b"icns" and icon.parent == folder
    assert not (folder / "icon.iconset").exists()
    # A changed icon is a changed setting, so the app is made afresh.
    built = folder / "build/todo/macos/app"
    built.mkdir(parents=True)
    _cli.briefcase_project(_cli.Project(app), str(wheel))
    assert built.exists(), "the same icon keeps the built app"
    _png(app / "icon.png", (90, 170, 120))
    _cli.briefcase_project(_cli.Project(app), str(wheel))
    assert not built.exists() and not icns.exists(), "a new icon makes the app afresh and drops the old .icns"
    # An .icns is taken as it is.
    (app / "icon.icns").write_bytes(icns.read_bytes() if icns.exists() else b"icns")
    config.write_text(config.read_text().replace('icon = "icon.png"', 'icon = "icon.icns"'))
    folder = _cli.briefcase_project(_cli.Project(app), str(wheel))
    icon = Path(tomllib.loads((folder / "pyproject.toml").read_text())["tool"]["briefcase"]["app"]["todo"]["icon"])
    assert icon.with_suffix(".icns").read_bytes() == (app / "icon.icns").read_bytes()
    config.write_text(config.read_text().replace('icon = "icon.icns"', 'icon = "icon.txt"'))
    (app / "icon.txt").write_text("no")
    with pytest.raises(_cli.Fail, match="neither a PNG nor an .icns"):
        _cli.briefcase_project(_cli.Project(app), str(wheel))


def test_new_document_makes_a_document_app_whose_self_checks_pass(tmp_path):
    made = cli("new", "Plain Notes", "--document", cwd=tmp_path)
    assert made.returncode == 0 and "a document app" in made.stdout, made.stderr
    app = tmp_path / "plain-notes"
    settings = tomllib.loads((app / "pyproject.toml").read_text())["tool"]["ferrokit"]
    assert settings["documents"] == [{"name": "Text", "extensions": ["txt", "md"]}]
    assert "DocumentType" in (app / "src/plain_notes/app.py").read_text()
    checked = cli("check", cwd=app)
    assert checked.returncode == 0, checked.stdout + checked.stderr
    assert checked.stderr.count(" PASS") == 6


def test_document_types_reach_info_plist(tmp_path):
    cli("new", "Data", cwd=tmp_path)
    app = tmp_path / "data"
    config = app / "pyproject.toml"
    config.write_text(config.read_text() + """
[[tool.ferrokit.documents]]
name = "Rows & Columns"
extensions = ["db"]
role = "viewer"
uti = "org.example.db"
related = ["-wal"]
""")
    project = _cli.Project(app)
    info = _cli.document_info(project.documents)
    assert info["CFBundleDocumentTypes"] == [
        {"CFBundleTypeName": "Rows &amp; Columns", "CFBundleTypeRole": "Viewer", "LSHandlerRank": "Alternate",
         "LSItemContentTypes": ["org.example.db"], "CFBundleTypeExtensions": ["db"]},
        {"CFBundleTypeName": "Rows &amp; Columns (related)", "CFBundleTypeRole": "Editor", "LSHandlerRank": "None",
         "NSIsRelatedItemType": True, "CFBundleTypeExtensions": ["db-wal"]}]
    assert info["UTImportedTypeDeclarations"][0]["UTTypeConformsTo"] == ["public.data"]
    wheel = tmp_path / "ferrokit.whl"
    wheel.write_bytes(b"")
    folder = _cli.briefcase_project(project, str(wheel))
    written = tomllib.loads((folder / "pyproject.toml").read_text())["tool"]["briefcase"]["app"]["data"]["macOS"]["info"]
    assert written["CFBundleDocumentTypes"] == info["CFBundleDocumentTypes"]
    config.write_text(config.read_text().replace('role = "viewer"', 'role = "reader"'))
    assert "role is" in cli("check", cwd=app).stderr
    config.write_text(config.read_text().replace('extensions = ["db"]', 'extensions = [".db"]'))
    assert "without dots" in cli("check", cwd=app).stderr


def test_bundle_notarize_needs_a_developer_id_before_it_builds(tmp_path):
    cli("new", "Todo", cwd=tmp_path)
    app = tmp_path / "todo"
    refused = cli("bundle", "--notarize", cwd=app, env={"FERROKIT_WHEEL": ""})
    assert refused.returncode == 2 and "needs a Developer ID" in refused.stderr
    signed = cli("bundle", "--notarize", "--sign", "Developer ID Application: Someone (TEAM)", cwd=app)
    assert signed.returncode == 2 and "needs `notary-profile`" in signed.stderr
    assert not (app / "build").exists()


def test_the_app_store_build_needs_the_sandbox_and_a_category_then_sets_them(tmp_path):
    cli("new", "Todo", "--id", "dev.example.todo", cwd=tmp_path)
    app = tmp_path / "todo"
    assert "needs the App Sandbox" in cli("bundle", "--app-store", cwd=app).stderr
    assert "go with --app-store" in cli("bundle", "--dry-run", cwd=app).stderr
    config = app / "pyproject.toml"
    config.write_text(config.read_text().replace('min-macos = "15.0"', 'min-macos = "15.0"\nsandbox = true'))
    assert "needs a category" in cli("bundle", "--app-store", cwd=app).stderr
    config.write_text(config.read_text().replace("\nsandbox = true", '\nsandbox = true\ncategory = "public.app-category.productivity"'))
    missing = cli("bundle", "--app-store", cwd=app).stderr
    assert "an Apple Distribution identity" in missing and "`ferrokit doctor --app-store` lists" in missing
    assert "numbers and dots" in cli("bundle", "--app-store", "--dry-run", "--build", "1a", cwd=app).stderr
    project = _cli.Project(app)
    store = _cli.Store(project, "42", dry_run=True)
    arm = tmp_path / "ferrokit-0.0.1-cp311-abi3-macosx_15_0_arm64.whl"
    arm.write_bytes(b"")
    with pytest.raises(_cli.Fail, match="universal2 ferrokit wheel"):
        _cli.briefcase_project(project, str(arm), store)
    assert store.identity is None and len(store.notes) == 3
    wheel = tmp_path / "ferrokit-0.0.1-cp311-abi3-macosx_15_0_universal2.whl"
    wheel.write_bytes(b"")
    folder = _cli.briefcase_project(project, str(wheel), store)
    config_out = tomllib.loads((folder / "pyproject.toml").read_text())["tool"]["briefcase"]
    todo = config_out["app"]["todo"]["macOS"]
    assert config_out["build"] == "42" and todo["universal_build"] is True
    assert todo["info"]["LSApplicationCategoryType"] == "public.app-category.productivity"
    assert todo["entitlement"] == {"com.apple.security.app-sandbox": True,
                                   "com.apple.security.files.user-selected.read-write": True,
                                   "com.apple.security.files.bookmarks.app-scope": True}



DIST, INST = "A" * 39 + "1", "B" * 39 + "2"
KEYCHAIN = f"""
Policy: Basic X.509
  Matching identities
  1) {DIST} "Apple Distribution: Ann Lee (TEAM123456)"
  2) {INST} "3rd Party Mac Developer Installer: Ann Lee (TEAM123456)"
  3) {"C" * 39}3 "Apple Distribution: Ann Lee (TEAM123456)" (CSSMERR_TP_CERT_EXPIRED)
  4) {"D" * 39}4 "Developer ID Application: Ann Lee (TEAM123456)"
     4 identities found

  Valid identities only
  1) {DIST} "Apple Distribution: Ann Lee (TEAM123456)"
  2) {INST} "3rd Party Mac Developer Installer: Ann Lee (TEAM123456)"
  3) {"D" * 39}4 "Developer ID Application: Ann Lee (TEAM123456)"
     3 valid identities found
"""


def _store_profile(**changes) -> _cli.Profile:
    import datetime
    profile = _cli.Profile("Todo Mac App Store", "TEAM123456.com.ann.todo", "TEAM123456", ["OSX"], "app-store",
                           datetime.datetime(2027, 11, 8, 18, 3, 49), [DIST])
    for key, value in changes.items():
        setattr(profile, key, value)
    return profile


def test_doctor_reads_the_keychain_and_profiles():
    ids = _cli.parse_identities(KEYCHAIN)
    assert [i.valid for i in ids] == [True, True, False, True] and ids[0].team == "TEAM123456"
    line = lambda kind, wanted: _cli.certificate_line(kind, wanted, ids)[0]  # noqa: E731
    assert line(_cli.DISTRIBUTION, "Apple Distribution: Ann Lee")[0] == "ok", "the expired twin doesn't count"
    assert line(_cli.INSTALLER, INST)[0] == "ok", "by SHA-1"
    assert "isn't a Mac App Store certificate" in line(_cli.DISTRIBUTION, "Developer ID Application")[1]
    assert 'installer-sign = "3rd Party Mac Developer Installer: Ann Lee (TEAM123456)"' in line(_cli.INSTALLER, None)[1]
    assert "matches 3 certificates" in line(_cli.DISTRIBUTION, "Ann Lee")[1]
    others = [i for i in ids if i.name.startswith("Developer ID")]
    made = _cli.certificate_line(_cli.DISTRIBUTION, None, others)[0][1]
    assert "Manage Certificates ▸ + ▸ Apple Distribution" in made and "the Developer ID Application one you have" in made
    import hashlib
    data = {"Name": "N", "Platform": ["OSX"], "DeveloperCertificates": [b"hello"], "ProvisionedDevices": ["X"],
            "Entitlements": {"com.apple.application-identifier": "TEAM123456.com.ann.todo"}}
    profile = _cli.profile_from_plist(data)
    assert profile.kind == "development" and profile.team == "TEAM123456"
    assert profile.certificates == [hashlib.sha1(b"hello").hexdigest().upper()]


def test_doctor_names_what_the_app_store_needs_and_how_to_set_it_up(tmp_path):
    cli("new", "Todo", cwd=tmp_path)
    app = tmp_path / "todo"
    report = cli("doctor", "--app-store", cwd=app)
    assert report.returncode == 1 and "things to fix before `ferrokit bundle --app-store`" in report.stderr
    for expected in ["✗ the App Sandbox is off", "✗ no category", "✗ the bundle id com.example.todo is the template's",
                     "✓ version", "`provisioning-profile` isn't set: register the bundle id com.example.todo"]:
        assert expected in report.stdout, expected
    # Set up, with a keychain and a profile that fit: nothing to fix.
    config = app / "pyproject.toml"
    (app / "icon.png").write_bytes(b"")
    config.write_text(config.read_text().replace("com.example.todo", "com.ann.todo").replace(
        'min-macos = "15.0"', 'min-macos = "15.0"\nsandbox = true\ncategory = "public.app-category.productivity"\n'
        'icon = "icon.png"\napp-store-sign = "Apple Distribution: Ann"\ninstaller-sign = "Installer: Ann"\n'
        'provisioning-profile = "Todo.provisionprofile"'))
    project = _cli.Project(app)
    found = _cli.Found(_cli.parse_identities(KEYCHAIN), _store_profile(), icon_width=1024, transporter=True)
    sections = _cli.doctor_report(project, found)
    fixes = [text for _, lines in sections for mark, text in lines if mark == "fix"]
    assert fixes == [], fixes
    assert '✓ it lets "Apple Distribution: Ann Lee (TEAM123456)" sign' in _cli.report_text("T", sections)
    # An expired development profile without the certificate, a small icon.
    found.profile = _store_profile(kind="development", certificates=[], expires=found.now.replace(year=2020))
    found.icon_width = 512
    fixes = "\n".join(text for _, lines in _cli.doctor_report(project, found) for mark, text in lines if mark == "fix")
    for expected in ["expired on 2020", "a development profile", "doesn't list the certificate", "512 pixels wide"]:
        assert expected in fixes, expected

@pytest.mark.skipif(not os.environ.get("FERROKIT_WHEEL"), reason="FERROKIT_WHEEL: a ferrokit wheel to bundle")
def test_bundle_makes_a_signed_trimmed_app_that_checks_itself(tmp_path):
    pytest.importorskip("briefcase")
    cli("new", "Todo", cwd=tmp_path)
    app = tmp_path / "todo"
    config = app / "pyproject.toml"
    config.write_text(config.read_text().replace('module = "todo"', 'module = "todo"\nlanguages = ["de"]'))
    made = cli("bundle", cwd=app)
    assert made.returncode == 0, made.stdout + made.stderr
    bundle = app / "dist/Todo.app"
    assert subprocess.run(["codesign", "--verify", "--deep", "--strict", str(bundle)]).returncode == 0
    assert (bundle / "Contents/Resources/de.lproj/InfoPlist.strings").exists()
    assert (bundle / "Contents/Resources/en.lproj").is_dir()
    assert not list(bundle.glob("Contents/Frameworks/Python.framework/Versions/*/lib/python3.*/test"))
    framework = bundle / "Contents/Frameworks/Python.framework/Versions"
    assert not list(framework.glob("*/Resources/Python.app")) and not list(framework.glob("*/bin/python3*"))
    checked = cli("check", "--bundled", cwd=app)
    assert checked.returncode == 0 and "[check] done, 0 failed" in checked.stderr


def test_url_schemes_reach_info_plist(tmp_path):
    cli("new", "Links", "--id", "dev.example.links", cwd=tmp_path)
    app = tmp_path / "links"
    config = app / "pyproject.toml"
    config.write_text(config.read_text().replace('module = "links"', 'module = "links"\nurl-schemes = ["links", "links-beta"]'))
    wheel = tmp_path / "ferrokit.whl"
    wheel.write_bytes(b"")
    folder = _cli.briefcase_project(_cli.Project(app), str(wheel))
    info = tomllib.loads((folder / "pyproject.toml").read_text())["tool"]["briefcase"]["app"]["links"]["macOS"]["info"]
    assert info["CFBundleURLTypes"] == [{"CFBundleURLName": "dev.example.links",
                                         "CFBundleURLSchemes": ["links", "links-beta"]}]
    config.write_text(config.read_text().replace('"links-beta"', '"links://"'))
    assert "isn't a URL scheme" in cli("check", cwd=app).stderr


LINK_APP = '''import os

import ferrokit as fk
from ferrokit import testing

LINK = "ferrokit-py-e2e-check://open/item%203?from=check"


def got(url: str) -> None:
    testing.check("open-url", url == LINK, f"the app got {url!r} from macOS")
    testing.finish()


def launch() -> None:
    if os.environ.get("CHECK") == "all" and not fk.open_url(LINK):
        testing.check("open-url", False, "macOS has no app for the scheme")
        testing.finish()


def main() -> None:
    app = fk.App("Links").window(fk.Window("Links", view=fk.text("Waiting for a link"))).on_open_url(got)
    app.run(on_launch=launch)
'''


@pytest.mark.skipif(not os.environ.get("FERROKIT_WHEEL"), reason="FERROKIT_WHEEL: a ferrokit wheel to bundle")
def test_a_bundled_app_gets_links_in_its_scheme_from_macos():
    # As check-ferrokit's url-scheme check: the bundled app opens a link in
    # its own scheme, and macOS hands it back to App.on_open_url. A copy
    # macOS starts instead also quits after the link. Not in a temporary
    # folder: macOS sends links to no app there.
    pytest.importorskip("briefcase")
    folder = Path(__file__).resolve().parents[3] / "target" / "py-links-e2e"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    cli("new", "Links", cwd=folder)
    app = folder / "links"
    config = app / "pyproject.toml"
    config.write_text(config.read_text().replace('module = "links"', 'module = "links"\nurl-schemes = ["ferrokit-py-e2e-check"]'))
    (app / "src/links/app.py").write_text(LINK_APP)
    made = cli("bundle", cwd=app)
    assert made.returncode == 0, made.stdout + made.stderr
    plist = app / "dist/Links.app/Contents/Info.plist"
    scheme = subprocess.run(["plutil", "-extract", "CFBundleURLTypes.0.CFBundleURLSchemes.0", "raw", str(plist)],
                            capture_output=True, text=True).stdout.strip()
    assert scheme == "ferrokit-py-e2e-check"
    checked = cli("check", "--bundled", cwd=app)
    assert checked.returncode == 0 and "open-url PASS" in checked.stderr, checked.stdout + checked.stderr


@pytest.mark.skipif("universal2" not in os.environ.get("FERROKIT_WHEEL", ""),
                    reason="FERROKIT_WHEEL: a universal2 ferrokit wheel (the App Store takes universal apps)")
def test_an_app_store_dry_run_is_universal_sandboxed_and_checks_itself(tmp_path):
    pytest.importorskip("briefcase")
    cli("new", "Todo", "--id", "dev.ferrokit.store-dry-run", cwd=tmp_path)
    app = tmp_path / "todo"
    config = app / "pyproject.toml"
    config.write_text(config.read_text().replace(
        'min-macos = "15.0"', 'min-macos = "15.0"\nsandbox = true\ncategory = "public.app-category.productivity"'))
    made = cli("bundle", "--app-store", "--dry-run", "--build", "7", cwd=app)
    assert made.returncode == 0, made.stdout + made.stderr
    bundle = app / "dist/Todo.app"
    archs = subprocess.run(["lipo", "-archs", str(bundle / "Contents/MacOS/Todo")], capture_output=True, text=True)
    assert sorted(archs.stdout.split()) == ["arm64", "x86_64"]
    entitlements = subprocess.run(["codesign", "-d", "--entitlements", "-", str(bundle)], capture_output=True,
                                  text=True).stdout
    assert "com.apple.security.app-sandbox" in entitlements
    # No nested app: App Store Connect keeps a build out of TestFlight when
    # one carries the app's application identifier without a profile (90885).
    assert not list(bundle.glob("Contents/**/*.app")), list(bundle.glob("Contents/**/*.app"))
    nested = [f.name for f in bundle.rglob("*") if f.is_file() and not f.is_symlink() and os.access(f, os.X_OK)
              and "MacOS" not in f.parts and "Mach-O" in (kind := subprocess.run(
                  ["file", "-b", str(f)], capture_output=True, text=True).stdout) and "executable" in kind]
    assert nested == [], f"only the app's own executable: {nested}"
    version = subprocess.run(["plutil", "-extract", "CFBundleVersion", "raw", "-o", "-",
                              str(bundle / "Contents/Info.plist")], capture_output=True, text=True).stdout.strip()
    assert version == "7" and (app / "dist/Todo.pkg").exists()
    checked = cli("check", "--bundled", cwd=app)
    assert checked.returncode == 0 and "[check] done, 0 failed" in checked.stderr, checked.stderr


def test_bundling_without_a_wheel_uses_the_installed_ferrokit(tmp_path, monkeypatch):
    """From PyPI: that release. From a wheel file: that file. From a source
    tree: a wheel must be given."""
    import importlib.metadata as md
    import json

    wheel = tmp_path / "ferrokit-0.1.0a1-cp311-abi3-macosx_15_0_arm64.whl"
    wheel.write_bytes(b"")

    class Dist:
        def __init__(self, origin):
            self.version, self.origin = "0.1.0a1", origin

        def read_text(self, name):
            return json.dumps(self.origin) if name == "direct_url.json" and self.origin is not None else None

    project = type("P", (), {"settings": {}, "root": tmp_path, "project": {"dependencies": ["ferrokit>=0.1.0a1", "rich"]}})
    monkeypatch.delenv("FERROKIT_WHEEL", raising=False)
    for origin, expected in [(None, "ferrokit==0.1.0a1"),
                             ({"url": wheel.as_uri(), "archive_info": {}}, str(wheel))]:
        monkeypatch.setattr(md, "distribution", lambda name, d=Dist(origin): d)
        assert _cli._requires(project, None) == [expected, "rich"]
    monkeypatch.setattr(md, "distribution", lambda name: Dist({"url": tmp_path.as_uri(), "dir_info": {"editable": True}}))
    with pytest.raises(_cli.Fail, match="wasn't installed from PyPI"):
        _cli._requires(project, None)
    monkeypatch.setattr(md, "distribution", lambda name: Dist({"url": wheel.as_uri(), "archive_info": {}}))
    with pytest.raises(_cli.Fail, match="universal2"):
        _cli._requires(project, None, universal=True)
