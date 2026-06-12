# Monarch Game Development Library

## Overview

Monarch is a high-performance game development platform built in Rust, designed around zero-cost abstractions and compile-time safety. It provides a unified framework for task orchestration and GPU-accelerated graphics, enabling developers to build games with predictable performance and memory safety guarantees.

## Project Context

Monarch is a Rust game development library currently in development. Relevant components include:
- **monarch-tasks**: Task system with sequential/parallel composition macros and event loop
- **monarch-gpu**: Vulkan-based graphics API with typed initialization, resource management, batch command submission, and dynamic rendering
- **monarch-rendering**: High-level rendering frontend with mesh abstraction (includes monarch-rendering-macros)
- **monarch-assets**: Asset loading and GPU upload utilities (AssetLoader trait, glTF scene loading, batched texture upload)
- **monarch-input**: Action mapping layer translating physical input into typed signals (includes monarch-input-macros)


### File Structure

```
monarch/
├── Cargo.toml           # Workspace configuration
├── CLAUDE.md            # Project documentation and AI instructions
├── src/                 # Top-level reexports of monarch libraries
├── crates/              # Main workspace members
│   ├── tasks/           # Task system and event loop
│   │   ├── src/         # Task library implementation
│   │   ├── examples/    # Usage examples
│   │   └── tests/       # Integration tests
│   ├── gpu/             # Graphics abstraction layer
│   │   ├── src/         # GPU abstraction implementation
│   │   ├── examples/    # Rendering examples
│   │   │   ├── assets/  # Example assets
│   │   │   └── shaders/ # GLSL shader sources
│   │   └── tests/       # Graphics tests
│   ├── rendering/       # High-level rendering utilities
│   │   ├── src/         # Rendering implementation
│   │   │   └── mesh/    # Mesh abstraction module
│   │   ├── examples/    # Rendering examples
│   │   └── macros/      # VertexFormat derive macro
│   │       ├── src/     # Macro implementation
│   │       └── tests/   # Macro tests
│   ├── assets/          # Asset loading and GPU upload
│   │   └── src/
│   │       ├── gltf/    # glTF vertex, mesh, material, texture, scene modules
│   │       ├── image.rs # RawImage + ImageLoader (CPU-side decoding)
│   │       └── texture.rs # Batched GPU texture upload
│   ├── input/           # Action mapping and input system
│   │   ├── src/         # Input system implementation
│   │   ├── tests/       # Integration tests
│   │   └── macros/      # InputActions derive macro
│   │       └── src/     # Macro implementation
│   └── .../             # Additional crates may be added
├── sandbox/             # Standalone prototype/demo applications
│   └── sponza/          # Sponza scene renderer prototype
│       ├── src/         # Application source
│       ├── assets/      # glTF models and textures
│       └── shaders/     # Slang shader sources and compiled SPIR-V
└── docs/                # Additional documentation
```

## Build System & Commands

This is a Rust workspace project using Cargo:

```bash
# Build the entire workspace
cargo build

# Build a specific crate
cargo build -p monarch-tasks
cargo build -p monarch-gpu
cargo build -p monarch-rendering
cargo build -p monarch-assets
cargo build -p monarch-input

# Run tests
cargo test

# Run tests for specific crate
cargo test -p <crate_name>

# Run a specific example (within a given crate)
cargo run -p monarch-gpu --example <example_name>

# Compile shaders for monarch-gpu examples
cd crates/gpu && ./compile_shaders.sh
```

## Development Principles

Monarch prioritizes compile-time guarantees and zero-cost abstractions. Every design decision should push validation, dispatch, and invariants to compile time when possible.

### Core Principles

**Judicious Asserts**: Preconditions and postconditions should be validated via assertions. The more unlikely it seems for an assert to ever be triggered, the more information we gather when it is.

**Compile-Time Over Runtime**: Prefer generics with associated types over trait objects. Use marker types with `PhantomData` for type safety without runtime cost. Encode invariants in the type system—if the compiler can catch it, don't check it at runtime. When you need runtime dispatch (API boundaries, plugin systems), be explicit about the cost.

**Explicit Ownership**: Method signatures are documentation. `&self` reads, `&mut self` mutates exclusively, `self` consumes. Descriptors borrow slices (`&'a [T]`) for zero-copy configuration. Question every `clone()`—if a borrow works, use it. Reach for `Arc` only when shared ownership is genuinely required.

**Errors as Values**: Use `thiserror` for structured error types within modules. Panics are for bugs (violated invariants), never for runtime failures. Design APIs where misuse is a compile error when feasible.

**Resource Discipline**: RAII via `Drop` for cleanup. For GPU resources, use the handle pattern: opaque `Handle<T>` identifies entries in backend resource registries while shader-visible bindless indices/device addresses are queried explicitly. Pool frequently-allocated resources (temporary allocations, command buffers) rather than creating/destroying per-frame.
