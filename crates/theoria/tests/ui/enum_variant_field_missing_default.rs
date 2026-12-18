use theoria::{Choice, StoryArg};

#[derive(Clone, Debug, StoryArg)]
enum Kind {
    Plain,
    Picked(Choice<&'static str>),
}

fn main() {}
