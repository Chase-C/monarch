# `CLAUDE.md` - Monarch Game Development Platform

## Project Context

Monarch is a Rust game development platform with (currently) two main components:
- **monarch-core**: Task system with sequential/parallel composition macros and event loop
- **monarch-gpu**: Vulkan-based graphics API with resource management and rendering

### File Structure

```
monarch/
├── Cargo.toml          # Workspace configuration
├── CLAUDE.md           # Project documentation and AI instructions
└── crates/             # Main workspace members
    ├── core/           # Task system and event loop
    └── gpu/            # Graphics abstraction layer
└── tasks/              # Task management system
    ├── task_<id>_*.md  # Task description files
    └── completed/      # Completed tasks
```

## Build System & Commands

This is a Rust workspace project using Cargo:

```bash
# Build the entire workspace
cargo build

# Build a specific crate
cargo test -p monarch-core
cargo test -p monarch-gpu

# Run tests
cargo test

# Run tests for specific crate
cargo test -p <crate_name>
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

## Tasks

The task management system, implemented in the `tasks/` subdirectory, is used to track completed, ongoing and future work in the Monarch project. This system is designed to work seamlessly with Claude Code sessions, providing clear context and scope for development work.

### Workflow Overview

1. **Planning**: Create detailed `task_<id>_*.md` files when ready to implement specific work items
2. **Implementation**: Claude Code sessions use task files as context and implementation guides
3. **Completion**: Finished tasks are moved to `completed/` with implementation notes and outcomes

### Task Files

Each task file (`task_<id>_*.md`) corresponds to a single, well-defined task that is intended to be implemented by an invocation of Claude Code. These files contain:

#### Required Sections

- **Objective**: Clear, concise goal statement
- **Context**: Background information and architectural considerations
- **Acceptance Criteria**: Specific, testable requirements for completion
- **Implementation Notes**: Suggested approaches, potential pitfalls, related code locations

#### Optional Sections

- **Dependencies**: Prerequisites or related tasks
- **Testing Requirements**: Specific tests that should be added or updated
- **Documentation Updates**: Changes needed in docs or examples
- **Performance Considerations**: Expected impact on performance characteristics

### Task Lifecycle

```mermaid
graph LR
    A[Create task_<id>_*.md] --> B[Claude Implementation]
    B --> C[Testing & Validation]
    C --> D[completed/task_<id>_*.md]
```

### Naming Convention

Task files follow the pattern: `task_<id>_<short_description>.md`

- **id**: Sequential numeric identifier (001, 002, etc.)
- **short_description**: Brief, hyphenated description of the work (e.g., `vulkan_compute_shaders`, `memory_allocator_optimization`)

### Integration with Development

Task files should be consulted at the start of Claude Code sessions to:
- Provide immediate context about the work to be done
- Ensure alignment with project goals and architecture
- Guide implementation decisions and testing approaches
- Maintain consistency with established patterns

If a task file does not exist for a user query, ask if one should be created.
