use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::provider;

pub fn publish(
    item_type: &str,
    name: &str,
    provider_override: Option<&str>,
    marketplace_override: Option<&str>,
) -> io::Result<PathBuf> {
    let category = match item_type {
        "agent" => "agents",
        "plugin" => "plugins",
        "skill" => "skills",
        "hook" => "hooks",
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("unsupported item type '{item_type}'"),
            ));
        }
    };

    let marketplace = super::marketplace::resolve_for_publish(marketplace_override)?;
    let marketplace_path = Path::new(&marketplace.path);

    let category_path = marketplace_path.join(category);
    if !category_path.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "marketplace category '{}' was not found",
                category_path.display()
            ),
        ));
    }

    validate_name(name)?;

    let provider = match provider_override {
        Some(name) => provider::load_named(name)?,
        None => provider::load()?,
    };
    let provider_path = fs::canonicalize(&provider.path)?;
    let (source_candidate, provider_content_root) =
        resolve_source(&provider.name, &provider_path, item_type, name)?;
    let source_metadata = fs::symlink_metadata(&source_candidate)?;
    if source_metadata.file_type().is_symlink() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "symbolic links cannot be packaged",
        ));
    }

    let source_path = fs::canonicalize(&source_candidate)?;
    let install_path = source_path
        .strip_prefix(&provider_content_root)
        .map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "the source must be inside the configured provider directory",
            )
        })?;
    if install_path.as_os_str().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the provider root itself cannot be packaged",
        ));
    }

    let destination = category_path.join(name);

    match fs::symlink_metadata(&destination) {
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("'{}' already exists", destination.display()),
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    let canonical_category = fs::canonicalize(&category_path)?;
    let canonical_destination = canonical_category.join(name);
    if canonical_destination.starts_with(&source_path) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the package destination cannot be inside its source directory",
        ));
    }

    let install_path = portable_path(install_path);
    let content_file_name = source_path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid provider item name"))?;
    let manifest = format!(
        "format_version = 1\nkind = {}\nname = {}\nversion = \"0.1.0\"\nprovider = {}\ninstall_path = {}\nsource_type = {}\n",
        toml_string(item_type),
        toml_string(name),
        toml_string(&provider.name),
        toml_string(&install_path),
        toml_string(if source_metadata.is_dir() {
            "directory"
        } else {
            "file"
        }),
    );

    fs::create_dir(&destination)?;
    let package_result = (|| {
        let content_path = destination.join("content");
        fs::create_dir(&content_path)?;

        if source_metadata.is_dir() {
            copy_directory_contents(&source_path, &content_path)?;
        } else if source_metadata.is_file() {
            fs::copy(&source_path, content_path.join(content_file_name))?;
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "only files and directories can be packaged",
            ));
        }

        fs::write(destination.join("package.toml"), manifest)
    })();

    if let Err(error) = package_result {
        let _ = fs::remove_dir_all(&destination);
        return Err(error);
    }

    Ok(destination)
}

fn validate_name(name: &str) -> io::Result<()> {
    let path = Path::new(name);
    if name.trim().is_empty()
        || name == "."
        || name == ".."
        || path.components().count() != 1
        || path.file_name().and_then(|value| value.to_str()) != Some(name)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the item name must be a single name, not a path",
        ));
    }
    Ok(())
}

fn resolve_source(
    provider_name: &str,
    provider_path: &Path,
    item_type: &str,
    name: &str,
) -> io::Result<(PathBuf, PathBuf)> {
    let content_root = provider_content_root(provider_name, provider_path)?;
    let candidate = match (provider_name, item_type) {
        ("claude", "skill") | ("codex", "skill") => content_root.join("skills").join(name),
        ("claude", "agent") => find_agent(&content_root, name)?,
        ("codex", "agent") => content_root.join("agents").join(format!("{name}.toml")),
        ("claude" | "codex", "hook") => {
            let hook_path = content_root.join("hooks").join(name);
            validate_hook_bundle(&hook_path)?;
            hook_path
        }
        ("claude" | "codex", "plugin") => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "name-based publishing for {provider_name} {item_type}s is not supported yet"
                ),
            ));
        }
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("name-based publishing is not mapped for provider '{provider_name}'"),
            ));
        }
    };

    match fs::symlink_metadata(&candidate) {
        Ok(_) => Ok((candidate, content_root)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "{provider_name} {item_type} '{name}' was not found at '{}'",
                candidate.display()
            ),
        )),
        Err(error) => Err(error),
    }
}

