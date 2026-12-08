"""`ferrokit` the command (Py7): new, check, the Briefcase project bundle
writes, and a full bundle when a wheel is at hand (FERROKIT_WHEEL)."""
import os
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


def test_commands_say_what_is_missing(tmp_path):
    assert "no pyproject.toml" in cli("check", cwd=tmp_path).stderr
    assert "starts with a letter" in cli("new", "1st", cwd=tmp_path).stderr
    cli("new", "todo", cwd=tmp_path)
    app = tmp_path / "todo"
    assert "isn't empty" in cli("new", "todo", cwd=tmp_path).stderr
    assert "isn't on PyPI yet" in cli("bundle", cwd=app, env={"FERROKIT_WHEEL": ""}).stderr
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
    todo = config["app"]["todo"]
    assert todo["formal_name"] == "Todo" and todo["requires"] == [str(wheel)]
    assert todo["sources"] == ["src/todo"] and (folder / "src/todo/app.py").exists()
    assert todo["macOS"] == {"universal_build": False, "min_os_version": "15.0",
                             "info": {"CFBundleIdentifier": "dev.example.todo"}}


@pytest.mark.skipif(not os.environ.get("FERROKIT_WHEEL"), reason="FERROKIT_WHEEL: a ferrokit wheel to bundle")
def test_bundle_makes_a_signed_trimmed_app_that_checks_itself(tmp_path):
    pytest.importorskip("briefcase")
    cli("new", "Todo", cwd=tmp_path)
    app = tmp_path / "todo"
    made = cli("bundle", cwd=app)
    assert made.returncode == 0, made.stdout + made.stderr
    bundle = app / "dist/Todo.app"
    assert subprocess.run(["codesign", "--verify", "--deep", "--strict", str(bundle)]).returncode == 0
    assert not list(bundle.glob("Contents/Frameworks/Python.framework/Versions/*/lib/python3.*/test"))
    checked = cli("check", "--bundled", cwd=app)
    assert checked.returncode == 0 and "[check] done, 0 failed" in checked.stderr
