# Shipping a Python app to the Mac App Store

<!-- description: How to package a Python Mac app for the Mac App Store with Ferrokit: the App Sandbox, the certificates and provisioning profile, ferrokit doctor --app-store, and ferrokit bundle --app-store, which makes a universal, sandboxed, signed .pkg. No Python app has passed App Review with it yet. -->

The Mac App Store takes an installer package (`.pkg`) of a **sandboxed** app, signed with your App Store certificates and carrying a provisioning profile. `ferrokit bundle --app-store` makes that package from a Ferrokit app's `pyproject.toml`: a universal app (Apple silicon and Intel) with Python inside, in the App Sandbox, signed, in a signed `.pkg` for Transporter.

**Be aware:** no Python app made with Ferrokit has passed App Review yet. The package has been built and checked as a dry run (signed ad hoc, with the app's self-checks run inside the sandbox), but Apple's review is the real test, and this page will say when one has been through it. Ferrokit's Rust side has shipped an app through review; the Python path builds the same kind of package, with Python in it.

Ferrokit for Python is an alpha (`pip install --pre ferrokit`), for macOS 15 or later and Python 3.11 or later.

## What you need from Apple

From your Apple Developer account:

- an **Apple Distribution** certificate (signs the app) and a **Mac Installer Distribution** certificate (signs the package; Keychain Access shows it as "3rd Party Mac Developer Installer"), both in your keychain;
- a **Mac App Store provisioning profile** for the app's bundle id (developer.apple.com ▸ Profiles), saved next to `pyproject.toml`;
- the app in **App Store Connect**, with the same bundle id.

## The settings

In the app's `pyproject.toml` (`ferrokit new` writes them, commented out):

```toml
[tool.ferrokit]
name = "My App"
id = "com.example.myapp"
module = "my_app"
min-macos = "15.0"
icon = "icon.png"
sandbox = true
category = "public.app-category.productivity"
app-store-sign = "Apple Distribution: Your Name (TEAMID)"
installer-sign = "3rd Party Mac Developer Installer: Your Name (TEAMID)"
provisioning-profile = "MyApp.provisionprofile"
```

`sandbox = true` puts the app in the App Sandbox: it can read and write the files the user chooses (open and save panels, drops) and its own container, and keep bookmarks to reopen them. Add `network = true` if the app makes outgoing connections.

## Check your setup

```bash
ferrokit doctor --app-store
```

It checks the settings (the sandbox, the category, the bundle id), the two certificates in your keychain and the provisioning profile, and for each missing piece says where to make it. It can't see App Store Connect, so it reminds you of the app's record there and of the build number.

## Run it sandboxed first

```bash
ferrokit bundle --app-store --dry-run
```

```bash
ferrokit check --bundled
```

`--dry-run` builds everything but signs ad hoc, without your identities, so the self-checks can run inside the sandbox before you upload anything. In the sandbox, files outside the app's container are reachable only through what the user chooses, so check that opening, saving and Open Recent still work.

## Build the package

```bash
ferrokit bundle --app-store --build 42
```

It builds a universal app with its provisioning profile, signs it with `app-store-sign` and the sandbox entitlements, and writes `dist/My App.pkg`, signed with `installer-sign`. `--build` is the build number (`CFBundleVersion`): each upload needs a higher one. Upload the package with Apple's Transporter app, then submit the build in App Store Connect.

The app carries Python, so it's bigger than a Swift app: a new Ferrokit app is about 62 MB on disk for Apple silicon alone, and the store's build is universal, so expect more.

## Other ways in

- **Briefcase on its own** (BeeWare's packaging tool, which Ferrokit uses underneath) documents a route through Xcode: build with its "macOS Xcode" format, open the project in Xcode, archive it and send it to App Store Connect from Xcode's Organizer ([Briefcase: publishing for macOS](https://briefcase.beeware.org/en/latest/how-to/publishing/macOS/), checked 2026-12-22). That suits a Toga app, or any app you'd rather sign in Xcode.
- **Outside the store**, with no sandbox and no review: `ferrokit bundle --notarize` (Developer ID signing, notarisation, stapling) and Sparkle updates with `ferrokit appcast`. That path has worked end to end, including an app updating itself. See [Testing and shipping](python/guide/10-testing-and-shipping.md).
