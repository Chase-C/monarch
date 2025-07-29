pub trait Task: Send + Sync {
    type Input;
    type Output;

    fn execute(
        &self,
        input: Self::Input,
    ) -> Self::Output;
}

pub struct Sequential<A, B>
where
    A: Send,
    B: Send,
{
    first: A,
    second: B,
}

pub struct Parallel<A, B>
where
    A: Send,
    B: Send,
{
    left: A,
    right: B,
}

impl<A, B> Task for Sequential<A, B>
where
    A: Task,
    B: Task<Input = A::Output>,
{
    type Input = A::Input;
    type Output = B::Output;

    fn execute(
        &self,
        input: Self::Input,
    ) -> Self::Output {
        let intermediate = self.first.execute(input);
        self.second.execute(intermediate)
    }
}

impl<A, B> Task for Parallel<A, B>
where
    A: Task,
    B: Task,
    A::Input: Send,
    A::Output: Send,
    B::Input: Send,
    B::Output: Send,
{
    type Input = (A::Input, B::Input);
    type Output = (A::Output, B::Output);

    fn execute(
        &self,
        input: Self::Input,
    ) -> Self::Output {
        let (left_input, right_input) = input;
        rayon::join(|| self.left.execute(left_input), || self.right.execute(right_input))
    }
}
