check:
    cargo fmt --check
    cargo clippy --all-targets --all-features -- -D warnings
    cargo test --all-targets --all-features

install:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo install --path . --locked --force
    if cargo install --list | grep -q '^gitstats v'; then
        if uninstall_output=$(cargo uninstall gitstats 2>&1); then
            printf '%s\n' "$uninstall_output"
        else
            legacy_binary=$(printf '%s\n' "$uninstall_output" | sed -n 's/^error: corrupt metadata, `\(.*\)` does not exist when it should$/\1/p')
            if [[ "$legacy_binary" != /* || "$(basename -- "$legacy_binary")" != gitstats || "$(basename -- "$(dirname -- "$legacy_binary")")" != bin ]]; then
                printf '%s\n' "$uninstall_output" >&2
                exit 1
            fi
            placeholder=""
            legacy_backup=""
            cleanup_legacy_binary() {
                if [[ -n "$placeholder" && ( -e "$placeholder" || -L "$placeholder" ) ]]; then
                    unlink -- "$placeholder"
                fi
                if [[ -n "$legacy_backup" ]]; then
                    mv -- "$legacy_backup" "$legacy_binary"
                fi
            }
            trap cleanup_legacy_binary EXIT
            if [[ -L "$legacy_binary" ]]; then
                legacy_backup_path="${legacy_binary}.git-reckon-backup.$$"
                if [[ -e "$legacy_backup_path" || -L "$legacy_backup_path" ]]; then
                    printf 'error: legacy binary backup path already exists: %s\n' "$legacy_backup_path" >&2
                    exit 1
                fi
                mv -- "$legacy_binary" "$legacy_backup_path"
                legacy_backup="$legacy_backup_path"
            fi
            touch -- "$legacy_binary"
            placeholder="$legacy_binary"
            cargo uninstall gitstats
            placeholder=""
            if [[ -n "$legacy_backup" ]]; then
                unlink -- "$legacy_backup"
                legacy_backup=""
            fi
        fi
    fi
