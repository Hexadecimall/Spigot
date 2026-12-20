# Spigot

Spigot manages Wine runtimes, bottles, apps and Steam games from a Rust CLI and a GPUI desktop app. Multiple bottles can share one Wine installation. On launch Spigot discovers existing installations. It only downloads a runtime when you ask.

## Install the preview

- **Apple Silicon macOS** — extract the archive and open Spigot.app. The app is ad hoc signed and has no Apple notarization. The CLI is inside the bundle under Contents/MacOS. For x86-64 Wine builds, Rosetta may be required.
- **x86-64 Linux** — extract the archive and put its bin directory on PATH. The desktop entry expects spigot-ui on PATH. The package targets Ubuntu 24.04 with Vulkan, Fontconfig, Wayland or X11 and xkbcommon.
- Keep both executables in the same directory. Check the archive against SHA256SUMS before extracting. Supply curl, tar, a SHA-256 utility and an appropriate Wine runtime. No Wine binaries, Windows software, fonts or games are included.

## First run

Run `spigot gui` or open the desktop app. Use Runtimes to register an existing installation or download one. In the terminal, start with these read-only checks.

```sh
spigot --help
spigot doctor
spigot runtime list
spigot runtime install
spigot bottle list
spigot apps
```

To create a new prefix with the default runtime and open its configuration, run the following commands.

```sh
spigot bottle create Games --template clean
spigot bottle tool Games winecfg
spigot run ./Setup.exe --bottle Games
```

Only launch executables you trust. See [Security](SECURITY.md) for details.

## Desktop and terminal

| Desktop | CLI examples |
| --- | --- |
| Apps & Games | `spigot apps --search steam`, `spigot apps pin Steam`, `spigot apps --pinned` |
| Run | `spigot run Steam --bottle Games -- -silent` |
| Bottles | `spigot bottle info Games`, `spigot bottle clone Games Testing`, `spigot bottle restart Games` |
| Bottle settings | `spigot bottle set Games --dpi 192 --dark on`, `spigot bottle overrides Games` |
| Runtime selection | `spigot runtime use winecx`, `spigot bottle set Games --runtime winecx` |
| Settings | `spigot settings list`, `spigot settings set apps-layout list` |
| Launch presets | `spigot preset set steam -cef-force-gpu`, `spigot preset remove steam` |
| Diagnostics | `spigot logs`, `spigot logs 1`, `spigot diagnose ./crash.log` |
| Desktop session | `spigot running`, `spigot stop 'Steam (Games)'`, `spigot console --errors` |

Use Cmd/Ctrl+K to search, Cmd/Ctrl+J for the console, and Cmd/Ctrl+R to refresh after CLI changes. In dialogs, Tab moves between fields and Enter submits. Use the exact task label printed by `running`. Desktop controls address the first open GUI session. Standalone CLI launches stream output to the terminal. Wine launchers can exit before their child games.

Data lives in `~/.spigot`. Config, runtime files, bottle files, logs and caches are separate. Pinning uses the app name across bottles. Size estimates scan up to 25,000 entries and can include shared bytes. Window persistence and background preferences are stored but full window restoration and background lifetime handling are unfinished.

## Build

Use a current stable Rust toolchain (edition 2024), Xcode command line tools on macOS, or the Linux development packages listed in [the build workflow](.github/workflows/linux.yml).

```sh
cargo build --locked --release
cargo test --workspace --locked --release
target/release/spigot gui
```

For packaging, remap local paths as in the workflow and run `python3 scripts/package.py`. This preview is independent of upstream Wine projects and game storefronts. Compatibility varies by runtime and title.
