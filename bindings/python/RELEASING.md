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
   release commit (push its branch first; read the `ship` jobs' summaries too).
3. **Tag and push:** `git tag python-v<version>` on that commit, then
   `git push origin python-v<version>`. The `Python release` workflow
   (`.github/workflows/python-release.yml`) checks that the tag matches
   the version, builds the two wheels, runs `twine check --strict`,
   installs them in fresh 3.11 and 3.14t venvs and runs an example's and
   a new app's self-checks, then uploads them to PyPI through trusted
   publishing (no token; set up once on PyPI: owner `lhassa8`, repository
   `ferrokit`, workflow `python-release.yml`, environment `pypi`).
4. **After the upload:** in a fresh venv, `pip install --pre ferrokit`
   from PyPI, run an example's self-checks, and make and bundle a new app
   (`ferrokit bundle` installs `ferrokit==<version>` from PyPI). Then push
   `main`, whose docs say it's on PyPI.

To try the wheels before tagging, build them locally (the workflow's
`Wheels` step) and install them with `pip install --pre --no-index
--find-links dist ferrokit`.

A release on PyPI can't be replaced: a broken one is yanked
(`pypi.org` ▸ the release ▸ Options ▸ Yank) and fixed in the next version.
