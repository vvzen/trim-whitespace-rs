#!/usr/bin/env bash

set -e

file=/usr/share/dict/words

cargo flamegraph -o flamegraph-v1.svg -- -a v1 $file 1>/dev/null
cargo flamegraph -o flamegraph-v2.svg -- -a v2 $file 1>/dev/null

cargo build --release
hyperfine \
    --warmup 3 \
    --min-runs 20 \
    -n v1 "./target/release/trim -a v1 $file 1>/dev/null" \
    -n v2 "./target/release/trim -a v2 $file 1>/dev/null"
