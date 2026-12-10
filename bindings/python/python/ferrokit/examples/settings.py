"""A settings form in Python: the port of Ferrokit's `settings` example.

    python -m ferrokit.examples.settings           # the app
    CHECK=all python -m ferrokit.examples.settings # its self-checks, then quits

Every control is a real AppKit one (fields, a pop-up, a switch, a slider, a
stepper, a progress bar), laid out in the classic two-column settings form.
"""
import os
import time
from typing import Literal

import ferrokit as fk
from ferrokit import testing as t

name = fk.Signal("Ada Lovelace")
email = fk.Signal("ada@example.com")
password = fk.Signal("")
Theme = Literal["system", "light", "dark"]
theme: fk.Signal[Theme] = fk.Signal("system")
THEMES: dict[str, Theme] = {"System": "system", "Light": "light", "Dark": "dark"}
notify = fk.Signal(True)
sounds = fk.Signal(False)
volume = fk.Signal(0.6)
keep_days = fk.Signal(30.0)
syncing = fk.Signal(False)
status = fk.Signal("Not synced yet")


def email_ok() -> bool:
    user, at, host = email.get().partition("@")
    return bool(at) and bool(user) and "." in host


def sync() -> None:
    syncing.set(True)
    status.set("Syncing…")

    def done(_):
        syncing.set(False)
        status.set("Synced 7 settings")

    fk.spawn(lambda: time.sleep(0.3), done)


account = fk.section("Account", [
    fk.form_row("Name", fk.text_field(name, "Full name")),
    fk.form_row("Email", fk.text_field(email, "name@example.com")),
    fk.form_row("Password", fk.secure_field(password, "Required")),
    fk.form_content(fk.text(lambda: "" if email_ok() else "Enter a valid email address.")),
])

appearance = fk.section("Appearance", [
    fk.form_row("Theme", fk.picker(theme, THEMES).accessibility_label("Theme")),
])

notifications = fk.section("Notifications", [
    fk.form_content(fk.toggle("Show notifications", notify)),
    fk.form_content(fk.checkbox("Play sounds", sounds)),
    fk.form_row("Volume", fk.hstack(fk.image("speaker.fill"), fk.slider(volume, 0.0, 1.0))),
    fk.form_row("Keep for", fk.hstack(fk.stepper(keep_days, 1, 365), fk.text(lambda: f"{keep_days.get():.0f} days")),
                help="Older notifications are deleted."),
])

view = fk.vstack(
    fk.form([account, appearance, notifications], style="columns"),
    fk.watch(lambda: fk.set_appearance(theme.get())),
    fk.divider(),
    fk.hstack(
        fk.button("Sync Now", sync, disabled=syncing.get),
        fk.progress(lambda: None if syncing.get() else 1.0),
        fk.text(status.get),
    ),
    fk.spacer(),
    fk.hstack(fk.spacer(), fk.button("Save", lambda: None, default=True,
                                     disabled=lambda: not (email_ok() and name.get()))),
).padding(20)


# ---- self-checks (CHECK=all) ----

def checks() -> None:
    w = fk.windows()[0]
    w.bring_to_front()

    # Form layout: labels right-aligned in one column, fields after it.
    labels = [t.frame(n) for n in ("Name:", "Email:", "Password:")]
    rights = [x + width for x, _, width, _ in labels]
    fields = [t.frame(n) for n in ("Name", "Email", "Password")]
    t.check("form-layout",
            max(rights) - min(rights) < 0.5 and len({f[0] for f in fields}) == 1 and fields[0][0] > max(rights),
            f"label right edges {rights}; fields start at x {fields[0][0]:.0f}")

    # Validation: a bad email shows the hint and disables Save.
    ok_before = t.is_enabled("Save")
    t.edit("Email", "ada@")
    hint = "Enter a valid email address." in t.labels()
    disabled = not t.is_enabled("Save")
    t.edit("Email", "ada@example.org")
    t.check("validation",
            ok_before and hint and disabled and t.is_enabled("Save") and "Enter a valid email address." not in t.labels(),
            f"Save enabled {ok_before} → {not disabled} (bad email, hint {hint}) → {t.is_enabled('Save')}; email {email.get()!r}")

    # Tab: Name → Email → Password.
    t.focus("Name")
    t.tab()
    at_email = t.focused()
    t.tab()
    at_password = t.focused()
    t.check("tab-order", at_email == "Email" and at_password == "Password", f"Name → {at_email} → {at_password}")

    # ⌘A in the name field, through the menu bar.
    t.focus("Name")
    took = t.shortcut("a")
    sel = t.selection()
    t.check("select-all", took and sel == (0, len(name.get())), f"took {took}; selection {sel}")

    # Accessibility: every control is in the tree with its role.
    tree = t.ax_elements()
    has = lambda role, subrole="", nm="": any(  # noqa: E731
        e["role"] == role and (not subrole or e["subrole"] == subrole) and (not nm or e["name"] == nm) for e in tree)
    wanted = [("AXTextField", ""), ("AXTextField", "AXSecureTextField"), ("AXPopUpButton", ""), ("AXCheckBox", ""),
              ("AXSlider", ""), ("AXIncrementor", ""), ("AXButton", ""), ("AXProgressIndicator", "")]
    missing = [r for r in wanted if not has(*r)]
    t.check("accessibility-tree",
            not missing and any(e["subrole"] == "AXSwitch" for e in tree) and has("AXSlider", "", "Volume"),
            f"{len(tree)} elements; missing {missing}")
    problems = t.ax_audit()
    t.check("accessibility-audit", not problems, f"controls VoiceOver can't name: {problems}")

    # Sync: background work; the button is disabled while it runs.
    t.press("Sync Now")
    busy = syncing.get() and not t.is_enabled("Sync Now")

    def synced(ok: bool) -> None:
        t.check("sync", ok and busy and "Synced 7 settings" in t.labels() and t.is_enabled("Sync Now"),
                f"busy while running: {busy}; status {status.get()!r}")
        # AppKit animates the bar out of indeterminate mode (about 2 s) before
        # every view takes a new appearance; then count, as the Rust app does.
        fk.spawn(lambda: time.sleep(2.5), lambda _: fk.later(themes))

    t.wait_until(5000, lambda: not syncing.get(), synced)


def themes() -> None:
    # Theme picker → app appearance → every native view. A view can take its
    # new appearance a pass later (a bar still animating, say), so each count
    # waits up to 3 s for every view to follow.
    snap = os.environ.get("SNAP")
    theme.set("light")
    t.wait_until(3000, lambda: t.dark_views()[0] == 0, lambda _: light_done(snap))


def light_done(snap: str | None) -> None:
    if snap:
        t.snapshot(f"{snap}/light")
    light, _ = t.dark_views()
    theme.set("dark")

    def dark_done(_: bool) -> None:
        if snap:
            t.snapshot(f"{snap}/dark")
        dark, total = t.dark_views()
        still_light = t.light_views()
        theme.set("system")
        t.check("theme-picker", light == 0 and dark == total,
                f"Light: {light} of {total} views dark; Dark: {dark} of {total}"
                + (f"; still light: {sorted(set(still_light))}" if still_light else ""))
        finish()

    t.wait_until(3000, lambda: not t.light_views(), dark_done)


def finish() -> None:
    failures = t.failures()
    t.check("no-failures", not failures, f"{failures}")
    t.finish()


app = fk.App("Settings")
app.window(fk.Window("Settings", size=(460, 560), view=view))
app.run(on_launch=checks if os.environ.get("CHECK") == "all" else None)
