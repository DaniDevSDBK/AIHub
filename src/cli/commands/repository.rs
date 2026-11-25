use std::io;
use std::path::{Component, Path};
use std::process::{Command, Output};

use super::{marketplace, provider};

pub fn clone_marketplace(
    url: &str,
    folder_name: Option<&str>,
) -> io::Result<marketplace::RegisteredMarketplace> {
    if url.trim().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "repository URL cannot be empty",
        ));
    }
    let folder_name = match folder_name {
        Some(name) => validate_folder_name(name)?.to_owned(),
        None => repository_folder_name(url)?,
    };
    let target = provider::user_data_dir()?
        .join("marketplaces")
        .join(folder_name);
    if target.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("a checkout already exists at '{}'", target.display()),
        ));
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let output = Command::new("git")
        .arg("clone")
        .arg("--")
        .arg(url)
        .arg(&target)
        .output()
        .map_err(git_unavailable)?;
    ensure_success(&output, "Could not clone repository")?;

    if !target.join(".aihub").is_file() {
        let head = git(&target, &["rev-parse", "--verify", "HEAD"])?;
        if head.status.success() {
            let _ = std::fs::remove_dir_all(&target);
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the Git repository does not contain an AIHub marketplace (.aihub is missing)",
            ));
        }
        super::init::create_marketplace_root(&target)?;
    }

    marketplace::register(&target.to_string_lossy())
}

pub fn initialize(path: &Path) -> io::Result<()> {
    if path.join(".git").exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("'{}' is already a Git repository", path.display()),
        ));
    }
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("init")
        .output()
        .map_err(git_unavailable)?;
    ensure_success(&output, "Could not initialize Git repository")
}

pub fn ensure_git_available() -> io::Result<()> {
    let output = Command::new("git")
        .arg("--version")
        .output()
        .map_err(git_unavailable)?;
    ensure_success(&output, "Could not run Git")
}

pub fn set_origin(path: &Path, url: &str) -> io::Result<()> {
    if url.trim().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "remote URL cannot be empty",
        ));
    }
    let remotes = git(path, &["remote"])?;
    ensure_success(&remotes, "Could not inspect marketplace remotes")?;
    if output_text(&remotes)
        .lines()
        .any(|remote| remote == "origin")
    {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "this marketplace already has a remote named 'origin'",
        ));
    }
    let add = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["remote", "add", "origin"])
        .arg(url)
        .output()
        .map_err(git_unavailable)?;
    ensure_success(
        &add,
        "Could not connect marketplace to the remote repository",
    )
}

/// Create a private GitHub repository named after the marketplace and publish
/// the local marketplace to it. GitHub CLI supplies the user's authenticated
/// account; AIHub keeps Git operations behind the marketplace commands.
pub fn create_private_github_repository(path: &Path, account_url: &str) -> io::Result<String> {
    let owner = github_owner(account_url)?;
    ensure_git_available()?;
    ensure_github_authenticated()?;

    let name = marketplace_name(path)?;
    validate_github_repo_name(&name)?;
    let full_name = format!("{owner}/{name}");

    if !is_repository(path)? {
        initialize(path)?;
    }
    let head = git(path, &["rev-parse", "--verify", "HEAD"])?;
    if !head.status.success() {
        let add = git(path, &["add", "--all"])?;
        ensure_success(&add, "Could not prepare marketplace files")?;
        let commit = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["commit", "-m", "Initialize AIHub marketplace"])
            .output()
            .map_err(git_unavailable)?;
        ensure_success(&commit, "Could not create the marketplace's first commit")?;
    } else {
        let status = git(path, &["status", "--porcelain"])?;
        ensure_success(&status, "Could not check marketplace changes")?;
        if !output_text(&status).is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the local marketplace has uncommitted changes; publish or commit them before creating its GitHub repository",
            ));
        }
    }

    let create = Command::new("gh")
        .args(["repo", "create", &full_name, "--private"])
        .output()
        .map_err(gh_unavailable)?;
    ensure_success(
        &create,
        "Could not create the private GitHub repository (it may already exist)",
    )?;

    let remote_url = format!("https://github.com/{full_name}.git");
    let remotes = git(path, &["remote"])?;
    ensure_success(&remotes, "Could not inspect marketplace remotes")?;
    if output_text(&remotes)
        .lines()
        .any(|remote| remote == "origin")
    {
        let update = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["remote", "set-url", "origin"])
            .arg(&remote_url)
            .output()
            .map_err(git_unavailable)?;
        ensure_success(&update, "Could not connect the marketplace to GitHub")?;
    } else {
        set_origin(path, &remote_url)?;
    }
    let push = git(path, &["push", "--set-upstream", "origin", "HEAD"])?;
    ensure_success(
        &push,
        "The private GitHub repository was created, but the marketplace could not be pushed; retry with 'aihub mkt push'",
    )?;

    Ok(format!("https://github.com/{full_name}"))
}

