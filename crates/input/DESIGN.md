# monarch-input Design

`monarch-input` is Monarch's action-mapping layer. It translates raw
physical input into typed gameplay signals such as `Jump`, `Throttle`,
`Movement`, and `Look`.

Gameplay code should not know whether `Jump` came from Space, a mouse
button, or a gamepad button. It should poll typed action values or react
to action transitions.

## Overview

The crate has two core runtime objects:

- `InputState`: raw physical state for one logical input stream,
  usually one player.
- `InputMap<A>`: bindings, resolved action values, and action events
  for one action enum `A`.

Applications may create many maps for the same `InputState`, such as
`gameplay`, `menu`, and `hud`. The application decides which maps are
active each frame by choosing which maps receive events and ticks.
Maps are independent: there is no built-in cross-map priority,
consumption, layering, or registration.

For focus stacks, keep cross-map consumption in the application event
pump. `InputState` still sees the event; lower layers only receive it if
higher layers do not claim it.

```rust
raw.handle(&event);

let mut consumed = false;
if ui_active {
    ui.handle(&event, &raw);
    consumed = ui_consumes(&event); // application/UI policy
}
if gameplay_active && !consumed {
    gameplay.handle(&event, &raw);
}
```

When a map is skipped for a modal layer, reactivate it with the
`clear_pending()` / `sync()` pattern described below.

The core API is platform-agnostic and depends only on `std`. Optional
`winit` and `sdl3` adapters translate platform events into
`monarch-input`'s `InputEvent` values.

## Core Concepts

### Input flow

For each platform input event, the application:

1. translates it into an `InputEvent`,
2. sends it to `InputState`,
3. sends it to each active `InputMap`,
4. ticks each active map once at the end of the frame,
5. reads typed accessors and/or iterates action events.

```text
Platform event
    │
    ▼
InputSource::translate(...) -> Option<InputEvent>
    │
    ▼
raw.handle(&event)
    │
    ├─ gameplay.handle(&event, &raw)   if gameplay active
    ├─ menu.handle(&event, &raw)       if menu active
    └─ hud.handle(&event, &raw)        if hud active

End of frame:
    gameplay.tick(now, dt)
    read gameplay accessors / gameplay.events()
```

`InputState` is the authoritative physical snapshot. Maps consult it
for held-state queries, preconditions, and level-source values while
maintaining their own timing, chord, sequence, delta-accumulator, and
event state.

### Actions and signals

Actions are user-defined enum variants annotated with an action kind.
The action kind determines the signal type and binding family.

| Attribute | Signal | Meaning |
|---|---:|---|
| `#[discrete]` | `bool` | binary active/inactive action |
| `#[trigger]` | `f32` in `[0, 1]` | non-negative sustained intensity |
| `#[axis(level)]` | `f32` in `[-1, 1]` | signed sustained intensity |
| `#[axis(delta)]` | `f32` unbounded | per-frame displacement |
| `#[vector(level)]` | `[f32; 2]` in `[-1, 1]` per axis | 2D sustained intensity |
| `#[vector(delta)]` | `[f32; 2]` unbounded | 2D per-frame displacement |

`level` and `delta` are intentionally different semantics:

- **Level** sources report sustained bounded state: keys, buttons,
  triggers, and sticks.
- **Delta** sources report accumulated per-frame displacement: mouse
  motion and scroll.

Crossing between these families requires an explicit converted binding
constructor, such as `DeltaBinding2D::integrated(...)` or
`AxisBinding1D::differentiated(...)`, so the `dt` semantics are visible
at the binding site.

### Events

Action events are transitional. They report action-level changes, not a
per-frame stream of current state.

```rust
pub enum Phase {
    Activated,
    Deactivated,
    Changed,
}
```

- `Activated` / `Deactivated` are used by discrete actions.
- `Changed` is used by continuous actions when the resolved value moves
  by at least the effective threshold.
- Current state is read through typed accessors.
- Public event emission can be disabled per action per map with
  `.events(false)`; current-state and edge accessors still update.

## Quickstart

```rust
#[derive(InputActions)]
enum Action {
    #[discrete]      Jump,
    #[discrete]      Fire,
    #[trigger]       Throttle,
    #[vector(level)] Movement,
    #[vector(delta)] Look,
}

let mut raw = InputState::new();

let mut gameplay = InputMap::<Action>::new(|m| {
    m.jump()
        .bind(Key(KeyCode::Space))
        .bind(Gamepad(GamepadButton::South));

    m.fire()
        .bind(Mouse(MouseButton::Left))
        .bind(ButtonSource::threshold(
            GamepadTrigger::Right,
            Hysteresis::new(0.5, 0.4),
        ));

    m.throttle()
        .bind(GamepadTrigger::Left)
        .bind(Key(KeyCode::W)); // Button -> Trigger widening

    m.movement()
        .bind(AxisBinding2D::new(
            AxisSource2D::wasd(),
            AxisOptions2D {
                normalize: true,
                ..Default::default()
            },
        ))
        .bind(AxisBinding2D::new(
            AxisSource2D::stick(GamepadStick::Left),
            AxisOptions2D {
                dead_zone: Some(DeadZone2D::radial(0.1)),
                ..Default::default()
            },
        ));

    m.look()
        .events(false)
        .bind(DeltaBinding2D::new(
            DeltaSource2D::MouseDelta,
            DeltaOptions2D {
                sensitivity: 2.0,
                ..Default::default()
            },
        ))
        .bind(DeltaBinding2D::integrated(
            AxisBinding2D::new(
                AxisSource2D::stick(GamepadStick::Right),
                AxisOptions2D {
                    dead_zone: Some(DeadZone2D::radial(0.1)),
                    ..Default::default()
                },
            ),
            DeltaOptions2D::default(),
        ));
});

// Per platform event:
if let Some(event) = input_source.translate(&platform_event) {
    raw.handle(&event);
    gameplay.handle(&event, &raw);
}

// End of frame:
gameplay.tick(now, dt);

if gameplay.jump_pressed() {
    player.start_jump();
}

let movement = gameplay.movement();
let look_delta = gameplay.look();
```

Simple one-source bindings keep the `.bind(source)` shorthand. Anything
with gesture structure, preconditions, consumption, or non-default value
processing uses an explicit binding descriptor.

## Driving Input

### Frame API

```rust
impl InputState {
    pub fn new() -> Self;
    pub fn handle(&mut self, event: &InputEvent);
    pub fn reset(&mut self);
}

impl<A: InputActions> InputMap<A> {
    pub fn handle(&mut self, event: &InputEvent, state: &InputState);
    pub fn tick(&mut self, now: Duration, dt: Duration);
    pub fn sync(&mut self, state: &InputState);
    pub fn clear_pending(&mut self);
    pub fn events(&self) -> impl Iterator<Item = &A::Event>;
}
```

