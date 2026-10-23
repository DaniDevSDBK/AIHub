use serde_json::{Map, Value, json};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct ProviderConfig {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Debug)]
pub struct ConfiguredProvider {
    pub name: String,
    pub path: PathBuf,
    pub active: bool,
}

pub fn set(name: &str, path: &str) -> io::Result<()> {
    validate_provider_name(name)?;
    let provider_path = fs::canonicalize(path)?;
    if !provider_path.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the provider path must be a directory",
        ));
    }

    let mut store = load_store()?;
    let providers = providers_object_mut(&mut store)?;
    providers.insert(
        name.to_owned(),
        json!({ "path": portable_absolute_path(&provider_path) }),
    );
    store["active_provider"] = json!(name);
    save_store(&store)
}

pub fn use_provider(name: &str) -> io::Result<()> {
    validate_provider_name(name)?;
    let mut store = load_store()?;
    let providers = store
        .get("providers")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "no providers are configured; use 'aihub set-provider <name> <path>' first",
            )
        })?;
    if !providers.contains_key(name) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("provider '{name}' is not configured; use 'aihub set-provider {name} <path>'"),
        ));
    }

    store["active_provider"] = json!(name);
    save_store(&store)
}

pub fn clear(name: Option<&str>) -> io::Result<usize> {
    let mut store = load_store()?;
    let active_name = store
        .get("active_provider")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let removed = {
        let providers = providers_object_mut(&mut store)?;
        match name {
            Some(name) => {
                validate_provider_name(name)?;
                usize::from(providers.remove(name).is_some())
            }
            None => {
                let count = providers.len();
                providers.clear();
                count
            }
        }
    };

    if name.is_none() || name == active_name.as_deref() {
        store["active_provider"] = Value::Null;
    }
    save_store(&store)?;
    Ok(removed)
}

pub fn list() -> io::Result<Vec<ConfiguredProvider>> {
    let store = load_store()?;
    let active_name = store
        .get("active_provider")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(providers) = store.get("providers").and_then(Value::as_object) else {
        return Ok(Vec::new());
    };

    let mut configured = Vec::new();
    for (name, entry) in providers {
        let path = entry
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid_config(&format!("provider '{name}' has no valid path")))?;
        configured.push(ConfiguredProvider {
            name: name.clone(),
            path: PathBuf::from(path),
            active: name == active_name,
        });
    }
    configured.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(configured)
}

pub fn load() -> io::Result<ProviderConfig> {
    let store = load_store()?;
    let name = store
        .get("active_provider")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "no provider is active; use 'aihub set-provider <name> <path>' first",
            )
        })?;
    load_provider_from_store(&store, name)
}

pub fn load_named(name: &str) -> io::Result<ProviderConfig> {
    validate_provider_name(name)?;
    let store = load_store()?;
    load_provider_from_store(&store, name)
}

fn load_provider_from_store(store: &Value, name: &str) -> io::Result<ProviderConfig> {
    let path = store
        .get("providers")
        .and_then(|providers| providers.get(name))
        .and_then(|entry| entry.get("path"))
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_config(&format!("active provider '{name}' has no valid path")))?;

    Ok(ProviderConfig {
        name: name.to_owned(),
        path: PathBuf::from(path),
    })
}

fn load_store() -> io::Result<Value> {
    let config_path = user_config_path()?;
    match fs::read_to_string(&config_path) {
        Ok(contents) => {
            let store: Value = serde_json::from_str(&contents).map_err(|error| {
                invalid_config(&format!("could not parse providers.json: {error}"))
            })?;
            if !store.is_object() {
                return Err(invalid_config("providers.json must contain a JSON object"));
            }
            Ok(store)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let mut store = empty_store();
            if let Some(legacy_provider) = load_legacy_provider()? {
                providers_object_mut(&mut store)?.insert(
                    legacy_provider.name.clone(),
                    json!({ "path": portable_absolute_path(&legacy_provider.path) }),
                );
                store["active_provider"] = json!(legacy_provider.name);
            }
            Ok(store)
        }
        Err(error) => Err(error),
    }
}

fn load_legacy_provider() -> io::Result<Option<ProviderConfig>> {
    let legacy_path = legacy_config_path()?;
    let contents = match fs::read_to_string(legacy_path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };

    let name = read_toml_value(&contents, "provider")
        .ok_or_else(|| invalid_config("legacy provider.toml is missing 'provider'"))?;
    let path = read_toml_value(&contents, "provider_path")
        .ok_or_else(|| invalid_config("legacy provider.toml is missing 'provider_path'"))?;
    validate_provider_name(&name)?;
    let path = PathBuf::from(path);
    let path = fs::canonicalize(&path).unwrap_or(path);
    Ok(Some(ProviderConfig { name, path }))
}

fn save_store(store: &Value) -> io::Result<()> {
    let config_path = user_config_path()?;
    let config_dir = config_path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "could not determine the user configuration directory",
        )
    })?;
    fs::create_dir_all(config_dir)?;
    let contents = serde_json::to_string_pretty(store)
        .map_err(|error| invalid_config(&format!("could not serialize providers.json: {error}")))?;
    fs::write(config_path, format!("{contents}\n"))
}

fn empty_store() -> Value {
    json!({ "active_provider": null, "providers": {} })
}

fn providers_object_mut(store: &mut Value) -> io::Result<&mut Map<String, Value>> {
    let root = store
        .as_object_mut()
        .ok_or_else(|| invalid_config("providers.json must contain a JSON object"))?;
    let providers = root
        .entry("providers".to_owned())
        .or_insert_with(|| Value::Object(Map::new()));
    providers
        .as_object_mut()
        .ok_or_else(|| invalid_config("'providers' must be a JSON object"))
}

fn validate_provider_name(name: &str) -> io::Result<()> {
    if name != "claude" && name != "codex" {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("unsupported provider '{name}' (supported: claude, codex)"),
        ));
    }
    Ok(())
}

fn portable_absolute_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(unc_path) = raw.strip_prefix(r"\\?\UNC\") {
        return format!("//{}", unc_path.replace('\\', "/"));
    }
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).replace('\\', "/")
}

fn read_toml_value(config: &str, key: &str) -> Option<String> {
    config.lines().find_map(|line| {
        let (line_key, value) = line.split_once('=')?;
        if line_key.trim() != key {
            return None;
        }
        let value = value.trim();
        Some(value.strip_prefix('"')?.strip_suffix('"')?.to_owned())
    })
}

fn invalid_config(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

pub(super) fn user_config_dir() -> io::Result<PathBuf> {
    #[cfg(windows)]
    let config_root = std::env::var_os("APPDATA").map(PathBuf::from);

    #[cfg(not(windows))]
    let config_root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));

    config_root.map(|root| root.join("aihub")).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "could not find the user configuration directory",
        )
    })
}

pub(super) fn user_data_dir() -> io::Result<PathBuf> {
    #[cfg(windows)]
    let data_root = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from);

    #[cfg(not(windows))]
    let data_root = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));

    data_root.map(|root| root.join("aihub")).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "could not find the user data directory",
        )
    })
}

fn user_config_path() -> io::Result<PathBuf> {
    Ok(user_config_dir()?.join("providers.json"))
}

fn legacy_config_path() -> io::Result<PathBuf> {
    Ok(user_config_dir()?.join("provider.toml"))
}
