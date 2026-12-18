use theoria::StoryArg;

#[derive(Clone, Debug, StoryArg)]
struct Tab {
    #[story_arg(lines)]
    code: f64,
}

fn main() {}