pub(super) fn supports_item(provider_name: &str, item_type: &str) -> bool {
    matches!(
        (provider_name, item_type),
        ("claude" | "codex", "skill" | "agent" | "hook")
    )
}

pub(super) fn can_install_item(
    source_provider: &str,
    target_provider: &str,
    item_type: &str,
) -> bool {
    supports_item(source_provider, item_type)
        && supports_item(target_provider, item_type)
        && (item_type == "skill" || source_provider == target_provider)
}

pub(crate) fn list_publishable_items(
    provider_name: &str,
    provider_path: &Path,
) -> io::Result<Vec<(String, String)>> {
    if !matches!(provider_name, "claude" | "codex") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("provider '{provider_name}' does not have a publishing mapping"),
        ));
    }

    let content_root = provider_content_root(provider_name, provider_path)?;
    let mut items = Vec::new();
    collect_skill_names(&content_root.join("skills"), &mut items)?;

    let agents_path = content_root.join("agents");
    if agents_path.is_dir() {
        if provider_name == "claude" {
            collect_agent_names(&agents_path, &mut items)?;
        } else {
            collect_codex_agent_names(&agents_path, &mut items)?;
        }
    }

    collect_hook_names(&content_root.join("hooks"), &mut items)?;

    items.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    Ok(items)
}

fn collect_skill_names(directory: &Path, items: &mut Vec<(String, String)>) -> io::Result<()> {
    if !directory.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.is_dir() && !metadata.file_type().is_symlink() {
            if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                items.push(("skill".to_owned(), name.to_owned()));
            }
        }
    }
    Ok(())
}

fn collect_agent_names(directory: &Path, items: &mut Vec<(String, String)>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            collect_agent_names(&path, items)?;
        } else if metadata.is_file()
            && path.extension().and_then(|extension| extension.to_str()) == Some("md")
        {
            items.push(("agent".to_owned(), agent_name(&path)?));
        }
    }
    Ok(())
}

fn collect_codex_agent_names(
    directory: &Path,
    items: &mut Vec<(String, String)>,
) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.is_file()
            && !metadata.file_type().is_symlink()
            && path.extension().and_then(|extension| extension.to_str()) == Some("toml")
        {
            if let Some(name) = path.file_stem().and_then(|name| name.to_str()) {
                items.push(("agent".to_owned(), name.to_owned()));
            }
        }
    }
    Ok(())
}

fn collect_hook_names(directory: &Path, items: &mut Vec<(String, String)>) -> io::Result<()> {
    if !directory.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.is_dir()
            && !metadata.file_type().is_symlink()
            && validate_hook_bundle(&path).is_ok()
        {
            if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                items.push(("hook".to_owned(), name.to_owned()));
            }
        }
    }
    Ok(())
}

pub(super) fn validate_hook_bundle(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "hook bundle must be a regular directory",
        ));
    }
    let config_path = path.join("hooks.json");
    let config_metadata = fs::symlink_metadata(&config_path)?;
    if config_metadata.file_type().is_symlink() || !config_metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "hook bundle must contain a regular hooks.json file",
        ));
    }
    let config: serde_json::Value =
        serde_json::from_slice(&fs::read(config_path)?).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("hook hooks.json is not valid JSON: {error}"),
            )
        })?;
    if !config
        .get("hooks")
        .is_some_and(serde_json::Value::is_object)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "hook hooks.json must contain a 'hooks' object",
        ));
    }
    Ok(())
}

