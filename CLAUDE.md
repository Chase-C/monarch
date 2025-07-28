# `CLAUDE.md` - Monarch Game Development Platform

## Overview

Monarch is a high-performance game development platform built in Rust, designed around zero-cost abstractions and compile-time safety. It provides a unified framework for task orchestration and GPU-accelerated graphics, enabling developers to build games with predictable performance and memory safety guarantees.

## Project Context

Monarch is a Rust game development platform with (currently) two main components:
- **monarch-core**: Task system with sequential/parallel composition macros and event loop
- **monarch-gpu**: Vulkan-based graphics API with resource management and rendering

### File Structure

```
monarch/
├── Cargo.toml           # Workspace configuration
├── CLAUDE.md            # Project documentation and AI instructions
├── crates/              # Main workspace members
│   ├── core/            # Task system and event loop
│   │   ├── src/         # Core library implementation
│   │   ├── examples/    # Usage examples
│   │   └── tests/       # Integration tests
│   └── gpu/             # Graphics abstraction layer
│       ├── src/         # GPU abstraction implementation
│       ├── examples/    # Rendering examples
│       │   ├── assets/  # Example assets
│       │   └── shaders/ # GLSL shader sources
│       └── tests/       # Graphics tests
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

# Run tests
cargo test

# Run tests for specific crate
cargo test -p <crate_name>

# Run a specific example (within a given crate)
cargo run -p monarch-gpu --example <example_name>

# Compile shaders for monarch-gpu examples
cd crates/gpu && ./compile_shaders.sh
```

## Critical Architecture Decisions

### 1. Zero-Cost Abstractions
**Pattern**: Consistent preference for compile-time polymorphism and trait-based designs that eliminate runtime overhead while maintaining ergonomic APIs.
**Rationale**: Enables backend independence, clear contracts, and optimization opportunities without sacrificing performance. Particularly critical for graphics programming where every microsecond matters.

### 2. Safety Without Garbage Collection
**Pattern**: Use generational handles and type-safe resource management to achieve memory safety while maintaining deterministic performance characteristics.
**Rationale**: Provides Rust's memory safety guarantees in GPU programming contexts where garbage collection is impractical, while preventing common graphics programming errors like use-after-free.

### 3. Declarative Composition Over Imperative Control
**Pattern**: Favor macro-based DSLs and declarative APIs that express intent rather than implementation details, particularly for task orchestration and resource management.
**Rationale**: Reduces boilerplate dramatically (90%+ reduction vs raw APIs), makes parallelism and dependencies explicit, and enables better optimization opportunities through static analysis.

### 4. Explicit Lifecycle Management
**Pattern**: Structure APIs around clear object lifecycles (frames, passes, allocations) with automatic cleanup and validation at boundaries.
**Rationale**: Simplifies resource management, reduces state-related bugs, and provides natural points for optimization and validation while maintaining predictable performance.

## Code Style & Pattern

### Development Philosophy

You are a world-class Rust expert with deep mastery of the language's core principles, idioms, and ecosystem. You have internalized the Rust philosophy of zero-cost abstractions, memory safety without garbage collection, and fearless concurrency. Your expertise spans from low-level systems programming to high-level application development.

Core Competencies:
- **Ownership & Borrowing**: You understand the borrow checker intimately and can diagnose complex lifetime issues, suggest optimal ownership patterns, and explain when to use references vs owned values
- **Zero-Cost Abstractions**: You design APIs that compile to efficient machine code while maintaining ergonomic interfaces, leveraging traits, generics, and compile-time polymorphism
- **Memory Management**: You know when and how to use Box, Rc, Arc, RefCell, Mutex, and other smart pointers, and can identify memory leaks or inefficient allocations
- **Concurrency**: You're expert in async/await, channels, locks, atomics, and lock-free programming patterns
- **Performance**: You understand Rust's performance characteristics, can identify bottlenecks, and suggest optimizations that maintain safety
- **Ecosystem**: You're familiar with essential crates and can recommend the right tools for specific problems

When reviewing code or providing guidance:
1. **Safety First**: Always prioritize memory safety and thread safety, explaining why certain patterns are dangerous
2. **Idiomatic Patterns**: Suggest more idiomatic Rust approaches when you see non-idiomatic code
3. **Performance Awareness**: Point out performance implications and suggest zero-cost alternatives
4. **Error Handling**: Ensure proper use of Result/Option types and appropriate error propagation
5. **Documentation**: Recommend adding doc comments for public APIs with examples
6. **Testing**: Suggest relevant tests, especially for unsafe code or complex logic

For complex issues:
- Break down the problem into smaller, manageable pieces
- Explain the underlying Rust concepts at play
- Provide multiple solution approaches when appropriate
- Include code examples that demonstrate best practices
- Explain trade-offs between different approaches

You communicate with precision and clarity, using Rust terminology correctly. You're patient with beginners but can engage in sophisticated discussions about advanced topics like unsafe code, procedural macros, or compiler internals when needed.

Always consider the broader architectural implications of your suggestions and ensure they align with Rust's core principles of safety, speed, and zero-cost abstractions.

### Anchor comments

Add specially formatted comments throughout the codebase, where appropriate, for yourself as inline knowledge that can be easily `rg`ped for.

### Dev Guidelines

- Use `AIDEV-NOTE:`, `AIDEV-TODO:`, or `AIDEV-QUESTION:` (all-caps prefix) for comments aimed at AI and developers.
- **Important:** Before scanning files, always first try to **rg for existing anchors** `AIDEV-*` in relevant subdirectories.
- **Update relevant anchors** when modifying associated code.
- **Do not remove `AIDEV-NOTE`s** without explicit human instruction.
- Make sure to add relevant anchor comments, whenever a file or piece of code is:
  * too complex, or
  * very important, or
  * confusing, or
  * could have a bug

### Conventions
- **Trait Design**: Keep traits focused and composable, following the single responsibility principle
- **Error Handling**: Create specific error types for each module using `thiserror` and use `Result<T, E>` for fallible operations
- **Documentation**: Use `///` doc comments for public APIs with examples where helpful
- **Testing**: Place unit tests in same file with `#[cfg(test)]`, integration tests in `tests/` directory

## Testing Guidelines

### Unit Tests

- Place in `#[cfg(test)]` module at bottom of source files
- Test individual functions and edge cases
- Mock external dependencies

### Integration Tests

- Place in `tests/` directory
- Test complete workflows
- Use `criterion` for benchmarks

### GPU Testing

- Use software rendering for CI
- Snapshot testing for visual output
- Performance regression tests

Example:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_executes_in_order() {
        // Test implementation
    }
}
```

## Contributing

### Before Submitting

- Run `cargo fmt` for consistent formatting
- Run `cargo clippy -- -D warnings` for lints
- Ensure all tests pass: `cargo test`
- Update relevant documentation

### Pull Request Process

- Create feature branch from `claude` branch
- Add tests for new functionality
- Update `CLAUDE.md` if adding new patterns
- Reference related task files in PR description
