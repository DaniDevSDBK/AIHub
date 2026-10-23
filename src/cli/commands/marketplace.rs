use serde_json::{Value, json};
use std::fs;
use std::io;
use std::path::Path;

const CONTENT_FOLDERS: [&str; 4] = ["agents", "plugins", "skills", "hooks"];

pub fn list(path: &str) -> io::Result<()> {
    let marketplace_path = Path::new(path);
    let config_path = marketplace_path.join(".aihub");

    if !config_path.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "could not find a marketplace at '{}' (expected a .aihub file)",
                marketplace_path.display()
            ),
        ));
    }

    let config = fs::read_to_string(&config_path)?;
    let name = read_config_value(&config, "name");
    let version = read_config_value(&config, "version");

    println!("Marketplace: {}", name.as_deref().unwrap_or("(unnamed)"));
    println!("Version: {}", version.as_deref().unwrap_or("(not set)"));
    println!("Path: {}", marketplace_path.display());

    for folder in CONTENT_FOLDERS {
        let folder_path = marketplace_path.join(folder);
        print!("{folder}: ");

        if !folder_path.is_dir() {
            println!("(directory not found)");
            continue;
        }

        let mut entries = Vec::new();
        for entry in fs::read_dir(folder_path)? {
            entries.push(entry?.file_name().to_string_lossy().into_owned());
        }
        entries.sort();

        if entries.is_empty() {
            println!("(empty)");
        } else {
            println!("{}", entries.join(", "));
        }
    }

    Ok(())
}

#[derive(Debug)]
pub struct RegisteredMarketplace {
    pub name: String,
    pub path: String,
    pub active: bool,
}

pub fn register(path: &str) -> io::Result<RegisteredMarketplace> {
    let marketplace_path = fs::canonicalize(path)?;
    if !marketplace_path.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "marketplace path must be a directory",
        ));
    }
    let config_path = marketplace_path.join(".aihub");
    if !config_path.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "'{}' is not a marketplace root (expected a .aihub file)",
                marketplace_path.display()
            ),
        ));
    }
    let config = fs::read_to_string(config_path)?;
    let name = read_config_value(&config, "name")
        .or_else(|| {
            marketplace_path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "(unnamed)".to_owned());
    let path = marketplace_path.to_string_lossy().into_owned();

    let config_path = registry_path()?;
    let mut store = load_registry(&config_path)?;
    let marketplaces = store["marketplaces"].as_array_mut().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "marketplaces.json field 'marketplaces' must be an array",
        )
    })?;
    if let Some(existing) = marketplaces
        .iter_mut()
        .find(|entry| entry["path"].as_str() == Some(&path))
    {
        *existing = json!({"name": name, "path": path});
    } else {
        marketplaces.push(json!({"name": name, "path": path}));
    }
    save_registry(&config_path, &store)?;

    let active = store["active_marketplace"].as_str() == Some(&path);
    Ok(RegisteredMarketplace { name, path, active })
}

pub fn list_registered() -> io::Result<Vec<RegisteredMarketplace>> {
    let store = load_registry(&registry_path()?)?;
    let active_path = store["active_marketplace"].as_str();
    let marketplaces = store["marketplaces"].as_array().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "marketplaces.json field 'marketplaces' must be an array",
        )
    })?;
    marketplaces
        .iter()
        .map(|entry| {
            let name = entry["name"].as_str().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "registered marketplace is missing a valid name",
                )
            })?;
            let path = entry["path"].as_str().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "registered marketplace is missing a valid path",
                )
            })?;
            Ok(RegisteredMarketplace {
                name: name.to_owned(),
                path: path.to_owned(),
                active: active_path == Some(path),
            })
        })
        .collect()
}

pub fn clear_registered() -> io::Result<usize> {
    let path = registry_path()?;
    let store = load_registry(&path)?;
    let count = store["marketplaces"].as_array().map_or(0, Vec::len);
    save_registry(&path, &json!({"marketplaces": []}))?;
    Ok(count)
}

