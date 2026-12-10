"""Updates through Sparkle, end to end (Py7), as cargo ferrokit's check
does: version 1.0.0 is installed, 1.1.0 goes in a feed served on this Mac;
an update signed with the wrong key is refused, the right one installs when
the app quits. Needs a ferrokit wheel (FERROKIT_WHEEL), Briefcase, and
Sparkle (FERROKIT_SPARKLE, or unpacked in RustKit's target/sparkle-*)."""
import base64
import os
import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path

import pytest

from ferrokit import updates

ROOT = Path(__file__).resolve().parents[3]


def sparkle() -> Path | None:
    given = os.environ.get("FERROKIT_SPARKLE")
    found = [Path(given)] if given else sorted(ROOT.glob("target/sparkle-*"))
    return next((d for d in reversed(found) if (d / "Sparkle.framework").is_dir()), None)


APP = '''import os

import ferrokit as fk
from ferrokit import testing, updates


def say(*parts: object) -> None:
    # Straight to stderr: in a Briefcase bundle, print() goes to the system log.
    os.write(2, (" ".join(map(str, parts)) + "\\n").encode())


def launch() -> None:
    try:
        menu = testing.menu_titles("Update Test")
    except LookupError as e:
        menu = [str(e)]
    say("[update] menu", "ok" if "Check for Updates…" in menu else f"missing {menu}")
    say("[update] available", updates.available())

    def heard(event: updates.UpdateEvent) -> None:
        say(f"[update] {event!r}")
        if not isinstance(event, updates.Found):
            fk.quit()
    updates.on_event(heard)
    updates.set_automatic_checks(True)
    updates.set_automatic_downloads(True)
    updates.check_in_background()


app = fk.App("Update Test")
app.window(fk.Window("Update Test", size=(300, 100), view=fk.text("Update Test")))
app.run(on_launch=launch)
'''


def openssl() -> str:
    """An openssl that makes Ed25519 keys: OPENSSL, Homebrew's OpenSSL 3 (on
    GitHub's Mac runners), else the PATH's (macOS's own LibreSSL can't)."""
    for candidate in (os.environ.get("OPENSSL"), "/opt/homebrew/opt/openssl@3/bin/openssl",
                      "/usr/local/opt/openssl@3/bin/openssl"):
        if candidate and Path(candidate).exists():
            return candidate
    return "openssl"


def keys(folder: Path) -> tuple[str, dict[str, Path]]:
    """An Ed25519 key pair and a wrong one: the good public key, and each
    private key in the file format generate_appcast takes."""
    files = {}
    public = ""
    for name in ("good", "bad"):
        pem = folder / f"{name}.pem"
        if subprocess.run([openssl(), "genpkey", "-algorithm", "ed25519", "-out", str(pem)],
                          capture_output=True).returncode != 0:
            pytest.skip("this openssl can't make Ed25519 keys")
        der = subprocess.run([openssl(), "pkey", "-in", str(pem), "-outform", "DER"], capture_output=True).stdout
        files[name] = folder / f"{name}.txt"
        files[name].write_text(base64.b64encode(der[-32:]).decode())
        if name == "good":
            pub = subprocess.run([openssl(), "pkey", "-in", str(pem), "-pubout", "-outform", "DER"],
                                 capture_output=True).stdout
            public = base64.b64encode(pub[-32:]).decode()
    return public, files


def test_without_sparkle_updates_do_nothing():
    assert not updates.available() and not updates.can_check() and updates.last_check() is None


