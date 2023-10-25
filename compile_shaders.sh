#! /bin/env bash

find examples/assets/shaders -maxdepth 1 -type f -printf "-o %h/bin/%f.spv %p\0" | xargs -0 -P 8 -I {} bash -c "glslc {}"
