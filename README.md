# AuroraView CLI and packaging

[try-auroraview](https://github.com/try-auroraview) · [Website](https://try-auroraview.github.io/) · [Core Repo](https://github.com/try-auroraview/auroraview) · [Packaging Boundary](docs/packaging-boundary.md) · [llms.txt](https://try-auroraview.github.io/llms.txt)

Independent Rust workspace for `auroraview-cli`, `auroraview-pack`, and
`auroraview-protect`, extracted with Git history from
[`try-auroraview/auroraview`](https://github.com/try-auroraview/auroraview)
according to RFC 0020. Runtime Core baseline:
`08a18735741cd83d8e23d522a78e2c70a67d7b97`.

## Workspace & provenance

The WebView runtime, desktop plugins, assets, and telemetry remain external,
pinned Git dependencies. No local checkout of the Core repository is required.
`PROVENANCE.json` records the extraction baseline; `migration/commit-map.txt`
maps original commits to the retained history (zero hashes mark pruned commits).

| Crate | Role |
| --- | --- |
| [`crates/auroraview-cli`](crates/auroraview-cli) | Standalone WebView client binary and CLI entry point |
| [`crates/auroraview-pack`](crates/auroraview-pack) | Console packager for static and Python-backed standalone bundles |
| [`crates/auroraview-protect`](crates/auroraview-protect) | Packaging protection helpers |

## Build and test

```powershell
vx just build
vx just test
vx just lint
vx just check-runtime
vx just pack --runtime path/to/auroraview-cli.exe --config auroraview.pack.toml
vx just build-runtime
```

The console packager takes an explicit native runtime. It does not create a
window or depend on a DCC host. Standalone Python bundles include the interpreter,
application code, and installed dependencies. The target Windows machine needs
WebView2 but does not need a Python installation or development tools.

### CI validation scope

The shared CI planner distinguishes proven documentation-only pull requests
from source or packaging changes. Documentation-only changes run the Linux
README, license and locked offline Cargo metadata check, plus the repository
contract. Crate-local README files are package metadata, not a docs-only
shortcut. All other changes and main-branch pushes retain the original
Windows, Linux and macOS tests, builds and runtime verification.

Maintainers can request the full matrix through **Actions > Toolchain CI >
Run workflow** for the target branch. If configured, the shared planner honors
`ci:full` or `ci:macos` labels present at the start of a pull-request run;
changing a label alone does not trigger CI. Neither the docs check nor a
successful contract check substitutes for native build or release verification.

## Packaging examples

For a self-contained HTML/JavaScript application, no Python is bundled:

```powershell
vx just pack --runtime path/to/auroraview-cli.exe --frontend examples/static_client/index.html --output static-notes
```

Use `--frontend path/to/dist` for a built frontend containing `index.html` and
relative assets. See [`docs/packaging-boundary.md`](docs/packaging-boundary.md),
[`examples/static_client/`](examples/static_client/), and
[`examples/standalone_client/`](examples/standalone_client/) for the build
contract and runnable clients.

Add simple custom logic and styling without a Python backend:

```powershell
vx just pack --runtime path/to/auroraview-cli.exe --config examples/custom_client/auroraview.pack.toml
vx just verify-static-clients
```

Manifest `[inject].js` and `.css` paths resolve relative to the manifest.
`--inject-js` and `--inject-css` accept paths relative to the current directory
and override the corresponding manifest injection. The generated client embeds
the source text and needs none of those files alongside its executable.

## Self-update contract

`self-update` reads releases from this repository using `auroraview-cli-vX.Y.Z`
tags and the `auroraview-cli-X.Y.Z-<platform>` archive names. It never replaces
the independent client with a Core repository release. Until a matching release
is published on this repository, update checks report no release found.

## License

MIT; see [LICENSE](LICENSE).
