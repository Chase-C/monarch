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