pub fn show() {
    println!("AIHub — share AI resources across providers");
    println!();
    println!("Usage: aihub <group> <command> [options]");
    println!();
    println!("Marketplace:  aihub mkt <init|list|show|register|use|clear>");
    println!("              aihub mkt <publish|discover|install|validate>");
    println!("Provider:     aihub provider <set|list|show|use|clear>");
    println!("AIHub CLI:    aihub self <version|uninstall>");
    println!("              aihub help");
    println!();
    println!("Quick start:");
    println!("  aihub provider set claude <path-to-.claude>");
    println!("  aihub mkt init <name> [--path <parent-folder>]");
    println!("  aihub mkt publish skill <name>");
    println!("  aihub mkt discover");
    println!("  aihub mkt install skill <name>");
    println!();
    println!(
        "Run 'aihub <group>' for that group's commands. Existing command names remain supported."
    );
    println!("Use --provider <name> to override the active provider for one command.");
    println!("Hooks are copied as files; review them before registering or running them.");
}

pub fn show_group(group: &str) {
    match group {
        "mkt" => {
            println!("Marketplace commands:");
            println!("  aihub mkt init <name> [--path <parent-path>] [--repo] [--remote <url>]");
            println!(
                "  aihub mkt init <name> <GitHub-profile-url>  Create a private GitHub marketplace"
            );
            println!(
                "  aihub mkt list | show [name] | register <path-or-url> | use <name> | clear"
            );
            println!("  aihub mkt push [marketplace]  Retry pushing committed changes");
            println!(
                "  aihub mkt publish [marketplace] <skill|agent|plugin|hook> <name> [--provider <name>]"
            );
            println!("  aihub mkt discover [marketplace] [type] [--provider <name>] [--no-pull]");
            println!("  --no-pull skips the automatic Git update during discover.");
            println!(
                "  aihub mkt install [marketplace] <skill|agent|plugin|hook> <name> [--provider <name>]"
            );
            println!("  Put a registered marketplace name or path before the type to target it.");
            println!("  Example: aihub mkt discover team-market skill");
            println!("  aihub mkt validate [path]");
            println!("  Claude plugins are supported; Codex plugin mapping is not available yet.");
            println!(
                "Publishing commits and pushes automatically when the marketplace has a remote."
            );
        }
        "provider" => {
            println!("Provider commands:");
            println!("  aihub provider set <claude|codex> <path>");
            println!("  aihub provider list");
            println!("  aihub provider show [name]");
            println!("  aihub provider use <name>");
            println!("  aihub provider clear [name]");
        }
        "self" => {
            println!("AIHub CLI commands:");
            println!("  aihub self version");
            println!("  aihub self uninstall (Windows installer only)");
        }
        _ => {}
    }
    println!("Short forms: mkt i, mkt ls, mkt pub, mkt d, mkt ins; provider ls.");
}
