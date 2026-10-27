use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use super::{provider, publish};

pub fn install(
    item_type: &str,
    name: &str,
    provider_override: Option<&str>,
    marketplace_override: Option<&str>,
) -> io::Result<PathBuf> {
    let category = category_for(item_type)?;
    validate_name(name)?;

    let marketplace = super::marketplace::resolve_for_publish(marketplace_override)?;
    let marketplace_path = PathBuf::from(marketplace.path);

    let category_path = marketplace_path.join(category);
    let category_metadata = fs::symlink_metadata(&category_path)?;
    if category_metadata.file_type().is_symlink() || !category_metadata.is_dir() {
        return Err(invalid_package(
            "marketplace category must be a regular directory",
        ));
    }

    let package_path = category_path.join(name);
    let package_metadata = fs::symlink_metadata(&package_path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("package '{name}' was not found in '{category}'"),
            )
        } else {
            error
        }
    })?;
    if package_metadata.file_type().is_symlink() || !package_metadata.is_dir() {
        return Err(invalid_package("package must be a regular directory"));
    }

    let manifest_path = package_path.join("package.toml");
    let manifest_metadata = fs::symlink_metadata(&manifest_path)?;
    if manifest_metadata.file_type().is_symlink() || !manifest_metadata.is_file() {
        return Err(invalid_package("package.toml must be a regular file"));
    }
    let manifest = fs::read_to_string(&manifest_path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("package '{name}' was not found in '{category}'"),
            )
        } else {
            error
        }
    })?;

    validate_manifest(&manifest, item_type, name)?;
    let install_path = manifest_value(&manifest, "install_path")?;
    let relative_install_path = safe_relative_path(&install_path)?;
    let source_type = manifest_value(&manifest, "source_type")?;
    if source_type != "directory" && source_type != "file" {
        return Err(invalid_package("source_type must be 'directory' or 'file'"));
    }

    let configured_provider = match provider_override {
        Some(name) => provider::load_named(name)?,
        None => provider::load()?,
    };
    let manifest_provider = manifest_value(&manifest, "provider")?;
    if !publish::supports_item(&manifest_provider, item_type) {
        return Err(invalid_package(format!(
            "package provider '{manifest_provider}' is not mapped for '{item_type}'"
        )));
    }
    if !publish::can_install_item(&manifest_provider, &configured_provider.name, item_type) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "'{item_type}' packages from provider '{manifest_provider}' cannot be installed for provider '{}'",
                configured_provider.name,
            ),
        ));
    }

    let provider_path = fs::canonicalize(&configured_provider.path)?;
    validate_install_mapping(item_type, name, &relative_install_path, &manifest_provider)?;
    let provider_root = publish::provider_content_root(&configured_provider.name, &provider_path)?;
    let provider_root = if provider_root.exists() {
        fs::canonicalize(provider_root)?
    } else {
        provider_root
    };
    if !provider_root.starts_with(&provider_path) {
        return Err(invalid_package(
            "the Claude configuration directory resolves outside the configured provider path",
        ));
    }
    let destination = provider_root.join(relative_install_path);
    ensure_safe_destination(&provider_root, &destination)?;

    let package_content = package_path.join("content");
    let content_metadata = fs::symlink_metadata(&package_content)?;
    if !content_metadata.is_dir() || content_metadata.file_type().is_symlink() {
        return Err(invalid_package("content must be a regular directory"));
    }
    if item_type == "hook" {
        publish::validate_hook_bundle(&package_content)?;
    }

    match fs::symlink_metadata(&destination) {
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!(
                    "the install destination already exists: '{}'",
                    destination.display()
                ),
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    let parent = destination
        .parent()
        .ok_or_else(|| invalid_package("install_path must include a file or directory name"))?;
    create_safe_directories(&provider_root, parent)?;

    let install_result = match source_type.as_str() {
        "directory" => {
            fs::create_dir(&destination)?;
            copy_directory_contents(&package_content, &destination)
        }
        "file" => install_single_file(&package_content, &destination),
        _ => unreachable!(),
    };

    if let Err(error) = install_result {
        let _ = if destination.is_dir() {
            fs::remove_dir_all(&destination)
        } else {
            fs::remove_file(&destination)
        };
        return Err(error);
    }

    Ok(destination)
}

