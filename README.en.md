# ollama-watchtower

[日本語](README.md) | **English**

![ollama-watchtower: a llama keeping watch from a tower with binoculars](assets/banner.png)

**Is that model really on your GPU?** ollama-watchtower is a free tray monitor that shows each Ollama model's VRAM and RAM use, its generation speed, and your CPU, GPU and memory. Its mascot is Larry, a llama on watch. Written in Rust with GPUI. Unofficial project, not affiliated with Ollama.

**[Website](https://equinox79.github.io/ollama-watchtower/en/)** · **[Download](https://github.com/equinox79/ollama-watchtower/releases/latest)** · **[Releases](https://github.com/equinox79/ollama-watchtower/releases)**

## Screens

| Detail | Mini |
|---|---|
| <img src="docs/img/en/detail.png" width="360" alt="Detail mode"> | <img src="docs/img/en/compact.png" width="300" alt="Mini mode"> |

## Supported systems

| OS | GPU readings | Tested |
|---|---|---|
| Windows (x64) | NVIDIA only | Windows 11 with an NVIDIA GPU |
| macOS (Apple Silicon) | Built-in GPU | Build and unit tests only |
| Linux (x64) | NVIDIA, AMD | Build and unit tests only |

- A running [Ollama](https://ollama.com/download) is required.
- On Windows with an AMD or Intel GPU, GPU usage, temperature and total VRAM are not shown. CPU, system memory and loaded models are.

## Install and run

Download the file for your OS from the [latest release](https://github.com/equinox79/ollama-watchtower/releases/latest), extract it and run the executable (on macOS, open the dmg instead).

| OS | File | Executable |
|---|---|---|
| Windows | `ollama-watchtower-<version>-windows-x64.zip` | `ollama-watchtower.exe` |
| macOS | `ollama-watchtower-<version>-macos-arm64.dmg` | `ollama-watchtower.app` (open the dmg and drag it to Applications first) |
| Linux | `ollama-watchtower-<version>-linux-x64.tar.gz` | `ollama-watchtower` |

The macOS `ollama-watchtower-<version>-macos-arm64.tar.gz` is for in-app updates. Use the dmg to install by hand.

A window opens in a corner of the screen and the app stays in the tray (the menu bar on macOS). On Windows the icon may be hidden under `^` on the taskbar.

The executables are not code-signed, so your OS may warn you the first time.

- **Windows:** on "Windows protected your PC", choose "More info", then "Run anyway".
- **macOS:** see [Opening on macOS](#opening-on-macos).
- **Linux:** needs runtime libraries such as GTK 3, libayatana-appindicator3 and libxdo (not tested on a real machine).

### Opening on macOS

The app is neither signed nor notarized, so macOS blocks it the first time. Do not choose "Move to Trash".

1. Click "Done".
2. Open System Settings, then Privacy & Security, and click "Open Anyway" near the bottom.

"Open" from the right-click menu no longer works (macOS 15 and later).

Or drag `ollama-watchtower.app` to Applications and run these in Terminal. The first removes the mark macOS puts on downloaded files.

```bash
xattr -dr com.apple.quarantine /Applications/ollama-watchtower.app
```

```bash
open /Applications/ollama-watchtower.app
```

The `.app` itself was tested on an Apple Silicon Mac. These two ways of opening it were not.

`SHA256SUMS.txt` in the same release lets you check that your file matches the published one.

## Usage

- **Open and close:** click the tray icon, or choose "Show / Hide" from its menu (on Linux, clicks often do not work, so use the menu). The window closes when you switch to another one; "Pin" keeps it open, and is remembered.
- **Quit:** "Quit" in the tray menu.
- **Loading:** while a model is being loaded into memory, its name and the elapsed time are shown. There is no percentage, as none is available (Ollama on the same PC only).
- **Unload a model:** "Unload" removes a model from memory. The downloaded files stay. A model that is generating is unloaded after it finishes. This also affects models other apps are using.
- **Modes:** "Detail", "Mini" and "Larry" (in Mini mode, Larry is the picture button).
- **Bar colors:** purple is VRAM, cyan is RAM (Ollama's share in the system memory bar), gray is everything else. "Total" on a model is VRAM plus RAM.
- **Light and dark:** switch with ☀ / ☾. Until you do, it follows the OS setting.
- **Start at login:** toggle it in the tray menu. It records where the executable is now, so toggle it again if you move the file.
- **Window position:** drag the header. "Reset position" in the tray menu puts it back. On Linux Wayland, apps cannot set window positions.

- **Updates:** when a newer version exists, a "Get v<version>" button appears in the header. It downloads the file, checks it against `SHA256SUMS.txt`, replaces the executable (the whole `.app` on macOS) and restarts. It fails if the folder is not writable. The check catches damaged downloads, not tampering with the release: the app is unsigned. (Since v0.1.3. Not tested on real macOS or Linux; Intel Macs are not covered.)

### Language

The app is in Japanese on a Japanese system and in English otherwise. To choose, start it with `--lang=en` or `--lang=ja`, or set the `OLLAMA_WATCHTOWER_LANG` environment variable to `en` or `ja`.

### Larry mode

Larry shows the current state as a picture. When several apply, the upper row wins.

![Larry mode](docs/img/en/larry-mode.png)

| Picture | State | When |
|:---:|---|---|
| <img src="docs/img/larry/offline.png" width="110" alt=""> | Can't reach Ollama | Ollama does not answer |
| <img src="docs/img/larry/hot.png" width="110" alt=""> | Hot | GPU at 80°C or more, or CPU at 90°C or more |
| <img src="docs/img/larry/memory.png" width="110" alt=""> | Memory almost full | VRAM at 95% or more, or RAM at 90% or more |
| <img src="docs/img/larry/loading.png" width="110" alt=""> | Loading | A runner process is loading a model (progress is unknown) |
| <img src="docs/img/larry/generating.png" width="110" alt=""> | Generating | A model is working |
| <img src="docs/img/larry/pulling.png" width="110" alt=""> | Pulling | A file is being written to the model folder (same machine only; appears a few seconds late) |
| <img src="docs/img/larry/unloading.png" width="110" alt=""> | Unloaded | For a few seconds after a model leaves the list |
| <img src="docs/img/larry/watching.png" width="110" alt=""> | Watching | A model is loaded and idle |
| <img src="docs/img/larry/idle.png" width="110" alt=""> | Resting | No model is loaded |

### Command-line options

| Option | Effect |
|---|---|
| (none) | Open the window and stay in the tray |
| `--hidden` | Stay in the tray without opening (used by start at login) |
| `--pinned` | Open pinned |
| `--lang=en`, `--lang=ja` | Choose the language |

### Server address and settings file

The server is taken from `OLLAMA_HOST` (default `127.0.0.1:11434`). Even if you point it at another machine, **CPU, GPU and system memory are those of the PC running this app**.

The last mode, theme, pin and window position are saved in `settings.json`.

| OS | Location |
|---|---|
| Windows | `%APPDATA%\ollama-watchtower\settings.json` |
| macOS | `~/Library/Application Support/ollama-watchtower/settings.json` |
| Linux | `$XDG_CONFIG_HOME/ollama-watchtower/settings.json` (or `~/.config/ollama-watchtower/settings.json`) |

### Uninstall

1. In the tray menu, turn off "Start at login", then "Quit".
2. Delete the extracted files.
3. Delete the `ollama-watchtower` folder listed above.

## Network

The app connects only to the Ollama server you specify and to GitHub, for checking and downloading updates. It checks at startup and once a day, sending only the app name and version (GitHub also sees your IP address). Turn off "Check for updates" in the tray menu to stop it. It also listens on `127.0.0.1:47611`, inside your PC only, to prevent running twice.

## Where the values come from

| Value | Source |
|---|---|
| Loaded models, ctx, time until unload | Ollama `/api/ps` |
| VRAM / RAM per model (measured) | The `llama-server` process. VRAM comes from performance counters on Windows and NVML on Linux. If it cannot be measured, the `/api/ps` value is shown ("Reported by Ollama"), which can be lower than actual use |
| Generating / idle, tok/s | `/slots` of each model's `llama-server` (same machine only) |
| CPU, system memory, Ollama's memory | `sysinfo` |
| GPU, VRAM, temperature, power | NVML; sysfs for AMD on Linux; `ioreg` on macOS |

`/slots` is not part of Ollama's public API, so an Ollama update may break it; models then show as "Loaded". CPU temperature is often unavailable on Windows.

## Development

Install [rustup](https://rustup.rs). The Rust version is picked from `rust-toolchain.toml`. On Linux, you also need the packages listed under `Linux packages` in [build.yml](.github/workflows/build.yml).

```powershell
git clone https://github.com/equinox79/ollama-watchtower.git
```

```powershell
cd ollama-watchtower
```

```powershell
cargo run --release
```

Run the tests with:

```powershell
cargo test --release --locked
```

## License

[MIT](LICENSE). Release archives also include `THIRD-PARTY-LICENSES.txt` with the licenses of the dependencies.
