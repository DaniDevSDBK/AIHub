use std::io::{self, IsTerminal};

const BLUE: &str = "\x1b[96m";
const GREEN: &str = "\x1b[92m";
const YELLOW: &str = "\x1b[93m";
const RESET: &str = "\x1b[0m";

fn paint(text: &str, color: &str) -> String {
    if io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none() {
        format!("{color}{text}{RESET}")
    } else {
        text.to_owned()
    }
}

pub fn blue(text: &str) -> String {
    paint(text, BLUE)
}

pub fn green(text: &str) -> String {
    paint(text, GREEN)
}

pub fn yellow(text: &str) -> String {
    paint(text, YELLOW)
}