@pytest.mark.skipif(not os.environ.get("FERROKIT_WHEEL"), reason="FERROKIT_WHEEL: a ferrokit wheel to bundle")
@pytest.mark.skipif(sparkle() is None, reason="no Sparkle (FERROKIT_SPARKLE, or target/sparkle-<version>)")
@pytest.mark.parametrize("sandboxed", [False, True], ids=["plain", "sandboxed"])
def test_an_update_installs_and_a_wrongly_signed_one_is_refused(tmp_path, sandboxed, request):
    """Sandboxed, Sparkle installs (and downloads, without network access)
    through its XPC services."""
    pytest.importorskip("briefcase")
    app_id = "dev.ferrokit.python-update-test" + ("-sandboxed" if sandboxed else "")
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    # The feed's server starts first: a fresh Python on a CI runner can take
    # more than 15 seconds to listen, and the bundling below takes minutes.
    feed = tmp_path / "feed"
    feed.mkdir()
    server = subprocess.Popen([sys.executable, "-I", "-m", "http.server", str(port), "--bind", "127.0.0.1",
                               "--directory", str(feed)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    request.addfinalizer(server.terminate)
    (tmp_path / "keys").mkdir()
    public, private = keys(tmp_path / "keys")

    def cli(*args: str) -> None:
        done = subprocess.run([sys.executable, "-m", "ferrokit", *args], cwd=app, capture_output=True, text=True,
                              timeout=600)
        assert done.returncode == 0, done.stdout + done.stderr

    subprocess.run([sys.executable, "-m", "ferrokit", "new", "Update Test", "--id", app_id], cwd=tmp_path, check=True,
                   capture_output=True)
    app = tmp_path / "update-test"
    (app / "src/update_test/app.py").write_text(APP)
    (app / "src/update_test/__main__.py").write_text("from . import app  # noqa: F401\n")
    config = app / "pyproject.toml"
    if sandboxed:
        config.write_text(config.read_text().replace('min-macos = "15.0"', 'min-macos = "15.0"\nsandbox = true'))
    config.write_text(config.read_text().replace('version = "0.1.0"', 'version = "1.0.0"') +
                      f'\n[tool.ferrokit.updates]\nfeed = "http://127.0.0.1:{port}/appcast.xml"\n'
                      f'public-key = "{public}"\nsparkle = "{sparkle()}"\n')
    cli("bundle")
    installed = tmp_path / "installed" / "Update Test.app"
    subprocess.check_call(["ditto", str(app / "dist/Update Test.app"), str(installed)])
    assert updates_in(installed) == ("1.0.0", True)
    config.write_text(config.read_text().replace('version = "1.0.0"', 'version = "1.1.0"'))
    cli("bundle")
    cli("appcast", "--key-file", str(private["bad"]), "--out", str(tmp_path / "bad"))
    cli("appcast", "--key-file", str(private["good"]), "--out", str(tmp_path / "good"))

    try:
        # Listening, not just started.
        deadline = time.monotonic() + 60
        while True:
            try:
                socket.create_connection(("127.0.0.1", port), timeout=1).close()
                break
            except OSError:
                assert server.poll() is None and time.monotonic() < deadline, "the feed's server didn't start"
                time.sleep(0.2)
        bad_log, after_bad = run_installed(installed, tmp_path / "bad", feed, wait=8)
        good_log, after_good = run_installed(installed, tmp_path / "good", feed, wait=30)
        good_log += f"\n(the feed's server: {'running' if server.poll() is None else f'exited {server.poll()}'})"
    finally:
        subprocess.run(["defaults", "delete", app_id], capture_output=True)
        for cache in ("Library/Caches", "Library/HTTPStorages"):
            shutil.rmtree(Path.home() / cache / app_id, ignore_errors=True)
    assert "[update] menu ok" in good_log and "[update] available True" in good_log, good_log
    assert after_bad == "1.0.0" and "[update] Failed(" in bad_log, bad_log
    assert after_good == "1.1.0" and "[update] ReadyOnQuit(version='1.1.0')" in good_log, good_log
    assert subprocess.run(["codesign", "--verify", "--strict", "--deep", str(installed)]).returncode == 0
    sandbox = subprocess.run(["codesign", "-d", "--entitlements", "-", str(installed)], capture_output=True,
                             text=True).stdout
    assert ("com.apple.security.app-sandbox" in sandbox) == sandboxed
    # (The sandboxed run's container stays: macOS protects it; later runs reuse it.)


def updates_in(app: Path) -> tuple[str, bool]:
    plist = app / "Contents/Info.plist"
    version = subprocess.run(["plutil", "-extract", "CFBundleShortVersionString", "raw", "-o", "-", str(plist)],
                             capture_output=True, text=True).stdout.strip()
    return version, (app / "Contents/Frameworks/Sparkle.framework").is_dir()


def run_installed(installed: Path, files: Path, feed: Path, wait: float) -> tuple[str, str]:
    """One run of the installed app against the feed in `files`: its log,
    and its version once it's 1.1.0 or after `wait` seconds (Sparkle
    installs in a second or two after the app quits)."""
    shutil.copytree(files, feed, dirs_exist_ok=True)
    proc = subprocess.Popen([str(installed / "Contents/MacOS/Update Test")], stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, text=True)
    try:
        log, _ = proc.communicate(timeout=60)
    except subprocess.TimeoutExpired:
        proc.kill()
        log, _ = proc.communicate()
    end = time.monotonic() + wait
    while time.monotonic() < end and updates_in(installed)[0] != "1.1.0":
        time.sleep(1)
    return log, updates_in(installed)[0]
