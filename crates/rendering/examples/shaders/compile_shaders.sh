#!/bin/bash
# Compile Slang shaders for monarch-rendering examples
# Requires slangc

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

mkdir -p bin

for slang_file in *.slang; do
    [ -f "$slang_file" ] || continue
    base=$(basename "$slang_file" .slang)

    if grep -q 'shader("vertex")' "$slang_file"; then
        echo "Compiling ${base} vertex shader..."
        slangc "$slang_file" -profile spirv_1_4 -target spirv -entry vertexMain -stage vertex -o "bin/${base}.vert.spv" &
    fi

    if grep -q 'shader("fragment")' "$slang_file"; then
        echo "Compiling ${base} fragment shader..."
        slangc "$slang_file" -profile spirv_1_4 -target spirv -entry fragmentMain -stage fragment -o "bin/${base}.frag.spv" &
    fi
done
wait

echo "Done! Compiled shaders are in bin/"
