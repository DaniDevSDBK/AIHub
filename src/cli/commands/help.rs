use crate::resources::color::yellow;

pub fn show() {
    println!("AIHub — package, publish, discover, and install AI resources");
    println!();
    println!("Usage: aihub <command> [options]");
    println!("Short aliases are shown in parentheses.");
    println!();
    println!("Commands:");
    println!(
        "  {} [name] <parent-path> [--repo] [--remote <url>] | <name> <GitHub-profile-url>",
        yellow("init (i)")
    );
    println!(
        "                                           Create <parent-path>/<name>; also accepts <parent-path> <name>."
    );
    println!("                                           --repo initializes a local repository.");
    println!(
        "                                           --remote <GitHub-profile> creates a private GitHub repo;"
    );
    println!(
        "                                           --remote <repository-url> connects an existing remote."
    );
    println!(
        "                                           <name> <GitHub-profile-url> creates the folder here and publishes it privately."
    );
    println!(
        "  {} [name]           Show contents of the current or a named marketplace",
        yellow("mkt-show (marketplace-show, ms)")
    );
    println!(
        "  {} <path-or-url> | <marketplace> <GitHub-profile-url>",
        yellow("mkt-register (marketplaces-register, mr)")
    );
    println!(
        "                                           A profile URL creates a private repository and publishes the local marketplace."
    );
    println!(
        "  {}                   List your registered marketplaces",
        yellow("mkt-list (marketplaces-list, ml)")
    );
    println!(
        "  {}                  Unregister all marketplaces (keeps local files)",
        yellow("mkt-clear (marketplaces-clear)")
    );
    println!(
        "  {} <name>              Set the preferred marketplace",
        yellow("mkt-use (marketplace-use, mu)")
    );
    println!(
        "  {} [path]                          Check marketplace structure and packages",
        yellow("validate (val)")
    );
    println!(
        "  {} [marketplace] <skill|agent|hook> <name> [--provider <name>]",
        yellow("mkt-publish (publish, pub)")
    );
    println!(
        "                                           Package an item, then commit and push if remote-backed"
    );
    println!(
        "  {} [marketplace] [type] [--provider <name>] List compatible installed and available items",
        yellow("discover (d)")
    );
    println!(
        "  {} [marketplace] <type> <name> [--provider <name>] Install a marketplace package",
        yellow("install (ins)")
    );
    println!(
        "  {} <name> <path>               Add or update a provider and make it active",
        yellow("set-provider (sp)")
    );
    println!(
        "  {}                         List configured providers",
        yellow("provider-list (pl)")
    );
    println!(
        "  {} [name]        Clear one or all provider configurations",
        yellow("provider-clear (pc)")
    );
    println!(
        "  {} [name]       Show resources available to publish",
        yellow("provider-show (ps)")
    );
    println!(
        "  {} <name>                   Change the active provider",
        yellow("provider-use (pu)")
    );
    println!(
        "  {}                         Run the installed Windows uninstaller",
        yellow("uninstall (un)")
    );
    println!();
    println!("Options:");
    println!("  --provider <name>  Use a configured provider for this command only");
    println!("  -h, --help         Show help");
    println!("  -V, --version      Show version");
    println!();
    println!("Providers: claude, codex");
    println!("Mapped resources: Claude and Codex skills, agents, and hook bundles");
    println!(
        "Hooks are installed as files; review and register them in provider settings to activate."
    );
    println!("Publishing to a connected marketplace commits and pushes automatically.");
    println!("Run publish, discover, and install from a marketplace root containing .aihub.");
}
