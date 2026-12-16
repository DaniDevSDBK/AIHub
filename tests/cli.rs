use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

fn aihub() -> Command {
    Command::new(env!("CARGO_BIN_EXE_aihub"))
}

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "aihub-cli-test-{}-{}",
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

fn run_aihub(arguments: &[&str], current_dir: &Path, data_root: &Path) -> Output {
    let mut command = aihub();
    command.args(arguments).current_dir(current_dir);
    #[cfg(windows)]
    command
        .env("APPDATA", data_root.join("config"))
        .env("LOCALAPPDATA", data_root.join("local-data"));
    #[cfg(not(windows))]
    command
        .env("XDG_CONFIG_HOME", data_root.join("config"))
        .env("XDG_DATA_HOME", data_root.join("local-data"));
    command.output().expect("run AIHub command")
}

#[test]
fn help_is_non_interactive_and_lists_the_command_groups() {
    let output = aihub().arg("--help").output().expect("run help");
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(output.status.success());
    assert!(stdout.contains("Usage: aihub <group> <command> [options]"));
    assert!(stdout.contains("Marketplace:"));
    assert!(stdout.contains("Provider:"));
}

#[test]
fn version_is_printed_without_starting_the_interactive_prompt() {
    let output = aihub().arg("--version").output().expect("run version");
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(output.status.success());
    assert_eq!(
        stdout.trim(),
        format!("aihub {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn incomplete_publish_returns_a_usage_error_instead_of_waiting_for_input() {
    let output = aihub()
        .args(["mkt", "publish"])
        .output()
        .expect("run incomplete publish");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success());
    assert!(stderr.contains("Usage: aihub mkt publish"));
}

#[test]
fn local_publish_discover_and_install_flow_works_across_providers() {
    let temp = TestDirectory::new();
    let provider_root = temp.0.join("claude");
    let codex_root = temp.0.join("codex");
    let marketplace_parent = temp.0.join("marketplaces");
    let marketplace = marketplace_parent.join("team-market");
    fs::create_dir_all(provider_root.join("skills/hello")).expect("create Claude skill");
    fs::create_dir_all(&codex_root).expect("create Codex provider");
    fs::create_dir_all(&marketplace_parent).expect("create marketplace parent");
    fs::write(
        provider_root.join("skills/hello/SKILL.md"),
        "# Hello from Claude\n",
    )
    .expect("write source skill");

    let init = run_aihub(
        &[
            "mkt",
            "init",
            "team-market",
            "--path",
            marketplace_parent.to_str().expect("UTF-8 test path"),
        ],
        &temp.0,
        &temp.0,
    );
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );

    for (provider, path) in [("claude", &provider_root), ("codex", &codex_root)] {
        let output = run_aihub(
            &[
                "provider",
                "set",
                provider,
                path.to_str().expect("UTF-8 provider path"),
            ],
            &temp.0,
            &temp.0,
        );
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let publish = run_aihub(
        &["mkt", "publish", "skill", "hello", "--provider", "claude"],
        &marketplace,
        &temp.0,
    );
    assert!(
        publish.status.success(),
        "{}",
        String::from_utf8_lossy(&publish.stderr)
    );

    let discover = run_aihub(
        &["mkt", "discover", "--provider", "codex", "--no-pull"],
        &marketplace,
        &temp.0,
    );
    assert!(
        discover.status.success(),
        "{}",
        String::from_utf8_lossy(&discover.stderr)
    );
    assert!(String::from_utf8_lossy(&discover.stdout).contains("[available] skill hello"));

    let install = run_aihub(
        &["mkt", "install", "skill", "hello", "--provider", "codex"],
        &marketplace,
        &temp.0,
    );
    assert!(
        install.status.success(),
        "{}",
        String::from_utf8_lossy(&install.stderr)
    );
    assert_eq!(
        fs::read_to_string(codex_root.join("skills/hello/SKILL.md")).expect("read installed skill"),
        "# Hello from Claude\n"
    );

    let discover_installed = run_aihub(
        &["mkt", "discover", "--provider", "codex", "--no-pull"],
        &marketplace,
        &temp.0,
    );
    assert!(discover_installed.status.success());
    assert!(
        String::from_utf8_lossy(&discover_installed.stdout).contains("[installed] skill hello")
    );
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn set_claude(provider_root: &Path, temp: &TestDirectory) {
    let path = provider_root.to_str().expect("UTF-8 provider path");
    assert_success(&run_aihub(
        &["provider", "set", "claude", path],
        &temp.0,
        &temp.0,
    ));
}

fn create_hello_skill(provider_root: &Path) {
    let skill = provider_root.join("skills/hello");
    fs::create_dir_all(&skill).expect("create source skill");
    fs::write(skill.join("SKILL.md"), "# Hello\n").expect("write source skill");
}

#[test]
fn no_pull_is_accepted_without_a_resource_type() {
    let temp = TestDirectory::new();
    let provider_root = temp.0.join("claude");
    create_hello_skill(&provider_root);
    assert_success(&run_aihub(&["mkt", "init", "market"], &temp.0, &temp.0));
    set_claude(&provider_root, &temp);

    for arguments in [
        &["mkt", "discover", "--no-pull"][..],
        &[
            "mkt",
            "discover",
            "market",
            "--no-pull",
            "--provider",
            "claude",
        ][..],
    ] {
        assert_success(&run_aihub(arguments, &temp.0, &temp.0));
    }
}

#[test]
fn install_creates_the_claude_directory_of_a_new_project() {
    let temp = TestDirectory::new();
    let source = temp.0.join("source");
    let project = temp.0.join("project");
    create_hello_skill(&source);
    fs::create_dir_all(&project).expect("create project");
    assert_success(&run_aihub(&["mkt", "init", "market"], &temp.0, &temp.0));
    set_claude(&source, &temp);
    assert_success(&run_aihub(
        &["mkt", "publish", "skill", "hello"],
        &temp.0,
        &temp.0,
    ));

    set_claude(&project, &temp);
    assert_success(&run_aihub(
        &["mkt", "install", "skill", "hello"],
        &temp.0,
        &temp.0,
    ));

    assert!(project.join(".claude/skills/hello/SKILL.md").is_file());
}

#[test]
fn marketplace_works_without_its_empty_category_directories() {
    let temp = TestDirectory::new();
    let provider_root = temp.0.join("claude");
    let marketplace = temp.0.join("market");
    create_hello_skill(&provider_root);
    assert_success(&run_aihub(&["mkt", "init", "market"], &temp.0, &temp.0));
    set_claude(&provider_root, &temp);
    for category in ["agents", "plugins", "skills", "hooks"] {
        fs::remove_dir(marketplace.join(category)).expect("remove empty category");
    }

    assert_success(&run_aihub(&["mkt", "validate"], &marketplace, &temp.0));
    let missing = run_aihub(&["mkt", "install", "hook", "nope"], &marketplace, &temp.0);
    assert!(String::from_utf8_lossy(&missing.stderr).contains("package 'nope' was not found"));
    assert_success(&run_aihub(
        &["mkt", "publish", "skill", "hello"],
        &marketplace,
        &temp.0,
    ));
    assert_success(&run_aihub(&["mkt", "validate"], &marketplace, &temp.0));
}
