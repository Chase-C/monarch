use monarch_gpu as gpu;

#[derive(gpu::GpuState)]
enum MyGpu<A: gpu::Api> {
    #[gpu(priority = 1)]
    First(A::Dispatcher),
}

fn main() {}
