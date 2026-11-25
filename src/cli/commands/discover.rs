use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{install, provider, publish};

pub(super) struct Package {
    pub(super) kind: String,
    pub(super) name: String,
    pub(super) source_provider: String,
    pub(super) version: String,
}

const CATEGORIES: [(&str, &str); 4] = [
    ("agents", "agent"),
    ("plugins", "plugin"),
    ("skills", "skill"),
    ("hooks", "hook"),
];

pub fn discover(
    filter: Option<&str>,
    provider_override: Option<&str>,
    marketplace_override: Option<&str>,
    update_marketplace: bool,
) -> io::Result<()> {
    if let Some(filter) = filter
        && !CATEGORIES.iter().any(|(_, kind)| *kind == filter)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "resource type must be agent, plugin, skill, or hook",
        ));
    }

    let marketplace = super::marketplace::resolve_for_publish(marketplace_override)?;
    let marketplace_path = PathBuf::from(marketplace.path);
    if update_marketplace {
        super::repository::update_before_discover(&marketplace_path)?;
    }

    let active_provider = match provider_override {
        Some(name) => provider::load_named(name)?,
        None => provider::load()?,
    };
    if filter == Some("plugin") && active_provider.name != "claude" {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "plugin discovery is currently supported only for Claude",
        ));
    }
    let provider_path = fs::canonicalize(&active_provider.path)?;
    let mut resources = Vec::new();

    for (category, kind) in CATEGORIES {
        if filter.is_some_and(|filter| filter != kind) {
            continue;
        }

        let category_path = marketplace_path.join(category);
        if !category_path.is_dir() {
            continue;
        }

        for entry in fs::read_dir(&category_path)? {
            let entry = entry?;
            let package_path = entry.path();
            let package_metadata = fs::symlink_metadata(&package_path)?;
            if package_metadata.file_type().is_symlink() || !package_metadata.is_dir() {
                continue;
            }

            let package = match read_package(&package_path, kind) {
                Ok(package) => package,
                Err(error) => {
                    eprintln!("Skipping '{}': {error}", package_path.display());
                    continue;
                }
            };

            if !publish::can_install_item(
                &package.source_provider,
                &active_provider.name,
                &package.kind,
            ) {
                eprintln!(
                    "Skipping '{}': provider '{}' is not compatible with '{}' for '{}'",
                    package_path.display(),
                    package.source_provider,
                    active_provider.name,
                    package.kind
                );
                continue;
            }

            let installed = publish::is_installed(
                &active_provider.name,
                &provider_path,
                &package.kind,
                &package.name,
            )?;
            resources.push((package, installed));
        }
    }

    resources.sort_by(|(left, _), (right, _)| {
        left.kind
            .cmp(&right.kind)
            .then_with(|| left.name.cmp(&right.name))
    });

    println!(
        "Marketplace resources for provider '{}':",
        active_provider.name
    );
    if resources.is_empty() {
        println!("  No new compatible resources found.");
    } else {
        for (package, installed) in resources {
            let status = if installed {
                crate::resources::color::green("[installed]")
            } else {
                crate::resources::color::blue("[available]")
            };
            println!(
                "  {} {} {} v{} (published from {})",
                status, package.kind, package.name, package.version, package.source_provider
            );
            if !installed {
                println!(
                    "    Install: aihub install {} {} --provider {}",
                    package.kind, package.name, active_provider.name
                );
            }
        }
    }
    Ok(())
}

pub(super) fn read_package(package_path: &Path, expected_kind: &str) -> io::Result<Package> {
    super::safety::inspect_package_tree(package_path, true)?;
    let manifest_path = package_path.join("package.toml");
    let manifest_metadata = fs::symlink_metadata(&manifest_path)?;
    if manifest_metadata.file_type().is_symlink() || !manifest_metadata.is_file() {
        return Err(invalid_package("package.toml is not a regular file"));
    }
    let manifest = fs::read_to_string(&manifest_path)?;
    let kind = install::manifest_value(&manifest, "kind")?;
    let name = install::manifest_value(&manifest, "name")?;
    let source_provider = install::manifest_value(&manifest, "provider")?;
    let version = install::manifest_value(&manifest, "version")?;

    if kind != expected_kind
        || package_path.file_name().and_then(|value| value.to_str()) != Some(name.as_str())
    {
        return Err(invalid_package(
            "package manifest does not match its folder",
        ));
    }
    let content_path = package_path.join("content");
    let content_metadata = fs::symlink_metadata(&content_path)?;
    if content_metadata.file_type().is_symlink() || !content_metadata.is_dir() {
        return Err(invalid_package("content is not a regular directory"));
    }
    super::safety::inspect_package_tree(&content_path, true)?;
    if expected_kind == "hook" {
        publish::validate_hook_bundle(&content_path)?;
    }
    if expected_kind == "plugin" {
        publish::validate_plugin_bundle(&content_path, &name)?;
    }

    Ok(Package {
        kind,
        name,
        source_provider,
        version,
    })
}

fn invalid_package(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}