`now` and `dt` are supplied by the application. Both use the same epoch
as `InputEvent::timestamp`. `Instant` does not appear in the public API.

### Event ordering

Events are processed in call order. Timestamps are metadata, not a
reordering mechanism. Identical timestamps are valid and preserve call
order.

Maps must see events in the same order as `InputState`. The normal
pattern is therefore:

```rust
raw.handle(&event);
for map in active_maps {
    map.handle(&event, &raw);
}
```

### Tick semantics

`tick(now, dt)` is the frame boundary for a map. It:

- advances timers,
- expires chord and sequence windows,
- resolves continuous bindings,
- coalesces `Changed` events to at most one per action,
- moves edge events produced during `handle()` into the public event
  buffer,
- resets per-frame delta accumulators,
- refreshes accessor caches.

Continuous bindings sample `InputState` during `handle()` and `sync()`.
`tick()` resolves them from the most recent samples and does not re-read
raw state.

Applications should read a map only after ticking it for the current
frame.

### Event buffers

Maps maintain two event buffers:

- a **pending** buffer populated during `handle()` and `sync()` by
  edge-driven transitions,
- a **public** buffer returned by `events()`.

At the start of `tick()`, the public buffer is cleared. The map then
moves pending events into the public buffer, emits timer-driven events,
emits coalesced `Changed` events, and clears pending events.

`events()` is non-destructive. Multiple systems may iterate it between
ticks.

Coalesced `Changed` events use the `now` passed to `tick()` as their
timestamp. Direct edge events use the triggering `InputEvent` timestamp.
Timer-driven events use the `now` of the tick that fires them.
Transitions queued by `sync()` have no originating input event; they use
the `now` of the next `tick()` that publishes them.

### Reset and synchronization

`InputState::reset()` clears held physical state and listening state. It
is used for focus loss or any situation where physical state should be
discarded.

Because maps keep edge-driven state, raw reset must be made visible to
active maps:

```rust
raw.reset();
for map in active_maps {
    map.sync(&raw);
}
for map in active_maps {
    map.tick(now, dt);
}
```

`sync(&raw)` reevaluates bindings against the current raw snapshot and
queues any resulting action transitions. After a raw reset, this lets
previously active actions emit `Deactivated` during the next tick.

`InputMap::clear_pending()` has narrower semantics. It clears pending
holds, taps, double-taps, sequences, chord windows, and deferred chord
queues. It does not clear raw physical state, resolved action values,
previous-frame values, or the public event buffer. Use it when a map is
reactivated after skipping events and should forget partial gestures
without forcing held actions to neutral.

### Active and inactive maps

A map is active for a frame if the application forwards events to it
and ticks it at frame end.

If a map stops receiving events, its edge-driven state may become stale:
pending taps, partial sequences, and half-formed chords may no longer
match user intent. Unless preserving that pending state is deliberate,
reactivate it with a reset-style sync, preceded by `clear_pending()`:

```rust
map.clear_pending();
map.sync(&raw);
map.tick(now, dt);
```

`clear_pending()` forgets partial gestures; `sync()` and `tick()`
reconcile current held state and publish any resulting transitions.

Plain held-state checks and preconditions observe the current
`InputState` snapshot on the next event because they query `InputState`
directly. Integrated level-to-delta bindings use only ticks in which the
map was active; missed frames do not back-fill motion.

## Actions and Generated API

### Defining actions

```rust
#[derive(InputActions)]
enum Action {
    #[discrete]      Jump,
    #[discrete]      Fire,
    #[trigger]       Throttle,
    #[axis(level)]   Steering,
    #[axis(delta)]   Zoom,
    #[vector(level)] Movement,
    #[vector(delta)] Look,
}
```

The `(level)` / `(delta)` suffix is mandatory on `axis` and `vector`.
`#[discrete]` and `#[trigger]` have no delta counterpart and therefore
carry no suffix.

Variant names must produce valid snake_case Rust method names. If a
variant would become a keyword after snake-casing, choose a different
variant name, such as `Movement` instead of `Move`.

### Generated surface

The user-facing trait the macro implements is intentionally small:

```rust
pub trait InputActions: Copy + 'static {
    type Storage: Default;
    type Event;

    fn kind(self) -> ActionKind;
    fn variants() -> &'static [Self];
}
```

`A::Storage` is a generated, opaque type accessed only through the
generated accessor trait. `A::Event` is the generated companion event
enum (named by appending `Event`).

The derive macro generates:

- an `InputActions` implementation,
- the opaque `Storage` type for action values,
- the companion event enum,
- an accessor trait implemented for `InputMap<Action>`,
- per-action `MapBuilder` methods such as `m.jump()` and `m.look()`.

Illustrative generated API:

```rust
pub trait ActionAccessors {
    fn jump(&self) -> bool;
    fn jump_pressed(&self) -> bool;
    fn jump_released(&self) -> bool;

    fn throttle(&self) -> f32;
    fn movement(&self) -> [f32; 2];
    fn movement_x(&self) -> f32;
    fn movement_y(&self) -> f32;
    fn movement_magnitude(&self) -> f32;

    fn look(&self) -> [f32; 2];
}

impl<'a> MapBuilder<'a, Action> {
    pub fn jump(&mut self)     -> ButtonActionBuilder<'_, Action>;
    pub fn throttle(&mut self) -> TriggerActionBuilder<'_, Action>;
    pub fn movement(&mut self) -> Axis2DActionBuilder<'_, Action>;
    pub fn look(&mut self)     -> Delta2DActionBuilder<'_, Action>;
}
```

The generated event enum has one variant per action. Discrete events
carry the phase and timestamp; continuous events also carry the resolved
value for that tick. For the Quickstart enum:

```rust
pub enum ActionEvent {
    Jump { phase: Phase, timestamp: Duration },
    Fire { phase: Phase, timestamp: Duration },
    Throttle { phase: Phase, value: f32, timestamp: Duration },
    Movement { phase: Phase, value: [f32; 2], timestamp: Duration },
    Look { phase: Phase, value: [f32; 2], timestamp: Duration },
}
```

The accessor trait is generated in the user's crate, so callers must
import it, or a prelude that re-exports it, to call `input.jump()`.

`InputMap<A>` stores `A::Storage` directly. The type is opaque and only
the generated accessor trait reads it; normal typed access does not use
a runtime `SignalValue` enum or `Any` dispatch.

For `#[discrete]` actions, `_pressed()` and `_released()` return `true`
when the corresponding `Activated` or `Deactivated` transition occurred
for the current tick. This edge cache is independent of public event
emission, so these accessors still update when `.events(false)` is set.

## Raw Input and Platform Abstraction

`monarch-input` defines its own physical input vocabulary:
`KeyCode`, `MouseButton`, `GamepadButton`, `GamepadAxisKind`, and
related enums. These are not re-exports of backend types. Each enum has
an `Other(u32)` escape hatch for uncommon backend-specific values.

