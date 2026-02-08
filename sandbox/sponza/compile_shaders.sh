#!/bin/env bash

# Compile Slang shaders to SPIR-V for the Sponza prototype

cd "$(dirname "$0")"

mkdir -p shaders/bin

# Compile Slang shaders
for slang_file in shaders/*.slang; do
    [ -f "$slang_file" ] || continue
    base=$(basename "$slang_file" .slang)

    # Vertex shader
    if grep -q 'shader("vertex")' "$slang_file"; then
        echo "Compiling ${base} vertex shader..."
        slangc "$slang_file" -profile spirv_1_4 -target spirv -entry vertexMain -stage vertex -o "shaders/bin/${base}.vert.spv" &
    fi

    # Fragment shader
    if grep -q 'shader("fragment")' "$slang_file"; then
        echo "Compiling ${base} fragment shader..."
        slangc "$slang_file" -profile spirv_1_4 -target spirv -entry fragmentMain -stage fragment -o "shaders/bin/${base}.frag.spv" &
    fi

    # Compute shader
    if grep -q 'shader("compute")' "$slang_file"; then
        echo "Compiling ${base} compute shader..."
        slangc "$slang_file" -profile spirv_1_4 -target spirv -entry computeMain -stage compute -o "shaders/bin/${base}.comp.spv" &
    fi
done

wait
echo "Shader compilation complete!"
