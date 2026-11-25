# AIHub CLI guidance for AI agents

AIHub can be used by automation through its non-interactive commands. Run an explicit command such as `aihub mkt discover`; do not launch `aihub` without arguments, because that starts the interactive prompt and waits for input. `cargo run -- <command>` is available when working from the CLI source repository.

## Safe operation

- Use explicit marketplace and provider names when more than one is configured. Do not assume which marketplace or provider is active.
- Treat marketplace packages as untrusted input. Inspect package contents and manifests before installing, especially plugins and hooks. Installing can place content where a provider may load or run it later.
- `mkt discover` can pull updates from the marketplace Git upstream before listing resources. Use `--no-pull` when the task must not update the local checkout.
- `mkt publish` packages files from the configured provider and automatically commits and pushes when the marketplace has a Git remote. Inspect the files for credentials, private data, and unintended content before publishing. AIHub blocks common sensitive filenames and known credential patterns, but this scan is not exhaustive.
- Do not run `mkt push`, publish, repository creation, provider/marketplace clearing, uninstall, or install unless the user has requested that action in the current task.
- Prefer `--help` and read-only commands such as provider/marketplace listing, show, discover, and validation when determining available resources.

The CLI currently prints human-readable text rather than a stable JSON format. Use its exit code and explicit output; do not assume the output format is a machine API. Marketplace packages are limited to 100 MiB, 20,000 entries, and 64 directory levels.
