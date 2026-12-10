# Stability of Ferrokit for Python

Ferrokit for Python is an **alpha** (`0.1.0a1` and the alphas after it).
What that means for an app written against it:

- **The API may change between alphas.** Names, arguments and behaviour
  can change when using them shows a better shape. Each change is in
  [CHANGELOG.md](CHANGELOG.md), with how to update an app.
- **Pin the version** your app is tested with: `ferrokit new` writes
  `ferrokit>=<the version you made it with>` in `pyproject.toml`; tighten it
  to `==` for an app you ship. `ferrokit bundle` puts the ferrokit you run
  into the app, so a bundle never picks up a newer one by itself.
- **What's least likely to change:** signals (`Signal`, `computed`,
  `batch`), the views and their keyword arguments, `App` and `Window`,
  tables from Arrow data, and `[tool.ferrokit]` in `pyproject.toml`.
- **What may change most:** `ferrokit.testing`'s helpers, the measurement
  hooks, and anything marked partial in [PARITY.md](PARITY.md).
- **Not public:** names starting with `_` (`_ferrokit`, `_t_…`,
  `_cli`), which change without notice.
- **Platforms:** macOS 15 or later, Apple silicon and Intel; Python 3.11 or
  later through one abi3 wheel, and the free-threaded 3.14t.

The Rust framework underneath has its own stability policy
([STABILITY.md](../../STABILITY.md)) and is at 0.17. A beta of the Python
package comes once people have built apps with it and the API has settled;
1.0 follows the Rust framework's 1.0.