fn category_for(item_type: &str) -> io::Result<&'static str> {
    match item_type {
        "agent" => Ok("agents"),
        "plugin" => Ok("plugins"),
        "skill" => Ok("skills"),
        "hook" => Ok("hooks"),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("unsupported item type '{item_type}'"),
        )),
    }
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

fn validate_manifest(manifest: &str, item_type: &str, name: &str) -> io::Result<()> {
    let manifest_kind = manifest_value(manifest, "kind")?;
    let manifest_name = manifest_value(manifest, "name")?;
    if manifest_kind != item_type || manifest_name != name {
        return Err(invalid_package(
            "package kind or name does not match its location",
        ));
    }
    Ok(())
}

pub(super) fn manifest_value(manifest: &str, key: &str) -> io::Result<String> {
    let Some(value) = manifest.lines().find_map(|line| {
        let (line_key, value) = line.split_once('=')?;
        (line_key.trim() == key).then(|| value.trim())
    }) else {
        return Err(invalid_package(&format!(
            "package manifest is missing '{key}'"
        )));
    };

    let Some(value) = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
    else {
        return Err(invalid_package(&format!(
            "package field '{key}' must be a string"
        )));
    };
    Ok(value.to_owned())
}

fn validate_install_mapping(
    item_type: &str,
    name: &str,
    path: &Path,
    source_provider: &str,
) -> io::Result<()> {
    let expected_skill_path = Path::new("skills").join(name);
    let valid = match item_type {
        "skill" => path == expected_skill_path,
        "agent" if source_provider == "claude" => {
            path.components()
                .next()
                .is_some_and(|component| component.as_os_str() == "agents")
                && path.extension().and_then(|extension| extension.to_str()) == Some("md")
        }
        "agent" if source_provider == "codex" => {
            path == Path::new("agents").join(format!("{name}.toml"))
        }
        "hook" => path == Path::new("hooks").join(name),
        _ => false,
    };
    if !valid {
        return Err(invalid_package(
            "install_path does not match the provider mapping for this item",
        ));
    }
    Ok(())
}

fn safe_relative_path(value: &str) -> io::Result<PathBuf> {
    let path = Path::new(value);
    if path.as_os_str().is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(invalid_package("install_path must be a safe relative path"));
    }
    Ok(path.to_path_buf())
}

fn ensure_safe_destination(root: &Path, destination: &Path) -> io::Result<()> {
    if !destination.starts_with(root) {
        return Err(invalid_package(
            "install_path escapes the provider directory",
        ));
    }
    let relative = destination
        .strip_prefix(root)
        .map_err(|_| invalid_package("install_path escapes the provider directory"))?;
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component.as_os_str());
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "install path contains a symbolic link: '{}'",
                        current.display()
                    ),
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn create_safe_directories(root: &Path, directory: &Path) -> io::Result<()> {
    let relative = directory
        .strip_prefix(root)
        .map_err(|_| invalid_package("install destination escapes the provider directory"))?;
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component.as_os_str());
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "install parent is not a regular directory: '{}'",
                        current.display()
                    ),
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => fs::create_dir(&current)?,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn install_single_file(source_directory: &Path, destination: &Path) -> io::Result<()> {
    let mut files = Vec::new();
    for entry in fs::read_dir(source_directory)? {
        let entry = entry?;
        let metadata = fs::symlink_metadata(entry.path())?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(invalid_package(
                "file packages must contain regular files only",
            ));
        }
        files.push(entry.path());
    }

    if files.len() != 1 {
        return Err(invalid_package(
            "file packages must contain exactly one file",
        ));
    }
    fs::copy(&files[0], destination)?;
    Ok(())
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
            format!("symbolic links cannot be installed: '{}'", source.display()),
        ));
    }
    if metadata.is_file() {
        fs::copy(source, destination)?;
    } else if metadata.is_dir() {
        fs::create_dir(destination)?;
        copy_directory_contents(source, destination)?;
    } else {
        return Err(invalid_package("package contains an unsupported file type"));
    }
    Ok(())
}

fn invalid_package(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}
