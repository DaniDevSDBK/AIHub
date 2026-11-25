# AIHub

AIHub is an early-stage command-line tool for packaging AI resources in a marketplace and installing compatible packages into a configured provider directory. It is currently a local-first tool: your marketplace files stay on your computer unless you connect the marketplace to a remote repository.

> **Pre-release (0.1.x): this is not AIHub v1 yet.** Command names and package formats may change. Claude plugins can be published and installed as user-scope plugins from the configured Claude `skills` directory. Codex plugin packaging and installation are not supported yet. Hook packages copy their files into the provider directory; review and register their configuration yourself before the provider activates them.

AIHub is source-available under the PolyForm Noncommercial License. It allows noncommercial use, but the standard license does not grant commercial use. See [LICENSE](LICENSE) for the terms. Commercial licensing can be requested from the project owner through GitHub. This license applies to AIHub's original code; dependencies retain their own licenses.

## What works today

| Provider | Publish | Discover and install |
| --- | --- | --- |
| Claude | Skills, agents, plugins, and hook bundles | Skills, agents, plugins, and hook bundles |
| Codex | Skills, agents, and hook bundles | Skills, agents, and hook bundles |

Claude agents are Markdown files under `.claude/agents`; AIHub uses the `name` in frontmatter when available. Codex agents are TOML files directly under `.codex/agents`, and AIHub uses each filename without `.toml` as its name. Agents can only be installed back into the provider format they were published from.

A hook bundle is a directory under `<provider-root>/hooks/<name>` containing a `hooks.json` file and any scripts or supporting files it needs. The JSON file must have a top-level `hooks` object. Claude hook entries are registered in `.claude/settings.json`; Codex hook entries are registered in `.codex/hooks.json`. AIHub copies the bundle but does not merge or activate hooks automatically. Review the commands and scripts before registering them because providers may run hooks during normal use.

A Claude plugin is a directory under `<provider-root>/skills/<name>` containing `.claude-plugin/plugin.json` and any plugin components such as `skills`, `agents`, `hooks`, or `.mcp.json`. The manifest's `name` must match the directory name. AIHub packages and installs the whole directory into Claude's user skills directory, where Claude Code loads it in a new session. Plugin files can define executable hooks and MCP servers, so review them before installation. Codex plugin mapping is not implemented yet.

From the marketplace root, publish and install a Claude plugin with:

```powershell
aihub mkt publish plugin my-plugin --provider claude
aihub mkt discover plugin --provider claude
aihub mkt install plugin my-plugin --provider claude
```

For example, a Claude hook named `format-on-edit` can be packaged from `.claude/hooks/format-on-edit/`, with `hooks.json` and its script in that directory:

```text
.claude/
  hooks/
    format-on-edit/
      hooks.json
      format.py
```

From a marketplace root, publish and install it with:

```text
aihub mkt publish hook format-on-edit --provider claude
aihub mkt discover hook --provider claude
aihub mkt install hook format-on-edit --provider claude
```

Then review the installed `hooks.json`, update any script paths to the installed files, and merge its event entries into `.claude/settings.json`. For Codex, merge the event entries into `.codex/hooks.json` instead. AIHub does not overwrite either settings file.

## Install

### Get the source

From the project's GitHub page, choose **Code → Download ZIP**, extract the archive, and open a terminal in the extracted `aihub` directory (the one containing `Cargo.toml`). You can also clone the repository using the clone URL shown by GitHub. Tagged GitHub releases include a Windows setup executable and a SHA-256 checksum.

### Install from source

