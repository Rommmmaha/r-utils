# r-utils

Personal Rust utilities for an Arch Linux desktop using Wayland, PipeWire, rofi, and a
portal-backed screenshot/stream flow. The workspace builds five small single-binary crates.

## Tools

| Binary | What it does |
| --- | --- |
| `r_multitool` | Volume OSD, output-sink cycling, push-to-talk badge, speech-to-text, and mic mute. |
| `r_peek` | Mirrors a PipeWire screencast stream from xdg-desktop-portal with click-drag zoom. |
| `r_cliphist-rofi` | `cliphist` image-thumbnail cache helper for rofi's clipboard mode. |
| `r_env` | Loads secrets from `~/.config/r/secrets.json` into shell exports or a child process. |
| `r_netstatus` | Foreground TCP reachability monitor printing status and interval durations. |

### `r_multitool`

- `r_multitool vol <amount>` — show/update the volume pill. Accepted forms include
  `2%+`, `2%-`, `+2%`, `-2%`, `2%`, `0.5`, `toggle`, and `mute`. The first tick starts an
  on-demand daemon on `$XDG_RUNTIME_DIR/r_vol.sock` that exits about 1.1 s after the last
  command. It targets the physical default sink when set, otherwise every physical sink.
- `r_multitool cycle` — unlink the virtual sink `X1` from the current physical sink, link the
  next one, and play the embedded notification sound.
- `r_multitool ptt` — push-to-talk badge that meters the mic while `pw-record` runs (60 s cap).
- `r_multitool stt` — record the same way, then send the WAV to Groq Whisper
  (`whisper-large-v3`) and print the transcript to stdout. Reads `GROQ_API_KEY` from the
  environment, falling back to `~/.config/r/secrets.json` (the same file as `r_env`).
- `r_multitool mute` — signal a live `ptt`/`stt` session to stop (`SIGUSR1`) and set the
  default source volume to `0.0`.

`ptt` and `stt` set the default mic volume to `0.4` while recording and restore `0.0` when
they stop. Release keybinds normally send `SIGUSR1` by invoking `r_multitool mute`; the
recorders also stop when the default source leaves `0.4` or after 60 s. `SIGINT`/`SIGTERM`
abort a session without transcribing.

### `r_peek`

Left-click starts a portal screencast selection. Left-drag crops to a region; Space resets
the crop, `S` selects Stretch mode, `F` selects Fit mode, and Esc stops the stream and clears
the frame. Needs xdg-desktop-portal with the ScreenCast interface and PipeWire.

### `r_cliphist-rofi`

Use as a rofi modi, for example
`rofi -modi clipboard:r_cliphist-rofi -show clipboard -show-icons`. With no arguments it
lists `cliphist` entries with decoded image thumbnails cached under
`$XDG_CACHE_HOME/cliphist/img`; with an argument it decodes that line through `cliphist`
and copies it with `wl-copy`. Needs `cliphist` and `wl-copy`.

### `r_env`

Secrets live in `~/.config/r/secrets.json` as a JSON object of string values.

```sh
eval "$(r_env GROQ_API_KEY)"                # prints export statements
r_env GROQ_API_KEY -- r_multitool stt       # execs a command with the variable set
```

Key names must be valid shell identifiers (`[A-Za-z_][A-Za-z0-9_]*`). Single quotes in values
are escaped for safe shell use.

### `r_netstatus`

`r_netstatus [host:port]` probes the target with a 2 s TCP connect timeout (default
`1.1.1.1:53`) and prints a timestamped online/offline line plus the previous interval's
duration on each state change.

## Build and test

Requires Rust 1.88+ (2024 edition and let-chains) and development headers for Wayland,
xkbcommon, and PipeWire (in CI: `libxkbcommon-dev`, `libwayland-dev`,
`libpipewire-0.3-dev`). `install.sh` and the CI packaging step need `jq`.

```sh
cargo build --release --workspace --locked
cargo test --workspace --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Runtime tools used by individual binaries: `wpctl`, `pw-link`, `pw-dump`, `pw-record`,
`pw-play`, `timeout` (for `r_multitool`); `cliphist`, `wl-copy` (for `r_cliphist-rofi`); a
running xdg-desktop-portal/PipeWire session (for `r_peek`).

## Install

- Local: `./install.sh` builds the release workspace and atomically installs the binaries
  into `$HOME/.local/bin` (override with `DEST_DIR=...`).
- Nightly: pushes to `master` first run the `verify` job (`fmt`, `clippy`, `test`) and then
  build `linux.tar.gz` and publish it to the GitHub release tagged `nightly` (asset
  `linux.tar.gz`, binaries at archive root). The release is updated in place with
  `gh release upload --clobber`, preserving the asset URL and layout used by the chezmoi
  script `run_before_02-install-utilities.bash`, which downloads that asset with ETag
  caching and extracts it into `~/.local/bin`.
