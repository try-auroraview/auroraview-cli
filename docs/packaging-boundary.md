# Packaging boundary

Status: implemented build/runtime boundary; repository cutover follows RFC 0020.

The client runtime, packaging engine and host adapters have separate responsibilities.
`auroraview-cli` owns client startup and its window/event loop. `auroraview-pack`
owns manifest resolution, dependency collection, platform resources and overlays.
DCC packages own their SDK calls and register with Core's generic registries.

## Build and runtime executables

`auroraview-pack` has an optional `cli` feature and a standalone console binary.
It consumes the client runtime explicitly:

```powershell
vx just pack --runtime path/to/auroraview-cli.exe --config auroraview.pack.toml
```

`PackManager::with_runtime(path)` provides the same boundary to library users.
The runtime path is a build input, never an overlay field. The original
`auroraview-cli pack` API delegates to this command and retains its default of
using the current executable. An already-packed executable cannot be used as a
new runtime, and output cannot overwrite its input runtime.

The packaging frontend depends on no WebView, Qt, PyO3 or DCC SDK. The CLI parser
and its regression tests live with the packer. RFC 0020's repository owner is
`auroraview-cli`, containing the CLI, pack and protect crates; native Core and
desktop libraries are consumed through pinned dependencies during extraction.

The default `extension-bundling` feature collects local and remote browser
extensions. Consumers that only need to package frontend assets can build
`auroraview-pack` with `default-features = false` to omit the extension
library from the compile graph. For the standalone console tool, use
`vx cargo build --locked -p auroraview-pack --no-default-features --features cli`.
This build reports a configuration error if a manifest requests bundling
extension sources. Desktop builders advertise the `Extensions` build capability
when collection is compiled in. The runtime setting `extensions.enabled`
is independent of collection and is preserved in the same overlay format.

## Complete applications and failed builds

Pure HTML/JavaScript needs only the native client runtime. A single self-contained
HTML file or a built frontend directory containing `index.html` can be packaged:

```powershell
vx just pack --runtime path/to/auroraview-cli.exe --frontend examples/static_client/index.html --output static-notes
vx just pack --runtime path/to/auroraview-cli.exe --frontend path/to/dist --output my-client
```

Directory packaging includes relative CSS, JavaScript and assets. Single-file
packaging includes that file only. No Python runtime is collected unless a
Python backend is configured. Input validation runs after frontend build hooks,
so a hook may generate the entry; invalid input cannot replace a previous client.
See `examples/static_client` for browser-only storage and simple business logic.

For additional startup logic, set `[inject].js` and `.css` in the manifest or
pass `--inject-js logic.js --inject-css theme.css`. Files must be UTF-8. They are
read after build hooks, so a frontend build can generate them. Manifest paths
are relative to its directory; command-line paths are relative to the working
directory. File contents precede `js_code` / `css_code`. Each command-line file
replaces both the corresponding manifest file and its inline code.

JavaScript runs as a WebView initialization script, before frontend scripts.
DOM-dependent code should wait for `DOMContentLoaded`. CSS is applied when the
document head exists; CSS interpolation-like text is preserved literally. Only
the resolved text is serialized, never the injection source paths. Missing or
invalid UTF-8 files fail without replacing the previous client. See
`examples/custom_client` for a complete manifest, HTML entry and custom logic.

`vx just verify-static-clients` builds the packager and runtime, packages a
single HTML file, a directory with ES modules and encoded asset names, manifest
injection, and command-line overrides. Every generated executable is copied to
an otherwise empty directory and launched with OS-only PATH. Real WebView2
instances verify the frontend and write a receipt through a scoped native
filesystem call. No external Python, Node, source files or development server
is available to the clients. Windows CI runs this gate; WebView2 is required.

Standalone Python packages are resolved against the embedded interpreter,
including its Python version and native wheel ABI. Each collection uses its own
temporary directory. Missing dependencies fail the build. The final executable
is replaced only after asset collection, resource updates and overlay writing
all succeed; failed builds leave the previous client intact.

Extension collection and Python package collection are separate builder modules.
The native executable builder coordinates them and does not own their details.

The runnable example is `examples/standalone_client`. Validate it after packing:

```powershell
vx just verify-standalone-client target/standalone-client/auroraview-client.exe
```

This copies only the executable to an empty working directory, removes external
Python environment variables and Python from PATH, and invokes the packaged
backend. GUI use requires the platform WebView runtime (WebView2 on Windows).

