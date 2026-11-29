#!/bin/sh
# Rebuild every tests/cases/**/test.elf from its assembly source.
#
# Each test.S defines `main`; the shared crt0.S calls it and then executes UD2.
set -eu

cd "$(dirname "$0")/.."

for src in tests/cases/*/*/test.S; do
    [ -e "$src" ] || continue
    dir=$(dirname "$src")
    out="$dir/test.elf"
    gcc -m32 -nostdlib -static -Wl,-Ttext=0x08048000 -Wl,--build-id=none \
        -o "$out" tests/cases/common/crt0.S "$src"
    echo "built $out"
done
