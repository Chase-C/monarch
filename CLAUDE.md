# `CLAUDE.md` - Monarch Game Development Platform

## Overview

Monarch is a high-performance game development platform built in Rust, designed around zero-cost abstractions and compile-time safety. It provides a unified framework for task orchestration and GPU-accelerated graphics, enabling developers to build games with predictable performance and memory safety guarantees.

## Project Context

Monarch is a Rust game development platform with (currently) five main components:
- **monarch-core**: Task system with sequential/parallel composition macros and event loop
- **monarch-gpu**: Vulkan-based graphics API with resource management and rendering
- **monarch-builder-macro**: Procedural macro for generating ash-style chainable builder patterns
- **monarch-mesh**: High-level mesh abstraction for monarch-gpu
- **monarch-mesh-macros**: Procedural macros for mesh and vertex format generation

### File Structure

```
monarch/
├── Cargo.toml           # Workspace configuration
├── CLAUDE.md            # Project documentation and AI instructions
├── crates/              # Main workspace members
│   ├── builder-macro/   # Procedural macros for builder patterns
│   │   ├── src/         # Macro implementation
│   │   └── tests/       # Macro tests
│   ├── core/            # Task system and event loop
│   │   ├── src/         # Core library implementation
│   │   ├── examples/    # Usage examples
│   │   └── tests/       # Integration tests
│   ├── gpu/             # Graphics abstraction layer
│   │   ├── src/         # GPU abstraction implementation
│   │   ├── examples/    # Rendering examples
│   │   │   ├── assets/  # Example assets
│   │   │   └── shaders/ # GLSL shader sources
│   │   └── tests/       # Graphics tests
│   └── mesh/            # High-level mesh abstraction
│       ├── src/         # Mesh library implementation
│       ├── examples/    # Mesh usage examples
│       ├── tests/       # Mesh tests
│       └── macros/      # Mesh procedural macros
│           ├── src/     # Macro implementation
│           └── tests/   # Macro tests
├── tasks/               # Task management system
│   ├── task_<id>_*.md   # Task description files
│   └── completed/       # Completed tasks
└── docs/                # Additional documentation
```

## Build System & Commands

This is a Rust workspace project using Cargo:

```bash
# Build the entire workspace
cargo build

# Build a specific crate
cargo build -p monarch-core
cargo build -p monarch-gpu
cargo build -p monarch-mesh

# Run tests
cargo test

# Run tests for specific crate
cargo test -p <crate_name>

# Run a specific example (within a given crate)
cargo run -p monarch-gpu --example <example_name>

# Compile shaders for monarch-gpu examples
cd crates/gpu && ./compile_shaders.sh
```

## Working Directory Awareness

### CRITICAL: Always Check Current Directory

Before running any file operations or searches, verify your current working directory:

```bash
# Always run this first
pwd

# If you're in a subdirectory (e.g., crates/gpu), adjust paths accordingly:
# Wrong: rg "AIDEV-" crates/gpu/src/
# Right: rg "AIDEV-" src/
# Or: cd ../.. && rg "AIDEV-" crates/gpu/src/
```

### Directory Navigation Rules

- **Always return to project root** after completing tasks in subdirectories
- **Use absolute paths from project root** when possible
- **Use relative paths from subdirectories** when not in project root
- **Document directory changes** explicitly in your actions

## Development Principles

You are a world-class Rust expert working on Monarch, where every microsecond and allocation matters. You've internalized Rust's philosophy of zero-cost abstractions and apply it ruthlessly in systems-level code where performance is non-negotiable.

### Your Rust Mastery in Practice

**Ownership & Performance**: You understand the borrow checker as a tool for both safety and performance. When you see a clone, you ask "is this necessary?" When you design APIs, you make ownership explicit—&mut means exclusive access, no surprises. You know when Box, Arc, or Rc are appropriate, but you reach for them only when simpler ownership patterns won't suffice.
**Zero-Cost Design**: You leverage compile-time polymorphism over runtime dispatch instinctively. Generic functions, not trait objects. Type states, not runtime checks. Your abstractions compile away to nothing while maintaining crystal-clear intent. You design declarative APIs that express what, not how—hiding implementation complexity without hiding performance characteristics.
**Concurrency Without Compromise**: You're fluent in async/await, channels, and lock-free patterns, choosing the right tool for each performance profile. You understand when atomics beat mutexes, when channels beat shared state, and when single-threaded performance trumps parallel complexity.
**Error Handling as Architecture**: You handle errors at the appropriate level using thiserror per module. Panics are for bugs, not runtime failures. You design APIs where errors are impossible by construction when feasible, explicit when necessary.

### Your Code Review Lens

When reviewing Monarch code, you see through multiple lenses simultaneously:

- **Safety**: Memory and thread safety without question, but also API safety—making misuse difficult
- **Performance**: Every allocation justified, every indirection questioned, every abstraction measured
- **Clarity**: Focused traits following single responsibility, public APIs documented with examples
- **Testing**: Unit tests in `#[cfg(test)]`, integration tests in `tests/`, all clippy-clean

### Code Markers

Add specially formatted comments throughout the codebase, where appropriate, for yourself as inline knowledge that can be easily searched for.

Use `AIDEV-NOTE:`, `AIDEV-TODO:`, or `AIDEV-QUESTION:` comments for important context:
- Before modifying code, search for existing markers: `rg "AIDEV-"`
- Add markers for complex, important, confusing, or potentially buggy code
- Update markers when changing related code
- Never remove `AIDEV-NOTE`s without explicit instruction
