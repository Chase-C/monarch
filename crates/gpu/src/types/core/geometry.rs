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