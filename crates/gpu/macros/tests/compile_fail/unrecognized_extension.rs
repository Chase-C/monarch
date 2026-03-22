use monarch_gpu as gpu;

#[derive(gpu::GpuState)]
enum MyGpu<A: gpu::Api> {
    #[gpu(priority = 1, requires(nonexistent_ext))]
    First {
        #[dispatcher(Graphics | Compute | Transfer | Present)]
        main: A::Dispatcher,
    },
}

fn main() {}
