use theoria::StoryArg;

#[derive(Clone, Debug, StoryArg)]
struct Theme {
    paper: &'static str,
    version: u32,
}

fn main() {}
