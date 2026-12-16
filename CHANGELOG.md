# Changelog

## 1.0.0

First stable release.

### What it includes

- Publish, discover, validate, and install skills, agents, and hook bundles for Claude Code and Codex, plus Claude plugins.
- Local marketplaces, and marketplaces shared through Git, with automatic commit and push when publishing.
- Checks that reject unsafe paths, symbolic links, oversized packages, and files that look like credentials. Existing files are never overwritten.
- A per-user Windows installer.

### Changed since 0.1.0

- The Windows executable did not start on a PC without the Visual C++ runtime. The runtime is now built in.
- The Windows installer could not be built with the documented command or in the CI workflows.
- `aihub mkt discover --no-pull` failed unless a resource type was also given.
- Installing into a project that had no `.claude` folder yet failed with a system error.
- A marketplace cloned from Git failed validation, and could not receive some resource types, when any of its categories was empty.
- Changed the license from PolyForm Noncommercial to MIT.
- Updated `serde_json`, `rustix`, and `serde` to versions without known vulnerabilities.

### Known limits

- Codex plugins are not supported.
- Hooks must be reviewed and registered by hand.
- Installed resources cannot be updated or removed with AIHub.
- The Windows installer is not code-signed, so SmartScreen may show a warning.