pub fn is_github_profile_url(value: &str) -> bool {
    github_owner(value).is_ok()
}

pub fn ensure_github_authenticated() -> io::Result<()> {
    let auth = Command::new("gh")
        .args(["auth", "status"])
        .output()
        .map_err(gh_unavailable)?;
    ensure_success(&auth, "Sign in to GitHub first by running 'gh auth login'")
}

fn github_owner(account_url: &str) -> io::Result<&str> {
    let owner = account_url
        .strip_prefix("https://github.com/")
        .or_else(|| account_url.strip_prefix("http://github.com/"))
        .unwrap_or_default()
        .trim_end_matches('/');
    if owner.is_empty() || owner.contains('/') || owner.contains(['?', '#', ':']) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a GitHub profile URL such as https://github.com/username",
        ));
    }
    Ok(owner)
}

fn marketplace_name(path: &Path) -> io::Result<String> {
    let config = std::fs::read_to_string(path.join(".aihub"))?;
    super::install::manifest_value(&config, "name")
        .ok()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "marketplace .aihub file must define a name before creating its GitHub repository",
            )
        })
}

fn validate_github_repo_name(name: &str) -> io::Result<()> {
    if name.len() > 100
        || name.is_empty()
        || !name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("'{name}' is not a valid GitHub repository name"),
        ));
    }
    Ok(())
}

pub fn register_source(source: &str) -> io::Result<marketplace::RegisteredMarketplace> {
    if is_git_url(source) {
        clone_marketplace(source, None)
    } else {
        marketplace::register(source)
    }
}

pub fn publish_package(
    marketplace_path: &Path,
    package_path: &Path,
    item_type: &str,
    item_name: &str,
) -> io::Result<Option<String>> {
    if !marketplace_path.join(".git").exists() || !is_repository(marketplace_path)? {
        return Ok(None);
    }

    let relative_package = package_path.strip_prefix(marketplace_path).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "published package is outside its marketplace",
        )
    })?;
    let pathspec = relative_package.to_string_lossy().replace('\\', "/");
    let head = git(marketplace_path, &["rev-parse", "--verify", "HEAD"])?;
    let first_commit = !head.status.success();
    let mut pathspecs = vec![pathspec.as_str()];
    if first_commit {
        pathspecs.insert(0, ".aihub");
    }
    let mut add_args = vec!["add", "--all", "--"];
    add_args.extend(pathspecs.iter().copied());
    let add = git(marketplace_path, &add_args)?;
    ensure_success(&add, "Could not stage the published package")?;

    let commit_message = format!("Publish {item_type} {item_name}");
    let commit = Command::new("git")
        .arg("-C")
        .arg(marketplace_path)
        .args(["commit", "--only", "-m"])
        .arg(&commit_message)
        .arg("--")
        .args(&pathspecs)
        .output()
        .map_err(git_unavailable)?;
    ensure_success(
        &commit,
        "The package was created, but Git could not commit it",
    )?;

    let remotes = git(marketplace_path, &["remote"])?;
    ensure_success(&remotes, "Could not inspect marketplace remotes")?;
    let remotes_output = output_text(&remotes);
    let remote_names = remotes_output
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>();
    if remote_names.is_empty() {
        return Ok(Some(format!(
            "Committed locally as '{commit_message}'. No remote is configured, so nothing was pushed."
        )));
    }

    let upstream = git(
        marketplace_path,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    )?;
    let push = if upstream.status.success() {
        git(marketplace_path, &["push"])?
    } else {
        let remote = if remote_names.contains(&"origin") {
            "origin"
        } else if remote_names.len() == 1 {
            remote_names[0]
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "the package was committed locally, but no upstream is configured and multiple remotes exist ({})",
                    remote_names.join(", ")
                ),
            ));
        };
        git(
            marketplace_path,
            &["push", "--set-upstream", remote, "HEAD"],
        )?
    };
    ensure_success(
        &push,
        "The package was committed locally, but pushing to the remote failed; retry with 'aihub mkt push'",
    )?;
    let output = output_text(&push);
    Ok(Some(if output.is_empty() {
        format!("Committed and pushed '{commit_message}'.")
    } else {
        format!("Committed '{commit_message}'.\n{output}")
    }))
}

