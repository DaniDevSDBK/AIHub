# AIHub v1 release gate

Status on 2026-12-16 for version 1.0.0: every check that can run on the development PC passes. The [open items](#open-items) must be closed before tagging `v1.0.0`.

## Automated gates

Run locally on Windows 11 with Rust 1.99.1, against the 1.0.0 sources:

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Pass |
| `cargo clippy --all-targets --all-features --locked -- -D warnings` | Pass |
| `cargo test --locked` | 17 tests pass |
| `cargo audit --deny warnings` | Pass: no vulnerabilities, no warnings |

CI repeats these on Windows and Linux, checks the minimum Rust version (1.88), and builds, installs, and removes the Windows installer. A tag must match the version in `Cargo.toml`.

## Manual acceptance

The marketplace checks used the release executable with temporary `APPDATA`, `LOCALAPPDATA`, provider, and marketplace folders. Windows Sandbox, without network access, served as the clean Windows profile.

### Installation

| Check | Result |
| --- | --- |
| `cargo install --path . --locked` into a temporary root | Pass: `aihub 1.0.0` |
| Build the setup with NSIS 3.13 from the documented command | Pass, after fixing the script's relative paths |
| Silent install on a clean Windows, default folder and a folder with spaces | Pass: files, user PATH entry, and uninstall entry created |
| Run the installed `aihub --version` on a clean Windows | Pass, after linking the C runtime statically. Before that, it failed with `0xC0000135` (missing `VCRUNTIME140.dll`) |
| README and guide first run on a clean Windows | Pass: configure, init, publish, validate, discover, install |
| Silent uninstall | Pass: executable, PATH entry, and registry entry removed |
| `aihub self uninstall` | Pass: opens the uninstaller |

### Marketplaces

| Check | Result |
| --- | --- |
| Publish and install a skill, an agent, a hook, and a Claude plugin; publish a Codex agent | Pass |
| Install a Claude skill for Codex | Pass |
| Install into a project without a `.claude` folder | Pass, after a fix |
| Publish to a local bare Git remote | Pass: commit and push reach the remote |
| Failed push, then `mkt push` | Pass: the commit is kept, the error names the retry command, and the retry delivers it |
| Second user registers the repository by URL and validates it | Pass, after a fix for empty categories |
| `discover --no-pull`, then `discover` | Pass, after a fix: the first shows the old copy, the second pulls the new package |

### Safety

| Check | Result |
| --- | --- |
| Publish over an existing package; install over an existing resource | Both refused; the original content is unchanged |
| Publish a skill containing `.env`, `server.pem`, `credentials.json`, a `ghp_` token, an `sk-ant-` token, or a private key | All refused; no package folder is left behind |
| Publish a skill containing `.env.example` | Allowed, as intended |
| Install with `install_path` set to `../../fuera`, `C:/fuera`, a UNC path, or another skill's folder | All refused |
| Item names containing `..` | Refused |
| Install through a directory junction that points outside the provider | Refused; nothing is written to the target |
| Install a package that contains `.env` | Refused |

### Licenses

The 34 third-party crates in the Windows executable are used under MIT or BSL-1.0. Their notices are in `THIRD_PARTY_LICENSES.txt`, which the installer includes. Regenerate that file when dependencies change.

## Accepted limits

Codex plugins are out of scope, hooks require manual registration, and there is no `update` command. The installer is not code-signed. These limits appear in the README and the changelog.

## Open items

- Choose the project's license before making the repository public.
- Confirm that CI passes after the push. This covers Linux, Rust 1.88, and the corrected installer jobs, none of which ran locally.
- Creating a private GitHub repository from AIHub (`mkt init <name> <GitHub-profile-url>`) was not exercised: it needs GitHub CLI and would create a real repository.

## Release procedure

1. Push the release commits and wait for CI to pass.
2. Tag the commit `v1.0.0` and push the tag. Confirm that the release workflow passes.
3. Create the GitHub release by hand with the notes from `CHANGELOG.md`, and attach the installer and its SHA-256 checksum. The workflow tests the installer but does not publish it.
