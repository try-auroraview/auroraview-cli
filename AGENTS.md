# AuroraView CLI toolchain

This repository owns the packaging engine, its console frontend, the native
client CLI and optional Python protection. Core WebView and DCC implementations
belong to their existing repositories and are consumed through pinned dependencies.

All commands use `vx`; use `vx just build`, `vx just test`, `vx just lint`, or
`vx just build-runtime`. Rust integration tests live in each crate's `tests/`
directory and use rstest. GitHub commits use loonghao <hal.long@outlook.com>.
Never replace a client's runtime executable with the packaging frontend.
