struct Counter;

impl monarch_tasks::Task for Counter {
    type Input = u32;
    type Output = Result<u32, u32>;

    fn execute(
        &self,
        input: Self::Input,
    ) -> Self::Output {
        if input < 10 { Ok(input + 1) } else { Err(input) }
    }
}

fn main() {
    let result = monarch_tasks::run_loop(Counter {}, 0, monarch_tasks::LoopConfig::default());
    println!("monarch-tasks says {}", result);
}