pub fn resolve_registered(name: &str) -> io::Result<RegisteredMarketplace> {
    let marketplaces = list_registered()?;
    if Path::new(name).exists() {
        let selected = fs::canonicalize(name)?.to_string_lossy().into_owned();
        if let Some(marketplace) = marketplaces
            .iter()
            .find(|marketplace| marketplace.path == selected)
        {
            return Ok(RegisteredMarketplace {
                name: marketplace.name.clone(),
                path: marketplace.path.clone(),
                active: marketplace.active,
            });
        }
    }
    let matches = marketplaces
        .into_iter()
        .filter(|marketplace| marketplace.name == name)
        .collect::<Vec<_>>();
    match matches.len() {
        1 => Ok(matches.into_iter().next().expect("one match")),
        0 => Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("marketplace '{name}' is not registered; use 'aihub marketplaces-list'"),
        )),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("more than one marketplace is named '{name}'; use its path instead"),
        )),
    }
}

pub fn set_active(name: &str) -> io::Result<RegisteredMarketplace> {
    let mut marketplace = resolve_registered(name)?;
    let config_path = registry_path()?;
    let mut store = load_registry(&config_path)?;
    store["active_marketplace"] = json!(marketplace.path);
    save_registry(&config_path, &store)?;
    marketplace.active = true;
    Ok(marketplace)
}

pub fn active() -> io::Result<RegisteredMarketplace> {
    let store = load_registry(&registry_path()?)?;
    let path = store["active_marketplace"].as_str().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "no preferred marketplace is set; use 'aihub marketplace-use <name>'",
        )
    })?;
    list_registered()?
        .into_iter()
        .find(|marketplace| marketplace.path == path)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "the preferred marketplace is no longer registered; register it again",
            )
        })
}

pub fn resolve_for_publish(selection: Option<&str>) -> io::Result<RegisteredMarketplace> {
    if let Some(selection) = selection {
        if Path::new(selection).join(".aihub").is_file() {
            return marketplace_at_path(selection);
        }
        // A marketplace name can also be an existing parent-folder name.
        // Only treat an argument as a path when it is an actual marketplace root.
        return resolve_registered(selection);
    }

    if Path::new(".aihub").is_file() {
        return marketplace_at_path(".");
    }
    active()
}

fn marketplace_at_path(path: &str) -> io::Result<RegisteredMarketplace> {
    let marketplace_path = fs::canonicalize(path)?;
    if !marketplace_path.join(".aihub").is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "'{}' is not a marketplace root (expected a .aihub file)",
                marketplace_path.display()
            ),
        ));
    }
    let config = fs::read_to_string(marketplace_path.join(".aihub"))?;
    let name = read_config_value(&config, "name")
        .or_else(|| {
            marketplace_path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "(unnamed)".to_owned());
    Ok(RegisteredMarketplace {
        name,
        path: marketplace_path.to_string_lossy().into_owned(),
        active: false,
    })
}

fn registry_path() -> io::Result<std::path::PathBuf> {
    Ok(super::provider::user_config_dir()?.join("marketplaces.json"))
}

fn load_registry(path: &Path) -> io::Result<Value> {
    match fs::read_to_string(path) {
        Ok(contents) => serde_json::from_str(&contents).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("could not parse marketplaces.json: {error}"),
            )
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(json!({"marketplaces": []})),
        Err(error) => Err(error),
    }
}

fn save_registry(path: &Path, store: &Value) -> io::Result<()> {
    let directory = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "could not determine AIHub configuration directory",
        )
    })?;
    fs::create_dir_all(directory)?;
    let contents = serde_json::to_string_pretty(store).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("could not serialize marketplaces.json: {error}"),
        )
    })?;
    fs::write(path, format!("{contents}\n"))
}

fn read_config_value(config: &str, key: &str) -> Option<String> {
    config.lines().find_map(|line| {
        let (line_key, value) = line.split_once('=')?;
        if line_key.trim() != key {
            return None;
        }

        Some(value.trim().trim_matches('"').to_owned())
    })
}
