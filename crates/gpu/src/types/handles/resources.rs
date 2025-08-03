use slotmap::DefaultKey;
use std::marker::PhantomData;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Handle<T: Resource> {
    pub(crate) key: DefaultKey,
    pub(crate) kind: PhantomData<T>,
}

impl<T: Resource> Handle<T> {
    pub fn new(key: DefaultKey) -> Self {
        Self { key, kind: PhantomData }
    }
}

impl<T: Resource> Default for Handle<T> {
    fn default() -> Self {
        Self {
            key: DefaultKey::default(),
            kind: PhantomData,
        }
    }
}

pub trait Resource {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Buffer;
impl Resource for Buffer {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Texture;
impl Resource for Texture {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderPass;
impl Resource for RenderPass {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderPassLayout;
impl Resource for RenderPassLayout {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shader;
impl Resource for Shader {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindGroup;
impl Resource for BindGroup {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindGroupLayout;
impl Resource for BindGroupLayout {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Semaphore;
impl Resource for Semaphore {}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MemoryResource {
    Buffer(Handle<Buffer>),
    Texture(Handle<Texture>),
}