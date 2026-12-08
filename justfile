set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]
set shell := ["sh", "-c"]

default:
    @vx just --list

build:
    vx cargo build --locked -p auroraview-pack --features cli --bin auroraview-pack

build-runtime:
    vx cargo build --locked --release -p auroraview-cli

check-runtime:
    vx cargo check --locked -p auroraview-cli --all-targets

test:
    vx cargo test --locked -p auroraview-pack --features cli --tests

lint:
    vx cargo fmt --all --check
    vx cargo clippy --locked -p auroraview-pack --features cli --all-targets -- -D warnings

check: test lint

pack *ARGS:
    vx cargo run --locked -p auroraview-pack --features cli --bin auroraview-pack -- {{ARGS}}

verify-standalone-client EXE:
    vx python scripts/check_standalone_client.py "{{EXE}}"
