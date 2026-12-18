use theoria::StoryArg;

#[derive(Clone, Debug, StoryArg)]
#[story_arg(seed = 5)]
struct Palette {
    paper: String,
}

fn main() {}
