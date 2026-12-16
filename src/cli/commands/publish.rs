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
    let marketplace = super::marketplace::resolve_for_publish(marketplace_override)?;
    let provider = match provider_override {
        Some(name) => provider::load_named(name)?,
        None => provider::load()?,
    };
    publish_from_roots(
        item_type,
        name,
        &provider.name,
        &provider.path,
        Path::new(&marketplace.path),
    )
}

fn publish_from_roots(
    item_type: &str,
    name: &str,
    provider_name: &str,
    provider_root: &Path,
    marketplace_root: &Path,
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

    let marketplace_path = fs::canonicalize(marketplace_root)?;

    let category_path = marketplace_path.join(category);
    // Git does not keep empty directories, so a cloned marketplace may lack some categories.
    if let Err(error) = fs::create_dir(&category_path)
        && error.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(error);
    }
    let category_metadata = fs::symlink_metadata(&category_path)?;
    if category_metadata.file_type().is_symlink() || !category_metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "marketplace category '{}' must be a regular directory",
                category_path.display()
            ),
        ));
    }
    let canonical_category = fs::canonicalize(&category_path)?;
    if !canonical_category.starts_with(&marketplace_path) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "marketplace category resolves outside the marketplace root",
        ));
    }

    validate_name(name)?;

    let provider_path = fs::canonicalize(provider_root)?;
    let (source_candidate, provider_content_root) =
        resolve_source(provider_name, &provider_path, item_type, name)?;
    let source_metadata = fs::symlink_metadata(&source_candidate)?;
    if source_metadata.file_type().is_symlink() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "symbolic links cannot be packaged",
        ));
    }

    let source_path = fs::canonicalize(&source_candidate)?;
    super::safety::inspect_package_tree(&source_path, true)?;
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
        toml_string(provider_name),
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
        ("claude", "plugin") => {
            let plugin_path = content_root.join("skills").join(name);
            validate_plugin_bundle(&plugin_path, name)?;
            plugin_path
        }
        ("codex", "plugin") => {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Codex plugin publishing is not supported yet",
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
        ("claude", "plugin") | ("claude" | "codex", "skill" | "agent" | "hook")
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
    let skills_path = content_root.join("skills");
    collect_skill_names(&skills_path, &mut items)?;
    if provider_name == "claude" {
        collect_plugin_names(&skills_path, &mut items)?;
    }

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
        if metadata.is_dir()
            && !metadata.file_type().is_symlink()
            && let Some(name) = path.file_name().and_then(|name| name.to_str())
        {
            if validate_plugin_bundle(&path, name).is_ok() {
                continue;
            }
            items.push(("skill".to_owned(), name.to_owned()));
        }
    }
    Ok(())
}

fn collect_plugin_names(directory: &Path, items: &mut Vec<(String, String)>) -> io::Result<()> {
    if !directory.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            continue;
        }
        if let Some(name) = path.file_name().and_then(|name| name.to_str())
            && validate_plugin_bundle(&path, name).is_ok()
        {
            items.push(("plugin".to_owned(), name.to_owned()));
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
            && let Some(name) = path.file_stem().and_then(|name| name.to_str())
        {
            items.push(("agent".to_owned(), name.to_owned()));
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
            && let Some(name) = path.file_name().and_then(|name| name.to_str())
        {
            items.push(("hook".to_owned(), name.to_owned()));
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
                Ok(metadata) => Ok(metadata.is_dir() && !metadata.file_type().is_symlink()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
                Err(error) => Err(error),
            }
        }
        ("claude", "agent") => match find_agent(&content_root, name) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        },
        ("claude", "plugin") => {
            let plugin_path = content_root.join("skills").join(name);
            match validate_plugin_bundle(&plugin_path, name) {
                Ok(()) => Ok(true),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
                Err(_) => Ok(false),
            }
        }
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

pub(super) fn validate_plugin_bundle(path: &Path, expected_name: &str) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "plugin must be a regular directory",
        ));
    }
    let plugin_metadata_path = path.join(".claude-plugin");
    let plugin_metadata = fs::symlink_metadata(&plugin_metadata_path)?;
    if plugin_metadata.file_type().is_symlink() || !plugin_metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Claude plugin .claude-plugin must be a regular directory",
        ));
    }
    let manifest_path = plugin_metadata_path.join("plugin.json");
    let manifest_metadata = fs::symlink_metadata(&manifest_path)?;
    if manifest_metadata.file_type().is_symlink() || !manifest_metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Claude plugin must contain a regular .claude-plugin/plugin.json file",
        ));
    }
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(manifest_path)?).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Claude plugin plugin.json is not valid JSON: {error}"),
            )
        })?;
    let manifest_name = manifest.get("name").and_then(serde_json::Value::as_str);
    if manifest_name != Some(expected_name) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Claude plugin manifest name must be '{expected_name}'"),
        ));
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::publish_from_roots;
    use crate::cli::commands::provider;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "aihub-publish-test-{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&path).expect("create test directory");
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn create_marketplace(root: &Path) -> PathBuf {
        let marketplace = root.join("marketplace");
        for category in ["agents", "plugins", "skills", "hooks"] {
            fs::create_dir_all(marketplace.join(category)).expect("create category");
        }
        fs::write(
            marketplace.join(".aihub"),
            "format_version = 1\nname = \"test-market\"\nversion = \"0.1.0\"\n",
        )
        .expect("write marketplace metadata");
        marketplace
    }

    fn create_provider_skill(root: &Path) -> PathBuf {
        let provider = root.join(".claude");
        let skill = provider.join("skills/hello");
        fs::create_dir_all(&skill).expect("create provider skill");
        fs::write(skill.join("SKILL.md"), "# Hello\n").expect("write skill");
        provider
    }

    #[test]
    fn publishes_a_skill_package_with_provider_mapping() {
        let temp = TestDirectory::new();
        let marketplace = create_marketplace(&temp.0);
        let provider = create_provider_skill(&temp.0);

        let package = publish_from_roots("skill", "hello", "claude", &provider, &marketplace)
            .expect("publish valid skill");

        let manifest = fs::read_to_string(package.join("package.toml")).expect("read manifest");
        assert!(manifest.contains("provider = \"claude\""));
        assert!(manifest.contains("install_path = \"skills/hello\""));
        assert_eq!(
            fs::read_to_string(package.join("content/SKILL.md")).expect("read packaged skill"),
            "# Hello\n"
        );
        crate::cli::commands::validate::validate(
            marketplace.to_str().expect("marketplace path is UTF-8"),
        )
        .expect("validate published marketplace");

        let codex_path = temp.0.join(".codex");
        fs::create_dir_all(&codex_path).expect("create target provider");
        let target_provider = provider::ProviderConfig {
            name: "codex".to_owned(),
            path: codex_path,
        };
        let installed = super::super::install::install_from_roots(
            "skill",
            "hello",
            &marketplace,
            &target_provider,
        )
        .expect("install published skill into Codex");
        assert_eq!(
            fs::read_to_string(installed.join("SKILL.md")).expect("read installed skill"),
            "# Hello\n"
        );
    }

    #[test]
    fn refuses_to_package_a_sensitive_filename() {
        let temp = TestDirectory::new();
        let marketplace = create_marketplace(&temp.0);
        let provider = create_provider_skill(&temp.0);
        fs::write(provider.join("skills/hello/.env"), "TOKEN=private\n")
            .expect("write sensitive file");

        let result = publish_from_roots("skill", "hello", "claude", &provider, &marketplace);

        assert!(result.is_err());
        assert!(!marketplace.join("skills/hello").exists());
    }
}
