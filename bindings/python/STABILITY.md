# Stability of Ferrokit for Python

Ferrokit for Python is an **alpha** today (`0.1.0a1` and the alphas after
it). Its API has been reviewed name by name for beta (the changes are in
[CHANGELOG.md](CHANGELOG.md)), and the **beta, `0.1.0b1`**, freezes it.

## From the beta on

- **No breaking change without a deprecation first.** A name or argument
  that changes keeps working for at least one release, with a
  `DeprecationWarning` that names its replacement, and the CHANGELOG
  says how to update. Type checkers flag the old form as soon as it's
  deprecated. Only then does it go.
- **This covers the whole public API:** every name `import ferrokit`
  exports (`ferrokit.__all__`) with its arguments, `ferrokit.testing`,
  `ferrokit.updates`, and `[tool.ferrokit]` in `pyproject.toml`.
- **Behaviour** stays as documented. A bug fix can change what was
  wrong; the CHANGELOG says so when an app might notice.
- **Excepted, and marked as such:** anything [PARITY.md](PARITY.md)
  lists as partial (it may grow), and the measurement helpers in
  `ferrokit.testing` (`timings`, `footprint_mb`, `scroll_bench`), whose
  numbers depend on the Mac.

## Until then (the alphas)

- **The API may still change between alphas**, though after the review
  that's unlikely. Every change made in the review still works, with a
  `DeprecationWarning`, until `0.1.0b1`, which removes the old forms. Run
  your app's checks with warnings shown (`python -W
  error::DeprecationWarning`, or pytest's default) to find what to update.

## Either way

- **Pin the version** your app is tested with: `ferrokit new` writes
  `ferrokit>=<the version you made it with>` in `pyproject.toml`; tighten it
  to `==` for an app you ship. `ferrokit bundle` puts the ferrokit you run
  into the app, so a bundle never picks up a newer one by itself.
- **Not public:** names starting with `_` (`_ferrokit`, `_compat`, `_t_…`,
  `_cli`), which change without notice.
- **Types:** the package ships type stubs, and `mypy --strict` passes on
  what `ferrokit new` writes. Stricter types that catch more mistakes
  (but don't reject correct code) aren't breaking changes.
- **Platforms:** macOS 15 or later, Apple silicon and Intel; Python 3.11 or
  later through one abi3 wheel, and the free-threaded 3.14t.

The Rust framework underneath has its own stability policy
([STABILITY.md](../../STABILITY.md)) and is at 0.17. Ferrokit for Python
1.0 follows the Rust framework's 1.0.