```rust
pub trait InputSource {
    type Event;

    fn translate(&self, event: &Self::Event) -> Option<InputEvent>;
}

pub struct InputEvent {
    pub kind: InputEventKind,
    pub timestamp: Duration,
}

pub enum InputEventKind {
    Key { code: KeyCode, pressed: bool },
    MouseButton { button: MouseButton, pressed: bool },
    MouseMotion { dx: f32, dy: f32 },
    Scroll { dx: f32, dy: f32 },
    GamepadButton { gamepad: GamepadId, button: GamepadButton, pressed: bool },
    GamepadAxis { gamepad: GamepadId, axis: GamepadAxisKind, value: f32 },
    GamepadConnected { gamepad: GamepadId },
    GamepadDisconnected { gamepad: GamepadId },
}

pub struct GamepadId(pub u64);
```

`GamepadId` derives `Copy`, `Clone`, `Hash`, `Eq`, `PartialEq`, and
`Debug` so it can be used as a `HashMap` key for player routing.

`MouseMotion` and `Scroll` are unbounded per-event displacement.
`GamepadAxis` is bounded sustained level state.

`GamepadDisconnected` clears all held buttons, triggers, and axes for
that gamepad in `InputState`. Maps that receive the disconnect event
reevaluate affected bindings against the cleared snapshot and queue any
transitions required by normal action semantics. Discrete actions may
emit `Deactivated`; level actions may emit neutral `Changed` events if
thresholds are crossed; delta actions do not synthesize a stopped-motion
event. No per-button release events are synthesized. Pending gesture
state rooted on the disconnected gamepad is invalidated to avoid ghost
activations on reconnect.

An `InputState` represents one logical player's raw input stream.
Gamepad IDs appear in `InputEvent`; routing gamepad events to the
correct player-owned `InputState` is the application's responsibility.
Source values inside maps do not carry player IDs.

```rust
struct PlayerInput {
    raw: InputState,
    gameplay: InputMap<Action>,
}

let mut players: Vec<PlayerInput> = vec![player_one, player_two];
let gamepad_owner: HashMap<GamepadId, usize> = /* app assignment */;

if let Some(event) = source.translate(&platform_event) {
    let target = match &event.kind {
        InputEventKind::GamepadButton { gamepad, .. }
        | InputEventKind::GamepadAxis { gamepad, .. }
        | InputEventKind::GamepadConnected { gamepad }
        | InputEventKind::GamepadDisconnected { gamepad } => {
            gamepad_owner.get(gamepad).copied()
        }
        _ => Some(0), // app policy for keyboard/mouse
    };

    if let Some(player) = target {
        let input = &mut players[player];
        input.raw.handle(&event);
        input.gameplay.handle(&event, &input.raw);
    }
}
```

Feature-gated adapters:

```toml
[features]
default = []
winit = ["dep:winit"]
sdl3 = ["dep:sdl3"]
serde = ["dep:serde"]
```

`winit` does not expose per-event timestamps, so the provided adapter
synthesizes them from `Instant::now() - app_start`. Backends that do
provide timestamps can map them into the application-chosen epoch.

## Sources and Bindings

### Source families

Sources are split by physical character.

| Family | Range | Semantic | Physical examples |
|---|---|---|---|
| `ButtonSource` | binary | level | keys, mouse buttons, gamepad buttons, thresholded sources |
| `TriggerSource` | `[0, 1]` | level | gamepad triggers, widened buttons |
| `AxisSource1D` | `[-1, 1]` | level | stick axes, composed positive/negative inputs |
| `AxisSource2D` | `[-1, 1]` per axis | level | sticks, WASD, arrows |
| `DeltaSource1D` | unbounded | delta | mouse axis, scroll axis |
| `DeltaSource2D` | unbounded | delta | mouse motion, scroll vector |

Common constructors and helpers:

| API | Result |
|---|---|
| `ButtonSource::Key(code)` | binary key source |
| `ButtonSource::Mouse(button)` | binary mouse-button source |
| `ButtonSource::Gamepad(button)` | binary gamepad-button source |
| `ButtonSource::threshold(source, hysteresis)` | binary source from trigger/axis magnitude |
| `ButtonSource::per_step(source, threshold)` | binary source from accumulated delta steps |
| `TriggerSource::trigger(trigger)` | gamepad trigger |
| `TriggerSource::positive_half(axis)` | rectified positive half of a signed axis |
| `AxisSource1D::stick_axis(stick, axis)` | one signed stick axis |
| `AxisSource1D::axis(pos, neg)` | signed axis from two trigger-like inputs |
| `AxisSource2D::stick(stick)` | 2D gamepad stick |
| `AxisSource2D::vector(x, y)` | 2D level vector from two 1D axes |
| `AxisSource2D::wasd()` | `D/A` for X, `W/S` for Y |
| `AxisSource2D::arrows()` | arrow-key movement |
| `DeltaSource1D::MouseAxis(axis)` | one mouse-motion axis |
| `DeltaSource1D::ScrollAxis(axis)` | one scroll axis |
| `DeltaSource1D::positive_half(source)` | rectified positive half of a 1D delta source |
| `DeltaSource1D::negative_half(source)` | rectified negative half of a 1D delta source, sign-flipped to positive |
| `DeltaSource2D::MouseDelta` | 2D mouse motion |
| `DeltaSource2D::Scroll` | 2D scroll |
| `DeltaSource2D::vector(x, y)` | 2D delta vector from two delta axes |

`Axis` is the 1D selector used by mouse, scroll, and stick axes:

```rust
pub enum Axis { X, Y }
```

For boundaries that need runtime dispatch, `Source` erases the family:

```rust
pub enum Source {
    Button(ButtonSource),
    Trigger(TriggerSource),
    Axis1D(AxisSource1D),
    Axis2D(AxisSource2D),
    Delta1D(DeltaSource1D),
    Delta2D(DeltaSource2D),
}
```

Typed composition APIs use typed source families. `Source` is for
serialization, listening, conflict reporting, and other boundaries that
need to inspect the family at runtime.

### Source conversions

Implicit widenings preserve semantics and expand range:

```text
ButtonSource -> TriggerSource -> AxisSource1D
```

A held button reads as `1.0` on a trigger and as a non-negative value on
a signed axis. These conversions happen automatically at `.bind()` sites
when the target binding accepts the wider family.

Explicit conversions are visible because they narrow information or
cross semantic boundaries:

