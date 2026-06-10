use std::fmt;

/// Per-binding mutable runtime state stored inline with binding descriptors.
///
/// Cloning resets the contained value to `T::default()` instead of copying it, so
/// cloning a descriptor always creates fresh runtime state. Equality ignores the
/// contained value, making descriptor equality compare configuration only.
pub(crate) struct RuntimeState<T>(pub(crate) T);

impl<T: Default> Default for RuntimeState<T> {
    fn default() -> Self {
        Self(T::default())
    }
}

impl<T: Default> Clone for RuntimeState<T> {
    fn clone(&self) -> Self {
        Self(T::default())
    }
}

impl<T> PartialEq for RuntimeState<T> {
    fn eq(
        &self,
        _other: &Self,
    ) -> bool {
        true
    }
}

impl<T: fmt::Debug> fmt::Debug for RuntimeState<T> {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        self.0.fmt(f)
    }
}
