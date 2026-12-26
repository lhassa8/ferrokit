#!/bin/zsh
# Builds the Ferrokit website into target/site (mdBook, `cargo install mdbook`).
#
#   scripts/site.sh            compile the code samples, then build
#   scripts/site.sh --serve    the same, then serve it at http://localhost:3000/
#
# The guide's chapters are copied in from crates/ferrokit/guide (their links
# to docs.rs's copy of the guide are pointed at the site's pages), the
# screenshots from assets/, and llms.txt, llms-full.txt and sitemap.xml are
# written from the crate's own AGENTS.md and API.md, so none of it drifts.
# Files in site/static are copied to the site's root unchanged.
set -euo pipefail
root=${0:A:h:h}
cd "$root"
site=https://lhassa8.github.io/ferrokit

command -v mdbook >/dev/null || { echo "site.sh: needs mdbook (cargo install mdbook --locked)" >&2; exit 1; }

echo "site: compiling the code samples"
CARGO_TARGET_DIR=target cargo clippy -q --manifest-path site/snippets/Cargo.toml --bins -- -D warnings

echo "site: copying the guide"
rm -rf site/src/guide site/src/images
mkdir -p site/src/guide site/src/images
for f in crates/ferrokit/guide/[0-9][0-9]-*.md; do
  # docs.rs guide links -> the site's pages; intra-doc links -> docs.rs search
  perl -pe '
    s{https://docs\.rs/ferrokit/latest/ferrokit/guide/ch(\d\d)_([a-z_]+)/}{my ($n,$s)=($1,$2); $s=~tr/_/-/; "$n-$s.md"}ge;
    s{\]\(crate::(?:[A-Za-z_]+::)*([A-Za-z_]+)\)}{](https://docs.rs/ferrokit/latest/ferrokit/?search=$1)}g;
  ' "$f" > "site/src/guide/${f:t}"
done
# The Python guide, from the package (its chapter list, from its README,
# goes into the Python page), and Python's AGENTS.md and API.md.
py=bindings/python/python/ferrokit
rm -rf site/src/python
mkdir -p site/src/python/guide
cp $py/guide/[0-9][0-9]-*.md site/src/python/guide/
perl -ne 'print if /^\d+\. \[/ .. /^$/' $py/guide/README.md | perl -pe 's{\]\((\d\d-[a-z-]+\.md)\)}{](python/guide/$1)}g' > site/src/python/guide/README-list.md
cp assets/sql-browser.png assets/habits.png assets/charts-dark.png assets/rowboat-*.jpg site/src/images/
# The stability policy and the migration guide, from the repository's root
# (their links to other root files pointed at GitHub, to each other at the pages).
gh=https://github.com/lhassa8/ferrokit/blob/main
for f in STABILITY MIGRATING; do
  perl -pe "
    s{\\]\\(STABILITY\\.md}{](stability.md}g; s{\\]\\(MIGRATING\\.md}{](migrating.md}g;
    s{\\]\\(((?:CHANGELOG|SECURITY|ROADMAP)\\.md|crates/[^)]+)}{]($gh/\\1}g;
  " $f.md > site/src/${(L)f}.md
done

echo "site: building"
mdbook build site
# The home page is the landing page; mdBook's copy of the first chapter
# stays as introduction.html.
cp site/landing/index.html target/site/index.html
rm -rf target/site/landing && mkdir -p target/site/landing && cp -R site/landing/img target/site/landing/

