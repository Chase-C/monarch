use std::ops::Deref;

pub struct Tracked<T> {
    data: T,
    generation: u64,
}

impl<T> Tracked<T> {
    pub fn new(data: T) -> Self {
        Self { data, generation: 1 }
    }

    pub fn get(&self) -> &T {
        &self.data
    }

    pub fn modify(
        &mut self,
        f: impl FnOnce(&mut T),
    ) {
        f(&mut self.data);
        self.generation += 1;
    }

    pub fn set(
        &mut self,
        data: T,
    ) {
        self.data = data;
        self.generation += 1;
    }

    pub fn touch(&mut self) {
        self.generation += 1;
    }

    pub fn into_inner(self) -> T {
        self.data
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }
}

impl<T> Deref for Tracked<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_starts_at_generation_1() {
        let t = Tracked::new(42);
        assert_eq!(t.generation(), 1);
        assert_eq!(*t, 42);
    }

    #[test]
    fn modify_bumps_generation() {
        let mut t = Tracked::new(10);
        t.modify(|v| *v += 5);
        assert_eq!(t.generation(), 2);
        assert_eq!(*t, 15);
    }

    #[test]
    fn set_bumps_generation() {
        let mut t = Tracked::new(10);
        t.set(99);
        assert_eq!(t.generation(), 2);
        assert_eq!(*t, 99);
    }

    #[test]
    fn touch_bumps_generation_without_changing_data() {
        let mut t = Tracked::new(42);
        t.touch();
        assert_eq!(t.generation(), 2);
        assert_eq!(*t, 42);
    }

    #[test]
    fn deref_does_not_bump() {
        let t = Tracked::new(42);
        let _ = *t;
        assert_eq!(t.generation(), 1);
    }

    #[test]
    fn into_inner_returns_data() {
        let t = Tracked::new(String::from("hello"));
        let s = t.into_inner();
        assert_eq!(s, "hello");
    }
}