| API | From | To | Meaning |
|---|---|---|---|
| `TriggerSource::positive_half(axis)` | `AxisSource1D` | `TriggerSource` | rectify signed axis to `[0, 1]` |
| `ButtonSource::threshold(source, hysteresis)` | non-button source | `ButtonSource` | hysteresis on magnitude |
| `ButtonSource::per_step(source, threshold)` | delta source | `ButtonSource` | one binary edge per accumulated step |
| `DeltaBinding1D::integrated(axis, options)` | level binding | delta binding | multiply sampled level by frame `dt` |
| `DeltaBinding2D::integrated(axis, options)` | level binding | delta binding | multiply sampled level by frame `dt` |
| `AxisBinding1D::differentiated(delta, options)` | delta binding | level binding | divide accumulated delta by frame `dt` |
| `AxisBinding2D::differentiated(delta, options)` | delta binding | level binding | divide accumulated delta by frame `dt` |

`integrated` and `differentiated` are binding constructors, not source
constructors, because they need the frame `dt` supplied to `tick()` and
because the source family keeps its own value options before conversion.

`integrated` evaluates the embedded level binding first. Normalize,
clamp, or dead-zone that binding there; the integrated result is the
level binding's processed value scaled by frame `dt`, with no additional
bounding from the outer delta options.

```rust
// Stick as mouse-look displacement.
DeltaBinding2D::integrated(
    AxisBinding2D::new(
        AxisSource2D::stick(GamepadStick::Right),
        AxisOptions2D {
            dead_zone: Some(DeadZone2D::radial(0.1)),
            ..Default::default()
        },
    ),
    DeltaOptions2D {
        sensitivity: 0.5,
        ..Default::default()
    },
)

// Mouse as a level-semantic axis.
AxisBinding1D::differentiated(
    DeltaBinding1D::new(
        DeltaSource1D::MouseAxis(Axis::X),
        DeltaOptions1D {
            sensitivity: 0.01,
            ..Default::default()
        },
    ),
    AxisOptions1D {
        clamp: Some(-1.0..=1.0),
        ..Default::default()
    },
)
```

Mixed level/delta composition inside one source is not supported.
Compose within one source family, or bind multiple converted bindings to
the same action and let action arbitration choose the resolved value.

### Discretizers

`ButtonSource::threshold(source, hysteresis)` creates a `ButtonSource`
with hysteresis:

- crossing above `hysteresis.press` activates,
- falling to or below `hysteresis.release` deactivates,
- values between thresholds preserve previous binary state,
- `release <= press` is required,
- 1D sources compare `abs(value)`,
- 2D sources compare vector magnitude.

```rust
pub struct Hysteresis {
    pub press: f32,
    pub release: f32,
}

impl Hysteresis {
    pub const fn new(press: f32, release: f32) -> Self;
}
```

`ButtonSource::per_step(source, threshold)` is for scroll detents, mouse
flicks, and similar "one edge per N units" patterns. It accumulates
signed delta magnitude and emits a binary edge each time the absolute
accumulator crosses the threshold. Each step is momentary and produces an
`Activated` / `Deactivated` pair with the timestamp of the event that
crossed the threshold. The resulting button is unsigned; for
direction-aware behavior, wrap the source in `DeltaSource1D::positive_half`
or `negative_half` and bind each rectified source separately.

The hysteresis and per-step accumulator state lives per binding instance
inside each `InputMap`. Descriptors remain immutable, and the same
source descriptor used by multiple bindings or maps does not share this
runtime state.

Constructors assert finite, non-negative thresholds and valid hysteresis
ordering. Runtime-loaded descriptors use `try_` validation instead.

### Binding descriptors

Each action kind has one native binding descriptor.

| Binding type | For action | Source family | Value options |
|---|---|---|---|
| `ButtonBinding` | `#[discrete]` | `ButtonPattern` | none |
| `TriggerBinding` | `#[trigger]` | `TriggerSource` | `TriggerOptions` |
| `AxisBinding1D` | `#[axis(level)]` | `AxisSource1D` | `AxisOptions1D` |
| `AxisBinding2D` | `#[vector(level)]` | `AxisSource2D` | `AxisOptions2D` |
| `DeltaBinding1D` | `#[axis(delta)]` | `DeltaSource1D` or integrated `AxisBinding1D` | `DeltaOptions1D` |
| `DeltaBinding2D` | `#[vector(delta)]` | `DeltaSource2D` or integrated `AxisBinding2D` | `DeltaOptions2D` |

Simple sources implement `Into` for their native binding descriptor with
default options, so common defaults stay concise:

```rust
m.jump().bind(Key(KeyCode::Space));

m.throttle()
    .bind(GamepadTrigger::Left)
    .bind(Key(KeyCode::W)); // ButtonSource widens to TriggerBinding
```

Use explicit descriptors when a binding has a gesture, preconditions,
button consumption, or non-default value options:

```rust
m.look().bind(DeltaBinding2D::new(
    DeltaSource2D::MouseDelta,
    DeltaOptions2D {
        sensitivity: 2.0,
        ..Default::default()
    },
));
```

Continuous binding descriptors pair a source, value options, and shared
binding options:

```rust
pub struct TriggerBinding {
    pub source: TriggerSource,
    pub value: TriggerOptions,
    pub options: BindingOptions,
}

pub struct AxisBinding2D {
    pub source: AxisSource2D,
    pub value: AxisOptions2D,
    pub options: BindingOptions,
}
```

Each continuous binding has a concise `new(source, value_options)`
constructor with default `BindingOptions`, plus an explicit
`with_options(source, value_options, binding_options)` constructor when
preconditions or priority are needed.

Per-action `.bind()` accepts only the matching binding descriptor family,
so mismatched action families fail to compile in the static path.

### Button patterns and binding options

Button bindings are composed from an explicit pattern plus options:

```rust
pub struct ButtonBinding {
    pub pattern: ButtonPattern,
    pub options: ButtonBindingOptions,
}

pub enum ButtonPattern {
    Press(ButtonSource),
    Hold { source: ButtonSource, duration: Duration },
    Tap { source: ButtonSource, max_duration: Duration },
    DoubleTap { source: ButtonSource, window: Duration },
    DoubleTapHold { source: ButtonSource, window: Duration },
    Chord(ChordPattern),
    Sequence(SequencePattern),
}

pub enum ChordPattern {
    Held(Vec<ButtonPattern>),
    Within {
        members: Vec<ButtonPattern>,
        window: Duration,
    },
}

pub struct SequencePattern {
    pub steps: Vec<ButtonPattern>,
    pub window: Duration,
    pub strict: bool,
}

pub struct ButtonBindingOptions {
    pub priority: i32,
    pub preconditions: Preconditions,
    pub consumption: Consumption,
}

pub struct BindingOptions {
    pub priority: i32,
    pub preconditions: Preconditions,
}

pub struct Preconditions {
    pub all: Vec<ButtonSource>,
}

pub enum Consumption {
    None,
    Consume,
}

impl ButtonPattern {
    pub fn press(source: impl Into<ButtonSource>) -> Self;
    pub fn hold(source: impl Into<ButtonSource>, duration: Duration) -> Self;
    pub fn tap(source: impl Into<ButtonSource>, max_duration: Duration) -> Self;
    pub fn double_tap(source: impl Into<ButtonSource>, window: Duration) -> Self;
    pub fn double_tap_hold(source: impl Into<ButtonSource>, window: Duration) -> Self;
}

impl ChordPattern {
    pub fn held<I: IntoIterator<Item = ButtonPattern>>(members: I) -> Self;
    pub fn within<I: IntoIterator<Item = ButtonPattern>>(
        members: I,
        window: Duration,
    ) -> Self;
}

impl Preconditions {
    pub fn all<I: IntoIterator<Item = ButtonSource>>(sources: I) -> Self;
}
```

