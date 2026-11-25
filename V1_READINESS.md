# AIHub v1 release gate

AIHub remains a `0.1.x` pre-release until every required check below is complete. The release workflow must pass before it publishes a GitHub release.

## Automated gates

- CI formats, compiles, runs tests, and runs Clippy on Windows and Linux for pushes and pull requests.
- CI checks that the project builds and tests on its declared minimum Rust version (1.88).
- CI and the tagged release workflow run `cargo audit` against the locked dependency graph.
- A tagged release must match the version in `Cargo.toml`.
- Before publishing the release, Windows CI builds the NSIS installer, installs it silently into a clean runner profile, checks `aihub --version`, and silently uninstalls it.

## Manual acceptance before `v1.0.0`

- Follow the README from a clean Windows user profile and verify source installation and the setup installer.
- Exercise local and remote marketplace flows: initialize, register, publish, discover with and without `--no-pull`, validate, install, and retry a failed push.
- Verify that publish never overwrites an existing package or publishes sensitive test fixtures, and that install rejects unsafe paths and existing destinations.
- Review the provider/resource support table and explicitly accept its limits: Codex plugins are out of scope; hooks require manual provider registration; `update` is not implemented.
- Review the release diff, package contents, third-party license obligations, and release notes. Do not create a release tag until all applicable checks pass.

## Release procedure

1. Complete the manual acceptance above and record any known issues in the release notes.
2. Set the version in `Cargo.toml` to `1.0.0` and update `Cargo.lock` with `cargo check`.
3. Update README release/install instructions and prepare release notes.
4. Run `cargo fmt --all -- --check`, `cargo check --locked`, `cargo test --locked`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo audit --deny warnings`.
5. Merge the release commit, tag it `v1.0.0`, and confirm the release workflow passes its installer smoke test before the GitHub release is published.
