use theoria::StoryArg;

#[derive(Clone, Debug, StoryArg)]
#[story_arg(copy = wrong_return)]
struct Snippet {
    code: String,
}

fn wrong_return(_: &Snippet) -> &'static str {
    "nope"
}

fn main() {}
