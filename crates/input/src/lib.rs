pub mod action;
pub mod axis;
pub mod binding;
pub mod context;
pub mod error;
pub mod gamepad;
pub mod input_event;
pub mod input_map;
pub mod input_source;
pub mod key_code;
pub mod listen;
pub mod mouse;
pub mod source;
pub(crate) mod machine;

#[cfg(feature = "winit")]
pub mod winit_source;

// Re-export the derive macro.
pub use monarch_input_macros::InputActions;

// Re-export core types at crate root for convenience.
pub use action::{InputActions as InputActionsTrait, Phase, RawSignal, SignalKind, StorageOps};
pub use binding::{AfterCondition, AxisCurve, Binding, TimingModifier};
pub use context::ContextId;
pub use error::BindingConflict;
pub use gamepad::{GamepadAxisKind, GamepadButton, GamepadId, GamepadStick};
pub use input_event::{InputEvent, InputEventKind};
pub use input_map::InputMap;
pub use input_source::InputSource;
pub use key_code::KeyCode;
pub use listen::ListenFilter;
pub use mouse::MouseButton;
pub use source::{Axis, CompositeKeysMap, Source};

#[cfg(feature = "winit")]
pub use winit_source::WinitInputSource;
