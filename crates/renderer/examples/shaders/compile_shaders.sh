#!/bin/bash
# Compile shaders for monarch-renderer examples
# Requires glslc (from Vulkan SDK or shaderc)

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

mkdir -p bin

echo "Compiling teacup.vert..."
glslc -fshader-stage=vert teacup.vert -o bin/teacup.vert.spv --target-spv=spv1.4

echo "Compiling teacup.frag..."
glslc -fshader-stage=frag teacup.frag -o bin/teacup.frag.spv --target-spv=spv1.4

echo "Done! Compiled shaders are in bin/"
