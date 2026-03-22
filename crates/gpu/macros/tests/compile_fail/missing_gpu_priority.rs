use monarch_gpu as gpu;

#[derive(gpu::GpuState)]
enum MyGpu<A: gpu::Api> {
    // Missing #[gpu(priority = N)]
    SingleQueue {
        #[dispatcher(Graphics | Compute | Transfer | Present)]
        main: A::Dispatcher,
    },
}

fn main() {}
