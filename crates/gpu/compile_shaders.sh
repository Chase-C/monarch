#! /bin/env bash

# Compile shaders with SPIR-V 1.4 target to support mesh shaders
find examples/shaders -maxdepth 1 -type f -printf "-o %h/bin/%f.spv --target-spv=spv1.4 %p\0" | xargs -0 -P 8 -I {} bash -c "glslc {}"
