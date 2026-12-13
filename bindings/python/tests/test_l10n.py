"""Translations, the user's locale, and appearance changes. Each test is an
app of its own: the language and the tables are per process."""
import tomllib

from harness import run_app

from ferrokit import _cli

DE = r'''
"Notes" = "Notizen";
"Open “{file}” in {app}" = "„{file}“ in {app} öffnen";
"{n} notes#one" = "{n} Notiz";
"{n} notes" = "{n} Notizen";
'''


def test_t_translates_fills_placeholders_and_counts():
    r = run_app(f'''
fk.App("Check").translations({{"de": {DE!r}}})
fk.set_language("de")
title = fk.t("Notes")
view = fk.text(title)
''', '''
done(title=title, lang=fk.language(), filled=fk.t("Open “{file}” in {app}", file="a.txt", app="Notes"),
     missing=fk.t("Not in the table"), one=fk.t_plural(1, "{n} note", "{n} notes"),
     many=fk.t_plural(1200, "{n} note", "{n} notes"), cat=fk.plural_category("ru", 3),
     back=(fk.set_language("en"), fk.t("Notes"), fk.language())[1:], rtl=fk.right_to_left())
''')
    assert r["rtl"] is False  # English and German lay out left to right
    assert r["failures"] == []
    assert r["title"] == "Notizen" and r["lang"] == "de"
    assert r["filled"] == "„a.txt“ in Notes öffnen"
    assert r["missing"] == "Not in the table"
    assert r["one"] == "1 Notiz"
    assert r["many"].endswith(" Notizen") and r["many"][:-8].replace(",", "").replace(".", "").replace(" ", "") \
        .replace("\xa0", "") == "1200"
    assert r["cat"] == "few"
    assert r["back"] == ["Notes", "en"]


def test_translations_from_a_folder_and_the_framework_menus_follow(tmp_path):
    (tmp_path / "de.strings").write_text(DE)
    (tmp_path / "fr.strings").write_text('"Notes" = "Notes (fr)";\n')
    r = run_app(f'''
fk.App("Check").translations({str(tmp_path)!r})
fk.set_language("fr")
view = fk.text(fk.t("Notes"))
''', '''
done(fr=fk.t("Notes"), menus=testing.menu_titles())
''')
    assert r["failures"] == []
    assert r["fr"] == "Notes (fr)"
    assert "Fenêtre" in r["menus"], r["menus"]


def test_numbers_and_days_in_the_users_locale():
    r = run_app('''
view = fk.text("x")
''', '''
day = fk.local_day(86400 * 20000 + 43200)
done(de=fk.format_number(1234.5, 1, "de_DE"), us=fk.format_number(1234.5, 1, "en_US"),
     day=day, start=fk.local_day(fk.local_day_start(day)), weekday=fk.weekday(day), today=fk.today(),
     year=fk.format_date(86400 * 200, "y"), parsed=fk.parse_strings('"a" = "b"; // note'))
''')
    assert r["failures"] == []
    assert r["de"] == "1.234,5" and r["us"] == "1,234.5"
    assert r["day"] == 20000 and r["start"] == 20000
    assert r["weekday"] == 4  # day 20000 is 4 October 2024, a Friday; 0 is Monday
    assert r["today"] > 20000 and r["year"] == "1970"
    assert r["parsed"] == {"a": "b"}


def test_appearance_changes_reach_the_app():
    r = run_app('''
heard = []
view = fk.text("x")
''', '''
fk.set_appearance("dark")
def back(ok):
    dark = fk.is_dark()
    fk.set_appearance("light")
    testing.wait_until(5000, lambda: len(heard) >= 2, lambda _: done(heard=heard, dark=dark))
testing.wait_until(5000, lambda: len(heard) >= 1, back)
''', app_setup='''
app.on_appearance_change(lambda: heard.append(fk.is_dark()))
''')
    assert r["failures"] == []
    assert r["dark"] is True
    assert r["heard"][:2] == [True, False]


def test_languages_reach_info_plist(tmp_path):
    from test_cli import cli
    cli("new", "Words", "--id", "dev.example.words", cwd=tmp_path)
    app = tmp_path / "words"
    config = app / "pyproject.toml"
    config.write_text(config.read_text().replace('module = "words"', 'module = "words"\nlanguages = ["de", "pt-BR", "en"]'))
    wheel = tmp_path / "ferrokit.whl"
    wheel.write_bytes(b"")
    folder = _cli.briefcase_project(_cli.Project(app), str(wheel))
    info = tomllib.loads((folder / "pyproject.toml").read_text())["tool"]["briefcase"]["app"]["words"]["macOS"]["info"]
    assert info["CFBundleLocalizations"] == ["en", "de", "pt-BR"]
    built = tmp_path / "Words.app"
    _cli.add_languages(built, _cli.Project(app).languages)
    assert sorted(p.name for p in (built / "Contents/Resources").iterdir()) == ["de.lproj", "en.lproj", "pt-BR.lproj"]
    config.write_text(config.read_text().replace('"pt-BR"', '"pt BR"'))
    assert "isn't a language code" in cli("check", cwd=app).stderr