AIHub requires Rust 1.88 or newer. Install Rust with [rustup](https://rustup.rs/), open a terminal in the AIHub source directory (the folder containing `Cargo.toml`), and run:

```powershell
cargo install --path . --locked
aihub --version
```

Cargo installs the executable in its `bin` directory. On Windows this is usually `%USERPROFILE%\.cargo\bin`; on macOS and Linux it is usually `$HOME/.cargo/bin`. Add that directory to your `PATH` if the `aihub` command is not found, then open a new terminal.

To run from the source directory without installing:

```powershell
cargo run -- --help
cargo run
```

The second command starts interactive mode. Type `help` to see the commands; in interactive mode, omit the `aihub` prefix. For example, type `provider list` at the `aihub>` prompt.

### Windows setup installer

If you have an AIHub setup executable, run it and keep **Add AIHub to your user PATH** selected if you want to run `aihub` from any terminal. The installer adds an entry to Windows Apps & Features and installs an uninstaller. `aihub self uninstall` starts that uninstaller. Uninstalling leaves provider settings and marketplace files in place.

This source checkout contains the NSIS installer definition. To build one yourself, install [NSIS](https://nsis.sourceforge.io/Download), then run these commands from the directory containing `Cargo.toml` (replace `0.1.0` with the version in `Cargo.toml`):

```powershell
cargo build --release
New-Item -ItemType Directory -Force dist | Out-Null
makensis /DAPP_VERSION=0.1.0 installer\windows\aihub.nsi
```

The setup executable is written to `dist\aihub-setup-0.1.0.exe`. The installer currently targets Windows. Source installation with Cargo also works on other platforms supported by Rust; the Windows uninstaller command is only available for NSIS installs.

To publish a release, update the version in `Cargo.toml` and `Cargo.lock`, commit the change, then push a matching tag such as `v0.2.0`. GitHub Actions checks the tag against the package version, builds the Windows installer, calculates its SHA-256 checksum, and attaches both files to a GitHub release.

## Quick start

This example configures Claude and Codex, creates a sample Claude skill, creates a local marketplace, publishes the skill, and installs it for Codex. Use PowerShell on Windows.

First, make sure the provider directories exist and configure them:

```powershell
New-Item -ItemType Directory -Force `
  "$env:USERPROFILE\.claude\skills", `
  "$env:USERPROFILE\.claude\agents", `
  "$env:USERPROFILE\.codex\skills" | Out-Null

aihub provider set claude "$env:USERPROFILE\.claude"
aihub provider set codex "$env:USERPROFILE\.codex"
aihub provider list
```

`provider set` saves the path for your Windows user and makes that provider active. The last provider configured above (Codex) becomes active. Use `--provider` to select a provider for one command without changing the active one.

Create a sample skill in Claude's skills folder:

```powershell
New-Item -ItemType Directory -Force "$env:USERPROFILE\.claude\skills\hello-aihub" | Out-Null
@'
# Hello AIHub

This skill was packaged and installed with AIHub.
'@ | Set-Content "$env:USERPROFILE\.claude\skills\hello-aihub\SKILL.md"
```

Create a marketplace, publish the skill, inspect the package, and install it for Codex:

```powershell
aihub mkt init hello-marketplace --path "$env:USERPROFILE\AIHub"
Set-Location "$env:USERPROFILE\AIHub\hello-marketplace"
aihub mkt publish skill hello-aihub --provider claude
aihub mkt validate
aihub mkt discover --provider codex
aihub mkt install skill hello-aihub --provider codex
```

The skill is copied into the marketplace under `skills/hello-aihub`. The installed copy goes to `.codex/skills/hello-aihub`. Publishing and installing copy files; the original skill remains in place.

On macOS or Linux, create and configure the provider folders like this, then follow the same marketplace commands using `$HOME/AIHub` as the parent path:

```sh
mkdir -p "$HOME/.claude/skills" "$HOME/.claude/agents" "$HOME/.codex/skills"
aihub provider set claude "$HOME/.claude"
aihub provider set codex "$HOME/.codex"
aihub provider list
```

For example, create and enter the marketplace with:

```sh
aihub mkt init hello-marketplace --path "$HOME/AIHub"
cd "$HOME/AIHub/hello-marketplace"
```

## Work with marketplaces

### Create a local marketplace

Create a marketplace folder named after the first argument under the chosen parent directory:

```powershell
aihub mkt init hello-marketplace --path "$env:USERPROFILE\AIHub"
```

AIHub creates `.aihub`, `agents`, `plugins`, `skills`, and `hooks` inside the new folder, registers it for your user, and selects it as preferred. Omit `--path` to create it in the current directory. To create the default `marketplace` folder:

```powershell
aihub mkt init marketplace
```

Run marketplace commands from its root, or use its registered name from another directory. To select a different registered marketplace, use `aihub mkt use <name>`.

Add `--repo` to initialize a local Git repository. AIHub commits packages locally when you publish; without a remote, nothing is uploaded. If you already have a Git repository URL, `--remote <repository-clone-url>` connects it but does not upload the initial marketplace. The first successful `mkt publish` pushes the package and any other committed marketplace files. To create a new private GitHub repository and push the initial marketplace, use the profile-URL flow in the next section instead.

### Publish a private marketplace to GitHub

Git must be installed for repository operations. To create a private GitHub repository named after the marketplace, install [GitHub CLI](https://cli.github.com/) and sign in once:

```powershell
gh auth login
```

For a new marketplace in the current directory, give `init` a name and your GitHub profile URL:

```powershell
aihub mkt init hello-marketplace https://github.com/your-account
```

AIHub creates the local marketplace, creates a **private** repository on GitHub, and pushes the initial marketplace. For an existing registered local marketplace, use:

```powershell
aihub mkt register hello-marketplace https://github.com/your-account
```

AIHub uses your authenticated GitHub CLI account. Repository names come from the marketplace's `name` in `.aihub`. If a repository with that name already exists, GitHub will reject the creation.

After the remote is connected, `mkt publish` commits and pushes each package. `mkt discover` pulls remote updates before listing resources; add `--no-pull` to inspect only the local copy. Git authentication uses the credentials configured on your computer.

If a commit succeeds locally but the push fails, retry the already committed changes with:

```powershell
aihub mkt push
```

Pass a registered marketplace name to push a different one: `aihub mkt push team-market`.

### Register a marketplace that already exists

Register a local marketplace folder:

```powershell
aihub mkt register "$env:USERPROFILE\AIHub\hello-marketplace"
```

Or clone an existing Git repository into AIHub's per-user data directory and register it:

```powershell
aihub mkt register https://github.com/owner/marketplace.git
```

The URL form expects a repository clone URL, not a GitHub profile URL. Private repositories require working Git credentials. Use `aihub mkt list` to see registered marketplaces and `aihub mkt show <name>` to inspect one.

## Providers and local data

Provider paths are stored per user, not in the marketplace:

| Platform | Provider configuration |
| --- | --- |
| Windows | `%APPDATA%\aihub\providers.json` |
| macOS/Linux | `$XDG_CONFIG_HOME/aihub/providers.json`, or `~/.config/aihub/providers.json` when `XDG_CONFIG_HOME` is unset |

Marketplace registrations are stored in `marketplaces.json` in the same AIHub configuration directory. Remote marketplace checkouts are stored under the user's AIHub data directory (`%LOCALAPPDATA%\aihub\marketplaces` on Windows, or `$XDG_DATA_HOME/aihub/marketplaces` on macOS/Linux; when `XDG_DATA_HOME` is unset, the default is `~/.local/share/aihub/marketplaces`).

`mkt clear` unregisters all marketplaces and clears the preferred marketplace but keeps marketplace files. `provider clear` clears all provider paths and the active provider; `provider clear claude` clears only Claude. These commands do not delete provider files or installed resources.

## Commands

Commands are grouped by what they manage. Interactive mode accepts the same syntax without the `aihub` prefix. Older flat command names remain available as aliases.

```text
aihub                         Start interactive mode
aihub help                    Show quick start and command groups

aihub mkt init <name> [--path <parent-path>] [--repo] [--remote <url>]
aihub mkt list
aihub mkt show [name]
aihub mkt register <path-or-repository-url>
aihub mkt register <name> <GitHub-profile-url>  Create a private repository
aihub mkt use <name>
aihub mkt clear                Unregister all marketplaces; keep their files
aihub mkt validate [path]
aihub mkt push [marketplace]   Push committed changes to its remote
aihub mkt publish [marketplace] <skill|agent|plugin|hook> <name> [--provider <name>]
aihub mkt discover [marketplace] [type] [--provider <name>] [--no-pull]
aihub mkt install [marketplace] <skill|agent|plugin|hook> <name> [--provider <name>]

aihub provider set <claude|codex> <path>
aihub provider list
aihub provider show [name]    List resources available to publish
aihub provider use <name>
aihub provider clear [name]

aihub self version
aihub self uninstall          Windows installer only
```

The usual flow is: configure a provider once, initialize or select a marketplace, then publish, discover, and install. If you run those marketplace commands from a folder containing `.aihub`, AIHub uses that marketplace automatically. Otherwise it uses the preferred marketplace. To target a different registered marketplace for one operation, put its name after the action, such as `aihub mkt install my-market skill hello-aihub`. Use `--provider <name>` only when you want to override the active provider for one command. Quote paths that contain spaces.

Supported discovery type filters are `agent`, `skill`, `plugin`, and `hook`. Claude and Codex have mappings for skills, agents, and hook bundles; Claude plugins are installed into the configured Claude skills directory. Hooks are copied as files and require review and manual registration in provider settings.

Packages are limited to 100 MiB, 20,000 entries, and 64 directory levels. AIHub blocks common sensitive filenames and several known credential patterns; this is a safety check, not a complete secret scanner. Review resources before publishing or installing them.

### Short forms and compatibility

Grouped commands accept these short forms: `aihub mkt i`, `aihub mkt ls`, `aihub mkt pub`, `aihub mkt d`, `aihub mkt ins`, and `aihub provider ls`. Existing flat forms such as `mkt-publish`, `discover`, `install`, `provider-list`, and `set-provider` continue to work for compatibility.

## Troubleshooting

- **`aihub` is not recognized:** open a new terminal after installation, or add Cargo's `bin` directory to `PATH` when installed from source.
- **Provider path not found:** `provider set` requires an existing directory. Create the provider directory first, then configure it.
- **Marketplace not found:** run `aihub mkt list`, use `aihub mkt use <name>`, or run the command from the marketplace root containing `.aihub`.
- **GitHub repository creation fails:** check that Git and GitHub CLI are installed, run `gh auth status`, and make sure the repository name is not already taken.
- **Publish cannot find a resource:** use `aihub provider show` to see publishable resources for the active provider. Claude agents use their frontmatter name when present; Codex agents use the `.toml` filename. Hook bundles need a valid `hooks.json` file.

## Current limitations

- Codex plugin publishing and installation are not implemented.
- Hook event registration is manual; AIHub does not edit provider settings or automatically enable hook code.
- `uninstall` only works for installations created with the Windows setup installer.
- There is no automatic `update` command yet. Install a newer setup build or update a source installation manually when a new version is released.
