use theoria::StoryArg;

#[derive(Clone, Debug, StoryArg)]
struct Theme {
    #[story_arg(range(String::new()..=String::new()))]
    radius: String,
}

fn main() {}
