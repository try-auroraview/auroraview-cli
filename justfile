set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]
set shell := ["sh", "-c"]

target_dir := env_var_or_default("CARGO_TARGET_DIR", "target")
exe_ext := if os() == "windows" { ".exe" } else { "" }

default:
    @vx just --list

build:
    vx cargo build --locked -p auroraview-pack --features cli --bin auroraview-pack

build-runtime:
    vx cargo build --locked --release -p auroraview-cli

check-runtime:
    vx cargo check --locked -p auroraview-cli --all-targets

test-runtime:
    vx --with python cargo test --locked -p auroraview-cli --features test-helpers --test packed_tests --test packed_assets_tests --test packed_startup_tests --test packed_backend_tests --test packed_console_tests --test inspect_tests

test:
    vx cargo test --locked -p auroraview-pack --features cli --tests
    vx cargo test --locked -p auroraview-pack --no-default-features --features cli --test runtime_tests --test builder_tests

lint:
    vx cargo fmt --all --check
    vx cargo clippy --locked -p auroraview-pack --features cli --all-targets -- -D warnings

check: test lint

pack *ARGS:
    vx cargo run --locked -p auroraview-pack --features cli --bin auroraview-pack -- {{ARGS}}

verify-standalone-client EXE:
    vx python scripts/check_standalone_client.py "{{EXE}}"

# Builds and launches real WebView2 clients in isolated directories (Windows only).
verify-static-clients: build build-runtime
    vx python scripts/check_static_clients.py "{{target_dir}}/debug/auroraview-pack{{exe_ext}}" "{{target_dir}}/release/auroraview-cli{{exe_ext}}"
