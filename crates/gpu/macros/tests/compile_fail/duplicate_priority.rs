use monarch_gpu as gpu;

#[derive(gpu::GpuState)]
enum MyGpu<A: gpu::Api> {
    #[gpu(priority = 1)]
    First {
        #[dispatcher(Graphics | Compute | Transfer | Present)]
        main: A::Dispatcher,
    },

    #[gpu(priority = 1)]
    Second {
        #[dispatcher(Graphics | Compute | Transfer | Present)]
        main: A::Dispatcher,
    },
}

fn main() {}
