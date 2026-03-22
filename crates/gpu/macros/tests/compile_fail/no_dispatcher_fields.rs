use monarch_gpu as gpu;

#[derive(gpu::GpuState)]
struct MyGpu<A: gpu::Api> {
    pub name: String,
    _marker: std::marker::PhantomData<A>,
}

fn main() {}