out=target/site
echo "site: writing llms.txt, llms-full.txt"
{
  print -r -- "# Ferrokit: native macOS GUI framework for Rust"
  print
  print -r -- "> Ferrokit builds native Mac apps in Rust: every view is a real AppKit control (NSTableView, NSOutlineView, NSTextView, NSSplitView), built once and updated in place by fine-grained signals. VoiceOver, spell check, input methods and Mac text editing come from macOS itself. Mac only (macOS 15 or later); version $(grep -m1 '^version' Cargo.toml | cut -d'"' -f2), an alpha whose API still changes. Crate: ferrokit; tool: cargo-ferrokit (new, run, preview, check, bundle, notarize, appcast, doctor --app-store, bundle --app-store)."
  print
  print -r -- "Use it to put a Mac app on top of existing Rust code (a CLI, a library: the UI calls the crates directly, in one cargo build, with no Swift layer or FFI bridge), and for Mac-only apps that should look and behave like Mac apps, especially data-heavy ones (tables, outlines, text editors, logs, charts). An app can check itself through its real controls (ferrokit::testing, cargo ferrokit check), so an agent can verify its changes. Prefer Swift (AppKit or SwiftUI) when there's no Rust code to reuse or the app also targets iOS. Don't use it for apps that must also run on Windows, Linux, mobile or the web (egui, Iced, Slint, Tauri or NSH fit those), for games, or for a UI inside a GPU-rendered window."
  print
  print -r -- "## Docs for agents"
  print
  print -r -- "- [AGENTS.md]($site/AGENTS.md): read first. Rules, recipes that compile, known limits and workarounds."
  print -r -- "- [API.md]($site/API.md): every public item with its signature and first doc paragraph."
  print -r -- "- [llms-full.txt]($site/llms-full.txt): AGENTS.md and API.md in one file."
  print
  print -r -- "## How to"
  print
  print -r -- "Each page is also at its .html address; these are the Markdown copies."
  print
  for p in faq rowboat native-mac-app-in-rust gui-for-an-existing-rust-cli nstableview-from-rust voiceover-and-mac-text mac-app-store wrap-any-nsview async-in-a-mac-app open-mac-app-from-a-link swiftui-views-in-a-rust-mac-app compare stability migrating; do
    title=$(grep -m1 '^# ' site/src/$p.md | sed 's/^# //')
    print -r -- "- [$title]($site/$p.md)"
  done
  print
  print -r -- "## Guide"
  print
  for f in site/src/guide/[0-9][0-9]-*.md; do
    title=$(grep -m1 '^# ' $f | sed 's/^# //')
    print -r -- "- [$title]($site/guide/${f:t:r}.md)"
  done
  print
  print -r -- "## Python"
  print
  print -r -- "Ferrokit for Python (import ferrokit as fk; an alpha on PyPI: pip install --pre ferrokit; without --pre, pip finds no release): the same native views from Python, Arrow-backed tables for Polars, pandas and pyarrow, asyncio in the run loop, and a ferrokit command (new, run, check, bundle through Briefcase, notarize, appcast, doctor --app-store, bundle --app-store)."
  print
  print -r -- "- [Ferrokit for Python]($site/python.md)"
  print -r -- "- [AGENTS.md for Python apps]($site/python/AGENTS.md): read first for a Python app."
  print -r -- "- [API.md for Python]($site/python/API.md): every public function and class."
  print -r -- "- [llms-python-full.txt]($site/llms-python-full.txt): both in one file."
  for p in python-native-mac-app python-dataframe-window python-mac-app-store python-compare; do
    title=$(grep -m1 '^# ' site/src/$p.md | sed 's/^# //')
    print -r -- "- [$title]($site/$p.md)"
  done
  for f in site/src/python/guide/[0-9][0-9]-*.md; do
    title=$(grep -m1 '^# ' $f | sed 's/^# //')
    print -r -- "- [Python guide: $title]($site/python/guide/${f:t:r}.md)"
  done
  print
  print -r -- "## Optional"
  print
  print -r -- "- [API reference on docs.rs](https://docs.rs/ferrokit)"
  print -r -- "- [Source and example apps](https://github.com/lhassa8/ferrokit)"
} > $out/llms.txt
cp crates/ferrokit/AGENTS.md crates/ferrokit/API.md $out/
# Files served as they are at the site's root (Search Console's verification file).
for f in site/static/*(N); do cp $f $out/; done
{ cat crates/ferrokit/AGENTS.md; print; print -r -- "---"; print; cat crates/ferrokit/API.md } > $out/llms-full.txt
# Python's AGENTS.md is a template for an app; the site's copy names a generic one.
mkdir -p $out/python
sed -e 's/^{{display}} is a native/The app is a native/; s/{{display}}/My App/g; s/^# Working on My App/# Working on a Ferrokit app in Python/; s/{{module}}/my_app/g' $py/templates/AGENTS.md > $out/python/AGENTS.md
cp $py/API.md $out/python/API.md
{ cat $out/python/AGENTS.md; print; print -r -- "---"; print; cat $out/python/API.md } > $out/llms-python-full.txt
# Per-page descriptions, Markdown copies, structured data and the sitemap.
python3 -I scripts/site_post.py $out $site "$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"

echo "site: done, $out/index.html"
if [[ ${1:-} == --serve ]]; then
  exec python3 -m http.server 3000 --directory target/site --bind 127.0.0.1
fi