`ButtonPattern`s are structural only. Windowed chords and sequences may
contain source-rooted patterns: `Press`, `Hold`, `Tap`, `DoubleTap`, and
`DoubleTapHold`. `ChordPattern::Held` is restricted to sustained members:
`Press`, `Hold`, and `DoubleTapHold`. Nested `Chord` and `Sequence`
patterns are rejected by constructors and `try_` validation. Nested
patterns do not carry their own preconditions, priorities, event toggles,
or consumption policy; those binding-level options live only on the outer
binding descriptor.

All binding families have priority and preconditions. Continuous
bindings use `BindingOptions`; button bindings use `ButtonBindingOptions`,
which adds button-only consumption. Preconditions are passive held-state
gates and are always `ButtonSource` values; use multiple bindings to
express OR.

Defaults for both option structs are `priority: 0`, no preconditions,
and (for `ButtonBindingOptions`) `consumption: Consumption::None`.

Constructors cover the common cases. Top-level `ButtonBinding::*`
constructors wrap a pattern with default options; `ButtonPattern::*`
constructors are for nested chord and sequence members.

```rust
impl ButtonBinding {
    pub fn press(source: impl Into<ButtonSource>) -> Self;
    pub fn hold(source: impl Into<ButtonSource>, duration: Duration) -> Self;
    pub fn tap(source: impl Into<ButtonSource>, max_duration: Duration) -> Self;
    pub fn double_tap(source: impl Into<ButtonSource>, window: Duration) -> Self;
    pub fn double_tap_hold(source: impl Into<ButtonSource>, window: Duration) -> Self;
    pub fn chord(pattern: ChordPattern) -> Self;
    pub fn sequence(pattern: SequencePattern) -> Self;
    pub fn with_options(pattern: ButtonPattern, options: ButtonBindingOptions) -> Self;
}

ButtonBinding::press(Key(KeyCode::Space));
ButtonBinding::hold(Key(KeyCode::E), Duration::from_millis(300));
ButtonBinding::chord(ChordPattern::within([
    ButtonPattern::press(Key(KeyCode::A)),
    ButtonPattern::press(Key(KeyCode::D)),
], Duration::from_millis(250)));
```

Rust-authored constructors are infallible and assert descriptor
preconditions. Dynamic and serialized descriptors use the `try_` APIs.

`Vec` fields are descriptor storage. They may allocate during
construction, loading, editing, or rebinding. `InputMap` caches validated
descriptors and per-binding runtime state; steady-state `handle()`,
`sync()`, `tick()`, and accessors do not allocate except when retained
event buffers need to grow.

## Binding Pipelines

Value processing is configured with option structs. Field order in the
struct does not define processing order; each binding family has a fixed
pipeline.

### Axis pipeline

`TriggerBinding`, `AxisBinding1D`, and `AxisBinding2D` apply options in
this order:

```text
dead_zone -> outer_dead_zone -> curve -> sensitivity -> invert
          -> user_clamp -> normalize -> output_clamp
```

Stages without a corresponding option for the binding family are skipped
(for example, triggers have no inversion, and 1D bindings have no
normalization stage). `user_clamp` is the optional per-binding clamp in
the value options. `output_clamp` is the final clamp imposed by the
action kind:

- `#[trigger]`: `[0, 1]`,
- `#[axis(level)]`: `[-1, 1]`,
- `#[vector(level)]`: `[-1, 1]` per axis.

Illustrative option structs:

```rust
pub struct TriggerOptions {
    pub dead_zone: Option<f32>,
    pub outer_dead_zone: Option<f32>,
    pub curve: AxisCurve,
    pub sensitivity: f32,
    pub clamp: Option<RangeInclusive<f32>>,
    pub threshold: f32,
}

pub struct AxisOptions1D {
    pub dead_zone: Option<f32>,
    pub outer_dead_zone: Option<f32>,
    pub curve: AxisCurve,
    pub sensitivity: f32,
    pub invert: bool,
    pub clamp: Option<RangeInclusive<f32>>,
    pub threshold: f32,
}

pub struct AxisOptions2D {
    pub dead_zone: Option<DeadZone2D>,
    pub outer_dead_zone: Option<f32>,
    pub curve: AxisCurve,
    pub sensitivity: f32,
    pub invert_x: bool,
    pub invert_y: bool,
    pub clamp: Option<AxisClamp2D>,
    pub normalize: bool,
    pub threshold: f32,
}

pub enum DeadZone2D {
    Radial(f32),
    PerAxis(f32),
}

pub struct AxisClamp2D {
    pub x: Option<RangeInclusive<f32>>,
    pub y: Option<RangeInclusive<f32>>,
}
```

Helper constructors such as `DeadZone2D::radial(value)` and
`DeadZone2D::per_axis(value)` are provided for readability.

Default trigger/axis options are linear, sensitivity `1.0`, no inversion
where applicable, no user clamp, no dead zone, no outer dead zone, and
threshold `0.01`. `AxisOptions2D::normalize` defaults to `false`.

For 2D axes, `normalize` caps vector magnitude at `1.0` while preserving
direction. Vectors with magnitude at or below `1.0` are unchanged.

`AxisSource2D::wasd()` and `AxisSource2D::arrows()` do not normalize
implicitly. Without `AxisOptions2D { normalize: true, .. }`, diagonal
input such as W+D produces `[1.0, 1.0]`.

`wasd()` and `arrows()` use physical `KeyCode` values, so they follow
key position rather than localized character layout.

### Delta pipeline

`DeltaBinding1D` and `DeltaBinding2D` apply options in this order:

```text
min_filter -> curve -> sensitivity -> invert
```

Delta sources are unbounded and rest at exact zero, so they have no
`dead_zone`, `outer_dead_zone`, `clamp`, `normalize`, or output clamp.

Illustrative option structs:

```rust
pub struct DeltaOptions1D {
    pub min_filter: f32,
    pub curve: AxisCurve,
    pub sensitivity: f32,
    pub invert: bool,
    pub threshold: f32,
}

pub struct DeltaOptions2D {
    pub min_filter: f32,
    pub curve: AxisCurve,
    pub sensitivity: f32,
    pub invert_x: bool,
    pub invert_y: bool,
    pub threshold: f32,
}
```

Default delta options are linear, sensitivity `1.0`, no inversion,
min-filter `0.0`, and threshold `0.0`.

