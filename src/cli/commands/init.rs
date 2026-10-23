use std::fs;
use std::io;
use std::path::Path;

const DEFAULT_CONFIG: &str = r#"
format_version = 1
name = "aihub.marketplace"
version = "0.1.0"
"#;

pub fn create_marketplace(path: &str) -> io::Result<()> {
    let marketplace_path = Path::new(path).join("marketplace");
    create_marketplace_root(&marketplace_path)
}

pub fn create_marketplace_root(marketplace_path: &Path) -> io::Result<()> {
    create_marketplace_root_with_name(marketplace_path, "aihub.marketplace")
}

pub fn create_named_marketplace(parent_path: &Path, name: &str) -> io::Result<()> {
    validate_marketplace_name(name)?;
    let marketplace_path = parent_path.join(name);
    create_marketplace_root_with_name(&marketplace_path, name)
}

pub fn create_marketplace_root_with_name(marketplace_path: &Path, name: &str) -> io::Result<()> {
    if marketplace_path.join(".aihub").exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!(
                "a marketplace is already initialized at '{}'",
                marketplace_path.display()
            ),
        ));
    }

    create_folder_structure(marketplace_path)?;
    let config = if name == "aihub.marketplace" {
        DEFAULT_CONFIG.to_owned()
    } else {
        format!("\nformat_version = 1\nname = \"{name}\"\nversion = \"0.1.0\"\n")
    };
    write_config_file(marketplace_path, &config)?;

    Ok(())
}

fn validate_marketplace_name(name: &str) -> io::Result<()> {
    if name.is_empty()
        || name.len() > 100
        || !name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "marketplace name must contain only letters, numbers, dots, underscores, or hyphens",
        ));
    }
    Ok(())
}

fn create_folder_structure(path: &Path) -> io::Result<()> {
    let folders = ["agents", "plugins", "skills", "hooks"];

    fs::create_dir_all(path)?;

    for folder in folders {
        fs::create_dir_all(path.join(folder))?;
    }

    Ok(())
}

fn write_config_file(path: &Path, content: &str) -> io::Result<()> {
    fs::write(path.join(".aihub"), content)
}
