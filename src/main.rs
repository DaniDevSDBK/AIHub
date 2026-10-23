mod cli;
mod resources;

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        resources::print_banner();
        return cli::interactive::run();
    }
    let is_help_or_version = args.first().is_some_and(|argument| {
        matches!(
            argument.as_str(),
            "help" | "--help" | "-h" | "--version" | "-V"
        )
    });
    if !is_help_or_version {
        resources::print_banner();
    }
    cli::args::read()
}
