#!/bin/bash
# Compile shaders for monarch-rendering examples
# Delegates to examples/shaders/compile_shaders.sh

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec bash "$SCRIPT_DIR/examples/shaders/compile_shaders.sh"
