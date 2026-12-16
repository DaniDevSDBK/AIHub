use super::commands;
use std::env;
use std::path::Path;
use std::process::ExitCode;

pub fn read() -> ExitCode {
    let args: Vec<String> = env::args().collect();

    execute_command(&args)
}

pub fn execute_command(args: &[String]) -> ExitCode {
    let Some(command) = args.get(1).map(String::as_str) else {
        commands::help::show();
        return ExitCode::SUCCESS;
    };

    if matches!(command, "mkt" | "provider" | "self") {
        return grouped_command(args, command);
    }

    match command {
        "init" | "i" => init_command(args),
        "discover" | "d" => discover_command(args),
        "install" | "ins" => install_command(args),
        "marketplace-show" | "mkt-show" | "ms" => marketplace_show_command(args),
        "marketplaces-list" | "mkt-list" | "ml" => marketplaces_list_command(args),
        "marketplaces-clear" | "mkt-clear" => marketplaces_clear_command(args),
        "marketplaces-register" | "mkt-register" | "mr" => marketplaces_register_command(args),
        "marketplace-use" | "mkt-use" | "mu" => marketplace_use_command(args),
        "publish" | "mkt-publish" | "pub" => publish_command(args),
        "mkt-push" => marketplaces_push_command(args),
        "provider" => provider_command(args),
        "provider-list" | "pl" => provider_list_command(args),
        "provider-clear" | "pc" => provider_clear_command(args),
        "provider-show" | "ps" => provider_show_command(args),
        "provider-use" | "pu" => provider_use_command(args),
        "uninstall" | "un" => uninstall_command(args),
        "set" => set_command(args),
        "set-provider" | "sp" => set_provider_alias(args),
        "validate" | "val" => validate_command(args),
        "help" | "h" | "--help" | "-h" => {
            commands::help::show();
            ExitCode::SUCCESS
        }
        "--version" | "-V" => {
            println!("aihub {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("Unrecognized command: {command}");
            ExitCode::FAILURE
        }
    }
}

fn grouped_command(args: &[String], group: &str) -> ExitCode {
    let Some(subcommand) = args.get(2).map(String::as_str) else {
        commands::help::show_group(group);
        return ExitCode::SUCCESS;
    };
    if matches!(subcommand, "help" | "-h" | "--help") {
        commands::help::show_group(group);
        return ExitCode::SUCCESS;
    }
    if group == "mkt" && matches!(subcommand, "init" | "new" | "i") {
        return grouped_marketplace_init(args);
    }

    let legacy = match (group, subcommand) {
        ("mkt", "list" | "ls") => Some("mkt-list"),
        ("mkt", "show") => Some("mkt-show"),
        ("mkt", "register" | "add") => Some("mkt-register"),
        ("mkt", "use") => Some("mkt-use"),
        ("mkt", "clear" | "remove-all") => Some("mkt-clear"),
        ("mkt", "publish" | "pub") => Some("mkt-publish"),
        ("mkt", "push") => Some("mkt-push"),
        ("mkt", "discover" | "d") => Some("discover"),
        ("mkt", "install" | "ins") => Some("install"),
        ("mkt", "validate" | "check") => Some("validate"),
        ("provider", "list" | "ls") => Some("provider-list"),
        ("provider", "show" | "sources") => Some("provider-show"),
        ("provider", "use") => Some("provider-use"),
        ("provider", "set" | "add") => Some("set-provider"),
        ("provider", "clear" | "remove") => Some("provider-clear"),
        ("self", "help" | "h") => Some("help"),
        ("self", "version" | "-V" | "--version") => Some("--version"),
        ("self", "uninstall" | "remove") => Some("uninstall"),
        _ => None,
    };

    let Some(legacy) = legacy else {
        eprintln!("Unknown '{group}' command: {subcommand}");
        commands::help::show_group(group);
        return ExitCode::FAILURE;
    };

    let mut expanded = Vec::with_capacity(args.len());
    expanded.push(args[0].clone());
    expanded.push(legacy.to_owned());
    expanded.extend(args.iter().skip(3).cloned());
    execute_command(&expanded)
}

fn grouped_marketplace_init(args: &[String]) -> ExitCode {
    let usage = "Usage: aihub mkt init <name> [--path <parent-folder>] [--repo] [--remote <url>]";
    let Some(name) = args.get(3) else {
        eprintln!("{usage}");
        return ExitCode::FAILURE;
    };

    let mut parent = ".".to_owned();
    let mut position = 4;
    let profile_url = args
        .get(position)
        .filter(|value| commands::repository::is_github_profile_url(value))
        .cloned();
    if profile_url.is_some() {
        position += 1;
    }
    let mut create_repo = false;
    let mut remote_url = None;

    while let Some(option) = args.get(position).map(String::as_str) {
        match option {
            "--path" if profile_url.is_none() => {
                let Some(path) = args.get(position + 1) else {
                    eprintln!("{usage}");
                    return ExitCode::FAILURE;
                };
                parent = path.clone();
                position += 2;
            }
            "--repo" if profile_url.is_none() => {
                create_repo = true;
                position += 1;
            }
            "--remote" if profile_url.is_none() => {
                let Some(url) = args.get(position + 1) else {
                    eprintln!("{usage}");
                    return ExitCode::FAILURE;
                };
                remote_url = Some(url.clone());
                create_repo = true;
                position += 2;
            }
            _ => {
                eprintln!("{usage}");
                return ExitCode::FAILURE;
            }
        }
    }

    let mut legacy_arguments = vec![args[0].clone(), "init".to_owned()];
    if let Some(profile_url) = profile_url {
        legacy_arguments.push(name.clone());
        legacy_arguments.push(profile_url);
    } else {
        legacy_arguments.push(parent);
        legacy_arguments.push(name.clone());
        if create_repo && remote_url.is_none() {
            legacy_arguments.push("--repo".to_owned());
        }
        if let Some(url) = remote_url {
            legacy_arguments.push("--remote".to_owned());
            legacy_arguments.push(url);
        }
    }

    execute_command(&legacy_arguments)
}

fn set_provider_alias(args: &[String]) -> ExitCode {
    let mut expanded = vec![args[0].clone(), "set".to_owned(), "provider".to_owned()];
    expanded.extend(args.iter().skip(2).cloned());
    set_command(&expanded)
}

pub fn validate_command(args: &[String]) -> ExitCode {
    if args.get(3).is_some() {
        eprintln!("Usage: aihub mkt validate [path]");
        return ExitCode::FAILURE;
    }
    let path = args.get(2).map(String::as_str).unwrap_or(".");
    match commands::validate::validate(path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Marketplace validation failed: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn uninstall_command(args: &[String]) -> ExitCode {
    if args.get(2).is_some() {
        eprintln!("Usage: aihub self uninstall");
        return ExitCode::FAILURE;
    }

    #[cfg(windows)]
    {
        let uninstall_path = match env::current_exe() {
            Ok(executable) => executable
                .parent()
                .map(|directory| directory.join("Uninstall.exe")),
            Err(error) => {
                eprintln!("Could not locate the AIHub installation: {error}");
                return ExitCode::FAILURE;
            }
        };
        let Some(uninstall_path) = uninstall_path else {
            eprintln!("Could not locate the AIHub uninstaller.");
            return ExitCode::FAILURE;
        };
        if !uninstall_path.is_file() {
            eprintln!("AIHub does not appear to be installed with the Windows installer.");
            return ExitCode::FAILURE;
        }
        match std::process::Command::new(uninstall_path).spawn() {
            Ok(_) => {
                println!("Starting the AIHub uninstaller...");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("Could not start the AIHub uninstaller: {error}");
                ExitCode::FAILURE
            }
        }
    }

    #[cfg(not(windows))]
    {
        eprintln!("The AIHub uninstaller is available for Windows installer installs only.");
        ExitCode::FAILURE
    }
}

pub fn init_command(args: &[String]) -> ExitCode {
    let Some(first_argument) = args.get(2).map(String::as_str) else {
        eprintln!(
            "Usage: aihub mkt init <parent-path> <name> [--repo] [--remote <url>] | <name> <GitHub-profile-url>"
        );
        return ExitCode::FAILURE;
    };

    let second_argument = args.get(3).map(String::as_str);
    let (path, mut marketplace_name, mut create_repository, mut remote_url, mut position) =
        match second_argument {
            Some(profile_url) if commands::repository::is_github_profile_url(profile_url) => {
                (".", Some(first_argument), true, Some(profile_url), 4)
            }
            Some(second_argument)
                if Path::new(second_argument).is_absolute()
                    && !Path::new(first_argument).is_absolute() =>
            {
                (second_argument, Some(first_argument), false, None, 4)
            }
            Some("." | "..") if !Path::new(first_argument).is_absolute() => (
                second_argument.unwrap(),
                Some(first_argument),
                false,
                None,
                4,
            ),
            _ => (first_argument, None, false, None, 3),
        };
    while let Some(argument) = args.get(position).map(String::as_str) {
        match argument {
            "--repo" => create_repository = true,
            "--remote" => {
                let Some(url) = args.get(position + 1) else {
                    eprintln!(
                        "Usage: aihub mkt init <parent-path> <name> [--repo] [--remote <url>]"
                    );
                    return ExitCode::FAILURE;
                };
                remote_url = Some(url);
                create_repository = true;
                position += 1;
            }
            value if !value.starts_with('-') && marketplace_name.is_none() => {
                marketplace_name = Some(value);
            }
            _ => {
                eprintln!("Usage: aihub mkt init <parent-path> <name> [--repo] [--remote <url>]");
                return ExitCode::FAILURE;
            }
        }
        position += 1;
    }

    let marketplace_path = marketplace_name
        .map(|name| Path::new(path).join(name))
        .unwrap_or_else(|| Path::new(path).join("marketplace"));
    if create_repository {
        if marketplace_path.join(".aihub").exists() || marketplace_path.join(".git").exists() {
            eprintln!(
                "A marketplace or repository already exists at '{}'",
                marketplace_path.display()
            );
            return ExitCode::FAILURE;
        }
        if let Err(error) = commands::repository::ensure_git_available() {
            eprintln!("Could not initialize marketplace repository: {error}");
            return ExitCode::FAILURE;
        }
        if remote_url.is_some_and(commands::repository::is_github_profile_url)
            && let Err(error) = commands::repository::ensure_github_authenticated()
        {
            eprintln!("Could not create a private GitHub repository: {error}");
            return ExitCode::FAILURE;
        }
    }

    let create_result = match marketplace_name {
        Some(name) => commands::init::create_named_marketplace(Path::new(path), name),
        None => commands::init::create_marketplace(path),
    };
    if let Err(error) = create_result {
        eprintln!("Could not create the marketplace: {error}");
        return ExitCode::FAILURE;
    }

    let marketplace_path = match std::fs::canonicalize(&marketplace_path) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("Marketplace created, but its path could not be resolved: {error}");
            return ExitCode::FAILURE;
        }
    };

    let registered = match commands::marketplace::register(&marketplace_path.to_string_lossy()) {
        Ok(marketplace) => marketplace,
        Err(error) => {
            eprintln!("Marketplace created, but registration failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = commands::marketplace::set_active(&registered.path) {
        eprintln!("Marketplace created, but could not be selected: {error}");
        return ExitCode::FAILURE;
    }

    if !create_repository {
        println!(
            "Created and selected marketplace '{}' at {}",
            registered.name, registered.path
        );
        return ExitCode::SUCCESS;
    }

    if let Err(error) = commands::repository::initialize(&marketplace_path) {
        eprintln!("Marketplace created, but repository initialization failed: {error}");
        return ExitCode::FAILURE;
    }
    if let Some(url) = remote_url {
        let remote_result = if commands::repository::is_github_profile_url(url) {
            commands::repository::create_private_github_repository(&marketplace_path, url).map(
                |repository_url| {
                    println!("Created private GitHub repository: {repository_url}");
                },
            )
        } else {
            commands::repository::set_origin(&marketplace_path, url)
        };
        if let Err(error) = remote_result {
            eprintln!("Marketplace created locally, but remote setup failed: {error}");
            return ExitCode::FAILURE;
        }
    }
    println!(
        "Created and selected marketplace '{}' at {}",
        registered.name, registered.path
    );
    if remote_url.is_some() {
        println!("AIHub will push marketplace packages after each successful publish.");
    } else {
        println!("AIHub will commit published packages locally until a remote URL is configured.");
    }
    ExitCode::SUCCESS
}

pub fn marketplace_show_command(args: &[String]) -> ExitCode {
    if args.get(3).is_some() {
        eprintln!("Usage: aihub mkt show [name]");
        return ExitCode::FAILURE;
    }

    let selected_path = match args.get(2) {
        None => ".".to_owned(),
        Some(name_or_path) if Path::new(name_or_path).exists() => name_or_path.clone(),
        Some(name) => {
            let marketplaces = match commands::marketplace::list_registered() {
                Ok(marketplaces) => marketplaces,
                Err(error) => {
                    eprintln!("Could not read registered marketplaces: {error}");
                    return ExitCode::FAILURE;
                }
            };
            let matches = marketplaces
                .into_iter()
                .filter(|marketplace| marketplace.name == *name)
                .collect::<Vec<_>>();
            match matches.as_slice() {
                [marketplace] => marketplace.path.clone(),
                [] => {
                    eprintln!(
                        "Marketplace '{name}' is not registered. Use 'aihub marketplaces-list' to see registered marketplaces."
                    );
                    return ExitCode::FAILURE;
                }
                _ => {
                    eprintln!("More than one marketplace is named '{name}'. Use its path instead.");
                    return ExitCode::FAILURE;
                }
            }
        }
    };

    match commands::marketplace::list(&selected_path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Could not show marketplace: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn marketplaces_list_command(args: &[String]) -> ExitCode {
    if args.get(2).is_some() {
        eprintln!("Usage: aihub mkt list");
        return ExitCode::FAILURE;
    }
    match commands::marketplace::list_registered() {
        Ok(marketplaces) if marketplaces.is_empty() => {
            println!("No marketplaces registered. Use 'aihub mkt register <path-or-url>'.");
            ExitCode::SUCCESS
        }
        Ok(marketplaces) => {
            println!("Registered marketplaces:");
            for marketplace in marketplaces {
                let active_label = if marketplace.active {
                    " (preferred)"
                } else {
                    ""
                };
                println!(
                    "  {}{} — {}",
                    marketplace.name, active_label, marketplace.path
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Could not list registered marketplaces: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn marketplaces_register_command(args: &[String]) -> ExitCode {
    if args.get(2).is_none() || args.get(4).is_some() {
        eprintln!("Usage: aihub mkt register <path-or-url> | <marketplace> <GitHub-profile-url>");
        return ExitCode::FAILURE;
    }
    if let Some(profile_url) = args.get(3) {
        if !commands::repository::is_github_profile_url(profile_url) {
            eprintln!(
                "The second argument must be a GitHub profile URL, for example https://github.com/username"
            );
            return ExitCode::FAILURE;
        }
        let marketplace = match commands::marketplace::resolve_for_publish(Some(&args[2])) {
            Ok(marketplace) => marketplace,
            Err(error) => {
                eprintln!("Could not find local marketplace '{}': {error}", args[2]);
                return ExitCode::FAILURE;
            }
        };
        return match commands::repository::create_private_github_repository(
            Path::new(&marketplace.path),
            profile_url,
        ) {
            Ok(repository_url) => {
                let registered = match commands::marketplace::register(&marketplace.path) {
                    Ok(marketplace) => marketplace,
                    Err(error) => {
                        eprintln!(
                            "Repository was created, but marketplace registration failed: {error}"
                        );
                        return ExitCode::FAILURE;
                    }
                };
                if let Err(error) = commands::marketplace::set_active(&registered.path) {
                    eprintln!(
                        "Repository was created, but marketplace could not be selected: {error}"
                    );
                    return ExitCode::FAILURE;
                }
                println!(
                    "Created private repository {repository_url} and published marketplace '{}'.",
                    registered.name
                );
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("Could not create private GitHub repository: {error}");
                ExitCode::FAILURE
            }
        };
    }
    match commands::repository::register_source(&args[2]) {
        Ok(marketplace) => {
            if let Err(error) = commands::marketplace::set_active(&marketplace.path) {
                eprintln!("Marketplace registered, but could not be selected: {error}");
                return ExitCode::FAILURE;
            }
            println!(
                "Registered and selected marketplace '{}' at {}",
                marketplace.name, marketplace.path
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Could not register marketplace: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn marketplaces_clear_command(args: &[String]) -> ExitCode {
    if args.get(2).is_some() {
        eprintln!("Usage: aihub mkt clear");
        return ExitCode::FAILURE;
    }
    match commands::marketplace::clear_registered() {
        Ok(0) => {
            println!("There are no registered marketplaces to clear.");
            ExitCode::SUCCESS
        }
        Ok(count) => {
            println!(
                "Unregistered {count} marketplace(s). Local files and repositories were kept."
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Could not clear registered marketplaces: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn marketplaces_push_command(args: &[String]) -> ExitCode {
    if args.get(3).is_some() {
        eprintln!("Usage: aihub mkt push [marketplace]");
        return ExitCode::FAILURE;
    }
    let selection = args.get(2).map(String::as_str);
    let marketplace = match commands::marketplace::resolve_for_publish(selection) {
        Ok(marketplace) => marketplace,
        Err(error) => {
            eprintln!("Could not select marketplace to push: {error}");
            return ExitCode::FAILURE;
        }
    };
    match commands::repository::push(Path::new(&marketplace.path)) {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Could not push marketplace: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn marketplace_use_command(args: &[String]) -> ExitCode {
    if args.get(2).is_none() || args.get(3).is_some() {
        eprintln!("Usage: aihub mkt use <name>");
        return ExitCode::FAILURE;
    }
    match commands::marketplace::set_active(&args[2]) {
        Ok(marketplace) => {
            println!(
                "Preferred marketplace is now '{}' at {}",
                marketplace.name, marketplace.path
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Could not set preferred marketplace: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn publish_command(args: &[String]) -> ExitCode {
    let usage = "Usage: aihub mkt publish [marketplace] <skill|agent|plugin|hook> <name> [--provider <name>]";
    let (marketplace_name, type_position) = match args.get(2).map(String::as_str) {
        Some("skill" | "agent" | "plugin" | "hook") => (None, 2),
        Some(_) => (args.get(2).map(String::as_str), 3),
        None => {
            eprintln!("{usage}");
            return ExitCode::FAILURE;
        }
    };
    let name_position = type_position + 1;
    let option_position = type_position + 2;
    let Some((position, provider_name)) = parse_provider_option(args, option_position, usage)
    else {
        return ExitCode::FAILURE;
    };

    let Some(item_type) = args.get(type_position) else {
        eprintln!("{usage}");
        return ExitCode::FAILURE;
    };

    let Some(name) = args.get(name_position) else {
        eprintln!("{usage}");
        return ExitCode::FAILURE;
    };
    if position != args.len() {
        eprintln!("{usage}");
        return ExitCode::FAILURE;
    }

    match commands::publish::publish(item_type, name, provider_name, marketplace_name) {
        Ok(destination) => {
            println!("Package created at: {}", destination.display());
            let marketplace_path = destination
                .parent()
                .and_then(Path::parent)
                .expect("published package is nested under a marketplace category");
            match commands::repository::publish_package(
                marketplace_path,
                &destination,
                item_type,
                name,
            ) {
                Ok(Some(message)) => println!("{message}"),
                Ok(None) => {}
                Err(error) => {
                    eprintln!(
                        "The package was created, but automatic repository publishing failed: {error}"
                    );
                    return ExitCode::FAILURE;
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Could not publish item: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn install_command(args: &[String]) -> ExitCode {
    let usage = "Usage: aihub mkt install [marketplace] <skill|agent|plugin|hook> <name> [--provider <name>]";
    let (marketplace_name, type_position) = match args.get(2).map(String::as_str) {
        Some("agent" | "plugin" | "skill" | "hook") => (None, 2),
        Some(candidate) if is_marketplace_argument(candidate) => (Some(candidate), 3),
        Some(_) => (None, 2),
        None => {
            eprintln!("{usage}");
            return ExitCode::FAILURE;
        }
    };
    let name_position = type_position + 1;
    let Some((position, provider_name)) = parse_provider_option(args, type_position + 2, usage)
    else {
        return ExitCode::FAILURE;
    };

    let Some(item_type) = args.get(type_position) else {
        eprintln!("{usage}");
        return ExitCode::FAILURE;
    };

    let Some(name) = args.get(name_position) else {
        eprintln!("{usage}");
        return ExitCode::FAILURE;
    };
    if position != args.len() {
        eprintln!("{usage}");
        return ExitCode::FAILURE;
    }

    match commands::install::install(item_type, name, provider_name, marketplace_name) {
        Ok(destination) => {
            println!("Installed at: {}", destination.display());
            if item_type == "hook" {
                let is_codex = provider_name
                    .map(|name| name == "codex")
                    .unwrap_or_else(|| {
                        commands::provider::load().is_ok_and(|provider| provider.name == "codex")
                    });
                let settings_file = if is_codex {
                    "hooks.json"
                } else {
                    "settings.json"
                };
                println!(
                    "Review {}/hooks.json and register its events in the provider's {settings_file} to activate the hook.",
                    destination.display()
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Could not install item: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn discover_command(args: &[String]) -> ExitCode {
    let usage = "Usage: aihub mkt discover [marketplace] [agent|plugin|skill|hook] [--provider <name>] [--no-pull]";
    let first = args.get(2).map(String::as_str);
    let marketplace_name = match first {
        Some("--provider" | "--no-pull" | "agent" | "plugin" | "skill" | "hook") | None => None,
        Some(candidate) if is_marketplace_argument(candidate) => Some(candidate),
        Some(_) => None,
    };
    let mut next_position = if marketplace_name.is_some() { 3 } else { 2 };
    let filter = match args.get(next_position).map(String::as_str) {
        Some("--provider" | "--no-pull") | None => None,
        Some(kind) => {
            next_position += 1;
            Some(kind)
        }
    };
    let mut provider_name = None;
    let mut update_marketplace = true;
    while next_position < args.len() {
        match args[next_position].as_str() {
            "--provider" if provider_name.is_none() => {
                let Some(name) = args
                    .get(next_position + 1)
                    .filter(|name| !name.starts_with('-'))
                else {
                    eprintln!("{usage}");
                    return ExitCode::FAILURE;
                };
                provider_name = Some(name.as_str());
                next_position += 2;
            }
            "--no-pull" if update_marketplace => {
                update_marketplace = false;
                next_position += 1;
            }
            _ => {
                eprintln!("{usage}");
                return ExitCode::FAILURE;
            }
        }
    }
    match commands::discover::discover(filter, provider_name, marketplace_name, update_marketplace)
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Could not discover marketplace resources: {error}");
            ExitCode::FAILURE
        }
    }
}

fn is_marketplace_argument(candidate: &str) -> bool {
    Path::new(candidate).exists()
        || commands::marketplace::list_registered()
            .is_ok_and(|marketplaces| marketplaces.iter().any(|item| item.name == candidate))
}

fn parse_provider_option<'a>(
    args: &'a [String],
    first_optional: usize,
    usage: &str,
) -> Option<(usize, Option<&'a str>)> {
    match args.get(first_optional).map(String::as_str) {
        None => Some((args.len(), None)),
        Some("--provider") => match args.get(first_optional + 1) {
            Some(name) if !name.starts_with('-') => Some((first_optional + 2, Some(name))),
            _ => {
                eprintln!("{usage}");
                None
            }
        },
        Some(_) => {
            eprintln!("{usage}");
            None
        }
    }
}

pub fn set_command(args: &[String]) -> ExitCode {
    if args.get(5).is_some() {
        eprintln!("Usage: aihub provider set <name> <path>");
        return ExitCode::FAILURE;
    }

    let Some(setting) = args.get(2) else {
        eprintln!("Usage: aihub provider set <name> <path>");
        return ExitCode::FAILURE;
    };

    if setting != "provider" {
        eprintln!("Unrecognized setting: {setting}. Usage: aihub provider set <name> <path>");
        return ExitCode::FAILURE;
    }

    let Some(provider) = args.get(3) else {
        eprintln!("Usage: aihub provider set <name> <path>");
        return ExitCode::FAILURE;
    };

    let Some(path) = args.get(4) else {
        eprintln!("Usage: aihub provider set <name> <path>");
        return ExitCode::FAILURE;
    };

    match commands::provider::set(provider, path) {
        Ok(()) => {
            println!("Provider '{provider}' configured and active for this CLI user.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Could not configure provider: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn provider_command(args: &[String]) -> ExitCode {
    let Some(action) = args.get(2).map(String::as_str) else {
        eprintln!("Usage: aihub provider <set|list|show|use|clear> [name] [path]");
        return ExitCode::FAILURE;
    };

    match action {
        "list" => {
            if args.get(3).is_some() {
                eprintln!("Usage: aihub provider list");
                return ExitCode::FAILURE;
            }
            provider_list()
        }
        "use" => {
            if args.get(4).is_some() {
                eprintln!("Usage: aihub provider use <name>");
                return ExitCode::FAILURE;
            }
            let Some(name) = args.get(3) else {
                eprintln!("Usage: aihub provider use <name>");
                return ExitCode::FAILURE;
            };
            provider_use(name)
        }
        "clear" => provider_clear_action(args.get(3).map(String::as_str)),
        _ => {
            eprintln!(
                "Unknown provider action: {action}. Usage: aihub provider <set|list|show|use|clear> [name] [path]"
            );
            ExitCode::FAILURE
        }
    }
}

pub fn provider_list_command(args: &[String]) -> ExitCode {
    if args.get(2).is_some() {
        eprintln!("Usage: aihub provider list");
        return ExitCode::FAILURE;
    }
    provider_list()
}

pub fn provider_clear_command(args: &[String]) -> ExitCode {
    if args.get(3).is_some() {
        eprintln!("Usage: aihub provider clear [name]");
        return ExitCode::FAILURE;
    }
    provider_clear_action(args.get(2).map(String::as_str))
}

fn provider_clear_action(name: Option<&str>) -> ExitCode {
    match commands::provider::clear(name) {
        Ok(0) => match name {
            Some(name) => {
                println!("Provider '{name}' was not configured.");
                ExitCode::SUCCESS
            }
            None => {
                println!("There are no configured providers to clear.");
                ExitCode::SUCCESS
            }
        },
        Ok(count) => {
            let target = name.unwrap_or("all providers");
            println!(
                "Cleared {target} ({count} provider configuration(s)). Provider files and installed resources were kept."
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Could not clear provider configuration: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn provider_show_command(args: &[String]) -> ExitCode {
    if args.get(3).is_some() {
        eprintln!("Usage: aihub provider show [name]");
        return ExitCode::FAILURE;
    }

    let provider = match args.get(2) {
        Some(name) => commands::provider::load_named(name),
        None => commands::provider::load(),
    };
    let provider = match provider {
        Ok(provider) => provider,
        Err(error) => {
            eprintln!("Could not load provider: {error}");
            return ExitCode::FAILURE;
        }
    };
    let provider_path = match std::fs::canonicalize(&provider.path) {
        Ok(path) if path.is_dir() => path,
        Ok(_) => {
            eprintln!(
                "Provider path is not a directory: {}",
                provider.path.display()
            );
            return ExitCode::FAILURE;
        }
        Err(error) => {
            eprintln!(
                "Could not access provider path '{}': {error}",
                provider.path.display()
            );
            return ExitCode::FAILURE;
        }
    };

    match commands::publish::list_publishable_items(&provider.name, &provider_path) {
        Ok(items) => {
            println!(
                "Resources you can publish from provider '{}' ({}):",
                provider.name,
                provider_path.display()
            );
            if items.is_empty() {
                println!("No publishable resources found.");
            } else {
                for (kind, name) in items {
                    println!("  {kind}: {name}");
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Could not list publishable provider resources: {error}");
            ExitCode::FAILURE
        }
    }
}

fn provider_list() -> ExitCode {
    match commands::provider::list() {
        Ok(providers) if providers.is_empty() => {
            println!("No providers configured. Use 'aihub provider set <name> <path>'.");
            ExitCode::SUCCESS
        }
        Ok(providers) => {
            println!("Configured providers:");
            for provider in providers {
                let active_label = if provider.active { " (active)" } else { "" };
                println!(
                    "  {}{} — {}",
                    provider.name,
                    active_label,
                    provider.path.display()
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Could not list providers: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn provider_use_command(args: &[String]) -> ExitCode {
    if args.get(3).is_some() {
        eprintln!("Usage: aihub provider use <name>");
        return ExitCode::FAILURE;
    }
    let Some(name) = args.get(2) else {
        eprintln!("Usage: aihub provider use <name>");
        return ExitCode::FAILURE;
    };
    provider_use(name)
}

fn provider_use(name: &str) -> ExitCode {
    match commands::provider::use_provider(name) {
        Ok(()) => {
            println!("Provider '{name}' is now active.");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Could not activate provider: {error}");
            ExitCode::FAILURE
        }
    }
}
