use theoria::StoryArg;

#[derive(Clone, Debug, StoryArg)]
struct Theme {
    #[story_arg(color)]
    paper: String,
}

fn main() {}
