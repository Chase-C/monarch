use std::time::{Duration, Instant};

// Macro for sequential composition
#[macro_export]
macro_rules! seq {
    // Base case - single task
    ($task:expr) => {
        $task
    };

    // Two or more tasks - compose them sequentially
    ($first:expr, $($rest:expr),+ $(,)?) => {{
        let first = $first;
        let rest = seq!($($rest),+);
        Sequential { first, second: rest }
    }};
}

// Macro for parallel composition
#[macro_export]
macro_rules! par {
    // Base case - single task
    ($task:expr) => {
        $task
    };

    // Two tasks - basic parallel composition
    ($left:expr, $right:expr $(,)?) => {{
        Parallel { left: $left, right: $right }
    }};

    // More than two tasks - compose as balanced binary tree
    ($first:expr, $second:expr, $($rest:expr),+ $(,)?) => {{
        let left = par!($first, $second);
        let right = par!($($rest),+);
        par!(left, right)
    }};
}

pub mod task;
pub use task::Task;

#[derive(monarch_builder_macro::ChainableBuilder)]
pub struct LoopConfig {
    pub target_frame_time: Duration,
    pub max_frame_time: Duration,
}

impl Default for LoopConfig {
    fn default() -> Self {
        Self {
            target_frame_time: Duration::from_secs_f64(1.0 / 60.0), // 60 FPS
            max_frame_time: Duration::from_secs_f64(1.0 / 10.0),    // Never slower than 10 FPS
        }
    }
}

impl LoopConfig {
    /// Set target FPS (convenience method)
    pub fn target_fps(mut self, fps: f64) -> Self {
        self.target_frame_time = Duration::from_secs_f64(1.0 / fps);
        self
    }
    
    /// Set max FPS (convenience method)  
    pub fn max_fps(mut self, fps: f64) -> Self {
        self.max_frame_time = Duration::from_secs_f64(1.0 / fps);
        self
    }
}

pub fn run_loop<T, S>(
    task: T,
    initial_state: S,
    config: LoopConfig,
) -> S
where
    T: task::Task<Input = S, Output = Result<S, S>>,
    S: Send,
{
    let mut _frame_number = 0;
    let mut state = initial_state;

    loop {
        let now = Instant::now();

        // Don't really know why there isn't a returning rayon::spawn function
        let (next_state, ()) = rayon::join(|| task.execute(state), || {});
        if let Ok(next_state) = next_state {
            state = next_state;
        } else if let Err(next_state) = next_state {
            return next_state;
        } else {
            panic!("Task returned neither Ok nor Err");
        }

        // Frame rate limiting
        let frame_end = Instant::now();
        let frame_duration = frame_end - now;
        if frame_duration < config.target_frame_time {
            std::thread::sleep(config.target_frame_time - frame_duration);
        }

        _frame_number += 1;
    }
}