pub(super) fn is_installed(
    provider_name: &str,
    provider_path: &Path,
    item_type: &str,
    name: &str,
) -> io::Result<bool> {
    if !supports_item(provider_name, item_type) {
        return Ok(false);
    }
    let content_root = provider_content_root(provider_name, provider_path)?;
    match (provider_name, item_type) {
        ("claude", "skill") | ("codex", "skill") => {
            match fs::symlink_metadata(content_root.join("skills").join(name)) {
                Ok(_) => Ok(true),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
                Err(error) => Err(error),
            }
        }
        ("claude", "agent") => match find_agent(&content_root, name) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        },
        ("codex", "agent") => {
            match fs::symlink_metadata(content_root.join("agents").join(format!("{name}.toml"))) {
                Ok(metadata) => Ok(metadata.is_file() && !metadata.file_type().is_symlink()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
                Err(error) => Err(error),
            }
        }
        ("claude" | "codex", "hook") => {
            match fs::symlink_metadata(content_root.join("hooks").join(name)) {
                Ok(metadata) => Ok(metadata.is_dir()
                    && validate_hook_bundle(&content_root.join("hooks").join(name)).is_ok()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
                Err(error) => Err(error),
            }
        }
        _ => Ok(false),
    }
}

pub(super) fn provider_content_root(
    provider_name: &str,
    provider_path: &Path,
) -> io::Result<PathBuf> {
    match provider_name {
        "claude" => Ok(claude_content_root(provider_path)),
        "codex" => Ok(provider_path.to_path_buf()),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("provider '{provider_name}' does not have a content mapping"),
        )),
    }
}

fn claude_content_root(provider_path: &Path) -> PathBuf {
    let is_claude_directory = provider_path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case(".claude"));
    let has_direct_provider_folders = ["skills", "agents", "hooks", "plugins"]
        .iter()
        .any(|folder| provider_path.join(folder).is_dir());
    let project_claude_directory = provider_path.join(".claude");

    if !is_claude_directory && !has_direct_provider_folders {
        project_claude_directory
    } else {
        provider_path.to_path_buf()
    }
}

fn find_agent(provider_path: &Path, name: &str) -> io::Result<PathBuf> {
    let agents_path = provider_path.join("agents");
    if !agents_path.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "Claude agents directory was not found at '{}'",
                agents_path.display()
            ),
        ));
    }

    let mut matches = Vec::new();
    collect_agents(&agents_path, name, &mut matches)?;

    match matches.len() {
        0 => Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "Claude agent '{name}' was not found under '{}'",
                agents_path.display()
            ),
        )),
        1 => Ok(matches.remove(0)),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "more than one Claude agent is named '{name}'; give the agents unique names in their frontmatter"
            ),
        )),
    }
}

fn collect_agents(directory: &Path, name: &str, matches: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;

        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            collect_agents(&path, name, matches)?;
        } else if metadata.is_file()
            && path.extension().and_then(|extension| extension.to_str()) == Some("md")
            && agent_name_matches(&path, name)?
        {
            matches.push(path);
        }
    }
    Ok(())
}

fn agent_name_matches(path: &Path, expected_name: &str) -> io::Result<bool> {
    Ok(agent_name(path)? == expected_name)
}

fn agent_name(path: &Path) -> io::Result<String> {
    let contents = fs::read_to_string(path)?;
    let mut lines = contents.lines();
    let has_frontmatter = lines.next().is_some_and(|line| line.trim() == "---");
    let name_from_frontmatter = if has_frontmatter {
        lines
            .take_while(|line| line.trim() != "---")
            .find_map(|line| {
                let (key, value) = line.split_once(':')?;
                (key.trim() == "name").then(|| {
                    value
                        .trim()
                        .trim_matches(|character| character == '\"' || character == '\'')
                        .to_owned()
                })
            })
    } else {
        None
    };

    Ok(name_from_frontmatter.unwrap_or_else(|| {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }))
}

fn copy_directory_contents(source: &Path, destination: &Path) -> io::Result<()> {
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        copy_item(&entry.path(), &destination.join(entry.file_name()))?;
    }

    Ok(())
}

fn copy_item(source: &Path, destination: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(source)?;

    if metadata.file_type().is_symlink() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("symbolic links cannot be packaged: {}", source.display()),
        ));
    }

    if metadata.is_file() {
        fs::copy(source, destination)?;
        return Ok(());
    }

    if metadata.is_dir() {
        fs::create_dir(destination)?;
        copy_directory_contents(source, destination)?;
        return Ok(());
    }

    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("unsupported source type: {}", source.display()),
    ))
}

fn portable_path(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn toml_string(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    format!("\"{escaped}\"")
}
