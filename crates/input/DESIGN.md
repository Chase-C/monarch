# monarch-input Design

## Table of Contents

- [Purpose](#purpose)
- [Design Goals](#design-goals)
- [Layering](#layering)
- [Core Concepts](#core-concepts)
  - [Signals](#signals)
  - [Actions](#actions)
  - [Bindings](#bindings)
  - [Platform Abstraction](#platform-abstraction)
    - [Provided adapters](#provided-adapters)
  - [Input Contexts](#input-contexts)
  - [Multi-Device and Local Multiplayer](#multi-device-and-local-multiplayer)
  - [Action Events](#action-events)
    - [Phase lifecycle](#phase-lifecycle)
- [Binding System](#binding-system)
  - [Sources](#sources)
  - [The `Binding` Descriptor](#the-binding-descriptor)
  - [Conditions: `.precondition()`, `.and()`, and `.after()`](#conditions-precondition-and-and-after)
    - [`.precondition(source)` — prerequisite gate](#preconditionsource--prerequisite-gate)
    - [`.and(binding)` — simultaneous chord](#andbinding--simultaneous-chord)
    - [`.after(binding, window)` — sequential](#afterbinding-window--sequential)
    - [Composability](#composability)
  - [Modifiers](#modifiers)
    - [Axis Processing](#axis-processing)
    - [Timing](#timing)
    - [General](#general)
  - [Signal Resolution](#signal-resolution)
    - [Multi-binding arbitration](#multi-binding-arbitration)
  - [Composite Key Sources](#composite-key-sources)
  - [Evaluation Order and Priority](#evaluation-order-and-priority)
  - [Input Consumption](#input-consumption)
  - [`ActionBuilder` and Registration](#actionbuilder-and-registration)
    - [Disabling event emission](#disabling-event-emission)
  - [Runtime Rebinding](#runtime-rebinding)
    - [Adding and clearing bindings](#adding-and-clearing-bindings)
    - [Inspecting and modifying bindings](#inspecting-and-modifying-bindings)
    - [Listening for input](#listening-for-input)
    - [Serialization](#serialization)
- [Core API (sketch)](#core-api-sketch)
  - [Initialization with default bindings](#initialization-with-default-bindings)
  - [Activating contexts](#activating-contexts)
  - [Polling signals](#polling-signals)
  - [Action events](#action-events-1)
  - [Input event ingestion](#input-event-ingestion-called-by-event-loop-owner)
- [Dependencies](#dependencies)
- [Implementation Phasing](#implementation-phasing)
- [Test Strategy](#test-strategy)
  - [Axis processing pipeline](#axis-processing-pipeline)
  - [Timing modifier lifecycles](#timing-modifier-lifecycles)
  - [Precondition behavior](#precondition-behavior)
  - [Chord, consumption, and context interactions](#chord-consumption-and-context-interactions)
  - [Sequence validation](#sequence-validation)
  - [Multi-binding arbitration](#multi-binding-arbitration-1)
  - [Derive macro expansion](#derive-macro-expansion)
  - [Context switch timing](#context-switch-timing)
  - [Listening mode state transitions](#listening-mode-state-transitions)
  - [Threshold and timing interaction](#threshold-and-timing-interaction)
  - [Composite key normalization](#composite-key-normalization)
  - [Conflict detection](#conflict-detection)
  - [Zero-input frames](#zero-input-frames)
  - [InputSource adapter mapping coverage](#inputsource-adapter-mapping-coverage)
  - [Serialization round-trip](#serialization-round-trip)
  - [`hold_progress()` edge cases](#hold_progress-edge-cases)
  - [Full headless integration](#full-headless-integration)
- [Design Decisions](#design-decisions)

## Purpose

`monarch-input` is the action mapping layer for Monarch applications.
It translates raw physical input (key presses, mouse axes, gamepad
buttons) into typed, game-meaningful **signals** that application code
queries directly. The goal is to fully decouple game logic from
physical input devices.

The crate also provides concrete `InputSource` implementations for
platform backends (winit, SDL3) behind feature flags, so the event
loop owner can translate platform events into monarch-input's
platform-agnostic `InputEvent` type without writing mapping code.

## Design Goals

- **Signals, not buttons**: Game logic asks "is Jump active?" not "is
  Space held?" Actions are typed signals — `bool`, `f32`,
  `[f32; 2]` — not physical device concepts.
- **Compile-time safety**: Actions are user-defined enums with a
  derive macro. Signal types are associated at compile time.
- **Runtime rebindable**: Default bindings are defined at
  initialization, but can be changed at runtime for settings menus,
  accessibility, and user preferences.
- **Event-driven and pollable**: Signal changes emit action events
  automatically. Game code can poll current values or drain events
  — whichever suits the action.
- **Input contexts**: Different game states (gameplay, menu,
  dialogue) have different active binding sets. Context switches
  are explicit.
- **Multi-device**: A single action can be bound to keyboard, mouse,
  and gamepad sources simultaneously. The binding layer resolves
  them transparently.
- **Platform-agnostic core, platform adapters behind feature flags**:
  The core API depends only on `std`. Platform-specific `InputSource`
  implementations are provided behind feature flags (`winit`, `sdl3`).
- **Testable without a window**: Synthetic `InputEvent` values can be
  injected to drive the action mapping system in headless tests.

## Layering

```
Platform (winit / SDL3 / ...)
    │
    │  InputSource impl (provided by monarch-input behind feature flag)
    ▼
Event loop owner     Calls input_source.translate() → InputEvent
    │
    │  input_map.handle()  (one or more times per frame)
    ▼
InputMap<A>          Accumulates input events
    │
    │  input_map.end_frame(now)
    ▼
InputMap<A>          Resolves bindings → typed signals + action events
    │
    ▼
Game code            Polls signals and/or drains action events
```

The event loop owner uses an `InputSource` to translate platform
events into `InputEvent` values, feeds them into the `InputMap`,
and calls `end_frame()` to resolve bindings and emit action events.
Game code then queries the `InputMap` for signal values and events.

## Core Concepts

### Signals

A **signal** is a typed value that an action carries. It is the
universal primitive of the input system. There are three signal
types:

- **`bool`** — discrete on/off. A key press produces `true`,
  release produces `false`. Events fire on every transition.
- **`f32`** — continuous scalar. **Unsigned** sources (gamepad
  triggers, keys mapped to 0.0/1.0) produce values in [0.0, 1.0].
  **Signed** sources (individual stick axes, mouse axes) produce
  values in [-1.0, 1.0]. The source determines the default range;
  `.clamp()` can override it.
- **`[f32; 2]`** — two continuous values. A gamepad stick produces
  signed values (each axis [-1.0, 1.0]). Composite key sources
  (e.g., `Source::wasd()`) produce signed values per axis [-1.0,
  1.0] via key-to-axis aggregation (see **Composite Key Sources**).
  Mouse deltas are unbounded raw displacement (not clamped to any
  range). The `.sensitivity()` modifier can scale them.

The signal type is a property of the action, not the physical input.
The binding layer converts physical inputs into the action's signal
type.

### Actions

An **action** is a user-defined enum variant with an associated
signal type. Actions are defined with a derive macro:

```rust
#[derive(InputActions)]
enum Action {
    #[signal(bool)]
    Jump,

    #[signal(bool)]
    Fire,

    #[signal(f32)]
    Throttle,

    #[signal([f32; 2], rename = "movement")]
    Move,

    #[signal([f32; 2])]
    Look,
}
```

The optional `rename` attribute overrides the generated accessor
and event variant names. This avoids Rust keyword collisions —
without it, `Move` would generate `input.r#move()`. With
`rename = "movement"`, the accessor becomes `input.movement()`
and the event variant becomes `ActionEvent::Movement { .. }`.

The derive macro generates:

1. The `InputActions` trait implementation, which encodes the signal
   type for each variant.
2. A companion **event enum** (`ActionEvent`) where each variant
   carries typed `value` and `prev` fields matching the action's
   signal type.
3. An internal **storage struct** with a concrete typed field per
   action, used by `InputMap` to store current signal values. This
   is never exposed in the public API — it exists so that signal
   storage is fully typed with zero indirection.
4. An **extension trait** (e.g., `ActionAccessors`) with typed
   accessor methods, plus a blanket `impl ActionAccessors for
   InputMap<Action>` block. This is how methods like `input.jump()`
   attach to the generic `InputMap<A>` — the macro generates the
   trait and its implementation in the user's crate, which is valid
   because the trait is local. Callers must import the trait (or
   use a glob import of the crate prelude) to access the typed
   methods.

```rust
// Generated by #[derive(InputActions)] on `Action`:
pub trait ActionAccessors {
    fn jump(&self) -> bool;
    fn fire(&self) -> bool;
    fn throttle(&self) -> f32;
    fn movement(&self) -> [f32; 2];
    fn look(&self) -> [f32; 2];

    // Per-axis accessors for 2D signals
    fn movement_x(&self) -> f32;
    fn movement_y(&self) -> f32;
    fn look_x(&self) -> f32;
    fn look_y(&self) -> f32;

    // Hold progress for any action (returns 0.0
    // if no hold binding is active)
    fn hold_progress(&self, action: Action) -> f32;
}

impl ActionAccessors for InputMap<Action> {
    fn jump(&self) -> bool {
        self.storage::<Action>().jump
    }
    // ...
}
```

Accessor names are the **snake_case** form of the variant name, or
the `rename` value if provided (e.g., `Move` with
`rename = "movement"` → `input.movement()`).

The `InputActions` trait includes an associated type
`type Storage: Default` that the macro sets to the generated
storage struct. `InputMap<A: InputActions>` stores `A::Storage`
directly as a field — no indirection, no `Any`-based downcasting.
This is how the typed accessor methods reach signal values: the
extension trait's `impl ActionAccessors for InputMap<Action>`
casts `self.storage` (which is `A::Storage`) to the concrete
generated struct and reads its fields. Because the storage type
is an associated type, the compiler monomorphizes `InputMap` per
action enum with full type information — zero-cost.

All generated types inherit the **visibility modifier** of the
source action enum. If the user writes `pub(crate) enum Action`,
the macro generates `pub(crate) enum ActionEvent`,
`pub(crate) trait ActionAccessors`, and a `pub(crate)` storage
struct. This prevents leaking private types or breaking
cross-module access.

### Bindings

A **binding** maps a physical input source to an action. Bindings
are configured through the `Binding` descriptor described in the
**Binding System** section below. Default bindings are defined at
initialization and are mutable at runtime for rebinding support.

### Platform Abstraction

`monarch-input` defines its own platform-agnostic physical input
vocabulary: `KeyCode`, `MouseButton`, `GamepadButton`,
`GamepadAxis`, etc. These are monarch-input's own enums — not
re-exports of winit or SDL3 types. This ensures the public API is
stable regardless of which platform backend is in use.

The initial set covers common inputs (alphanumerics, modifiers,
arrows, standard gamepad layout). An `Other(u32)` variant on each
enum provides an escape hatch for unusual inputs without requiring
monarch-input updates.

The `InputSource` trait bridges platform-specific event types into
this vocabulary:

```rust
/// Defined in monarch-input. Implemented per platform behind
/// feature flags.
pub trait InputSource {
    /// The platform's native event type.
    type Event;

    /// Translate a platform event into an InputEvent.
    /// Returns None if the event isn't input-related.
    fn translate(&self, event: &Self::Event) -> Option<InputEvent>;
}
```

`InputEvent` is a struct pairing a timestamp with a physical input
kind. The timestamp is a `Duration` since application start (or
another fixed epoch chosen by the event loop owner), avoiding
`Instant` for portability. Every input event always carries a
timestamp.

```rust
pub struct InputEvent {
    pub kind: InputEventKind,
    pub timestamp: Duration,
}

pub enum InputEventKind {
    Key { code: KeyCode, pressed: bool },
    MouseButton { button: MouseButton, pressed: bool },
    MouseMotion { dx: f64, dy: f64 },
    Scroll { dx: f64, dy: f64 },
    GamepadButton { gamepad: GamepadId, button: GamepadButton, pressed: bool },
    GamepadAxis { gamepad: GamepadId, axis: GamepadAxisKind, value: f32 },
    GamepadConnected { gamepad: GamepadId },
    GamepadDisconnected { gamepad: GamepadId },
}
```

#### Provided adapters

Concrete `InputSource` implementations are provided behind feature
flags:

```toml
# Cargo.toml
[features]
default = []
winit = ["dep:winit"]
sdl3  = ["dep:sdl3"]
```

```rust
// Provided by monarch-input behind the "winit" feature flag
#[cfg(feature = "winit")]
pub struct WinitInputSource {
    app_start: Instant,
}

#[cfg(feature = "winit")]
impl WinitInputSource {
    pub fn new(app_start: Instant) -> Self {
        Self { app_start }
    }
}

#[cfg(feature = "winit")]
impl InputSource for WinitInputSource {
    type Event = winit::event::WindowEvent;

    fn translate(&self, event: &Self::Event) -> Option<InputEvent> {
        let kind = match event {
            WindowEvent::KeyboardInput { event, .. } => {
                InputEventKind::Key {
                    code: map_winit_keycode(event.physical_key),
                    pressed: event.state.is_pressed(),
                }
            }
            WindowEvent::MouseInput { button, state, .. } => {
                InputEventKind::MouseButton {
                    button: map_winit_mouse_button(*button),
                    pressed: state.is_pressed(),
                }
            }
            // ...
            _ => return None,
        };
        // winit does not provide per-event timestamps — synthesize
        // from wall clock. Precision is sub-millisecond in practice.
        Some(InputEvent {
            kind,
            timestamp: Instant::now() - self.app_start,
        })
    }
}
```

Users with custom platform integrations can implement `InputSource`
themselves, or bypass it entirely and construct `InputEvent` values
directly.

### Input Contexts

An **input context** is a named set of action bindings. Only active
contexts are evaluated each frame. Contexts have a priority order
— higher-priority contexts can consume inputs so lower ones don't
see them.

Examples:
- `"gameplay"` — movement, camera, fire, jump
- `"menu"` — navigate, select, back
- `"dialogue"` — advance, skip

The application activates/deactivates contexts as game state
changes. Context switches take effect at the next `end_frame()`
call — see **Activating contexts** in the API sketch below.

Context identifiers are `ContextId` values — a newtype wrapping
`&'static str` with a `const` constructor:

```rust
pub struct ContextId(&'static str);

impl ContextId {
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }
}

// Usage: define contexts as constants
const GAMEPLAY: ContextId = ContextId::new("gameplay");
const MENU: ContextId = ContextId::new("menu");
```

The `const` constructor ensures context identifiers are
compile-time values, preventing accidental use of dynamic
strings. While this does not fully prevent typos across modules,
it encourages centralizing context definitions as named constants
— a typo in a constant name is a compile error. All APIs that
accept context identifiers (`set_active()`, `bind()`,
`clear_bindings()`, etc.) take `ContextId` rather than `&str`.

### Multi-Device and Local Multiplayer

`Source` variants do not carry a device ID — a
`GamepadButton(South)` binding fires regardless of which gamepad
pressed it. This is intentional: a single `InputMap` represents
one logical player's input, not one physical device.

For local multiplayer, the application instantiates **one
`InputMap` per player**. The event loop owner routes `InputEvent`
values to the correct `InputMap` based on `GamepadId` (or
keyboard vs. gamepad assignment):

```rust
// Event loop routes by device
match event.kind {
    InputEventKind::GamepadButton { gamepad, .. }
    | InputEventKind::GamepadAxis { gamepad, .. } => {
        if let Some(player) = player_for_gamepad(gamepad) {
            player.input.handle(event);
        }
    }
    // Keyboard/mouse → player 1 (or configurable)
    _ => player1.input.handle(event),
}
```

This keeps `InputMap` simple (no internal device routing) and
gives the application full control over device-to-player
assignment, which varies by game (some allow keyboard + gamepad
co-op, others restrict it).

### Action Events

Whenever a signal's value changes, the system emits an action event.
Action events are accumulated per frame and drained by game code.
This provides a reactive interface without polling.

The derive macro generates a companion event enum where each variant
carries its typed signal payload directly. No runtime type erasure
or unwrapping is needed — the signal type is encoded in the variant.
Each variant carries a `timestamp`:

```rust
// Given the Action enum above, the macro generates:
enum ActionEvent {
    Jump { value: bool, prev: bool, timestamp: Duration },
    Fire { value: bool, prev: bool, timestamp: Duration },
    Throttle { value: f32, prev: f32, timestamp: Duration },
    Movement { value: [f32; 2], prev: [f32; 2], timestamp: Duration },
    Look { value: [f32; 2], prev: [f32; 2], timestamp: Duration },
}
```

Note that `Move` generates `Movement` due to the `rename` attribute.

The `timestamp` is propagated from the `InputEvent` that triggered
the signal change.

The generated event enum is named by appending `Event` to the
user's action enum name (e.g., `Action` → `ActionEvent`).

Events are strictly **transitional** — they fire only on state
changes, never continuously. This keeps the event queue sparse
and preserves the separation between event-driven (transitions)
and pollable (continuous state) interfaces. For actions consumed
exclusively via polling (e.g., mouse-driven camera look), event
emission can be disabled entirely — see **Disabling event
emission** under **ActionBuilder and Registration**.

```rust
// Bool binding lifecycle:
// Frame N (press):   Jump { value: true,  prev: false }
// Frame M (release): Jump { value: false, prev: true  }

// f32 binding (gamepad trigger):
// Frame N (press):   Throttle { value: 0.3, prev: 0.0 }
// Frame N+1:         Throttle { value: 0.7, prev: 0.3 }
// Frame N+2:         Throttle { value: 0.0, prev: 0.7 }
```

Transitions are self-evident from the `value` and `prev` fields
— `prev: false, value: true` is activation, the reverse is
deactivation.

Game code drains action events for the frame and pattern-matches
on the variant:

```rust
for event in input.events() {
    match event {
        ActionEvent::Jump { value: true, .. } => {
            self.player.start_jump();
        }
        ActionEvent::Movement { value, .. } => {
            self.player.set_move_dir(value);
        }
        _ => {}
    }
}
```

For `bool` signals, events fire on `false → true` and `true → false`
transitions. For `f32` and `[f32; 2]` signals, events fire when the
value changes (subject to epsilon/threshold configuration).

#### Phase lifecycle

All event variants include a `phase: Phase` field that communicates
the binding's lifecycle state:

```rust
pub enum Phase {
    /// The binding's trigger was just activated (pressed).
    /// Only emitted for bindings with timing modifiers.
    Started,
    /// The binding's timing condition was met (e.g., hold
    /// duration reached). For bindings without timing modifiers,
    /// this is the only phase emitted — on both activation and
    /// deactivation.
    Completed,
    /// The trigger was released before the timing condition
    /// was met (e.g., released during a hold wind-up).
    /// Only emitted for bindings with timing modifiers.
    Canceled,
}
```

The three-phase lifecycle (`Started`, `Completed`, `Canceled`) is
reserved for bindings **with** timing modifiers. These phases
mark transition points in the timing state machine:

```rust
// .hold(500ms) phase lifecycle:
// Frame 1 (press):     Started    — begin charge animation
// Frame N (500ms):     Completed  — execute heavy attack
// (if released early): Canceled   — abort charge
```

For bindings **without** timing modifiers, only `Completed` is
emitted — on activation and on deactivation. This keeps game
code for non-timed actions simple.

For continuous state during a hold wind-up (e.g., updating a
charge bar every frame), **poll** instead of draining events:

```rust
// Polling: returns 0.0..=1.0 based on hold elapsed / duration
let progress: f32 = input.hold_progress(Action::HeavyAttack);
self.ui.set_charge_bar(progress);
```

`hold_progress()` returns `0.0` when not held, ramps linearly
to `1.0` at the hold threshold, and stays at `1.0` while the
hold condition is satisfied. It is available for any action via
the generated extension trait as `input.hold_progress(action)`.
If the action has no active `.hold()` binding, it returns `0.0`.
The progress is computed as `clamp(elapsed / hold_duration, 0.0,
1.0)`, where `elapsed` is the difference between the original
press event's timestamp and the `now` value passed to
`end_frame()`.

## Binding System

Bindings connect physical input sources to actions. The binding
system is built on a single composable primitive — the `Binding`
descriptor — which unifies simple bindings, chords, sequences,
and timing conditions into one model.

### Sources

A **source** identifies a physical input. Sources are values of
the `Source` enum, expressed in monarch-input's platform-agnostic
vocabulary (see **Platform Abstraction** above):

```rust
pub enum Source {
    /// A keyboard key.
    Key(KeyCode),
    /// A mouse button.
    MouseButton(MouseButton),
    /// Mouse motion (2D delta).
    MouseDelta,
    /// A single axis of mouse motion.
    MouseAxis(Axis),
    /// Scroll wheel (2D delta).
    Scroll,
    /// A single axis of scroll.
    ScrollAxis(Axis),
    /// A gamepad button.
    GamepadButton(GamepadButton),
    /// A single gamepad axis (trigger, one stick axis).
    GamepadAxis(GamepadAxisKind),
    /// Both axes of a gamepad stick (2D).
    GamepadStick(GamepadStick),
    /// Multiple keys composed into a 2D signal.
    CompositeKeys(CompositeKeysMap),
}

pub enum Axis { X, Y }
```

The binding layer converts source values into the action's signal
type automatically. A `Key` source produces `true`/`false` for a
`bool` action, `0.0`/`1.0` for an `f32` action, etc. Invalid
conversions (e.g., binding a `Key` directly to an `[f32; 2]`
action without axis composition) are caught at bind time.

`Source` implements `Into<Binding>`, so a bare source can be
passed anywhere a `Binding` is expected. This keeps simple cases
free of boilerplate.

**Mouse delta and framerate**: `MouseDelta` and `MouseAxis`
provide **raw accumulated deltas** for the frame — the sum of
all `MouseMotion` events received since the last `end_frame()`.
These values are **displacement**, not velocity — they represent
how far the mouse moved, not how fast. At higher framerates, each
frame accumulates less displacement, but the total displacement
over any time period sums to the same physical distance regardless
of frame count.

For camera rotation, the standard approach is to treat the delta
directly as angular displacement: `rotation_angle = delta *
sensitivity`. This is inherently framerate-independent because
the sum of per-frame deltas equals the total physical motion. Do
**not** multiply mouse deltas by `dt` — that would make camera
sensitivity inversely proportional to framerate.

`InputMap` does not normalize mouse deltas. The `.sensitivity()`
modifier scales the raw delta but does not change this contract.
`end_frame()` resets the mouse delta and scroll accumulators to
zero.

### The `Binding` Descriptor

A `Binding` is a self-contained value that fully describes how a
physical input maps to an action signal. It consists of:

- A **trigger** — the source that drives the signal value.
- Zero or more **preconditions** — sources that must be active
  when the trigger fires (checked against current physical state).
- Zero or more **conditions** — chords (`.and()`) and sequences
  (`.after()`) that participate in the binding's lifecycle.
- Optional **modifiers** — axis processing, timing, and
  consumption settings.

`Binding::new(source)` creates a binding with the given source
as its trigger. Modifiers and conditions are chained onto it:

```rust
Binding::new(MouseDelta)
    .sensitivity(2.0)

Binding::new(GamepadStick(GamepadStick::Right))
    .dead_zone(0.1)
    .curve(AxisCurve::Quadratic)
```

### Conditions: `.precondition()`, `.and()`, and `.after()`

Conditions compose bindings. There are three condition types,
distinguished by **when** and **how** the condition is evaluated:

- `.precondition(source)` — the source must already be active
  when the trigger fires. A point-in-time check against current
  physical input state.
- `.and(binding)` — the condition must be simultaneously active
  with the trigger. Press order does not matter.
- `.after(binding, window)` — the condition must have completed
  before the trigger, within a time window.

Both `.and()` and `.after()` accept `impl Into<Binding>`, so
conditions can be bare sources for simple cases or full `Binding`
descriptors with their own timing and modifiers.

#### `.precondition(source)` — prerequisite gate

The source must be **already active** when the trigger fires.
Unlike `.and()`, press order matters — the precondition must be
satisfied *before* the trigger activates. This models modifier
keys and ambient state that gates a binding without being part
of the gesture itself:

```rust
// Ctrl+W — Ctrl must be held before W is pressed
Binding::new(Key(KeyCode::W))
    .precondition(Key(KeyCode::ControlLeft))

// Ctrl+Shift+S — multiple preconditions compose freely
Binding::new(Key(KeyCode::S))
    .precondition(Key(KeyCode::ControlLeft))
    .precondition(Key(KeyCode::ShiftLeft))
```

Preconditions take a `Source`, not a `Binding` — they cannot
carry timing modifiers or their own conditions. They are pure
predicates: "is this source active right now?"

**Context independence**: Because preconditions check current
physical input state rather than tracking activation history,
they work correctly across context switches. If `Ctrl` is held
when a context activates, bindings gated on
`.precondition(Key(ControlLeft))` are immediately available —
it does not matter when or why `Ctrl` was pressed:

```rust
// Menu context activates while Ctrl is already held.
// Pressing W immediately fires this binding.
ctx.action(Action::CloseTab)
    .bind(Binding::new(Key(KeyCode::W))
        .precondition(Key(KeyCode::ControlLeft)));
```

Preconditions are checked each time the binding's trigger is
evaluated, gating the entire binding progression. If a
precondition becomes unsatisfied mid-sequence (e.g., Ctrl is
released during a double-tap), the sequence fails:

```rust
// Double-tap W while Ctrl is held — if Ctrl is released
// between the two taps, the double-tap does not complete.
Binding::new(Key(KeyCode::W))
    .double_tap(Duration::from_millis(300))
    .precondition(Key(KeyCode::ControlLeft))
```

#### `.and(binding)` — simultaneous chord

All chord members must be **simultaneously active** for the
binding to fire. Press order does not matter — the chord is
satisfied when all members are held at the same time, regardless
of which was pressed first. This models compound actions where
every input is a deliberate part of the gesture:

```rust
// Shift+Click heavy attack — press Shift then Click,
// or Click then Shift, both work.
Binding::new(MouseButton(MouseButton::Left))
    .and(Key(KeyCode::ShiftLeft))

// Three-key chord
Binding::new(MouseButton(MouseButton::Left))
    .and(Key(KeyCode::ControlLeft))
    .and(Key(KeyCode::ShiftLeft))
```

**Context scoping**: Unlike preconditions, chord state is scoped
to the binding's context lifecycle. If `Shift` was held for
unrelated reasons in a previous context, activating a new context
with a `Shift+Click` chord requires re-pressing `Shift` — the
held state from the prior context does not carry over. This
prevents accidental chord activation from stale input that was
intended for a different context.

**Choosing between `.precondition()` and `.and()`**: Use
`.precondition()` for modifier keys and ambient state (Ctrl, Alt,
Shift as keyboard modifiers) — situations where the key is held
as background context and the user expects it to work regardless
of when it was pressed. Use `.and()` for compound gestures where
every input is an intentional part of the action (Shift+Click for
heavy attack, two buttons pressed together for a combo) — the
inputs form a single deliberate interaction.

#### `.after(binding, window)` — sequential

The condition must have been **completed** within `window`
before the trigger fires. The time window is a parameter of
`.after()` itself, keeping each sequential condition
self-contained — important when multiple `.after()` conditions
have different windows:

```rust
// Press South after West within 500ms → dive attack
Binding::new(GamepadButton(GamepadButton::South))
    .after(GamepadButton(GamepadButton::West), Duration::from_millis(500))

// Hold heavy attack after a quick parry → riposte
Binding::new(MouseButton(MouseButton::Left))
    .hold(Duration::from_millis(400))
    .after(
        Binding::new(MouseButton(MouseButton::Right))
            .tap(Duration::from_millis(150)),
        Duration::from_millis(600),
    )
```

Sequences are **lenient** by default — unrelated physical inputs
between the condition and the trigger do not invalidate the
sequence. This fits the common case (e.g., double-tap W to sprint
should not break because A was pressed in between).

For fighting-game-style combos where intermediate inputs should
invalidate the chain, `.strict()` opts in to strict sequence
validation. Any physical input that does not match the next
expected step in the sequence flushes the window:

```rust
// Lenient (default): A, C, B still fires
Binding::new(Key(KeyCode::B))
    .after(Key(KeyCode::A), Duration::from_millis(500))

// Strict: A, C, B does NOT fire — C interrupts the sequence
Binding::new(Key(KeyCode::B))
    .after(Key(KeyCode::A), Duration::from_millis(500))
    .strict()
```

#### Composability

All three condition types compose freely with each other and
with timing modifiers. `.and()` and `.after()` accept
`Into<Binding>`, so any binding can be a condition of another
binding. `.precondition()` accepts a `Source` and gates the
entire binding progression:

```rust
// Precondition + timing: double-tap W while Ctrl is held
Binding::new(Key(KeyCode::W))
    .double_tap(Duration::from_millis(300))
    .precondition(Key(KeyCode::ControlLeft))

// Chord + timing: double-tap W as a simultaneous gesture
// with Shift (press order doesn't matter)
Binding::new(Key(KeyCode::W))
    .double_tap(Duration::from_millis(300))
    .and(Key(KeyCode::ShiftLeft))

// Precondition + sequence: Ctrl held, then A → B
Binding::new(Key(KeyCode::B))
    .after(Key(KeyCode::A), Duration::from_millis(500))
    .precondition(Key(KeyCode::ControlLeft))

// Sequence of two chords within a window
Binding::new(Key(KeyCode::B))
    .and(Key(KeyCode::ShiftLeft))
    .after(
        Binding::new(Key(KeyCode::A))
            .and(Key(KeyCode::ShiftLeft)),
        Duration::from_millis(500),
    )
```

### Modifiers

Modifiers configure how a binding's raw source value is processed
before it becomes the action's signal. All modifiers are methods
on `Binding`.

#### Axis Processing

Available on bindings whose trigger produces continuous values
(`f32` or `[f32; 2]`):

| Modifier | Summary |
|---|---|
| `.dead_zone(f32)` | Remapping dead zone. Radial for `[f32; 2]`. |
| `.dead_zone_per_axis(f32)` | Per-axis remapping dead zone for `[f32; 2]`. |
| `.outer_dead_zone(f32)` | Upper remapping threshold. Compensates for worn sticks. |
| `.sensitivity(f32)` | Multiplier applied to the source value. |
| `.curve(AxisCurve)` | Response curve: `Linear`, `Quadratic`, `Logarithmic`. |
| `.invert()` | Negate the axis value. `.invert_x()` / `.invert_y()` for individual axes. |
| `.clamp(f32, f32)` | Hard clamp to bounds. No remapping. |
| `.normalize()` | Clamp `[f32; 2]` vector length to 1.0. |

Processing order: dead zone → outer dead zone → curve →
sensitivity → invert → clamp → normalize.

**Dead zones** use **remapping**, not hard cutoffs. Values below
the threshold produce `0.0`; values at or above are smoothly
remapped so the live range fills `[0.0, 1.0]` (unsigned) or
`[-1.0, 1.0]` (signed):

- **Unsigned `f32`**: `output = (value - threshold) / (1.0 - threshold)`
- **Signed `f32`**: the absolute value is remapped using the
  formula above, and the sign is preserved.
- **`[f32; 2]` (`.dead_zone()`)**: **Radial** — the vector
  magnitude is remapped and the direction is preserved. This
  avoids the diamond-shaped movement artifact of per-axis dead
  zones.
- **`[f32; 2]` (`.dead_zone_per_axis()`)**: Each axis is
  independently remapped using the signed `f32` formula. Use
  when radial behavior is not desired.

**Outer dead zone** also remaps. Values above the threshold
produce `1.0` (or `-1.0` for the negative end of signed axes).
The live range between the inner and outer thresholds is remapped
to `[0.0, 1.0]`: `output = (value - inner) / (outer - inner)`.
This compensates for worn gamepad sticks that physically max out
below `1.0` (e.g., `.dead_zone(0.1).outer_dead_zone(0.9)` remaps
`[0.1, 0.9]` → `[0.0, 1.0]`).

**Curve** is applied to the remapped value after dead zone
processing. `Linear` (default) passes through unchanged.
`Quadratic` squares the value (preserving sign), giving finer
control at low deflections. `Logarithmic` provides the inverse
— more sensitivity at low deflections, less at high.

**Clamp** is a **hard clamp** — values outside the range are
capped to the bounds with no remapping. Default is `[0.0, 1.0]`
for unsigned, `[-1.0, 1.0]` for signed axes. Useful for
constraining output after `.sensitivity()` scaling (e.g.,
sensitivity of `2.0` with `.clamp(-1.0, 1.0)` chops excess
rather than compressing the curve).

**Normalize** clamps the `[f32; 2]` vector length to a maximum
of `1.0`, preventing diagonal overshoot (e.g., W+D producing
magnitude ~1.41). Applied after all other processing.

#### Timing

Timing modifiers add temporal conditions to the binding's trigger.
They use `InputEvent` timestamps, so timing is based on when the
physical input occurred, not when `end_frame()` runs.

| Modifier | Summary |
|---|---|
| `.hold(Duration)` | Fires after the trigger is held for at least the duration. |
| `.tap(Duration)` | Fires on release if held for less than the duration. |
| `.double_tap(Duration)` | Fires when the trigger is pressed twice within the duration. |

**`.hold(Duration)`** — Fires only after the trigger has been
held continuously for at least the duration. Deactivates on
release. **Phases**: `Started` on the initial press (begin
charge animation, etc.), `Completed` when the hold duration
elapses (execute the action), `Canceled` if released before the
duration is reached (abort charge). On release **after** the
hold was satisfied, a second `Completed` is emitted to signal
deactivation (the signal transitions from active to default).

**`.tap(Duration)`** — Fires on release, but only if the trigger
was held for less than the duration. Complement of `.hold()`.
**Phases**: `Started` on the initial press, `Completed`
on release if the press duration was shorter than the threshold
(execute the action), `Canceled` on release if the press duration
exceeded the threshold (tap window missed). `Canceled` fires at
the moment of **release**, not when the threshold is crossed
while the key is still held — the system waits for release to
determine the outcome.

**`.double_tap(Duration)`** — Fires when the trigger is pressed
twice within the duration. **Phases**: `Started` on the
first press (allows anticipatory feedback, e.g., a visual hint
that a double-tap is in progress), `Completed` on the second
press within the window (execute the action — signal remains
active until release), `Canceled` if the window expires without
a second press.

`.hold()` and `.tap()` are complementary — together they allow
the same physical input to drive different actions based on press
duration:

```rust
// Quick click → light attack
ctx.action(Action::LightAttack)
    .bind(Binding::new(MouseButton(MouseButton::Left))
        .tap(Duration::from_millis(200)));

// Long press → heavy attack
ctx.action(Action::HeavyAttack)
    .bind(Binding::new(MouseButton(MouseButton::Left))
        .hold(Duration::from_millis(500)));
```

**UX note**: `.tap()` inherently introduces input lag. Because
the system must wait to determine whether the press will exceed
the tap threshold, a `.tap()` action cannot fire on the physical
press event — it is delayed until release. In latency-sensitive
contexts (e.g., an attack in an action game), this delay can feel
sluggish. Consider whether tap/hold disambiguation is worth the
latency tradeoff for the specific action, or whether separate
buttons would provide better responsiveness.

#### General

| Modifier | Description |
|---|---|
| `.consumes()` | Consume the physical input — lower-priority contexts will not see it (see **Input Consumption** below). |
| `.threshold(f32)` | Minimum absolute signal change required to emit an action event. Default is `0.01` for `f32` and `[f32; 2]` signals (filters sub-perceptual jitter). At exactly the threshold, the event fires (inclusive). Not applicable to `bool` signals. Threshold filtering applies to **event emission only** — it does not affect signal value tracking or timing modifier activation state. A signal oscillating near the threshold during a `.hold()` does not reset the hold timer. |
| `.priority(i32)` | Override automatic specificity-based evaluation order. Higher values are evaluated first. Default is `0` (use specificity). See **Evaluation Order and Priority**. |
| `.strict()` | Strict sequence validation for `.after()` conditions. Unrelated inputs between steps invalidate the sequence. Default is lenient. |

### Signal Resolution

The **trigger** source determines the signal value produced by a
binding:

- **`bool` actions**: The signal is `true` when the trigger is
  active and all conditions (preconditions, chords, sequences)
  are satisfied, `false` otherwise.
- **`f32` actions**: The trigger's continuous value is passed
  through (after axis processing). Conditions act as gates — the
  signal is `0.0` if any condition is unsatisfied.
- **`[f32; 2]` actions**: Same as `f32`, but with two axes from
  the trigger source.

#### Multi-binding arbitration

When multiple bindings for the same action are active
simultaneously (e.g., gamepad stick and WASD both bound to Move),
the binding producing the **highest magnitude** signal wins. For
`f32` signals, this is the absolute value. For `[f32; 2]` signals,
this is the vector magnitude. For `bool` signals, any active
binding producing `true` wins (logical OR).

This avoids signal overshoot from accumulation and produces
natural behavior — if the player is lightly tilting the stick
(0.3) while also holding W (1.0), the W key's full-strength
value takes over.

### Composite Key Sources

`Source` includes a `CompositeKeys` variant for mapping multiple
discrete keys to an `[f32; 2]` signal:

```rust
pub enum Source {
    // ... other variants ...

    /// Multiple keys composed into a 2D signal.
    CompositeKeys(CompositeKeysMap),
}

/// Maps keys to axis contributions. SmallVec avoids heap
/// allocation for the common case (WASD = 4 entries).
pub struct CompositeKeysMap {
    pub mappings: SmallVec<[(KeyCode, Axis, f32); 4]>,
}
```

Named constructors provide the common layouts:

| Constructor | Maps To |
|---|---|
| `Source::wasd()` | W(+Y), S(-Y), A(-X), D(+X) |
| `Source::arrows()` | Up(+Y), Down(-Y), Left(-X), Right(+X) |

Because `CompositeKeys` is a `Source` variant — not syntactic
sugar over multiple bindings — modifiers on the binding apply to
the **aggregated** `[f32; 2]` result naturally. `.consumes()`
consumes all constituent keys. `.sensitivity()`, `.dead_zone()`,
and other axis modifiers apply to the composed signal, not
per-key. Timing modifiers (`.hold()`, `.tap()`) apply to the
composite as a whole (active when any constituent key is held).

**Aggregation**: Positive-direction keys (W, D) contribute `+1.0`
on their axis; negative-direction keys (S, A) contribute `-1.0`.
When both directions on an axis are held, they sum to `0.0`
(cancellation). The aggregated vector is then passed through the
normal axis processing pipeline.

For multi-binding arbitration, the aggregated `[f32; 2]`
magnitude is compared against other bindings for the same action.

`Source::wasd()` and `Source::arrows()` do **not** auto-apply
any modifiers — they produce the raw aggregated vector. Without
`.normalize()`, diagonal input (e.g., W+D) produces `[1.0, 1.0]`
(magnitude ~1.41), which causes the classic "strafe-running" bug
where diagonal movement is ~41% faster than orthogonal movement.
Add `.normalize()` on the binding to prevent this:

```rust
ctx.action(Action::Move)
    .bind(Binding::new(Source::wasd()).normalize())
    .bind(Binding::new(GamepadStick(GamepadStick::Left))
        .dead_zone(0.15));
```

Both use physical `KeyCode` values (scan codes), so they map to
physical key positions regardless of keyboard layout (AZERTY,
QWERTZ, etc.). This is correct for game input but may surprise
users who expect character-based mapping.

Custom compositions use `CompositeKeysMap` directly for arbitrary
key-to-axis mappings (e.g., IJKL).

Since `Source` implements `Into<Binding>`, composite sources chain
with modifiers naturally.

### Evaluation Order and Priority

Within a context, bindings are evaluated in **specificity order**:
bindings with more conditions (`.precondition()` / `.and()` /
`.after()`) are evaluated before simpler bindings. This ensures
that `Shift+Click` is evaluated before a bare `Click` without
requiring the user to manage ordering manually.

An explicit `.priority(i32)` modifier overrides specificity when
set. Higher values are evaluated first. Default is `0` (use
automatic specificity). This is useful for runtime-rebound
bindings where declaration order is meaningless, or when the
automatic ordering isn't what you want:

```rust
// Automatic: HeavyAttack (1 condition) evaluates before
// Attack (0 conditions) due to higher specificity.
ctx.action(Action::HeavyAttack)
    .bind(Binding::new(MouseButton(MouseButton::Left))
        .and(Key(KeyCode::ShiftLeft))
        .consumes());

ctx.action(Action::Attack)
    .bind(Binding::new(MouseButton(MouseButton::Left))
        .consumes());

// Override: force a bare binding to evaluate first.
ctx.action(Action::Parry)
    .bind(Binding::new(MouseButton(MouseButton::Right))
        .priority(100)
        .consumes());
```

Ties at equal priority and specificity are resolved by
**declaration order** — earlier `.bind()` calls evaluate first.
This order is stable across frames.

### Input Consumption

Bindings are non-consuming by default — the same physical input
can fire actions in multiple active contexts. `.consumes()` on a
binding prevents subsequent bindings (both within the same context
and in lower-priority contexts) from seeing that physical input
for the remainder of the frame.

Consumption is resolved during `end_frame()`. Between contexts,
evaluation follows context priority order (first in the active
list = highest priority). Within a context, evaluation follows
the specificity / `.priority()` order described above. When a
consuming binding fires, its trigger source is removed from the
input set before evaluating subsequent bindings — including
bindings for other actions in the same context. This enables
patterns like `Shift+Click` consuming Click so that a bare
`Click` binding on a different action in the same context does
not fire.

```rust
ctx.action(Action::Fire)
    .bind(Binding::new(MouseButton(MouseButton::Left))
        .consumes());
```

### `ActionBuilder` and Registration

`ctx.action(action)` returns an `ActionBuilder`. Its `.bind()`
method accepts `impl Into<Binding>` — either a bare `Source` or
a fully configured `Binding` descriptor — and returns
`&mut ActionBuilder` for chaining:

```rust
ctx.action(Action::Jump)
    .bind(Key(KeyCode::Space))                     // bare Source
    .bind(GamepadButton(GamepadButton::South));    // bare Source

ctx.action(Action::Look)
    .bind(Binding::new(MouseDelta)                 // full Binding
        .sensitivity(2.0))
    .bind(Binding::new(GamepadStick(GamepadStick::Right))
        .dead_zone(0.1)
        .curve(AxisCurve::Quadratic));
```

#### Disabling event emission

By default, every signal change emits an action event. For actions
that are consumed exclusively via polling (e.g., mouse-driven camera
look), event emission can be disabled per-action per-context with
`.events(false)`:

```rust
ctx.action(Action::Look)
    .events(false)
    .bind(Binding::new(MouseDelta).sensitivity(2.0))
    .bind(Binding::new(GamepadStick(GamepadStick::Right))
        .dead_zone(0.1)
        .curve(AxisCurve::Quadratic));
```

When events are disabled, the signal is still resolved and pollable
— only `ActionEvent` emission is suppressed. This is useful for
continuous signals like mouse look, where the value changes nearly
every frame and the resulting events would be pure overhead if no
consumer matches on them.

The setting is per-context: the same action can have events enabled
in one context and disabled in another. It is also runtime-mutable
via `input.set_events(context, action, enabled)` for the same
reasons bindings are mutable at runtime.

### Runtime Rebinding

Bindings are data (`Action → Vec<Binding>`) and can be inspected
and modified at runtime for settings menus and user preferences.

#### Adding and clearing bindings

```rust
// Clear existing bindings for an action in a context
input.clear_bindings(GAMEPLAY, Action::Jump);

// Set new binding
input.bind(GAMEPLAY, Action::Jump, Key(KeyCode::Enter));

// Add additional binding without clearing
input.bind(GAMEPLAY, Action::Jump, GamepadButton(GamepadButton::East));
```

#### Inspecting and modifying bindings

`input.bindings()` returns a read-only slice of the current
bindings for an action in a context. `Binding` provides getter
methods (`.get_sensitivity()`, `.get_dead_zone()`, etc.) so a
settings UI can display current values. To modify, clone the
binding, apply changes, and replace the full set with
`input.set_bindings()`:

```rust
// Read current bindings
let bindings = input.bindings(GAMEPLAY, Action::Look);

// Display in UI
for (i, b) in bindings.iter().enumerate() {
    ui.label(format!("Binding {}: {:?}", i, b.source()));
    ui.slider("Sensitivity", b.get_sensitivity());
}

// Update a binding's sensitivity from a UI slider
let mut bindings = input.bindings(GAMEPLAY, Action::Look).to_vec();
bindings[1] = bindings[1].clone().sensitivity(new_value);
input.set_bindings(GAMEPLAY, Action::Look, bindings);
```

#### Listening for input

For rebinding UIs ("Press any key..."), the `InputMap` provides
a listening mode that captures the next physical input as a
`Source` instead of evaluating bindings:

```rust
impl<A: InputActions> InputMap<A> {
    /// Enter listening mode. While listening, `handle()` captures
    /// the next physical input instead of evaluating bindings.
    /// Pass `ListenFilter::Any` to capture any input, or a
    /// specific filter to restrict by device type.
    pub fn start_listening(&mut self, filter: ListenFilter);

    /// Returns the captured source if a physical input has been
    /// received since `start_listening()`. Returns `None` if
    /// still waiting. Clears listening mode on success.
    pub fn poll_listen(&mut self) -> Option<Source>;

    /// Cancel listening mode without capturing.
    pub fn stop_listening(&mut self);
}

pub enum ListenFilter {
    /// Capture any physical input.
    Any,
    /// Only keyboard keys.
    Keyboard,
    /// Only mouse buttons and axes.
    Mouse,
    /// Only gamepad buttons and axes.
    Gamepad,
}
```

A typical rebinding flow in a settings menu:

```rust
// User clicks "Rebind Jump"
input.start_listening(ListenFilter::Any);

// Each frame, check for captured input
if let Some(source) = input.poll_listen() {
    input.clear_bindings(GAMEPLAY, Action::Jump);
    input.bind(GAMEPLAY, Action::Jump, source);
}
```

While listening, `handle()` still processes events (so the
captured input has correct timestamps), but `end_frame()` skips
binding evaluation. This prevents the captured input from
accidentally triggering game actions.

#### Serialization

Binding configuration can be serialized/deserialized for
persisting user keybinds (via serde behind the `serde` feature
flag). Conflicting bindings (same physical input bound to multiple
actions in one context) are allowed. Conflicts can be detected
on demand via `input.conflicts(context)`, which returns a
`Vec<BindingConflict>` describing each overlap. A conflict is
defined as two bindings for different actions whose **trigger
sources** overlap, ignoring conditions — `Key(S)` and
`Binding::new(Key(S)).and(Key(ControlLeft))` are reported as a
conflict even though the chord only fires when Ctrl is held.
This is conservative (may over-report) but safe for settings UIs.
Consumption and condition evaluation handle the actual runtime
behavior — conflict detection is purely informational. This is opt-in
— `bind()` and `set_bindings()` do not report conflicts inline,
keeping their return types clean for chaining. A typical settings
UI checks for conflicts after applying a rebinding:

```rust
input.bind(GAMEPLAY, Action::Jump, source);
let conflicts = input.conflicts(GAMEPLAY);
if !conflicts.is_empty() {
    ui.show_conflict_warning(&conflicts);
}
```

## Core API (sketch)

### Initialization with default bindings

```rust
let mut input = InputMap::<Action>::new(|bind| {
    bind.context(GAMEPLAY, |ctx| {
        ctx.action(Action::Jump)
            .bind(Key(KeyCode::Space))
            .bind(GamepadButton(GamepadButton::South));

        ctx.action(Action::Fire)
            .bind(MouseButton(MouseButton::Left))
            .bind(GamepadButton(GamepadButton::RightTrigger2));

        ctx.action(Action::Move)
            .bind(Binding::new(Source::wasd()).normalize())
            .bind(Binding::new(GamepadStick(GamepadStick::Left))
                .dead_zone(0.15));

        ctx.action(Action::Look)
            .events(false)
            .bind(Binding::new(MouseDelta)
                .sensitivity(2.0))
            .bind(Binding::new(GamepadStick(GamepadStick::Right))
                .dead_zone(0.1)
                .curve(AxisCurve::Quadratic));

        ctx.action(Action::Throttle)
            .bind(Binding::new(GamepadAxis(GamepadAxisKind::LeftTrigger))
                .dead_zone(0.05));
    });

    bind.context(MENU, |ctx| {
        ctx.action(Action::Jump)   // reuse as "select"
            .bind(Key(KeyCode::Enter))
            .bind(GamepadButton(GamepadButton::South));

        // Ctrl+W closes the menu — Ctrl may already be held
        // when the menu context activates.
        ctx.action(Action::Fire)   // reuse as "close"
            .bind(Binding::new(Key(KeyCode::W))
                .precondition(Key(KeyCode::ControlLeft)));
    });
});
```

### Activating contexts

```rust
input.set_active(&[GAMEPLAY]);

// Pause menu opened
input.set_active(&[MENU]);

// Layered contexts (HUD over gameplay)
const HUD: ContextId = ContextId::new("hud");
input.set_active(&[GAMEPLAY, HUD]);
```

`set_active()` takes effect at the next `end_frame()` call.
When a context is activated, its bindings' chord and timing state
starts fresh — held keys from a prior context do not count toward
`.and()` chords or timing modifiers in the new context. This
prevents stale input from accidentally triggering actions (e.g.,
a key held for sprinting in gameplay should not immediately
satisfy a hold-to-drop binding in a menu). Preconditions are
unaffected by context switches — they check current physical
input state at evaluation time regardless of when the input
occurred.

Events accumulated via `handle()` before the context switch are
evaluated against the newly active contexts when `end_frame()`
runs. In practice this is rarely an issue because context
switches typically happen between frames (after `end_frame()`
and before the next `handle()` calls). If mid-frame context
switching is needed, call `end_frame()` to flush pending events
before switching.

### Polling signals

The derive macro generates typed accessor methods on `InputMap<Action>`,
so each action returns its associated signal type directly:

```rust
let jumping: bool = input.jump();
let throttle: f32 = input.throttle();
let movement: [f32; 2] = input.movement(); // renamed via #[signal]

// Individual axis access for 2D signals
let move_x: f32 = input.movement_x();
let move_y: f32 = input.movement_y();
```

### Action events

`events()` returns a borrowing iterator over the current frame's
action events. Events are populated by `end_frame()` and cleared
at the start of the next `end_frame()` call. Multiple consumers
can iterate per frame without losing events:

```rust
// System 1: player controller
for event in input.events() {
    match event {
        ActionEvent::Jump { value: true, .. } => {
            self.player.start_jump();
        }
        ActionEvent::Throttle { value, .. } => {
            self.engine.set_throttle(value);
        }
        _ => {}
    }
}

// System 2: audio — same events are still available
for event in input.events() {
    match event {
        ActionEvent::Jump { value: true, .. } => {
            audio.play("jump_sfx");
        }
        _ => {}
    }
}
```

### Input event ingestion (called by event loop owner)

```rust
impl<A: InputActions> InputMap<A> {
    /// Feed a physical input event translated via InputSource.
    pub fn handle(&mut self, event: InputEvent);

    /// Resolve all active bindings and emit action events.
    /// Called once per frame after all input events are fed.
    ///
    /// `now` is the current frame time as a `Duration` since the
    /// same epoch used for `InputEvent` timestamps. This is used
    /// to evaluate timing modifiers (`.hold()`, `.tap()`,
    /// `.double_tap()`, `.after()`) and to compute `hold_progress()`.
    ///
    /// Also resets per-frame accumulators (mouse delta, scroll delta).
    pub fn end_frame(&mut self, now: Duration);
}
```

Accepting an explicit timestamp makes timing deterministic and
testable — tests can advance time precisely without wall-clock
dependence. The event loop owner typically computes `now` as
`Instant::now() - app_start`, the same epoch used for `InputEvent`
timestamps.

**Event ordering**: Events fed via `handle()` are processed in
call order — timestamps are metadata, not used for reordering.
Identical timestamps are valid and processed in call order.
`handle()` calls after `end_frame()` accumulate into the next
frame.

**State pruning**: `end_frame()` prunes expired sequence and
timing state (e.g., `.after()` windows that have elapsed,
completed `.double_tap()` counters). Memory for timing state is
bounded by the number of active bindings with timing modifiers,
not by input history length.

## Dependencies

- Core: `std` only
- `monarch-input-macros`: proc-macro crate for `#[derive(InputActions)]`
- `winit` (optional, feature-gated): `WinitInputSource` adapter
- `sdl3` (optional, feature-gated): `Sdl3InputSource` adapter
- `serde` (optional, feature-gated): serialization for binding configs

## Implementation Phasing

The design originally planned two phases (v0.1: core signals and
bindings, v0.2: timing modifiers and `Phase`), but the initial
implementation shipped all features together:

- `bool`/`f32`/`[f32; 2]` signals, `Binding` with
  `.precondition()`, `.and()`, and `.after()` conditions
  (including `.strict()`), axis processing pipeline, input
  contexts with consumption, derive macro (extension trait,
  event enum, storage struct), `InputSource` adapters, listening
  mode, timing modifiers (`.hold()`, `.tap()`, `.double_tap()`),
  `Phase` lifecycle (`Started`/`Completed`/`Canceled`), and
  `hold_progress()`.

**Current limitation:** `.after()` conditions detect trigger
activation (press), not timed completion. A condition with
`.tap(150ms)` fires when the key is pressed, not when the tap
completes. Evaluating nested timing modifiers in conditions would
require per-condition timing state machines — this is deferred as
a future enhancement.

## Test Strategy

The binding system has high combinatorial complexity. The following
test categories ensure correctness across the interaction surface.
All tests use synthetic `InputEvent` injection and explicit
timestamps via `end_frame(now)` — no windowing system or wall-clock
dependence required.

### Axis processing pipeline

Unit tests with known inputs and expected outputs for each stage
of the processing chain (dead zone → outer dead zone → curve →
sensitivity → invert → clamp → normalize). Tests should cover
boundary values (exactly at dead zone threshold, exactly at outer
dead zone), the radial vs. per-axis dead zone distinction, and
verify the fixed processing order.

### Timing modifier lifecycles

Unit tests for each timing modifier's `Phase` state machine:
- `.hold(duration)`: Started on press → Completed after duration
  elapses → release before duration produces Canceled.
- `.tap(duration)`: Started on press, release within duration →
  Completed, release after duration → Canceled.
- `.double_tap(window)`: second press within window → fires;
  second press outside window → does not fire.

Tests use explicit timestamps to control timing precisely.

### Precondition behavior

Integration tests for `.precondition()`:
- Precondition source held before trigger press → binding fires.
- Trigger pressed before precondition source → binding does not
  fire (order-dependent).
- Precondition held before context activation → binding fires
  immediately on trigger press in the new context (context
  independence).
- Precondition released mid-sequence (e.g., during a double-tap
  window) → sequence fails.
- Multiple preconditions: all must be satisfied simultaneously.
- Precondition on a timing binding (`.hold()`, `.tap()`): the
  precondition is checked at each evaluation point, not just
  initial activation.

### Chord, consumption, and context interactions

Integration tests for:
- A consuming chord in a high-priority context suppresses the
  bare trigger in a lower-priority context.
- Non-consuming bindings fire across multiple active contexts.
- Intra-context consumption: a consuming binding prevents other
  actions in the same context from seeing the input.
- Specificity ordering: `Shift+Click` evaluates before bare
  `Click` without explicit priority.

### Sequence validation

Integration tests for `.after()` sequences:
- Lenient (default): unrelated inputs between steps do not
  invalidate the chain.
- Strict (`.strict()`): an unrelated input between steps
  flushes the sequence window.
- Expired windows: the condition completed too long ago.

### Multi-binding arbitration

Property-based tests verifying that when multiple bindings for the
same action are active, the highest-magnitude signal wins (`f32`
absolute value, `[f32; 2]` vector magnitude, `bool` logical OR).

### Derive macro expansion

Compile-time tests via `trybuild` (or equivalent) for:
- Correct `ActionEvent` enum generation with typed fields.
- `rename` attribute produces expected accessor and event names.
- Visibility modifiers propagate to all generated types.
- Compile-error diagnostics for invalid signal types and missing
  attributes.

### Context switch timing

Verify that `set_active()` mid-frame applies to the next
`end_frame()`: accumulate events under one context set, switch
contexts, call `end_frame()`, and assert events are evaluated
against the new context set. Additionally:
- Chord state (`.and()`) does not carry over: holding Shift in
  context A, switching to context B with a `Shift+Click` chord,
  and clicking does not fire — Shift must be re-pressed.
- Precondition state does carry over: holding Ctrl in context A,
  switching to context B with a `.precondition(Ctrl)` binding,
  and pressing the trigger fires immediately.
- Timing state (`.hold()`) does not carry over: holding a key
  in context A, switching to context B with a `.hold(2s)` binding
  on the same key, does not immediately complete the hold.

### Listening mode state transitions

- Enter listening mode, feed input, verify no action events emit.
- `poll_listen()` returns the correct `Source` and clears mode.
- After exiting listening mode, normal binding evaluation resumes.
- `stop_listening()` without input leaves no residual state.

### Threshold and timing interaction

Verify that `.threshold()` filtering interacts correctly with
timing modifiers: a signal oscillating around the threshold
during a `.hold()` should not reset the hold timer (threshold
filtering gates event emission, not activation tracking).

### Composite key normalization

Feed simultaneous W+D key presses through a
`Binding::new(Source::wasd()).normalize()` binding, verify the
resulting `[f32; 2]` signal has magnitude <= 1.0. Without
`.normalize()`, verify the raw magnitude is ~1.41. Also test
W+S cancellation (Y axis = 0.0).

### Conflict detection

Bind the same physical source to two different actions in one
context, verify `input.conflicts(context)` returns the correct
overlap. Verify no-conflict case returns empty vec.

### Zero-input frames

Call `end_frame()` with no preceding `handle()` calls. Verify:
mouse/scroll deltas are zero, active `.hold()` timers continue
advancing based on the `now` parameter, signal values for held
keys remain stable, no spurious events are emitted.

### InputSource adapter mapping coverage

Exhaustive mapping tests for each provided adapter (winit, SDL3),
verifying every platform input variant maps to the expected
monarch-input `KeyCode`/`MouseButton`/`GamepadButton`. Use
snapshot-style tests (table of input/output pairs) to catch
regressions when upstream crate versions change.

### Serialization round-trip

For each modifier and condition type, create a `Binding` with
that modifier, serialize via serde, deserialize, and assert
structural equality. Include a composite test with all modifiers
active simultaneously. Test that deserialized bindings behave
identically to originals when evaluated through
`handle()` → `end_frame()` → poll/events.

### `hold_progress()` edge cases

Verify `hold_progress()` returns `0.0` after the trigger is
released, regardless of whether the hold completed or was
canceled. Verify it returns `0.0` for actions without any
`.hold()` binding. Verify it ramps linearly during the hold
window and clamps to `1.0` after the hold duration is reached.

### Full headless integration

End-to-end tests exercising the complete flow: construct
`InputEvent` values → `handle()` → `end_frame(now)` → poll
signals and drain action events. Covers context activation,
rebinding, and listening mode.

## Design Decisions

This section records rationale and tradeoffs not already covered
in the body of the document. For behavioral details, see the
relevant sections above.

1. **Per-binding axis processing** — Each binding configures its
   own dead zone, sensitivity, and curve independently, rather
   than per-action. This allows different processing for the same
   action depending on input source (e.g., mouse sensitivity vs
   gamepad dead zone + curve for "look").

2. **Conflicting bindings allowed** — The same physical input can
   be bound to multiple actions in one context. Conflicts are
   detected on demand via `input.conflicts(context)` rather than
   inline on `bind()`, keeping mutation methods clean for chaining.
   Settings UIs check for conflicts after applying rebindings.

3. **No runtime type erasure** — No `SignalValue` enum exists.
   Signal types are resolved entirely at compile time via the
   derive macro's generated storage struct and extension trait.
   This eliminates a class of match-arm bugs and enables the
   compiler to optimize signal storage layout.

4. **Lenient sequences by default** — `.after()` does not require
   strict input ordering because the common case (double-tap W to
   sprint) should tolerate unrelated inputs in between. `.strict()`
   is the opt-in for fighting-game-style combos where intermediate
   inputs must invalidate the chain.

5. **Polling-based listening mode** — `start_listening()` /
   `poll_listen()` uses polling rather than callbacks because
   Monarch's frame-driven model means the game loop stays in
   control with no closure lifetime issues.

6. **Clone-modify-replace for binding inspection** — `Binding` is
   an immutable descriptor. Settings UIs read values via getters,
   clone to modify, and replace via `set_bindings()`. This avoids
   partial-mutation bugs and keeps `Binding` consistent as a value
   type.

7. **No per-frame `Ongoing` phase** — Events are strictly
   transitional. Continuous hold progress (charge bars, animation
   blending) uses `hold_progress()` polling instead. This
   prevents event queue flooding and preserves the separation
   between event-driven and pollable interfaces.

8. **Highest-magnitude arbitration** — Chosen over accumulation
   (which causes overshoot) and last-write-wins (which is
   order-dependent). Magnitude comparison produces natural
   behavior for the common case of gamepad + keyboard both
   bound to the same action.

9. **No device IDs in `Source`** — Keeps `InputMap` simple as
   "one logical player's input." Device-to-player assignment
   varies too much between games to internalize. The application
   routes events by `GamepadId` at the event loop level.

10. **Preconditions vs. chords** — `.precondition()` and `.and()`
    both gate a binding on additional sources, but serve different
    use cases. Preconditions check current physical input state at
    evaluation time — they are order-dependent (must be active
    before the trigger) and context-independent (survive context
    switches). Chords track simultaneous activation as part of
    the binding's lifecycle — they are order-independent (any press
    order satisfies them) and context-scoped (reset on context
    switch). This separation ensures that modifier keys (Ctrl, Alt)
    work immediately in a newly activated context, while compound
    gestures (Shift+Click) require a fresh interaction, preventing
    stale input from a prior context from leaking into the new one.

11. **Touch input out of scope for v1** — Gestures and multi-touch
    have fundamentally different semantics that don't map cleanly
    to the signal model. May require extending the source or signal
    model in a future version.
