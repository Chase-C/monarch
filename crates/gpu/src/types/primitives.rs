// Basic device identifiers and types

/// Enumeration index into the physical device list returned by the backend.
///
/// This is not the hardware model id: identical GPUs can report the same
/// hardware device id, so device selection uses this per-enumeration index.
pub type DeviceId = u32;

/// Hardware vendor identifier (e.g., NVIDIA, AMD, Intel)
pub type VendorId = u32;

/// Unique tag identifying a specific command dispatcher instance
pub type DispatcherTag = u32;

/// Classification of GPU device types based on hardware architecture
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceType {
    /// Unknown or unrecognized device type
    Unknown,
    /// Dedicated GPU with its own memory (e.g., desktop graphics cards)
    Discrete,
    /// GPU integrated into the CPU or chipset, sharing system memory
    Integrated,
    /// Software-emulated GPU or virtualized graphics device
    Virtual,
    /// CPU-based software rendering fallback
    CPU,
}

/// Command queue execution priority for GPU operations
///
/// Maps to Vulkan queue priorities with specific float values:
/// - High: 0.8, Medium: 0.5, Low: 0.2
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    /// High priority operations (0.8) - critical rendering tasks
    High,
    /// Medium priority operations (0.5) - standard rendering workloads
    Medium,
    /// Low priority operations (0.2) - background processing, uploads
    Low,
}

impl Priority {
    pub(crate) fn value(&self) -> f32 {
        match self {
            Priority::Low => 0.2,
            Priority::Medium => 0.5,
            Priority::High => 0.8,
        }
    }
}

// Basic geometric primitives

/// Represents a contiguous range with a starting point and length
///
/// Commonly used for specifying array layer ranges in textures and
/// other indexed resource operations.
#[derive(Debug, Clone, Copy, PartialOrd, Ord, PartialEq, Eq, Hash)]
pub struct Range<T> {
    /// Starting index or offset of the range
    pub first: T,
    /// Number of elements in the range
    pub length: T,
}

/// Two-dimensional size specification for images, surfaces, and viewports
///
/// Used extensively for swapchain dimensions, texture sizes, and render target extents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Extent2D<T> {
    /// Width in pixels or other units
    pub width: T,
    /// Height in pixels or other units
    pub height: T,
}

/// Two-dimensional position offset for rectangular regions
///
/// Used in combination with Extent2D to define positioned rectangles
/// for viewports, scissor regions, and image operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Offset2D<T> {
    /// Horizontal offset from origin
    pub x: T,
    /// Vertical offset from origin
    pub y: T,
}

/// Three-dimensional size specification for volumes and 3D textures
///
/// Also used as a 3D offset when all dimensions represent positions
/// rather than sizes (e.g., texture copy operations).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Extent3D<T> {
    /// Width in pixels or other units
    pub width: T,
    /// Height in pixels or other units
    pub height: T,
    /// Depth in pixels or other units (1 for 2D images)
    pub depth: T,
}

/// Two-dimensional rectangle defined by position and size
///
/// Generic over offset and extent types to support different coordinate systems
/// (e.g., integer pixels vs. normalized coordinates). Used for viewport bounds,
/// scissor rectangles, and rendering regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect2D<O, E> {
    /// Position offset from origin
    pub offset: Offset2D<O>,
    /// Size of the rectangle
    pub extent: Extent2D<E>,
}

/// RGBA color representation with generic component type
///
/// Commonly used with f32 for clear colors and normalized color values,
/// or with integer types for pixel data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba<T> {
    /// Red component
    pub r: T,
    /// Green component
    pub g: T,
    /// Blue component
    pub b: T,
    /// Alpha (transparency) component
    pub a: T,
}

impl<T: Default> Default for Range<T> {
    fn default() -> Self {
        Self {
            first: T::default(),
            length: T::default(),
        }
    }
}

impl<T: Default> Default for Extent2D<T> {
    fn default() -> Self {
        Self {
            width: T::default(),
            height: T::default(),
        }
    }
}

impl<T: Default> Default for Offset2D<T> {
    fn default() -> Self {
        Self {
            x: T::default(),
            y: T::default(),
        }
    }
}

impl<T: Default> Default for Extent3D<T> {
    fn default() -> Self {
        Self {
            width: T::default(),
            height: T::default(),
            depth: T::default(),
        }
    }
}

impl<O: Default, E: Default> Default for Rect2D<O, E> {
    fn default() -> Self {
        Self {
            offset: Offset2D::default(),
            extent: Extent2D::default(),
        }
    }
}

impl<T: Default> Default for Rgba<T> {
    fn default() -> Self {
        Self {
            r: T::default(),
            g: T::default(),
            b: T::default(),
            a: T::default(),
        }
    }
}
