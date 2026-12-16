# AIHub

A small command-line tool, written in Rust, for sharing AI coding resources: skills, agents, plugins, and hooks for Claude Code and Codex.

**The problem:** these resources live as loose files in each person's `.claude` or `.codex` folder, so sharing them means copying folders by hand and hoping nobody overwrites a file or includes a secret. AIHub packages them into a *marketplace*, a plain folder that can also be a Git repository, and installs them in the right place for each tool.

[Resumen en español](#resumen-en-español) · [Full guide](docs/GUIDE.md) · [Release notes](CHANGELOG.md)

## Example

Package a Claude skill and install it for Codex:

```console
> aihub mkt init team-market
Created and selected marketplace 'team-market' at C:\demo\team-market

> aihub mkt publish skill hello --provider claude
Package created at: C:\demo\team-market\skills\hello

> aihub mkt discover --provider codex
Marketplace resources for provider 'codex':
  [available] skill hello v0.1.0 (published from claude)
    Install: aihub install skill hello --provider codex

> aihub mkt install skill hello --provider codex
Installed at: C:\demo\.codex\skills\hello
```

It refuses to publish files that look like credentials, and it never overwrites an existing package or installed resource:

```console
> aihub mkt publish skill deploy --provider claude
Could not publish item: sensitive-looking file 'C:\demo\.claude\skills\deploy\.env' must be removed before publishing

> aihub mkt install skill hello --provider codex
Could not install item: the install destination already exists: 'C:\demo\.codex\skills\hello'
```

The output above is from version 1.0.0, without the banner and with paths shortened.

## What it does

- **Packages and installs** skills, agents, and hook bundles for Claude Code and Codex, plus Claude plugins. Skills can move from one tool to the other.
- **Shares through Git.** If the marketplace has a remote, publishing commits and pushes the package, and `discover` pulls updates first. If a push fails, `aihub mkt push` retries it.
- **Checks packages before copying them.** It rejects paths that leave the provider folder, symbolic links, oversized packages, common sensitive filenames, and several known credential formats.
- **Works in scripts.** Every command can run without prompts and returns an exit code. Running `aihub` alone opens an interactive prompt.

## Install

**From source**, on any platform, with Rust 1.88 or newer:

```sh
git clone https://github.com/DaniDevSDBK/aihub.git
cd aihub
cargo install --path . --locked
```

**On Windows**, you can instead download the setup executable from [Releases](https://github.com/DaniDevSDBK/aihub/releases). It installs for the current user and needs no administrator rights. It is not code-signed, so Windows SmartScreen may show a warning.

Then tell AIHub where your tools keep their files. The folders must already exist:

```powershell
aihub provider set claude "$env:USERPROFILE\.claude"
aihub provider set codex "$env:USERPROFILE\.codex"
```

The [guide](docs/GUIDE.md) covers a complete first run, private GitHub marketplaces, every command, and troubleshooting.

## Limits

- Codex plugins are not supported.
- Agents, hooks, and plugins install only into the tool they were published from. Only skills can cross over.
- Hooks are copied but never activated. You review them and register them yourself.
- There is no command to update or remove an installed resource, or to publish a new version over an old one.
- The credential check catches common cases. It is not a full secret scanner.
- Plugins and hooks can run code, so review a package before installing it.
- The Windows installer is tested on Windows 11. Automated tests also run on Linux; macOS is untested.

## Development

```sh
cargo test --locked
cargo clippy --all-targets --all-features -- -D warnings
cargo audit --deny warnings
```

The code has few dependencies: `serde_json`, `toml`, and `rustyline`. Git operations call the installed `git`. [V1_READINESS.md](V1_READINESS.md) records what was checked by hand before version 1.0.0.

## Resumen en español

AIHub es una herramienta de línea de comandos, escrita en Rust, para compartir recursos de asistentes de programación: *skills*, agentes, *plugins* y *hooks* de Claude Code y Codex.

**Qué problema resuelve:** esos recursos son archivos sueltos en la carpeta `.claude` o `.codex` de cada persona, y compartirlos obliga a copiar carpetas a mano, con el riesgo de sobrescribir algo o de incluir una clave. AIHub los empaqueta en un *marketplace*, que es una carpeta normal y puede ser también un repositorio Git, y los instala donde corresponde en cada herramienta.

- Publica, busca, valida e instala paquetes. Una *skill* de Claude se puede instalar en Codex.
- Si el marketplace tiene un remoto de Git, al publicar hace el commit y el push.
- Nunca sobrescribe lo que ya existe, y rechaza rutas peligrosas, enlaces simbólicos y archivos que parezcan contener credenciales.

**Límites:** no admite plugins de Codex, no activa los hooks (hay que revisarlos y registrarlos a mano), no actualiza ni desinstala recursos, y la detección de credenciales no es exhaustiva. El instalador de Windows no está firmado.

## License

AIHub is source-available under the [PolyForm Noncommercial License 1.0.0](LICENSE), which does not allow commercial use. Third-party components keep their own licenses, listed in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
