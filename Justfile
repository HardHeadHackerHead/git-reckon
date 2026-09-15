check:
    cargo fmt --check
    cargo clippy --all-targets --all-features -- -D warnings
    cargo test --all-targets --all-features

install:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo install --path . --locked --force
    if cargo install --list | grep -q '^gitstats v'; then
        cargo uninstall gitstats
    fi
