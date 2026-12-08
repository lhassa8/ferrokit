//! Links as a Python extension (`-undefined dynamic_lookup` on macOS), so
//! plain `cargo build` and clippy work, not only maturin.
fn main() {
    pyo3_build_config::add_extension_module_link_args();
}
