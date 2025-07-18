# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Monarch is a Rust graphics engine and task execution framework with two main components:
- **monarch-core**: Task system with sequential/parallel composition macros and event loop
- **monarch-gpu**: Vulkan-based graphics API with resource management and rendering

## Build System & Commands

This is a Rust workspace project using Cargo:

```bash
# Build the entire workspace
cargo build

# Build with optimizations
cargo build --release

# Run tests
cargo test

# Run examples (from crates/gpu directory)
cd crates/gpu
cargo run --example triangle
cargo run --example texture

# Compile shaders (from crates/gpu directory)
./compile_shaders.sh
```

## Architecture

### Core Components

**Task System** (`crates/core/`):
- `Task` trait: Core abstraction for executable units with `Input`/`Output` types
- `Sequential<A, B>`: Chains tasks where B takes A's output
- `Parallel<A, B>`: Runs tasks concurrently using rayon
- Macros: `seq!(...)` and `par!(...)` for composing task graphs
- `run_loop()`: Main event loop with frame rate limiting

**GPU Layer** (`crates/gpu/`):
- Trait-based API abstraction with Vulkan implementation
- `Api` trait: Top-level interface defining associated types
- `Renderer`: Device enumeration, surface/swapchain creation
- `ResourceManager`: GPU resource creation (buffers, textures, shaders)
- `Dispatcher`: Command recording and frame management
- `Frame`: Render pass management and command submission

### Key Architecture Patterns

1. **Trait-Based Abstraction**: All GPU functionality goes through traits to enable multiple backends
2. **Handle-Based Resources**: Resources identified by `Handle<T>` types managed by slotmaps
3. **Composition Over Inheritance**: Task system uses composition with macros for ergonomic API
4. **Parallel Execution**: Core uses rayon for task parallelism, GPU manages command buffer concurrency

### File Structure

```
crates/
├── core/           # Task execution framework
│   └── src/
│       ├── lib.rs  # Event loop and composition macros
│       └── task.rs # Task trait and combinators
└── gpu/            # Graphics engine
    ├── examples/   # Example applications
    ├── src/
    │   ├── allocate/     # Memory allocation
    │   ├── types/        # Type definitions
    │   ├── vulkan/       # Vulkan implementation
    │   └── monarch.rs    # Core trait definitions
    └── compile_shaders.sh
```

## Code Style & Conventions

### Rust Style
- Follow standard Rust conventions and `rustfmt` formatting
- Use `snake_case` for functions, variables, and modules
- Use `PascalCase` for types, traits, and enums
- Prefer explicit type annotations for public APIs
- Use `Result<T, E>` for fallible operations, avoid panicking in library code

### Project-Specific Conventions
- **Handle Types**: Use `Handle<T>` for resource references managed by slotmaps
- **Trait Design**: Keep traits focused and composable, following the single responsibility principle
- **Error Handling**: Create specific error types for each module using `thiserror`
- **Documentation**: Use `///` doc comments for public APIs with examples where helpful
- **Testing**: Place unit tests in same file with `#[cfg(test)]`, integration tests in `tests/` directory

### GPU Code Patterns
- Prefix Vulkan-specific types with `Vk` when wrapping raw ash types
- Use builder patterns for complex resource creation
- Group related GPU operations into logical render passes
- Always validate GPU resource handles before use

### Task System Patterns
- Implement `Task` trait with clear `Input` and `Output` associated types
- Use composition macros (`seq!`, `par!`) rather than manual nesting
- Keep task implementations pure and side-effect free when possible
- Document task dependencies and data flow in complex graphs

## Development Notes

- Shader compilation uses `glslc` via the shell script in `crates/gpu/`
- Examples demonstrate basic triangle rendering and texture loading
- Vulkan backend uses ash crate with extensions for modern features
- Memory allocation uses custom allocators with gpu-descriptor