## FullStack startup

The runtime prepares the embedded interpreter and assets before spawning the
Python entry point. From process creation the backend has 30 seconds to send
its first UTF-8 JSON line. After 10 seconds the loading screen reports slow
initialization. A ready message contains `"type":"ready"` and a string array
named `handlers`; an empty array is valid. Heartbeat timing starts on acceptance.

Early EOF, an invalid first line and a missed deadline fail startup and reap
the child. A late handshake cannot navigate past a startup error. Closing a
running client closes the backend input so Python can run its exit hooks.

## Rebuilding the pinned Core loading assets

The CLI pins Core revision `92d2be8d8943db5ddd0cd0e55fe398f86f21fd9f` in its
crate manifests. A clean CLI checkout can build two valid runtime variants.

The default build uses the committed Core dependency and keeps the loading
page fallback. FullStack startup navigates directly after `PythonReady` when
the embedded loading bridge is unavailable.

```powershell
$target = Join-Path $pwd "target/repro-no-assets"
$env:CARGO_TARGET_DIR = $target
vx rustup run 1.95.0 cargo build --release --locked `
  -p auroraview-cli -p auroraview-pack --features auroraview-pack/cli
```

To embed the built Core pages, use a separate clean Core checkout and build its
frontend first.

```powershell
$core = Join-Path $env:TEMP "auroraview-core-92d2be8d"
vx git clone https://github.com/try-auroraview/auroraview.git $core
vx git -C $core checkout 92d2be8d8943db5ddd0cd0e55fe398f86f21fd9f
Push-Location $core
vx just assets-build
Pop-Location
```

Build the CLI from a disposable checkout because the path patch changes the
Cargo source recorded for `auroraview-assets`. Keep its Cargo HOME and target
directory isolated from the normal build.

```powershell
$cli = Join-Path $env:TEMP "auroraview-cli-assets"
vx git worktree add --detach $cli HEAD
Push-Location $cli
$cargoHome = Join-Path $env:TEMP "auroraview-cargo-home-assets"
$target = Join-Path $env:TEMP "auroraview-target-assets"
New-Item -ItemType Directory -Force $cargoHome | Out-Null
$coreAssets = (Resolve-Path (Join-Path $core "crates/auroraview-assets")).Path
$patch = @"
[patch."https://github.com/try-auroraview/auroraview.git"]
auroraview-assets = { path = "$($coreAssets -replace '\\', '/')" }
"@
Set-Content (Join-Path $cargoHome "config.toml") $patch -Encoding utf8
$env:CARGO_HOME = $cargoHome
$env:CARGO_TARGET_DIR = $target
vx rustup run 1.95.0 cargo build --release `
  -p auroraview-cli -p auroraview-pack --features auroraview-pack/cli
vx cargo test --release -p auroraview-cli --test core_asset_contract_tests -- --ignored
Pop-Location
vx git worktree remove $cli
```

The resource build intentionally omits `--locked` because the path patch is a
source change. The disposable checkout keeps that lock update out of the
canonical CLI history.

Package either runtime with the same independent packer and a fresh output
directory.

```powershell
& "$target/release/auroraview-pack.exe" `
  --config path/to/auroraview.pack.toml `
  --runtime "$target/release/auroraview-cli.exe" `
  --output-dir path/to/output `
  --output auroraview-client
```

Use `auroraview-cli inspect path/to/output/auroraview-client.exe` to inspect
the overlay. A resource build should report the loading page bridge through the
overlay and the ignored `core_asset_contract_tests` test should pass against
the resource build. `inspect` validates overlay files only. The ignored test
calls `auroraview_assets::list_assets` and `get_page_html` from the compiled
runtime dependency, which verifies the embedded loading HTML, JavaScript and
CSS. A no-resource build should report zero Core assets and use the direct
FullStack navigation path. Both variants use the same frontend and backend
overlay contract.

## Core and host integration

Dispatcher registration and language bindings belong to Core and the DCC
adapters. This workspace consumes a pinned Core baseline; it does not replace
host registries or carry their implementation. The proposed language-neutral
facade, C ABI and Node binding direction is tracked in Core's
[RFC 0021](https://github.com/try-auroraview/auroraview/blob/main/docs/rfcs/0021-language-neutral-client-api.md).
These bindings are not prerequisites for packaging a static frontend.

Checks: `vx just test`, `vx just lint` and `vx just check-runtime`.