pub fn sync(path: &Path) -> io::Result<String> {
    ensure_repository(path)?;
    let output = git(path, &["pull", "--ff-only"])?;
    ensure_success(&output, "Could not update marketplace")?;
    let text = output_text(&output);
    Ok(if text.is_empty() {
        "Marketplace is up to date.".to_owned()
    } else {
        text
    })
}

pub fn push(path: &Path) -> io::Result<String> {
    ensure_repository(path)?;
    let remotes = git(path, &["remote"])?;
    ensure_success(&remotes, "Could not inspect marketplace remotes")?;
    let remotes_output = output_text(&remotes);
    let remote_names = remotes_output
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>();
    if remote_names.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "this marketplace has no remote; connect one with 'aihub mkt init <name> --remote <url>' or register its repository",
        ));
    }

    let upstream = git(
        path,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    )?;
    let push = if upstream.status.success() {
        git(path, &["push"])?
    } else {
        let remote = if remote_names.contains(&"origin") {
            "origin"
        } else if remote_names.len() == 1 {
            remote_names[0]
        } else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "no upstream is configured and multiple remotes exist ({}); configure a Git upstream before pushing",
                    remote_names.join(", ")
                ),
            ));
        };
        git(path, &["push", "--set-upstream", remote, "HEAD"])?
    };
    ensure_success(
        &push,
        "Could not push marketplace commits; check the remote and try 'aihub mkt push' again",
    )?;
    let output = output_text(&push);
    Ok(if output.is_empty() {
        "Marketplace commits pushed successfully.".to_owned()
    } else {
        output
    })
}

pub fn update_before_discover(path: &Path) -> io::Result<()> {
    if !path.join(".git").exists() {
        return Ok(());
    }
    if !is_repository(path)? {
        return Ok(());
    }
    let upstream = git(
        path,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    )?;
    if !upstream.status.success() {
        println!("No Git upstream is configured; using the local marketplace copy.");
        return Ok(());
    }
    println!("Checking for marketplace updates...");
    println!("{}", sync(path)?);
    Ok(())
}

fn validate_folder_name(name: &str) -> io::Result<&str> {
    let mut components = Path::new(name).components();
    if !matches!(components.next(), Some(Component::Normal(_)))
        || components.next().is_some()
        || name == "."
        || name == ".."
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "checkout folder must be a single folder name",
        ));
    }
    Ok(name)
}

fn repository_folder_name(url: &str) -> io::Result<String> {
    let trimmed = url.trim_end_matches('/').trim_end_matches(".git");
    let name = trimmed.rsplit(['/', ':']).next().unwrap_or_default();
    validate_folder_name(name)?;
    Ok(name.to_owned())
}

fn is_repository(path: &Path) -> io::Result<bool> {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .map_err(git_unavailable)?;
    Ok(output.status.success() && output_text(&output).trim() == "true")
}

fn ensure_repository(path: &Path) -> io::Result<()> {
    if is_repository(path)? {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "marketplace '{}' has no repository metadata available for this operation",
                path.display()
            ),
        ))
    }
}

fn git(path: &Path, args: &[&str]) -> io::Result<Output> {
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .map_err(git_unavailable)
}

fn ensure_success(output: &Output, action: &str) -> io::Result<()> {
    if output.status.success() {
        Ok(())
    } else {
        let details = output_text(output);
        Err(io::Error::other(if details.is_empty() {
            action.to_owned()
        } else {
            format!("{action}: {details}")
        }))
    }
}

fn output_text(output: &Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    [stdout.trim(), stderr.trim()]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn git_unavailable(error: io::Error) -> io::Error {
    if error.kind() == io::ErrorKind::NotFound {
        io::Error::new(
            error.kind(),
            "Git is required for repository marketplaces but was not found on PATH",
        )
    } else {
        error
    }
}

fn gh_unavailable(error: io::Error) -> io::Error {
    if error.kind() == io::ErrorKind::NotFound {
        io::Error::new(
            error.kind(),
            "GitHub CLI (gh) is required to create a private GitHub repository; install it and sign in with 'gh auth login'",
        )
    } else {
        error
    }
}

fn is_git_url(value: &str) -> bool {
    value.starts_with("https://")
        || value.starts_with("http://")
        || value.starts_with("ssh://")
        || value.starts_with("git@")
        || value.starts_with("file://")
}
