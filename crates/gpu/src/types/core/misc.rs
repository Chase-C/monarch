use crate::types::handles::{Handle, Buffer, Texture};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MemoryResource {
    Buffer(Handle<Buffer>),
    Texture(Handle<Texture>),
}