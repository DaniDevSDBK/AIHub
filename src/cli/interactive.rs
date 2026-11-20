use std::borrow::Cow;
use std::process::ExitCode;

use rustyline::completion::{Completer, Pair};
use rustyline::highlight::Highlighter;
use rustyline::hint::Hinter;
use rustyline::validate::Validator;
use rustyline::{Editor, Helper, error::ReadlineError, history::DefaultHistory};

use super::args;

pub fn run() -> ExitCode {
    println!("Interactive mode. Enter 'help' for commands or 'exit' to quit.");
    let mut editor = match Editor::<CommandLine, DefaultHistory>::new() {
        Ok(editor) => editor,
        Err(error) => {
            eprintln!("Could not start interactive input: {error}");
            return ExitCode::FAILURE;
        }
    };
    editor.set_helper(Some(CommandLine));

    loop {
        let line = match editor.readline("aihub> ") {
            Ok(line) => line,
            Err(ReadlineError::Eof) => return ExitCode::SUCCESS,
            Err(ReadlineError::Interrupted) => continue,
            Err(error) => {
                eprintln!("Could not read command: {error}");
                return ExitCode::FAILURE;
            }
        };
        if !line.trim().is_empty() {
            let _ = editor.add_history_entry(line.as_str());
        }

        let tokens = match tokenize(line.trim()) {
            Ok(tokens) => tokens,
            Err(message) => {
                eprintln!("{message}");
                continue;
            }
        };
        if tokens.is_empty() {
            continue;
        }

        let tokens = tokens
            .into_iter()
            .skip_while(|token| token == "aihub")
            .collect::<Vec<_>>();
        if tokens.is_empty() {
            continue;
        }
        if tokens.len() == 1 && matches!(tokens[0].as_str(), "exit" | "quit") {
            return ExitCode::SUCCESS;
        }

        let mut command_args = vec!["aihub".to_owned()];
        let is_uninstall = matches!(tokens.first().map(String::as_str), Some("uninstall" | "un"))
            || (tokens.first().map(String::as_str) == Some("self")
                && tokens.get(1).map(String::as_str) == Some("uninstall"));
        command_args.extend(tokens);
        let result = args::execute_command(&command_args);
        if is_uninstall {
            return result;
        }
    }
}

struct CommandLine;

impl Helper for CommandLine {}
impl Completer for CommandLine {
    type Candidate = Pair;
}
impl Hinter for CommandLine {
    type Hint = String;
}
impl Validator for CommandLine {}

impl Highlighter for CommandLine {
    fn highlight<'line>(&self, line: &'line str, _position: usize) -> Cow<'line, str> {
        let command_end = line.find(char::is_whitespace).unwrap_or(line.len());
        if command_end == 0 {
            return Cow::Borrowed(line);
        }

        let highlighted = crate::resources::color::yellow(&line[..command_end]);
        Cow::Owned(format!("{highlighted}{}", &line[command_end..]))
    }

    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(
        &'s self,
        prompt: &'p str,
        _default: bool,
    ) -> Cow<'b, str> {
        Cow::Owned(crate::resources::color::blue(prompt))
    }

    fn highlight_char(
        &self,
        _line: &str,
        _position: usize,
        _kind: rustyline::highlight::CmdKind,
    ) -> bool {
        true
    }
}

fn tokenize(input: &str) -> Result<Vec<String>, &'static str> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut token_started = false;
    let mut characters = input.chars().peekable();

    while let Some(character) = characters.next() {
        if let Some(delimiter) = quote {
            if character == delimiter {
                quote = None;
            } else if character == '\\' && characters.peek() == Some(&delimiter) {
                current.push(characters.next().expect("peeked character exists"));
            } else {
                current.push(character);
            }
            token_started = true;
        } else {
            match character {
                '\'' | '"' => {
                    quote = Some(character);
                    token_started = true;
                }
                character if character.is_whitespace() => {
                    if token_started {
                        tokens.push(std::mem::take(&mut current));
                        token_started = false;
                    }
                }
                _ => {
                    current.push(character);
                    token_started = true;
                }
            }
        }
    }

    if quote.is_some() {
        return Err("Unclosed quote. Wrap paths with spaces in matching quotes.");
    }
    if token_started {
        tokens.push(current);
    }
    Ok(tokens)
}
