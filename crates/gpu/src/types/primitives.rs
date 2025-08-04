// Basic device identifiers and types
pub type DeviceId = u32;
pub type VendorId = u32;
pub type DispatcherTag = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceType {
    Unknown,
    Discrete,
    Integrated,
    Virtual,
    CPU,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    High,
    Medium,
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
#[derive(Debug, Clone, Copy, PartialOrd, Ord, PartialEq, Eq, Hash)]
pub struct Range<T> {
    pub first: T,
    pub length: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Extent2D<T> {
    pub width: T,
    pub height: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Offset2D<T> {
    pub x: T,
    pub y: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Extent3D<T> {
    pub width: T,
    pub height: T,
    pub depth: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rect2D<O, E> {
    pub offset: Offset2D<O>,
    pub extent: Extent2D<E>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgba<T> {
    pub r: T,
    pub g: T,
    pub b: T,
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