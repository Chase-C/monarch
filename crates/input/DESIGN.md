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
raw.handle(event)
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

Crossing between these families requires an explicit binding-level
conversion with `.integrate()` or `.differentiate()` so the `dt`
semantics are visible at the binding site.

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
- Event emission can be disabled per action per map with
  `.events(false)`.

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
        .bind(GamepadTrigger::Right.to_discrete(0.5, 0.4));

    m.throttle()
        .bind(GamepadTrigger::Left)
        .bind(Key(KeyCode::W)); // Button -> Trigger widening

    m.movement()
        .bind(AxisSource2D::wasd().into().normalize())
        .bind(GamepadStick::Left.into().dead_zone(0.1));

    m.look()
        .events(false)
        .bind(DeltaSource2D::MouseDelta.into().sensitivity(2.0))
        .bind(GamepadStick::Right.into().dead_zone(0.1).integrate());
});

// Per platform event:
if let Some(event) = input_source.translate(&platform_event) {
    raw.handle(event);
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

## Driving Input

### Frame API

```rust
impl InputState {
    pub fn new() -> Self;
    pub fn handle(&mut self, event: InputEvent);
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
raw.handle(event);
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
match user intent. Call `clear_pending()` before reactivating such a
map unless preserving that pending state is deliberate.

Plain held-state checks and preconditions observe the current
`InputState` snapshot on the next event because they query `InputState`
directly. `.integrate()` bindings use only ticks in which the map was
active; missed frames do not back-fill motion.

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

The derive macro generates:

- an `InputActions` implementation,
- typed storage for action values,
- a companion event enum named by appending `Event`,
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

The accessor trait is generated in the user's crate, so callers must
import it, or a prelude that re-exports it, to call `input.jump()`.

`InputMap<A>` stores `A::Storage` directly. Normal typed access does not
use a runtime `SignalValue` enum or `Any` dispatch.

For `#[discrete]` actions, `_pressed()` and `_released()` return `true`
when the corresponding `Activated` or `Deactivated` event was emitted
for the current tick.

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
```

`MouseMotion` and `Scroll` are unbounded per-event displacement.
`GamepadAxis` is bounded sustained level state.

An `InputState` represents one logical player's raw input stream.
Gamepad IDs appear in `InputEvent`; routing gamepad events to the
correct player-owned `InputState` is the application's responsibility.
Source values inside maps do not carry player IDs.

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
| `TriggerSource::trigger(trigger)` | gamepad trigger |
| `AxisSource1D::stick_axis(stick, axis)` | one signed stick axis |
| `AxisSource1D::axis(pos, neg)` | signed axis from two trigger-like inputs |
| `AxisSource2D::stick(stick)` | 2D gamepad stick |
| `AxisSource2D::vector(x, y)` | 2D level vector from two 1D axes |
| `AxisSource2D::wasd()` | `D/A` for X, `W/S` for Y |
| `AxisSource2D::arrows()` | arrow-key movement |
| `DeltaSource1D::MouseAxis(axis)` | one mouse-motion axis |
| `DeltaSource1D::ScrollAxis(axis)` | one scroll axis |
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
| `.positive_half()` | `AxisSource1D` | `TriggerSource` | rectify signed axis to `[0, 1]` |
| `.to_discrete(press, release)` | non-button source | `ButtonSource` | hysteresis on magnitude |
| `.per_step(threshold)` | delta source | `ButtonSource` | one binary edge per accumulated step |
| `.integrate()` | level binding | delta binding | multiply sampled level by frame `dt` |
| `.differentiate()` | delta binding | level binding | divide accumulated delta by frame `dt` |

`.integrate()` and `.differentiate()` live on bindings, not sources,
because they need the frame `dt` supplied to `tick()`. They come after
source composition and after any modifiers that apply to the original
family.

```rust
// Stick as mouse-look displacement.
GamepadStick::Right
    .into()          // AxisBinding2D
    .dead_zone(0.1)
    .integrate()     // DeltaBinding2D
    .sensitivity(0.5)

// Mouse as a level-semantic axis.
DeltaSource1D::MouseAxis(Axis::X)
    .into()
    .sensitivity(0.01)
    .differentiate()
    .clamp(-1.0, 1.0)
```

Mixed level/delta composition inside one source is not supported.
Compose within one source family, or bind multiple converted bindings to
the same action and let action arbitration choose the resolved value.

### Discretizers

`.to_discrete(press, release)` creates a `ButtonSource` with hysteresis:

- crossing above `press` activates,
- falling to or below `release` deactivates,
- values between thresholds preserve previous binary state,
- `release <= press` is required,
- 1D sources compare `abs(value)`,
- 2D sources compare vector magnitude.

`.per_step(threshold)` is for scroll detents, mouse flicks, and similar
"one edge per N units" patterns. It accumulates signed delta magnitude
and emits a binary edge each time the absolute accumulator crosses the
threshold. The resulting button is unsigned; bind separate sources for
direction-aware behavior.

### Binding types

Each action kind has one native binding type.

| Binding type | For action | Pipeline |
|---|---|---|
| `ButtonBinding` | `#[discrete]` | button |
| `TriggerBinding` | `#[trigger]` | axis |
| `AxisBinding1D` | `#[axis(level)]` | axis |
| `AxisBinding2D` | `#[vector(level)]` | axis |
| `DeltaBinding1D` | `#[axis(delta)]` | delta |
| `DeltaBinding2D` | `#[vector(delta)]` | delta |

Sources implement `Into<Binding>` for their native binding type, so
source-first authoring stays concise:

```rust
m.jump().bind(Key(KeyCode::Space));

m.throttle()
    .bind(GamepadTrigger::Left)
    .bind(Key(KeyCode::W)); // ButtonSource widens to TriggerBinding

m.look()
    .bind(DeltaSource2D::MouseDelta.into().sensitivity(2.0))
    .bind(GamepadStick::Right.into().dead_zone(0.1).integrate());
```

Per-action `.bind()` accepts only the matching binding family. Invalid
modifier calls, invalid source composition, and mismatched action
families fail to compile in the static path.

## Binding Pipelines

### Axis pipeline

`TriggerBinding`, `AxisBinding1D`, and `AxisBinding2D` apply modifiers
in this order:

```text
dead_zone -> outer_dead_zone -> curve -> sensitivity -> invert
          -> user_clamp -> normalize -> output_clamp
```

`user_clamp` is the optional per-binding `.clamp(min, max)`.
`output_clamp` is the final clamp imposed by the action kind:

- `#[trigger]`: `[0, 1]`,
- `#[axis(level)]`: `[-1, 1]`,
- `#[vector(level)]`: `[-1, 1]` per axis.

Axis modifiers:

| Modifier | Applies to | Meaning |
|---|---|---|
| `.dead_zone(f32)` | trigger, 1D, 2D | remapping dead zone; radial for 2D |
| `.dead_zone_per_axis(f32)` | 2D | per-axis signed dead zone |
| `.outer_dead_zone(f32)` | trigger, 1D, 2D | saturate near the physical maximum |
| `.sensitivity(f32)` | trigger, 1D, 2D | multiplicative scale |
| `.curve(AxisCurve)` | trigger, 1D, 2D | response curve |
| `.invert()` | 1D | negate scalar value |
| `.invert_x()`, `.invert_y()` | 2D | negate selected axis |
| `.clamp(min, max)` | trigger, 1D, 2D | user-stage clamp before normalize |
| `.normalize()` | 2D | cap vector length at `1.0` |
| `.threshold(f32)` | continuous bindings | `Changed` event threshold |

`AxisSource2D::wasd()` and `AxisSource2D::arrows()` do not normalize
implicitly. Without `.normalize()`, diagonal input such as W+D produces
`[1.0, 1.0]`.

`wasd()` and `arrows()` use physical `KeyCode` values, so they follow
key position rather than localized character layout.

### Delta pipeline

`DeltaBinding1D` and `DeltaBinding2D` apply:

```text
min_filter -> curve -> sensitivity -> invert
```

Delta sources are unbounded and rest at exact zero, so they have no
`dead_zone`, `outer_dead_zone`, `clamp`, `normalize`, or output clamp.

Delta modifiers:

| Modifier | Applies to | Meaning |
|---|---|---|
| `.min_filter(f32)` | 1D, 2D | per-frame jitter floor |
| `.sensitivity(f32)` | 1D, 2D | multiplicative scale |
| `.curve(AxisCurve)` | 1D, 2D | response curve |
| `.invert()` | 1D | negate scalar value |
| `.invert_x()`, `.invert_y()` | 2D | negate selected axis |
| `.threshold(f32)` | continuous bindings | `Changed` event threshold |

`.min_filter()` zeroes the per-frame value before arbitration.
`.threshold()` filters `Changed` event emission after arbitration.

Delta action values are already per-frame displacement:

```rust
yaw += input.look_x() * sensitivity;
// not: yaw += input.look_x() * sensitivity * dt;
```

Level values usually feed time integration. For example, a stick bound
to a delta action uses `.integrate()`, which multiplies the sampled
level by `dt` inside the input system.

### Curves

```rust
pub enum AxisCurve {
    Linear,
    Quadratic,
    Logarithmic,
}
```

Curves operate on normalized magnitudes and preserve sign or vector
direction:

- `Linear`: `x`,
- `Quadratic`: `sign(x) * abs(x)^2`,
- `Logarithmic`: `sign(x) * ln(1 + 9 * abs(x)) / ln(10)`.

For 2D values, the curve is applied to vector magnitude and then
projected back along the original direction. Zero stays zero.

### Timing modifiers

`ButtonBinding` supports timing modifiers:

| Modifier | Behavior |
|---|---|
| `.hold(duration)` | activates after a continuous hold; deactivates on release |
| `.tap(duration)` | emits `Activated` then `Deactivated` on release within the duration |
| `.double_tap(window)` | emits `Activated` then `Deactivated` on the second press within the window |

A binding may use at most one timing modifier. `.tap()` necessarily
waits for release before firing.

### General modifiers

| Modifier | Applies to | Meaning |
|---|---|---|
| `.priority(i32)` | all bindings | higher priority evaluates earlier |
| `.precondition(source)` | all bindings | passive held-state gate |
| `.consumes()` | all bindings | explicit suppression/deferral behavior |
| `.strict()` | button bindings | unrelated button edges invalidate an `.after()` sequence |

## Binding Semantics

### Signal resolution

The trigger contributes the value. Conditions only gate it.

- `#[discrete]`: `true` when active and conditions pass, else `false`.
- `#[trigger]`: processed scalar or `0.0`.
- `#[axis(level)]`: processed scalar or `0.0`.
- `#[axis(delta)]`: processed scalar delta or `0.0`.
- `#[vector(level)]` / `#[vector(delta)]`: processed vector or
  `[0.0, 0.0]`.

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
from the resolved action value.

- For `f32`, `delta = abs(current - previous)`.
- For `[f32; 2]`, `delta` is Euclidean distance.
- If a binding wins this frame, use that binding's `.threshold()`.
- If the action falls back to neutral, use the previous winner's
  threshold.
- Emit `Changed` when `delta >= threshold`.

Default thresholds:

- axis bindings: `0.01`,
- delta bindings: `0.0`.

## Conditions, Chords, and Sequences

Only button bindings support chords and sequences. All binding types
support `.precondition()`.

| Method | Form | Fires when | Typical use |
|---|---|---|---|
| `.precondition(source)` | asymmetric gate | trigger edge arrives while source is already held | Ctrl+S, mode gates |
| `.and_held(binding)` | unbounded symmetric AND | any member edge makes all members held | "while both held" actions |
| `.and(binding)` | windowed chord | members activate within a window (250ms) | deliberate simultaneous gestures |
| `.and_within(binding, duration)` | windowed chord | same, with explicit window | custom chord windows |
| `.after(binding, window)` | sequence | trigger follows a completed condition binding | combos, ordered inputs |

`.precondition()` is passive. It cannot have timing modifiers or
sub-conditions of its own. Multiple preconditions combine with AND. Use
multiple bindings to express OR.

`.and_held()`, `.and()`, and `.after()` accept a `ButtonSource` or a
`ButtonBinding` rooted in a `ButtonSource`. This allows timed or
conditioned button gestures to participate in larger button gestures.

A single binding may not mix windowed `.and()` and unbounded
`.and_held()` chord forms.

Examples:

```rust
// Ctrl+W: Ctrl must already be held when W is pressed.
ButtonBinding::new(Key(KeyCode::W))
    .precondition(Key(KeyCode::ControlLeft));

// Hold RMB to enable mouse look.
DeltaBinding2D::new(DeltaSource2D::MouseDelta)
    .precondition(Mouse(MouseButton::Right));

// A and D within the default chord window.
ButtonBinding::new(Key(KeyCode::A))
    .and(Key(KeyCode::D));

// Both triggers held, regardless of order or time gap.
ButtonBinding::new(GamepadTrigger::Left.to_discrete(0.5, 0.4))
    .and_held(GamepadTrigger::Right.to_discrete(0.5, 0.4));

// B after A within 500ms.
ButtonBinding::new(Key(KeyCode::B))
    .after(Key(KeyCode::A), Duration::from_millis(500));
```

Sequences are lenient by default: unrelated binary edges between steps
do not invalidate the chain. `.strict()` opts into fighting-game-style
behavior where an unrelated `ButtonSource` edge flushes the expected
next step. Raw analog motion that does not change a `ButtonSource`
state does not count as unrelated input.

### Evaluation order and specificity

Bindings inside one map are sorted by:

1. higher `.priority(i32)`,
2. greater specificity,
3. declaration order.

Specificity is the number of conditions attached to the binding.

When multiple bindings share a trigger source, the first binding whose
conditions are satisfied fires. Lower-precedence bindings on that
trigger source are suppressed for that edge automatically; `.consumes()`
is not needed for ordinary "more specific wins" behavior.

```rust
m.heavy_attack().bind(
    ButtonBinding::new(Mouse(MouseButton::Left))
        .precondition(Key(KeyCode::ShiftLeft)),
);

m.attack().bind(Mouse(MouseButton::Left));
```

With Shift held, `heavy_attack` wins. Without Shift, its precondition is
unsatisfied and `attack` fires.

### Consumption

`.consumes()` handles cases that automatic specificity does not cover:

1. equal-precedence overrides,
2. claims across non-trigger chord/sequence member sources,
3. windowed-chord deferral.

| Binding form | `.consumes()` behavior |
|---|---|
| single-source binding | suppress other same-trigger bindings for this edge |
| `.precondition(...)` only | same; preconditions remain passive and are never consumed |
| `.and(...)` | defer bare bindings on member sources during the chord window; drop them if the chord completes, fire them belatedly if it expires |
| `.and_held(...)` | consume only the edge that completed the conjunction |
| `.after(...)` | consume the trigger edge; earlier sequence-member edges are not retroactively suppressed |

Consumption is map-local. Another map receiving the same events performs
its own independent evaluation.

For composed 2D sources, consuming the composite consumes its
constituent physical inputs inside that map.

## Action Event Behavior

| Binding form | Event behavior |
|---|---|
| untimed `ButtonBinding` | press -> `Activated`; release -> `Deactivated` |
| continuous binding | `Changed` when resolved value moves by threshold |
| `.hold(duration)` | `Activated` when hold completes; `Deactivated` on later release |
| `.tap(duration)` | successful release emits `Activated`, then `Deactivated` |
| `.double_tap(window)` | successful second press emits `Activated`, then `Deactivated` |

For momentary bindings, `Activated` is emitted before `Deactivated` with
the same timestamp.

For delta actions, returning to zero after a motion frame is a value
change and may emit `Changed`. Subsequent idle frames do not emit events
because the value remains zero.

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
`.bind()` methods are infallible because they accept only the binding
family required by that action.

```rust
impl<'a, A: InputActions> ButtonActionBuilder<'a, A> {
    pub fn bind(self, binding: impl Into<ButtonBinding>) -> Self;
    pub fn clear(self) -> Self;
    pub fn events(self, on: bool) -> Self;
}
```

`events(false)` disables action-event emission for that action in that
map. Signal resolution and accessors still work.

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

    #[error("binding cannot combine multiple timing modifiers")]
    ConflictingTimingModifiers,

    #[error("binding cannot mix windowed (.and) and unbounded (.and_held) chord forms")]
    MixedChordForms,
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
    pub fn bindings(&self, action: A) -> &[Binding];
    pub fn conflicts(&self) -> Vec<BindingConflict<A>>;
}

