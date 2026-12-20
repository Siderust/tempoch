#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
set -euo pipefail
cd "$(dirname "$0")/.."
rustc -Vv
cargo run --locked -p tempoch --example 08_offline --no-default-features
cargo run --locked -p tempoch --example 08_offline
cargo test --locked -p tempoch-core -p tempoch --no-default-features
cargo test --locked -p tempoch-core --test portable
for target in thumbv7em-none-eabihf riscv32imac-unknown-none-elf; do
    flags=(--locked -p tempoch --no-default-features --target "$target")
    graph=$(cargo tree "${flags[@]}" -e normal,features,no-proc-macro)
    echo "$graph"
    if grep -E 'feature "(std|alloc)"|siderust-archive|chrono v' <<<"$graph"; then
        exit 1
    fi
    artifacts=$(cargo build "${flags[@]}" --release --message-format=json-render-diagnostics)
    dependencies=()
    while read -r path; do
        dependencies+=(-L "dependency=$(dirname "$path")")
    done < <(jq -r 'select(.reason=="compiler-artifact") | .filenames[]' <<<"$artifacts")
    dir="${CARGO_TARGET_DIR:-target}/$target/release"
    elf="$dir/offline.elf"
    # Direct consumer link keeps host-only example/dev dependencies out.
    rustc --edition 2021 --target "$target" -C panic=abort -C opt-level=s \
        -C link-arg=--entry=offline_entry "${dependencies[@]}" \
        --extern "tempoch=$dir/libtempoch.rlib" tempoch/examples/08_offline.rs -o "$elf"
    size "$elf"
    wc -c "$elf"
    nm "$elf" > "$elf.symbols"
    grep -w offline_entry "$elf.symbols"
    if grep -E '(__rust_(alloc|realloc|dealloc)|__rg_alloc|__rdl_alloc| [Uu] )' "$elf.symbols"; then
        exit 1
    fi
done
