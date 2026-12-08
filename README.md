# AuroraView CLI and packaging

Independent workspace for `auroraview-cli`, `auroraview-pack` and
`auroraview-protect`, extracted with Git history from AuroraView according to
RFC 0020. Core baseline: `a8592461848b69c12edd5b5d7460af968b51b422`.

The WebView runtime, desktop plugins, assets and telemetry remain external,
pinned Git dependencies. No checkout of the Core repository is required.

```powershell
vx just build
vx just test
vx just lint
vx just pack --runtime path/to/auroraview-cli.exe --config auroraview.pack.toml
vx just build-runtime
```

The console packager takes an explicit native runtime. It does not create a
window or depend on a DCC host. Standalone Python bundles include the interpreter,
application code and installed dependencies. The target Windows machine needs
WebView2 but does not need a Python installation or development tools.

See `docs/packaging-boundary.md` and `examples/standalone_client/` for the build
contract, failure handling and a runnable frontend/Python client.