`min_filter` zeroes the per-frame value before arbitration. `threshold`
filters `Changed` event emission after arbitration.

Delta action values are already per-frame displacement, so consumers do
not multiply them by `dt`:

```rust
yaw += input.look_x() * sensitivity;
```

Integrated level-to-delta bindings apply `dt` inside the input system.

### Curves

```rust
pub enum AxisCurve {
    Linear,
    Quadratic,
    Logarithmic,
}
```

Curves operate on magnitudes and preserve sign or vector direction:

- `Linear`: `x`,
- `Quadratic`: `sign(x) * abs(x)^2`,
- `Logarithmic`: `sign(x) * ln(1 + 9 * abs(x)) / ln(10)`.

Level bindings usually enter the curve in normalized physical ranges and
are later clamped by their action kind. Delta bindings may have
magnitudes greater than `1.0`; applying a curve to a delta value shapes
that unbounded magnitude but does not clamp the output. For 2D values,
the curve is applied to vector magnitude and then projected back along
the original direction. Zero stays zero.

## Binding Semantics

### Signal resolution

The trigger contributes the value. Conditions only gate it.

- `#[discrete]`: `true` when active and conditions pass, else `false`.
- `#[trigger]`: processed scalar or `0.0`.
- `#[axis(level)]`: processed scalar or `0.0`.
- `#[axis(delta)]`: processed scalar delta or `0.0`.
- `#[vector(level)]` / `#[vector(delta)]`: processed vector or
  `[0.0, 0.0]`.

Actions with no bindings always resolve to these neutral defaults.

A thresholded or per-step source widened back into a continuous binding
contributes the binary `0.0` / `1.0` it produced as a button, not the
original analog magnitude.

### Multi-binding arbitration

When multiple bindings for the same action are active, the resolved
value is:

- logical OR for `bool`,
- highest absolute value for `f32`,
- highest vector magnitude for `[f32; 2]`.

Continuous ties use declaration order. If two scalar bindings report
equal absolute values with opposite signs, the earlier binding wins.

Delta-semantic actions do not sum multiple delta bindings. The largest
per-frame motion wins. Applications that need summed motion should
compose or pre-process before binding.

### Changed thresholds

Continuous bindings arbitrate first. `Changed` emission is then decided
from the resolved action value, with different rules for level and
delta actions.

**Level actions** (`#[trigger]`, `#[axis(level)]`, `#[vector(level)]`)
emit `Changed` when the resolved value moves by at least the threshold:

- For `f32`, `delta = abs(current - previous)`.
- For `[f32; 2]`, `delta` is Euclidean distance from previous.
- Emit `Changed` when `delta >= threshold`.
- If a binding wins this frame, use that binding's effective threshold
  option.
- If the action falls back to neutral, use the previous winner's
  threshold.

**Delta actions** (`#[axis(delta)]`, `#[vector(delta)]`) emit `Changed`
when the resolved per-frame value itself exceeds the threshold:

- For `f32`, compare `abs(current)`.
- For `[f32; 2]`, compare vector magnitude.
- Emit `Changed` when the magnitude is strictly greater than the
  threshold of the winning binding.
- Idle frames (value at `0` / `[0, 0]`) never emit `Changed`.

Default thresholds:

- axis bindings: `0.01`,
- delta bindings: `0.0` (any nonzero motion emits).

Threshold values must be finite and non-negative. For level actions, the
effective threshold is clamped to at least `f32::EPSILON`, so setting
`threshold: 0.0` means "emit for any representable value change" rather
than "emit every tick." Delta actions keep `0.0` as a meaningful
threshold because idle frames never emit and nonzero motion uses a strict
`>` comparison.

`dt == Duration::ZERO` is allowed. Integrated level-to-delta bindings
resolve to neutral delta for that tick. Differentiated delta-to-level
bindings also resolve to neutral and suppress `Changed` emission for that
tick, avoiding division by zero and infinite values.

## Conditions, Chords, and Sequences

Only button bindings support holds, taps, double-taps, chords, and
sequences. All binding families support passive preconditions.

| Pattern / option | Form | Fires when | Typical use |
|---|---|---|---|
| `Preconditions::all(...)` | asymmetric gate | trigger edge/value arrives while sources are already held | Ctrl+S, mode gates |
| `ButtonPattern::Hold` | timed source | source remains held for duration | charge/use interactions |
| `ButtonPattern::Tap` | timed source | source releases within duration | quick taps |
| `ButtonPattern::DoubleTap` | timed source | second press arrives within window | dodge, dash |
| `ButtonPattern::DoubleTapHold` | timed source | second press arrives within window and remains held | sprint latch |
| `ChordPattern::Held` | unbounded symmetric AND | any member edge makes all members held | "while both held" actions |
| `ChordPattern::Within` | windowed chord | members activate within a window | deliberate simultaneous gestures |
| `SequencePattern` | ordered sequence | steps complete in order within the window | combos, ordered inputs |

Preconditions combine with AND; use multiple bindings to express OR.
Chords and sequences use the `ButtonPattern` nesting rules described
above.

Pattern activation times are:

- `Press`: press edge,
- `Hold`: tick when the hold duration completes,
- `Tap`: successful release edge,
- `DoubleTap`: successful second press edge,
- `DoubleTapHold`: successful second press edge.

`ChordPattern::Within` compares member activation times; all members must
activate within the window measured from the first member activation.
`SequencePattern::window` is the total duration from the first step
activation to the final step activation, not a per-step gap. `ChordPattern::Held`
accepts only sustained members: `Press`, `Hold`, and `DoubleTapHold`.

Examples:

```rust
// Ctrl+W: Ctrl must already be held when W is pressed.
ButtonBinding::with_options(
    ButtonPattern::press(Key(KeyCode::W)),
    ButtonBindingOptions {
        preconditions: Preconditions::all([Key(KeyCode::ControlLeft)]),
        ..Default::default()
    },
);

// Hold RMB to enable mouse look.
DeltaBinding2D::with_options(
    DeltaSource2D::MouseDelta,
    DeltaOptions2D::default(),
    BindingOptions {
        preconditions: Preconditions::all([Mouse(MouseButton::Right)]),
        ..Default::default()
    },
);

// A and D within 250ms.
ButtonBinding::chord(ChordPattern::within([
    ButtonPattern::press(Key(KeyCode::A)),
    ButtonPattern::press(Key(KeyCode::D)),
], Duration::from_millis(250)));

// Both triggers held, regardless of order or time gap.
ButtonBinding::chord(ChordPattern::held([
    ButtonPattern::press(ButtonSource::threshold(
        GamepadTrigger::Left,
        Hysteresis::new(0.5, 0.4),
    )),
    ButtonPattern::press(ButtonSource::threshold(
        GamepadTrigger::Right,
        Hysteresis::new(0.5, 0.4),
    )),
]));

// B after A within 500ms.
ButtonBinding::sequence(SequencePattern {
    steps: vec![
        ButtonPattern::press(Key(KeyCode::A)),
        ButtonPattern::press(Key(KeyCode::B)),
    ],
    window: Duration::from_millis(500),
    strict: false,
});
```

