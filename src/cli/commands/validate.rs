use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{discover, install, publish};

const CATEGORIES: [(&str, &str); 4] = [
    ("agents", "agent"),
    ("plugins", "plugin"),
    ("skills", "skill"),
    ("hooks", "hook"),
];

pub fn validate(path: &str) -> io::Result<()> {
    let root = Path::new(path);
    let mut issues = Vec::new();
    let config_path = root.join(".aihub");
    match fs::symlink_metadata(&config_path) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
            match fs::read_to_string(&config_path) {
                Ok(config) => match install::parse_toml(&config) {
                    Ok(document) => {
                        if document
                            .get("format_version")
                            .and_then(toml::Value::as_integer)
                            != Some(1)
                        {
                            issues.push(".aihub must declare format_version = 1".to_owned());
                        }
                        for key in ["name", "version"] {
                            match document.get(key).and_then(toml::Value::as_str) {
                                Some(value) if !value.trim().is_empty() => {}
                                _ => issues.push(format!(
                                    ".aihub must contain a non-empty string '{key}'"
                                )),
                            }
                        }
                    }
                    Err(error) => issues.push(format!(".aihub is not valid TOML: {error}")),
                },
                Err(error) => issues.push(format!("could not read .aihub: {error}")),
            }
        }
        Ok(_) => issues.push(".aihub must be a regular file".to_owned()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            issues.push(".aihub was not found; this is not an initialized marketplace".to_owned());
        }
        Err(error) => return Err(error),
    }

    let mut package_count = 0usize;
    for (folder, kind) in CATEGORIES {
        let category_path = root.join(folder);
        match fs::symlink_metadata(&category_path) {
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
            Ok(_) => {
                issues.push(format!("'{folder}' must be a regular directory"));
                continue;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                issues.push(format!("required directory '{folder}' is missing"));
                continue;
            }
            Err(error) => return Err(error),
        };
        for entry in fs::read_dir(&category_path)? {
            let entry = entry?;
            let package_path = entry.path();
            let package_metadata = fs::symlink_metadata(&package_path)?;
            if package_metadata.file_type().is_symlink() || !package_metadata.is_dir() {
                issues.push(format!(
                    "'{}' must be a regular package directory",
                    package_path.display()
                ));
                continue;
            }

            match validate_package(&package_path, kind) {
                Ok(()) => package_count += 1,
                Err(error) => issues.push(format!("'{}': {error}", package_path.display())),
            }
        }
    }

    if issues.is_empty() {
        println!(
            "Marketplace is valid: {} package(s) checked in '{}'",
            package_count,
            root.display()
        );
        Ok(())
    } else {
        let message = issues.join("\n  - ");
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} problem(s) found:\n  - {message}", issues.len()),
        ))
    }
}

fn validate_package(package_path: &Path, expected_kind: &str) -> io::Result<()> {
    let package = discover::read_package(package_path, expected_kind)?;
    if !publish::supports_item(&package.source_provider, &package.kind) {
        return Err(invalid_package(format!(
            "provider '{}' has no installation mapping for '{}'",
            package.source_provider, package.kind
        )));
    }

    let manifest = fs::read_to_string(package_path.join("package.toml"))?;
    if !has_numeric_field(&manifest, "format_version", "1") {
        return Err(invalid_package("format_version must be 1"));
    }
    let install_path = install::manifest_value(&manifest, "install_path")?;
    let relative_path = safe_relative_path(&install_path)?;
    validate_install_mapping(
        &package.kind,
        &package.name,
        &relative_path,
        &package.source_provider,
    )?;
    let source_type = install::manifest_value(&manifest, "source_type")?;
    if source_type != "directory" && source_type != "file" {
        return Err(invalid_package("source_type must be 'directory' or 'file'"));
    }
    let content_path = package_path.join("content");
    if package.kind == "hook" {
        publish::validate_hook_bundle(&content_path)?;
    }
    if package.kind == "plugin" {
        publish::validate_plugin_bundle(&content_path, &package.name)?;
    }
    validate_content(&content_path, &source_type)
}

fn validate_content(content: &Path, source_type: &str) -> io::Result<()> {
    let mut top_level_entries = 0usize;
    let mut top_level_files = 0usize;
    for entry in fs::read_dir(content)? {
        let path = entry?.path();
        top_level_entries += 1;
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            return Err(invalid_package("content must not contain symbolic links"));
        }
        if metadata.is_file() {
            top_level_files += 1;
        } else if metadata.is_dir() {
            validate_tree(&path)?;
        } else {
            return Err(invalid_package("content contains an unsupported file type"));
        }
    }
    if source_type == "file" && (top_level_files != 1 || top_level_entries != 1) {
        return Err(invalid_package(
            "file packages must contain exactly one top-level file",
        ));
    }
    Ok(())
}

fn validate_tree(directory: &Path) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            return Err(invalid_package("content must not contain symbolic links"));
        }
        if metadata.is_dir() {
            validate_tree(&path)?;
        } else if !metadata.is_file() {
            return Err(invalid_package("content contains an unsupported file type"));
        }
    }
    Ok(())
}

fn safe_relative_path(value: &str) -> io::Result<PathBuf> {
    let path = Path::new(value);
    if path.as_os_str().is_empty()
        || path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, std::path::Component::Normal(_)))
    {
        return Err(invalid_package("install_path must be a safe relative path"));
    }
    Ok(path.to_path_buf())
}

fn validate_install_mapping(
    kind: &str,
    name: &str,
    path: &Path,
    source_provider: &str,
) -> io::Result<()> {
    let expected = Path::new("skills").join(name);
    let valid = match kind {
        "skill" => path == expected,
        "plugin" if source_provider == "claude" => path == expected,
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
            "install_path does not match the current provider mapping",
        ));
    }
    Ok(())
}

fn invalid_package(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn has_numeric_field(document: &str, key: &str, expected: &str) -> bool {
    let Ok(document) = install::parse_toml(document) else {
        return false;
    };
    expected.parse::<i64>().ok().is_some_and(|expected| {
        document.get(key).and_then(toml::Value::as_integer) == Some(expected)
    })
}
