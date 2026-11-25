const CONTENT_WIDTH: usize = 64;

pub fn print_banner() {
    let logo = r#"
    _    ___ _   _ _   _ ____
   / \  |_ _| | | | | | | __ )
  / _ \  | || |_| | | | |  _ \
 / ___ \ | ||  _  | |_| | |_) |
/_/   \_\___|_| |_|\___/|____/
        "#;
    println!("{}", super::color::blue(logo));

    let border = "#".repeat(CONTENT_WIDTH + 4);
    println!("{}", super::color::blue(&border));
    print_box_line("AI RESOURCE HUB");
    print_box_line("Marketplace: package, publish, discover, install");
    print_box_line("Claude plugins + Claude/Codex skills, agents, hooks");
    print_box_line("Also: validate marketplaces and configure providers");
    print_box_line("EARLY DEVELOPMENT: commands and package formats may change");
    print_box_line("Use 'aihub --help' for help; run 'aihub' for interactive mode");
    print_box_line(&format!(
        "v{} | CLI EDITION | DaniDevSDBK",
        env!("CARGO_PKG_VERSION")
    ));
    println!("{}", super::color::blue(&border));
}

fn print_box_line(text: &str) {
    let line = format!("# {text:<width$} #", width = CONTENT_WIDTH);
    println!("{}", super::color::blue(&line));
}