Sequences are lenient by default: unrelated binary edges between steps
do not invalidate the chain. `SequencePattern { strict: true, .. }`
opts into fighting-game-style behavior where an unrelated `ButtonSource`
edge flushes the expected next step. The flushing edge is not consumed;
other bindings on that source observe it normally. Raw analog motion
that does not change a `ButtonSource` state does not count as unrelated
input.

### Evaluation order and specificity

Bindings inside one map are sorted by:

1. higher binding priority,
2. greater specificity,
3. declaration order.

For continuous bindings, specificity is the number of preconditions. For
button bindings, specificity also includes the number of additional
sources or steps encoded by the outer `ButtonPattern`. This keeps the
common "more specific gesture wins" behavior without requiring explicit
consumption.

When multiple button bindings share a trigger source, the first binding
whose conditions are satisfied fires. Lower-precedence bindings on that
trigger source are suppressed for that edge automatically; consumption is
not needed for ordinary "more specific wins" behavior.

```rust
m.heavy_attack().bind(ButtonBinding::with_options(
    ButtonPattern::press(Mouse(MouseButton::Left)),
    ButtonBindingOptions {
        preconditions: Preconditions::all([Key(KeyCode::ShiftLeft)]),
        ..Default::default()
    },
));

m.attack().bind(Mouse(MouseButton::Left));
```

With Shift held, `heavy_attack` wins. Without Shift, its precondition is
unsatisfied and `attack` fires.

### Consumption

Consumption is button-only and configured through
`ButtonBindingOptions::consumption`.

```rust
ButtonBindingOptions {
    consumption: Consumption::Consume,
    ..Default::default()
}
```

Consumption handles cases that automatic specificity does not cover:

1. equal-precedence overrides,
2. claims across non-trigger chord/sequence member sources,
3. windowed-chord deferral.

| Button pattern | `Consumption::Consume` behavior |
|---|---|
| `Press`, `Hold`, `Tap`, `DoubleTap`, `DoubleTapHold` | suppress other same-trigger button bindings for this edge |
| preconditioned binding | same; preconditions remain passive and are never consumed |
| `ChordPattern::Within` | defer bare bindings on member sources during the chord window; drop them if the chord completes, fire them belatedly if it expires |
| `ChordPattern::Held` | consume only the edge that completed the conjunction |
| `SequencePattern` | consume the final trigger edge; earlier sequence-member edges are not retroactively suppressed |

Consumption is map-local. Another map receiving the same events performs
its own independent evaluation. Continuous bindings do not consume;
they only arbitrate within their own action.

For composed 2D button sources, consuming the composite consumes its
constituent physical inputs inside that map.

## Action Event Behavior

| Binding form | Event behavior |
|---|---|
| `ButtonPattern::Press` | press -> `Activated`; release -> `Deactivated` |
| continuous binding | `Changed` when resolved value moves by threshold |
| `ButtonPattern::Hold` | `Activated` when hold completes; `Deactivated` on later release |
| `ButtonPattern::Tap` | successful release emits `Activated`, then `Deactivated` |
| `ButtonPattern::DoubleTap` | successful second press emits `Activated`, then `Deactivated` |
| `ButtonPattern::DoubleTapHold` | successful second press emits `Activated`; release of that press emits `Deactivated` |

For momentary bindings, `Activated` is emitted before `Deactivated` with
the same timestamp.

Delta-action `Changed` behavior follows the threshold rules above; there
is no synthetic "motion stopped" event.

## Runtime Rebinding

### Builder API

Construction and mutation share the same builder shape.

```rust
impl<A: InputActions> InputMap<A> {
    pub fn new<F>(f: F) -> Self
    where
        F: FnOnce(&mut MapBuilder<'_, A>);

    pub fn try_new<F>(f: F) -> Result<Self, BindError>
    where
        F: FnOnce(&mut MapBuilder<'_, A>) -> Result<(), BindError>;

    pub fn edit<F>(&mut self, f: F)
    where
        F: FnOnce(&mut MapBuilder<'_, A>);

    pub fn try_edit<F>(&mut self, f: F) -> Result<(), BindError>
    where
        F: FnOnce(&mut MapBuilder<'_, A>) -> Result<(), BindError>;
}
```

The macro generates typed per-action methods on `MapBuilder<A>`. Their
`.bind()` methods are infallible for valid Rust-authored descriptors
because they accept only the binding family required by that action.

```rust
impl<'a, A: InputActions> ButtonActionBuilder<'a, A> {
    pub fn bind(self, binding: impl Into<ButtonBinding>) -> Self;
    pub fn clear(self) -> Self;
    pub fn events(self, on: bool) -> Self;
}
```

`events(false)` disables public action-event emission for that action in
that map. Signal resolution, current-state accessors, and discrete edge
accessors still work.

Use `try_new()`, `try_edit()`, and `try_bind()` when accepting descriptors
from dynamic settings UIs, serde, or other data that may not have passed
through the asserting constructors.

### Runtime escape hatch

Dynamic settings UIs may not know the action or binding family at
compile time, so the API also exposes type-erased bindings.

```rust
pub enum Binding {
    Button(ButtonBinding),
    Trigger(TriggerBinding),
    Axis1D(AxisBinding1D),
    Axis2D(AxisBinding2D),
    Delta1D(DeltaBinding1D),
    Delta2D(DeltaBinding2D),
}

pub enum BindingKind {
    Button,
    Trigger,
    Axis1D,
    Axis2D,
    Delta1D,
    Delta2D,
}

pub enum ActionKind {
    Discrete,
    Trigger,
    AxisLevel,
    AxisDelta,
    VectorLevel,
    VectorDelta,
}

impl<'a, A: InputActions> MapBuilder<'a, A> {
    pub fn try_bind(&mut self, action: A, binding: Binding) -> Result<(), BindError>;
}
```

```rust
#[derive(Debug, thiserror::Error)]
pub enum BindError {
    #[error("binding kind {got:?} does not match action kind {action:?} (expected {expected:?})")]
    KindMismatch {
        action: ActionKind,
        expected: BindingKind,
        got: BindingKind,
    },

    #[error("invalid binding descriptor: {reason:?}")]
    InvalidDescriptor { reason: InvalidBindingReason },
}

pub enum InvalidBindingReason {
    EmptyChord,
    EmptySequence,
    NestedButtonPattern,
    InvalidHeldChordMember,
    NonFiniteValue,
    InvalidDuration,
    InvalidHysteresis,
    InvalidDeadZone,
    InvalidClamp,
}
```

Use cases:

| Use case | Action known at | Binding known at | API |
|---|---|---|---|
| defaults in code | compile time | compile time | `m.jump().bind(Key(...))` |
| per-action config load | compile time | runtime | `m.jump().bind(ButtonBinding::try_from(binding)?)` |
| generic settings UI | runtime | runtime | `m.try_bind(action, binding)?` |

`try_edit()` is atomic: if the closure returns an error, the map is left
unchanged.

### Inspecting bindings and conflicts

```rust
impl<A: InputActions> InputMap<A> {
    pub fn bindings(&self, action: A) -> impl Iterator<Item = BindingRef<'_>>;
    pub fn conflicts(&self) -> Vec<BindingConflict<A>>;
}

pub enum BindingRef<'a> {
    Button(&'a ButtonBinding),
    Trigger(&'a TriggerBinding),
    Axis1D(&'a AxisBinding1D),
    Axis2D(&'a AxisBinding2D),
    Delta1D(&'a DeltaBinding1D),
    Delta2D(&'a DeltaBinding2D),
}

impl Binding {
    pub fn from_source(source: Source) -> Self;
    pub fn sources(&self) -> impl Iterator<Item = Source> + '_;
    pub fn kind(&self) -> BindingKind;
}

impl BindingRef<'_> {
    pub fn to_owned_binding(&self) -> Binding;
    pub fn sources(&self) -> impl Iterator<Item = Source> + '_;
    pub fn kind(&self) -> BindingKind;
}

pub struct BindingConflict<A: InputActions> {
    pub source: Source,
    pub actions: Vec<A>,
}
```

Bindings are immutable descriptors. Settings UIs inspect `BindingRef`
values, convert the selected descriptor to an owned `Binding`, modify the
owned descriptor or option structs, validate it, then replace the
action's binding set through `edit()` or `try_edit()`.

Conflict detection is advisory and conservative:

- it reports overlapping trigger or pattern-member sources,
- it ignores conditions, including preconditions,
- it never rejects `.bind()`.

Binding data is serializable behind `feature = "serde"`.

## Listening Mode

Listening mode captures the next physical input as a `Source` for
rebinding UIs.

```rust
impl InputState {
    pub fn start_listening(&mut self, filter: ListenFilter);
    pub fn poll_listen(&mut self) -> Option<Source>;
    pub fn stop_listening(&mut self);
}

pub struct ListenFilter {
    pub devices: ListenDevices,
    pub kinds: ListenKindSet,
    pub threshold: f32,
}

pub enum ListenDevices {
    Any,
    Keyboard,
    Mouse,
    Gamepad,
}

bitflags::bitflags! {
    pub struct ListenKindSet: u8 {
        const BUTTON   = 1 << 0;
        const TRIGGER  = 1 << 1;
        const AXIS_1D  = 1 << 2;
        const AXIS_2D  = 1 << 3;
        const DELTA_1D = 1 << 4;
        const DELTA_2D = 1 << 5;
    }
}
```

Helpers:

```rust
pub const DEFAULT_LISTEN_THRESHOLD: f32 = 0.5;

impl ListenFilter {
    pub const ANY: Self;
    pub const fn for_action_native(kind: ActionKind) -> Self;
    pub const fn for_action_with_conversions(kind: ActionKind) -> Self;
    pub const fn with_threshold(self, threshold: f32) -> Self;
}
```

`for_action_native` accepts families that bind directly to the action.
`for_action_with_conversions` also accepts common families that can be
converted with widening, `TriggerSource::positive_half(...)`,
`DeltaBinding*::integrated(...)`, or `AxisBinding*::differentiated(...)`.
The settings UI remains responsible for choosing the converted binding
descriptor.

| Action kind | Native families | With conversions |
|---|---|---|
| `Discrete` | `BUTTON` | `BUTTON` |
| `Trigger` | `TRIGGER`, `BUTTON` | `TRIGGER`, `BUTTON`, `AXIS_1D` |
| `AxisLevel` | `AXIS_1D`, `TRIGGER`, `BUTTON` | `AXIS_1D`, `TRIGGER`, `BUTTON`, `DELTA_1D` |
| `AxisDelta` | `DELTA_1D` | `DELTA_1D`, `AXIS_1D`, `TRIGGER`, `BUTTON` |
| `VectorLevel` | `AXIS_2D` | `AXIS_2D`, `DELTA_2D` |
| `VectorDelta` | `DELTA_2D` | `DELTA_2D`, `AXIS_2D` |

Listening returns primitive physical sources only: keys, mouse buttons,
gamepad buttons, triggers, stick axes/sticks, mouse axes/motion, and
scroll axes/vectors. It does not synthesize composed sources,
thresholded sources, widened sources, or integrated/differentiated
bindings.

When listening starts, `InputState` records a baseline snapshot. Sources
already active at or above the filter threshold are ignored until they
return below the threshold and activate again. Buttons always capture
on pressed edges; the threshold does not apply to button captures.
Trigger, axis, stick, mouse-motion, and scroll captures require
`abs(value) >= threshold` for 1D sources or vector magnitude
`>= threshold` for 2D sources. `ListenFilter::ANY` and the action helper
constructors use `DEFAULT_LISTEN_THRESHOLD`.

While listening:

- `InputState::handle()` still records physical input,
- applications usually stop forwarding events to gameplay maps,
- `poll_listen()` returns the captured `Source` and clears listening
  mode,
- calling `start_listening()` while already listening is a no-op; call
  `stop_listening()` first to replace the filter.

Example native discrete rebind:

```rust
raw.start_listening(ListenFilter::for_action_native(ActionKind::Discrete));

if let Some(source) = raw.poll_listen() {
    gameplay.try_edit(|m| {
        m.jump().clear();
        m.try_bind(Action::Jump, Binding::from_source(source))
    })?;
}
```

For conversion-aware capture, the UI decides how to wrap the returned
source before calling `try_bind()`.

## Dependencies

- core API: `std`,
- `monarch-input-macros`: `#[derive(InputActions)]`,
- `bitflags`: `ListenKindSet`,
- `winit`: optional adapter,
- `sdl3`: optional adapter,
- `serde`: optional serialization.

## Rationale

- **Typed actions keep gameplay device-agnostic.** Gameplay reads
  `jump()` or `movement()` instead of raw keys, buttons, and axes.

- **Applications own map activation.** One physical snapshot can feed
  multiple independent binding maps.

- **Level and delta stay separate.** Explicit conversions prevent hidden
  `dt` mistakes.

- **Static binding is infallible for authored Rust.** Runtime errors are
  reserved for dynamic settings UIs and malformed serialized descriptors.

- **Specificity wins automatically.** Consumption is only for
  equal-precedence overrides, cross-source claims, and windowed-chord
  deferral.

- **`tick(now, dt)` is explicit.** Timing stays deterministic and
  independent of platform clocks.

- **Touch is out of scope.** Multi-touch gestures do not fit the current
  source and signal model.
