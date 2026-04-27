# monarch-audio Design

## Purpose

`monarch-audio` provides spatial audio playback for Monarch
applications. It handles audio device initialization, sound loading,
mixing, and 3D spatialization, giving games a straightforward API
for playing sounds and music without managing low-level audio
backends directly.

## Design Goals

- **Simple playback API**: Playing a sound effect or looping music
  should be a one-liner. Common cases should be trivial; advanced
  mixing should be possible.
- **Spatial audio**: First-class support for 3D positioned sound
  sources and listener tracking, integrated with the game's
  coordinate system.
- **Non-blocking**: Audio runs on its own thread(s). The game
  thread submits commands (play, stop, set volume, update
  position) without blocking on audio processing.
- **Resource-friendly**: Streaming for music/long audio, decoded
  buffers for short sound effects. Memory budget should be
  controllable.
- **Backend-agnostic**: Abstract over platform audio APIs behind
  a unified interface. Likely candidates: CPAL for cross-platform
  device access, with optional platform-specific backends.

## Core API

### `AudioEngine`

The central handle. Created once, typically owned by `AppContext`:

```rust
struct AudioEngine { /* ... */ }

impl AudioEngine {
    pub fn new(desc: AudioDesc) -> Result<Self>;
    pub fn play(&self, sound: &SoundHandle) -> PlaybackHandle;
    pub fn play_spatial(
        &self,
        sound: &SoundHandle,
        position: Vec3,
    ) -> PlaybackHandle;
    pub fn set_listener(
        &self,
        position: Vec3,
        forward: Vec3,
        up: Vec3,
    );
    pub fn set_master_volume(&self, volume: f32);
}
```

### `SoundHandle`

A loaded audio asset, either buffered or streaming:

```rust
// Decoded in memory — sound effects
let sfx = engine.load_buffer("assets/hit.wav")?;

// Streamed from disk — music, ambience
let music = engine.load_stream("assets/music.ogg")?;
```

### `PlaybackHandle`

Controls an active sound instance:

```rust
impl PlaybackHandle {
    pub fn set_volume(&self, volume: f32);
    pub fn set_position(&self, position: Vec3);
    pub fn pause(&self);
    pub fn resume(&self);
    pub fn stop(&self);
    pub fn is_playing(&self) -> bool;
}
```

### `AudioDesc`

Configuration for engine initialization:

```rust
struct AudioDesc {
    pub sample_rate: Option<u32>,   // None = device default
    pub channels: Option<u16>,      // None = device default
    pub max_concurrent_sounds: u32, // Voice limit
}
```

## Architecture

```
Game Thread                    Audio Thread
-----------                    ------------
engine.play(sfx)  ----cmd----> Mixer
engine.set_listener(...)       |-> Voice pool
                               |-> Spatial processing
                               |-> Output to device
```

Commands are sent via a lock-free ring buffer from the game thread
to the audio thread. No mutex contention on the hot path.

## Integration with monarch-app

When `monarch-app` has the `audio` feature enabled:

- `AppContext` gains an `audio: AudioEngine` field
- The framework initializes the audio engine during app startup
- The framework shuts it down cleanly on exit
- The user plays sounds via `ctx.audio.play(...)` in their
  `App::update()` or `App::init()`

## Integration with monarch-assets

Audio assets (WAV, OGG, FLAC) can be loaded through the asset
pipeline via an `AudioDecodeBridge`, following the same pattern
as `ImageDecodeBridge`. This is optional — `AudioEngine` can also
load files directly for simpler use cases.

## Dependencies

- `cpal` (required) — cross-platform audio device access
- `hound` or similar (required) — WAV decoding
- `lewton` / `ogg` (optional) — OGG/Vorbis decoding
- `glam` (required) — Vec3 for spatial audio positions

Does NOT depend on `monarch-gpu`, `monarch-rendering`, or
`monarch-app`.

## Open questions

- Should mixing/effects (reverb, low-pass, etc.) be in scope for
  v1, or deferred to a later iteration?
- Should the spatial audio model be simple (distance attenuation +
  panning) or full HRTF from the start?
- How should audio groups / buses work? (e.g., separate volume
  controls for SFX, music, voice)
- Should `SoundHandle` integrate with `monarch-assets`'s
  `AssetHandle` system, or remain independent?
- Is MIDI / tracker module playback worth supporting?
