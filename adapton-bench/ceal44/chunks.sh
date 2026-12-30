#!/bin/bash
# Run after build.sh and the Rust release build, from the CEAL checkout.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
deps="$here/../../target/release/deps"
rustc --edition=2021 -O --crate-type staticlib "$here/boundary.rs" -L "$deps" --extern adapton_rs="$(ls -t "$deps"/libadapton_rs-*.rlib | head -1)" -o boundary.a
for task in filter sum; do
    script=filter
    if [ "$task" = sum ]; then script=pilot; fi
    export task here
    sed -e 's/^mkdir -p .*/mkdir -p chunks-$task/' -e 's/^cd .*/cd chunks-$task/' \
        -e '/^gcc -E/i python3 "$here/chunks.py" "$task"' \
        -e 's@libceal.a -lm@libceal.a ../boundary.a -ldl -lpthread -lm@' \
        -e '/^here=/d' "$here/$script.sh" | bash -e
done