impl Binding {
    pub fn from_source(source: Source) -> Self;
    pub fn source(&self) -> Source;
    pub fn kind(&self) -> BindingKind;
}

pub struct BindingConflict<A: InputActions> {
    pub source: Source,
    pub actions: Vec<A>,
}
```

Bindings are immutable descriptors. Settings UIs read them, clone and
modify the clone with normal builder-style modifier setters, then
replace the action's binding set through `edit()` or `try_edit()`.

Conflict detection is advisory and conservative:

- it reports overlapping trigger sources,
- it ignores conditions,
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
impl ListenFilter {
    pub const ANY: Self;
    pub const fn for_action_native(kind: ActionKind) -> Self;
    pub const fn for_action_with_conversions(kind: ActionKind) -> Self;
}
```

`for_action_native` accepts families that bind directly to the action.
`for_action_with_conversions` also accepts common families that can be
wrapped with widening, `.positive_half()`, `.integrate()`, or
`.differentiate()`. The settings UI remains responsible for choosing the
wrapper.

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

- **Typed actions keep gameplay code device-agnostic.** Gameplay reads
  `jump()` or `movement()` instead of raw keys, buttons, and axes.

- **`InputState` and `InputMap` are separate.** One physical snapshot can
  feed multiple independent binding maps, and the application owns map
  activation policy.

- **Level and delta are separate semantics.** Sticks and triggers are
  sustained intensities; mouse and scroll are per-frame displacement.
  Explicit conversions prevent hidden `dt` mistakes.

- **Static binding should be infallible.** Generated per-action builders
  accept only the binding family required by the action. Runtime errors
  are reserved for dynamic settings UIs and conflicting timing/chord
  modifiers.

- **Specificity wins automatically.** The common case, such as
  Shift+Click overriding Click, should not require `.consumes()`.
  Consumption exists for equal-precedence overrides, cross-source
  claims, and windowed-chord deferral.

- **`tick(now, dt)` is explicit.** Timing stays deterministic,
  testable, and independent of platform clocks.

- **Touch is out of scope.** Multi-touch gestures do not fit cleanly into
  the current source and signal model.
