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

The core API is platform-agnostic and has no windowing backend
dependency. It uses `std` plus `bitflags` for listening filters.
Optional `winit` and `sdl3` adapters translate platform events into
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

`InputState` is the authoritative physical snapshot for held and level
state. Maps consult it for held-state queries, preconditions, and
level-source values while maintaining their own timing, chord, sequence,
delta-accumulator, and event state.

Mouse motion and scroll are event deltas, not raw state that can be
sampled later. `InputState` does not expose frame-delta getters or retain
mouse/scroll displacement for maps to sample. Each active `InputMap`
accumulates the delta events it receives during the frame and resets
those accumulators in `tick()`. A map that does not receive an event does
not see or back-fill that delta later.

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
#[derive(Copy, Clone, InputActions)]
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
        .bind(key(KeyCode::Space))
        .bind(gamepad_button(GamepadButton::South));

    m.fire()
        .bind(mouse_button(MouseButton::Left))
        .bind(SustainedButtonInput::threshold(
            trigger(GamepadTrigger::Right),
            Hysteresis::new(0.5, 0.4),
        ));

    m.throttle()
        .bind(trigger(GamepadTrigger::Left))
        .bind(key(KeyCode::W)); // Sustained button input -> Trigger widening

    m.movement()
        .bind(wasd().normalize())
        .bind(stick(GamepadStick::Left).dead_zone(DeadZone2D::radial(0.1)));

    m.look()
        .events(false)
        .bind(DeltaBinding2D::new(
            DeltaSource2D::MouseDelta,
            DeltaOptions2D::default().sensitivity(2.0),
        ))
        .bind(DeltaBinding2D::integrated(
            stick(GamepadStick::Right).dead_zone(DeadZone2D::radial(0.1)).into(),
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

Level continuous bindings sample `InputState` during `handle()` and
`sync()`. Delta bindings accumulate matching `InputEvent` displacement
inside the map during `handle()`. Integrated level-to-delta bindings use
the map's latest sampled level value and the `dt` passed to `tick()`.
`tick()` resolves continuous actions from those map-owned samples and
accumulators; it does not re-read raw state.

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
discarded. It preserves known connected gamepad IDs; device connection
state changes only through `GamepadConnected` and `GamepadDisconnected`
events.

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
directly. Mouse and scroll deltas are not retained in `InputState` for
skipped maps. Integrated level-to-delta bindings use only ticks in which
the map was active; missed frames do not back-fill motion.

## Actions and Generated API

### Defining actions

```rust
#[derive(Copy, Clone, InputActions)]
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

Action enums must be fieldless and implement `Copy + Clone`. The derive
macro does not generate those impls itself, so examples derive them
explicitly.

The `(level)` / `(delta)` suffix is mandatory on `axis` and `vector`.
`#[discrete]` and `#[trigger]` have no delta counterpart and therefore
carry no suffix.

Variant names must produce unique, valid snake_case Rust method stems.
The derive macro rejects keyword method names and collisions after
snake-casing; choose a different variant name, such as `Movement`
instead of `Move`.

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

This trait is the stable, user-facing marker. It is not the complete
implementation contract used by `InputMap`. The derive also implements a
doc-hidden support trait under `monarch_input::__private`:

```rust
#[doc(hidden)]
pub trait InputActionsInternal: InputActions {
    const COUNT: usize;

    fn index(self) -> usize;

    fn set_discrete(
        storage: &mut Self::Storage,
        action: Self,
        current: bool,
        pressed: bool,
        released: bool,
    );
    fn set_f32(storage: &mut Self::Storage, action: Self, value: f32);
    fn set_vec2(storage: &mut Self::Storage, action: Self, value: [f32; 2]);

    fn discrete_event(
        action: Self,
        phase: Phase,
        timestamp: Duration,
    ) -> Self::Event;
    fn f32_event(
        action: Self,
        phase: Phase,
        value: f32,
        timestamp: Duration,
    ) -> Self::Event;
    fn vec2_event(
        action: Self,
        phase: Phase,
        value: [f32; 2],
        timestamp: Duration,
    ) -> Self::Event;
}
```

The support trait is public only so the proc macro can implement it in
the user's crate. Manual implementations are unsupported and not
semver-stable. `InputMap` uses these hooks for dense action indexing,
storage writes, and typed event construction; user-facing examples still
show the `A: InputActions` bound.

For an enum named `Action`, the derive emits these companion items with
the same visibility as the enum:

- `ActionInputStorage`, the opaque storage type for action values,
- `ActionEvent`, the companion event enum,
- `ActionAccessors`, the accessor trait implemented for
  `InputMap<Action>`,
- `ActionBuilderExt`, the builder extension trait implemented for
  `MapBuilder<'_, Action>`.

`A::Storage` names the generated storage type and is accessed only
through the generated accessor trait. Its fields are private. `A::Event`
names the generated companion event enum. These associated types are
visible because Rust requires concrete associated types in the public
trait implementation, but their implementation details are not part of
the user-facing contract.

The derive macro generates:

- an `InputActions` implementation,
- a doc-hidden `InputActionsInternal` implementation,
- the opaque storage type for action values,
- the companion event enum,
- an accessor trait implemented for `InputMap<Action>`,
- a builder extension trait implemented for `MapBuilder<'_, Action>`,
  with per-action methods such as `m.jump()` and `m.look()`.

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

pub trait ActionBuilderExt {
    fn jump(&mut self)     -> ButtonActionBuilder<'_, Action>;
    fn throttle(&mut self) -> TriggerActionBuilder<'_, Action>;
    fn movement(&mut self) -> Axis2DActionBuilder<'_, Action>;
    fn look(&mut self)     -> Delta2DActionBuilder<'_, Action>;
}

// Implemented for MapBuilder<'_, Action> by the derive macro.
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

The accessor and builder extension traits are generated in the user's
crate, so callers outside the defining module must import them, or a
prelude that re-exports them, to call `input.jump()` or `m.jump()`.

`InputMap<A>` stores `A::Storage` directly. The type is opaque: the
internal support trait writes it and the generated accessor trait reads
it. Normal typed access does not use a runtime `SignalValue` enum or
`Any` dispatch.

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

`MouseMotion` and `Scroll` are unbounded per-event displacement. They
are accumulated by each active map that receives the event; `InputState`
does not retain a frame-level mouse or scroll delta for later sampling.
Raw state APIs should not grow mouse/scroll delta accessors; delta
handling belongs to `InputMap` and listening-mode capture only.
`GamepadAxis` is bounded sustained level state.

`GamepadDisconnected` removes the gamepad from `InputState`'s connected
set and clears all held buttons, triggers, and axes for that gamepad.
Maps that receive the disconnect event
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
| `ButtonSource` | binary | level | keys, mouse buttons, gamepad buttons |
| `SustainedButtonInput` | binary | level | physical buttons, thresholded level sources |
| `ButtonInput` | binary | level/delta | sustained or per-step button triggers |
| `TriggerSource` | `[0, 1]` | level | physical gamepad trigger addresses |
| `TriggerInput` | `[0, 1]` | level | triggers, widened buttons, rectified axes |
| `AxisSource1D` | `[-1, 1]` | level | physical stick-axis addresses |
| `AxisInput1D` | `[-1, 1]` | level | stick axes, widened trigger/buttons, positive/negative composition |
| `AxisSource2D` | `[-1, 1]` per axis | level | physical stick addresses |
| `AxisInput2D` | `[-1, 1]` per axis | level | sticks, scalar x/y composition, WASD, arrows |
| `DeltaSource1D` | unbounded | delta | mouse axis, scroll axis |
| `DeltaSource2D` | unbounded | delta | mouse motion, scroll vector |

Common constructors and helpers:

| API | Result |
|---|---|
| `key(code)` | sustained key source |
| `mouse_button(button)` | sustained mouse-button source |
| `gamepad_button(button)` | sustained gamepad-button source |
| `SustainedButtonInput::threshold(source, hysteresis)` | sustained binary source from level-source magnitude |
| `ButtonInput::per_step(source, threshold)` | momentary binary source from accumulated delta steps |
| `trigger(trigger)` | gamepad trigger input |
| `TriggerInput::positive_half(axis)` | rectified positive half of a signed axis |
| `stick_axis(stick, axis)` | one signed stick-axis input |
| `AxisInput1D::axis(pos, neg)` | signed axis from two trigger-like inputs |
| `stick(stick)` | 2D gamepad-stick input |
| `AxisInput2D::vector(x, y)` | 2D level vector from two 1D axes |
| `wasd()` | `D/A` for X, `W/S` for Y |
| `arrows()` | arrow-key movement |
| `DeltaSource1D::MouseAxis(axis)` | one mouse-motion axis |
| `DeltaSource1D::ScrollAxis(axis)` | one scroll axis |
| `DeltaSource1D::positive_half(source)` | rectified positive half of a 1D delta source |
| `DeltaSource1D::negative_half(source)` | rectified negative half of a 1D delta source, sign-flipped to positive |
| `DeltaSource2D::MouseDelta` | 2D mouse motion |
| `DeltaSource2D::Scroll` | 2D scroll |
| `DeltaSource2D::vector(x, y)` | 2D delta vector from two delta axes |

Source family types are descriptors with private internals where needed.
Primitive source constructors may be exposed as enum variants or
associated constructors for ergonomics, but invariant-bearing and
composed sources such as thresholded buttons, per-step buttons, and
vectors are built through constructors and inspected through accessors.
The tables below describe the conceptual shape, not a promise of public
fields or public enum variants for every source form.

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
SustainedButtonInput -> TriggerInput -> AxisInput1D
```

A held button reads as `1.0` on a trigger and as a non-negative value on
a signed axis. These conversions happen automatically at `.bind()` sites
when the target binding accepts the wider family.

Explicit conversions are visible because they narrow information or
cross semantic boundaries:

| API | From | To | Meaning |
|---|---|---|---|
| `TriggerInput::positive_half(axis)` | `AxisInput1D` | `TriggerInput` | rectify signed axis to `[0, 1]` |
| `SustainedButtonInput::threshold(source, hysteresis)` | level source | `SustainedButtonInput` | hysteresis on magnitude |
| `ButtonInput::per_step(source, threshold)` | delta source | `ButtonInput` | one binary edge per accumulated step |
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
    stick(GamepadStick::Right).dead_zone(DeadZone2D::radial(0.1)).into(),
    DeltaOptions2D::default().sensitivity(0.5),
)

// Mouse as a level-semantic axis.
AxisBinding1D::differentiated(
    DeltaBinding1D::new(
        DeltaSource1D::MouseAxis(Axis::X),
        DeltaOptions1D::default().sensitivity(0.01),
    ),
    AxisOptions1D::default().clamp(-1.0..=1.0),
)
```

Mixed level/delta composition inside one source is not supported.
Compose within one source family, or bind multiple converted bindings to
the same action and let action arbitration choose the resolved value.

### Discretizers

`SustainedButtonInput::threshold(source, hysteresis)` creates a sustained
button input with hysteresis from a trigger, 1D axis, or 2D axis
source:

- crossing above `hysteresis.press()` activates,
- falling to or below `hysteresis.release()` deactivates,
- values between thresholds preserve previous binary state,
- `release <= press` is required,
- 1D sources compare `abs(value)`,
- 2D sources compare vector magnitude.

```rust
pub struct Hysteresis { /* private fields */ }

impl Hysteresis {
    pub fn new(press: f32, release: f32) -> Self;
    pub fn try_new(press: f32, release: f32) -> Result<Self, InvalidBindingReason>;
    pub fn press(&self) -> f32;
    pub fn release(&self) -> f32;
}
```

`ButtonInput::per_step(source, threshold)` is for scroll detents, mouse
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
| `TriggerBinding` | `#[trigger]` | `TriggerInput` | `TriggerOptions` |
| `AxisBinding1D` | `#[axis(level)]` | `AxisInput1D` | `AxisOptions1D` |
| `AxisBinding2D` | `#[vector(level)]` | `AxisInput2D` | `AxisOptions2D` |
| `DeltaBinding1D` | `#[axis(delta)]` | `DeltaSource1D` or integrated `AxisBinding1D` | `DeltaOptions1D` |
| `DeltaBinding2D` | `#[vector(delta)]` | `DeltaSource2D` or integrated `AxisBinding2D` | `DeltaOptions2D` |

Simple sources implement `Into` for their native binding descriptor with
default options, so common defaults stay concise:

```rust
m.jump().bind(key(KeyCode::Space));

m.throttle()
    .bind(trigger(GamepadTrigger::Left))
    .bind(key(KeyCode::W)); // SustainedButtonInput widens to TriggerBinding
```

Use explicit descriptors when a binding has a gesture, preconditions,
button consumption, or non-default value options:

```rust
m.look().bind(DeltaBinding2D::new(
    DeltaSource2D::MouseDelta,
    DeltaOptions2D::default().sensitivity(2.0),
));
```

Descriptor and option fields that carry invariants are private. Rust
authored code uses constructors and by-value option setters; dynamic
loaders use `try_` constructors before inserting descriptors into a map.
This keeps static `.bind()` infallible for descriptors built through the
public API.

Continuous binding descriptors pair a source, value options, and shared
binding options. Conceptually:

```rust
pub struct TriggerBinding { /* private fields */ }
pub struct AxisBinding2D { /* private fields */ }

impl TriggerBinding {
    pub fn new(input: impl Into<TriggerInput>, value: TriggerOptions) -> Self;
    pub fn with_options(
        input: impl Into<TriggerInput>,
        value: TriggerOptions,
        options: BindingOptions,
    ) -> Self;

    pub fn input(&self) -> &TriggerInput;
    pub fn value(&self) -> &TriggerOptions;
    pub fn options(&self) -> &BindingOptions;
}
```

Each continuous binding has a concise `new(source, value_options)`
constructor with default `BindingOptions`, plus an explicit
`with_options(source, value_options, binding_options)` constructor when
preconditions or priority are needed.

For `TriggerBinding`, `AxisBinding1D`, and `AxisBinding2D`, the
`value_options` argument is authoritative. If the input was already
configured with fluent value modifiers, `new` and `with_options` replace
those input-owned options instead of merging them. Configure value
processing either on the input and bind it directly, or pass the desired
options to the binding constructor.

Per-action `.bind()` accepts only the matching binding descriptor family,
so mismatched action families fail to compile in the static path.

### Button patterns and binding options

Button bindings are composed from an explicit pattern plus options:

```rust
pub struct ButtonBinding { /* private fields */ }
pub struct ButtonPattern { /* private fields */ }
pub struct ChordPattern { /* private fields */ }
pub struct SequencePattern { /* private fields */ }
pub struct ButtonBindingOptions { /* private fields */ }
pub struct BindingOptions { /* private fields */ }
pub struct Preconditions { /* private fields */ }

pub enum Consumption {
    None,
    Consume,
}

pub enum ButtonPatternKind<'a> {
    Press(ButtonInput),
    Hold { source: SustainedButtonInput, duration: Duration },
    Tap { source: SustainedButtonInput, max_duration: Duration },
    DoubleTap { source: SustainedButtonInput, window: Duration },
    DoubleTapHold { source: SustainedButtonInput, window: Duration },
    Chord(&'a ChordPattern),
    Sequence(&'a SequencePattern),
}

impl ButtonPattern {
    pub fn press(source: impl Into<ButtonInput>) -> Self;
    pub fn hold(source: impl Into<SustainedButtonInput>, duration: Duration) -> Self;
    pub fn tap(source: impl Into<SustainedButtonInput>, max_duration: Duration) -> Self;
    pub fn double_tap(source: impl Into<SustainedButtonInput>, window: Duration) -> Self;
    pub fn double_tap_hold(source: impl Into<SustainedButtonInput>, window: Duration) -> Self;
    pub fn kind(&self) -> ButtonPatternKind<'_>;
}

impl ChordPattern {
    pub fn held<I: IntoIterator<Item = ButtonPattern>>(members: I) -> Self;
    pub fn within<I: IntoIterator<Item = ButtonPattern>>(
        members: I,
        window: Duration,
    ) -> Self;
    pub fn members(&self) -> &[ButtonPattern];
    pub fn window(&self) -> Option<Duration>;
}

impl SequencePattern {
    pub fn new<I: IntoIterator<Item = ButtonPattern>>(
        steps: I,
        window: Duration,
    ) -> Self;
    pub fn strict(self, strict: bool) -> Self;
    pub fn steps(&self) -> &[ButtonPattern];
    pub fn window(&self) -> Duration;
    pub fn is_strict(&self) -> bool;
}

impl BindingOptions {
    pub fn priority(self, priority: i32) -> Self;
    pub fn preconditions(self, preconditions: Preconditions) -> Self;
    pub fn priority_value(&self) -> i32;
    pub fn preconditions_value(&self) -> &Preconditions;
}

impl ButtonBindingOptions {
    pub fn priority(self, priority: i32) -> Self;
    pub fn preconditions(self, preconditions: Preconditions) -> Self;
    pub fn consumption(self, consumption: Consumption) -> Self;
    pub fn priority_value(&self) -> i32;
    pub fn preconditions_value(&self) -> &Preconditions;
    pub fn consumption_value(&self) -> Consumption;
}

impl Preconditions {
    pub fn all<I, S>(sources: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<SustainedButtonInput>;
    pub fn sources(&self) -> &[SustainedButtonInput];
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
gates and are always sustained `SustainedButtonInput` values; use multiple
bindings to express OR.

Sustained button inputs are primitive keys, mouse buttons, gamepad
buttons, and thresholded level sources. Momentary sources such as
`ButtonInput::per_step(...)` are valid button triggers, but invalid as
preconditions because they have no stable held state.

Defaults for both option structs are `priority: 0`, no preconditions,
and (for `ButtonBindingOptions`) `consumption: Consumption::None`.

Constructors cover the common cases. Top-level `ButtonBinding::*`
constructors wrap a pattern with default options; `ButtonPattern::*`
constructors are for nested chord and sequence members.

```rust
impl ButtonBinding {
    pub fn press(source: impl Into<ButtonInput>) -> Self;
    pub fn hold(source: impl Into<SustainedButtonInput>, duration: Duration) -> Self;
    pub fn tap(source: impl Into<SustainedButtonInput>, max_duration: Duration) -> Self;
    pub fn double_tap(source: impl Into<SustainedButtonInput>, window: Duration) -> Self;
    pub fn double_tap_hold(source: impl Into<SustainedButtonInput>, window: Duration) -> Self;
    pub fn chord(pattern: ChordPattern) -> Self;
    pub fn sequence(pattern: SequencePattern) -> Self;
    pub fn with_options(pattern: ButtonPattern, options: ButtonBindingOptions) -> Self;
    pub fn when(self, preconditions: impl Into<Preconditions>) -> Self;
    pub fn priority(self, priority: i32) -> Self;
    pub fn pattern(&self) -> &ButtonPattern;
    pub fn options(&self) -> &ButtonBindingOptions;
}

ButtonBinding::press(key(KeyCode::Space));
ButtonBinding::hold(key(KeyCode::E), Duration::from_millis(300));
ButtonBinding::chord(ChordPattern::within([
    ButtonPattern::press(key(KeyCode::A)),
    ButtonPattern::press(key(KeyCode::D)),
], Duration::from_millis(250)));
```

Rust-authored constructors are infallible and assert descriptor
preconditions. Dynamic and serialized descriptors use the `try_` APIs.

Descriptor internals may use `Vec` storage. They may allocate during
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

Option types have private fields and by-value setters for each
conceptual field:

```rust
pub struct TriggerOptions { /* private fields */ }
pub struct AxisOptions1D { /* private fields */ }
pub struct AxisOptions2D { /* private fields */ }

impl TriggerOptions {
    pub fn dead_zone(self, value: f32) -> Self;
    pub fn outer_dead_zone(self, value: f32) -> Self;
    pub fn curve(self, curve: AxisCurve) -> Self;
    pub fn sensitivity(self, sensitivity: f32) -> Self;
    pub fn clamp(self, range: RangeInclusive<f32>) -> Self;
    pub fn threshold(self, threshold: f32) -> Self;
}

impl AxisOptions1D {
    pub fn dead_zone(self, value: f32) -> Self;
    pub fn outer_dead_zone(self, value: f32) -> Self;
    pub fn curve(self, curve: AxisCurve) -> Self;
    pub fn sensitivity(self, sensitivity: f32) -> Self;
    pub fn invert(self, invert: bool) -> Self;
    pub fn clamp(self, range: RangeInclusive<f32>) -> Self;
    pub fn threshold(self, threshold: f32) -> Self;
}

impl AxisOptions2D {
    pub fn dead_zone(self, value: DeadZone2D) -> Self;
    pub fn outer_dead_zone(self, value: f32) -> Self;
    pub fn curve(self, curve: AxisCurve) -> Self;
    pub fn sensitivity(self, sensitivity: f32) -> Self;
    pub fn invert_x(self, invert: bool) -> Self;
    pub fn invert_y(self, invert: bool) -> Self;
    pub fn clamp(self, clamp: AxisClamp2D) -> Self;
    pub fn normalize(self, normalize: bool) -> Self;
    pub fn threshold(self, threshold: f32) -> Self;
}

pub enum DeadZone2D {
    Radial(f32),
    PerAxis(f32),
}

pub struct AxisClamp2D { /* private fields */ }

impl AxisClamp2D {
    pub fn new(
        x: Option<RangeInclusive<f32>>,
        y: Option<RangeInclusive<f32>>,
    ) -> Self;
}
```

Getter methods are available for inspection; they are omitted from this
sketch unless needed to explain behavior.

Helper constructors such as `DeadZone2D::radial(value)` and
`DeadZone2D::per_axis(value)` are provided for readability.

Default trigger/axis options are linear, sensitivity `1.0`, no inversion
where applicable, no user clamp, no dead zone, no outer dead zone, and
threshold `0.01`. `AxisOptions2D::normalize` defaults to `false`.

For 2D axes, `normalize` caps vector magnitude at `1.0` while preserving
direction. Vectors with magnitude at or below `1.0` are unchanged.

`wasd()` and `arrows()` do not normalize
implicitly. Without `AxisOptions2D::default().normalize(true)`, diagonal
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

Delta option types follow the same private-field, by-value setter style:

```rust
pub struct DeltaOptions1D { /* private fields */ }
pub struct DeltaOptions2D { /* private fields */ }

impl DeltaOptions1D {
    pub fn min_filter(self, value: f32) -> Self;
    pub fn curve(self, curve: AxisCurve) -> Self;
    pub fn sensitivity(self, sensitivity: f32) -> Self;
    pub fn invert(self, invert: bool) -> Self;
    pub fn threshold(self, threshold: f32) -> Self;
}

impl DeltaOptions2D {
    pub fn min_filter(self, value: f32) -> Self;
    pub fn curve(self, curve: AxisCurve) -> Self;
    pub fn sensitivity(self, sensitivity: f32) -> Self;
    pub fn invert_x(self, invert: bool) -> Self;
    pub fn invert_y(self, invert: bool) -> Self;
    pub fn threshold(self, threshold: f32) -> Self;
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
Every precondition source must be sustained: primitive buttons and
thresholded level sources are valid, while per-step delta sources are
rejected by constructors and `try_` validation. Chords and sequences use
the `ButtonPattern` nesting rules described above.

Pattern activation times are:

- `Press`: press edge,
- `Hold`: tick when the hold duration completes,
- `Tap`: successful release edge,
- `DoubleTap`: successful second press edge,
- `DoubleTapHold`: successful second press edge.

`ChordPattern::Within` compares member activation times; all members must
activate within the window measured from the first member activation.
`SequencePattern::window` is the total duration from the first step
activation to the final step activation, not a per-step gap.
`ChordPattern::Held` accepts only sustained members: `Press`, `Hold`,
and `DoubleTapHold` whose root source has stable held state. Per-step
delta sources are invalid in held chords.

Examples:

```rust
// Ctrl+W: Ctrl must already be held when W is pressed.
ButtonBinding::press(key(KeyCode::W))
    .when(key(KeyCode::ControlLeft));

// Hold RMB to enable mouse look.
DeltaBinding2D::with_options(
    DeltaSource2D::MouseDelta,
    DeltaOptions2D::default(),
    BindingOptions::default()
        .preconditions(Preconditions::all([mouse_button(MouseButton::Right)])),
);

// A and D within 250ms.
ButtonBinding::chord(ChordPattern::within([
    ButtonPattern::press(key(KeyCode::A)),
    ButtonPattern::press(key(KeyCode::D)),
], Duration::from_millis(250)));

// Both triggers held, regardless of order or time gap.
ButtonBinding::chord(ChordPattern::held([
    ButtonPattern::press(SustainedButtonInput::threshold(
        GamepadTrigger::Left,
        Hysteresis::new(0.5, 0.4),
    )),
    ButtonPattern::press(SustainedButtonInput::threshold(
        GamepadTrigger::Right,
        Hysteresis::new(0.5, 0.4),
    )),
]));

// B after A within 500ms.
ButtonBinding::sequence(SequencePattern::new(
    [
        ButtonPattern::press(key(KeyCode::A)),
        ButtonPattern::press(key(KeyCode::B)),
    ],
    Duration::from_millis(500),
));
```

Sequences are lenient by default: unrelated binary edges between steps
do not invalidate the chain. `SequencePattern::new(...).strict(true)`
opts into fighting-game-style behavior where an unrelated `ButtonInput`
edge flushes the expected next step. The flushing edge is not consumed;
other bindings on that input observe it normally. Raw analog motion
that does not cross a `ButtonInput` discretizer does not count as
unrelated input.

### Evaluation order and specificity

Bindings inside one map are sorted by:

1. higher binding priority,
2. greater specificity,
3. declaration order.

Specificity is an integer score. Higher scores are more specific.

For continuous bindings:

```text
specificity = precondition_count
```

For button bindings:

```text
specificity = precondition_count + pattern_score
```

`pattern_score` is:

- `1` for `Press`, `Hold`, `Tap`, `DoubleTap`, and `DoubleTapHold`,
- the number of member patterns for `ChordPattern::Held` and
  `ChordPattern::Within`,
- the number of sequence steps for `SequencePattern`.

Nested chords and sequences are invalid, so this score does not need
recursive weighting. This keeps the common "more specific gesture wins"
behavior without requiring explicit consumption.

When multiple button bindings share a trigger source, the first binding
whose conditions are satisfied fires. Lower-precedence bindings on that
trigger source are suppressed for that edge automatically; consumption is
not needed for ordinary "more specific wins" behavior. Suppression is
edge-based: a binding suppressed on a press edge does not activate later
while that physical source remains held. It can activate only on a later
qualifying press edge after the source has been released or otherwise
returned inactive.

```rust
m.heavy_attack()
    .bind(mouse_button(MouseButton::Left).when(key(KeyCode::ShiftLeft)));

m.attack().bind(mouse_button(MouseButton::Left));
```

With Shift held, `heavy_attack` wins. Without Shift, its precondition is
unsatisfied and `attack` fires.

### Consumption

Consumption is button-only and configured through
`ButtonBindingOptions::consumption`.

```rust
ButtonBindingOptions::default().consumption(Consumption::Consume)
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

The macro generates a builder extension trait, implemented for
`MapBuilder<'_, A>`, with typed per-action methods. The returned action
builders' `.bind()` methods are infallible for valid Rust-authored
descriptors because they accept only the binding family required by that
action.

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

`try_bind()` accepts the action's native binding kind plus lossless
widenings that mirror the static source conversions:

| Action kind | Accepted `BindingKind`s |
|---|---|
| `Discrete` | `Button` |
| `Trigger` | `Trigger`, simple `Button` |
| `AxisLevel` | `Axis1D`, `Trigger`, simple `Button` |
| `AxisDelta` | `Delta1D` |
| `VectorLevel` | `Axis2D` |
| `VectorDelta` | `Delta2D` |

Automatic widening is source-level only. A `Button` binding can widen to
a continuous action only when it is a simple `Press` pattern over a
`ButtonSource` with default button options. It becomes the target
continuous descriptor with default value and binding options. A `Trigger`
binding widened to `AxisLevel` preserves its source, shared binding
options, and compatible value-processing fields; axis-only options such
as inversion use defaults. Gesture bindings such as hold, tap, chord,
sequence, and consumption are not widened because doing so would discard
semantics. Cross-semantic conversions such as integrate, differentiate,
threshold, and `positive_half` must be constructed explicitly before
calling `try_bind()`.

```rust
#[derive(Debug, thiserror::Error)]
pub enum BindError {
    #[error("binding kind {got:?} does not match action kind {action:?} (expected one of {expected:?})")]
    KindMismatch {
        action: ActionKind,
        expected: &'static [BindingKind],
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
    InvalidPreconditionSource,
    UnsupportedWidening,
}
```

Use cases:

| Use case | Action known at | Binding known at | API |
|---|---|---|---|
| defaults in code | compile time | compile time | `m.jump().bind(key(...))` |
| per-action config load | compile time | runtime | `m.jump().bind(ButtonBinding::try_from(binding)?)` |
| generic settings UI | runtime | runtime | `m.try_bind(action, binding)?` |

`try_edit()` is atomic: the closure edits a staged descriptor set, and
if it returns an error the map is left unchanged. On success, `edit()`
and `try_edit()` replace the descriptor set and rebuild the map's
per-binding runtime state. Pending holds, taps, sequence/chord windows,
hysteresis state, per-step accumulators, and deferred chord queues are
cleared.

Edits do not receive an `InputState`, so they do not immediately
reconcile resolved action values against currently held physical input.
After rebinding an active map, call `sync(&raw)` and then `tick(now, dt)`
if the application wants current accessors and deactivation/changed
transitions to reflect the new bindings immediately.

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
converted with widening, `TriggerInput::positive_half(...)`,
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

When a paired input can be represented as either 1D or 2D and both
families are allowed by the filter, listening prefers the 2D source. A
stick movement captures `AxisSource2D::stick(...)`; mouse motion captures
`DeltaSource2D::MouseDelta`; scroll captures `DeltaSource2D::Scroll`. If
2D is not allowed but 1D is allowed, listening captures the dominant axis
that crosses the threshold; exact ties choose `Axis::X`.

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

## Implementation Staging

This document describes the full target API. Implementation should land
in stages so the core input path can stabilize before the more complex
gesture machinery:

1. raw input state, `InputActions` derive support, simple press
   bindings, continuous level/delta bindings, map-owned delta
   accumulation, `tick()`, `sync()`, and typed accessors,
2. runtime rebinding, descriptor validation, listening mode, serde, and
   advisory conflict inspection,
3. holds, taps, double-taps, chords, sequences, specificity edge cases,
   and consumption/deferral behavior.

Later stages must preserve the public semantics described above, but the
initial implementation does not need to land every advanced button
pattern at once.

## Dependencies

- core API: `std` and `bitflags` (`ListenKindSet`),
- `monarch-input-macros`: `#[derive(InputActions)]`,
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
