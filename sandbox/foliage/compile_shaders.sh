#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
mkdir -p shaders/bin

compile() {
    local source=$1
    local output=$2
    shift 2
    mkdir -p -- "$(dirname -- "$output")"
    glslc --target-env=vulkan1.2 --target-spv=spv1.4 -I shaders/shared "$@" "$source" -o "$output"
    if command -v spirv-val >/dev/null 2>&1; then
        spirv-val --target-env vulkan1.2 "$output"
    fi
}

for shader in shaders/*/*.task shaders/*/*.mesh shaders/*/*.vert shaders/*/*.frag; do
    [[ -f "$shader" ]] || continue
    compile "$shader" "shaders/bin/${shader#shaders/}.spv"
done

# Task-free comparison baseline. Its dispatch records must be CPU-split so every
# WorkRecord's accepted topology fits one 256 vertex / 256 primitive meshgroup.
compile shaders/procedural_mesh/foliage.mesh shaders/bin/procedural_mesh/foliage.direct.mesh.spv -DDIRECT_MESH
