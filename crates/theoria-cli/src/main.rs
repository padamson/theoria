//! The `theoria` binary: `serve`, `build`, and `generate` a gallery from a
//! `theoria.toml`. All of it is the library's `theoria_cli::run`.

fn main() -> std::process::ExitCode {
    theoria_cli::run(std::env::args_os())
}
