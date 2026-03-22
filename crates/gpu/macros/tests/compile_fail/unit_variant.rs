use monarch_gpu as gpu;

#[derive(gpu::GpuState)]
enum MyGpu<A: gpu::Api> {
    #[gpu(priority = 1)]
    Empty,
}

fn main() {}
