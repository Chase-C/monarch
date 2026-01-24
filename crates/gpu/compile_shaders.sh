#!/bin/env bash

# Compile remaining GLSL shaders with SPIR-V 1.4 target to support mesh shaders
find examples/shaders -maxdepth 1 -type f \( -name "*.vert" -o -name "*.frag" -o -name "*.comp" -o -name "*.mesh" -o -name "*.task" \) -printf "-o %h/bin/%f.spv --target-spv=spv1.4 %p\0" | xargs -0 -P 8 -I {} bash -c "glslc {}"

# Compile Slang shaders to SPIR-V
for slang_file in examples/shaders/*.slang; do
    [ -f "$slang_file" ] || continue
    base=$(basename "$slang_file" .slang)

    # Vertex shader
    if grep -q 'shader("vertex")' "$slang_file"; then
        slangc "$slang_file" -profile spirv_1_4 -target spirv -entry vertexMain -stage vertex -o "examples/shaders/bin/${base}.vert.spv" &
    fi

    # Fragment shader
    if grep -q 'shader("fragment")' "$slang_file"; then
        slangc "$slang_file" -profile spirv_1_4 -target spirv -entry fragmentMain -stage fragment -o "examples/shaders/bin/${base}.frag.spv" &
    fi

    # Compute shader
    if grep -q 'shader("compute")' "$slang_file"; then
        slangc "$slang_file" -profile spirv_1_4 -target spirv -entry computeMain -stage compute -o "examples/shaders/bin/${base}.comp.spv" &
    fi

    # Mesh shader
    if grep -q 'shader("mesh")' "$slang_file"; then
        slangc "$slang_file" -profile spirv_1_4 -target spirv -entry meshMain -stage mesh -o "examples/shaders/bin/${base}.mesh.spv" &
    fi

    # Task shader
    if grep -q 'shader("amplification")' "$slang_file"; then
        slangc "$slang_file" -profile spirv_1_4 -target spirv -entry taskMain -stage amplification -o "examples/shaders/bin/${base}.task.spv" &
    fi
done
wait
