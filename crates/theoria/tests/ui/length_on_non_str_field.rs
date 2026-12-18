use theoria::StoryArg;

#[derive(Clone, Debug, StoryArg)]
struct Theme {
    #[story_arg(length(min = 0, max = 2, unit = "rem"))]
    radius: f64,
}

fn main() {}
