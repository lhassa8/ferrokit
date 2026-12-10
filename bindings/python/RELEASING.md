# Releasing Ferrokit for Python to PyPI

The package is `ferrokit` on PyPI. Each release is two universal2 wheels:
one abi3 wheel for CPython 3.11 and later, and one for the free-threaded
3.14t. There's no source distribution: the package is macOS-only, and
building it needs the whole Rust workspace, so pip on other systems says
there's no matching release, which is the right answer.

1. **Version.** Set it in `pyproject.toml` (`0.1.0a2`, `0.1.0b1`, `0.1.0`)
   and `Cargo.toml` (`0.1.0-alpha.2`…), and date its section in
   `CHANGELOG.md`. Alphas and betas need `pip install --pre`.
2. **Checks.** `check.sh` passes, and the Python workflow is green on the
   release commit on `main` (read the `ship` jobs' summaries too).
3. **Wheels.** Download the `ferrokit-wheels` artifact of that run
   (`gh run download <run> -n ferrokit-wheels -D dist`), or build them:

   ```bash
   for py in 3.11 3.14t; do
     uv venv -p $py /tmp/w-$py && VIRTUAL_ENV=/tmp/w-$py uv pip install maturin
     MACOSX_DEPLOYMENT_TARGET=15.0 /tmp/w-$py/bin/maturin build --release \
       --target universal2-apple-darwin -i /tmp/w-$py/bin/python -o dist
   done
   ```

4. **Check the files.** `twine check dist/*` (the metadata and the page,
   `PYPI.md`, render), and that each wheel has `LICENSE-MIT`,
   `LICENSE-APACHE`, the guide, the examples and the templates.
5. **Install them as a user would,** from a folder instead of PyPI, in a
   fresh venv outside the repository:

   ```bash
   python3 -m venv /tmp/try && /tmp/try/bin/pip install --pre --no-index --find-links dist ferrokit
   CHECK=all /tmp/try/bin/python -m ferrokit.examples.settings
   cd /tmp && /tmp/try/bin/ferrokit new "Try It" && cd try-it && /tmp/try/bin/ferrokit check
   ```

6. **Upload** (the developer, with their PyPI account):
   `twine upload dist/*`. The first upload creates the project; after it,
   a token scoped to the `ferrokit` project, or a trusted publisher for
   this repository's workflow, replaces an account-wide token.
7. **After the upload:** in a fresh venv, `pip install --pre ferrokit`
   from PyPI and run step 5's checks again; bundle the new app
   (`ferrokit bundle`, which now installs `ferrokit==<version>` from
   PyPI). Then tag the release commit `python-v<version>` and push the tag,
   and push `main` (whose docs say it's on PyPI).

A release on PyPI can't be replaced: a broken one is yanked
(`pypi.org` ▸ the release ▸ Options ▸ Yank) and fixed in the next version.
