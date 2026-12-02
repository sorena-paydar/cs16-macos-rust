# cs16-macos-rust — Counter-Strike 1.6, native on macOS

Counter-Strike 1.6 running natively on Apple Silicon — no Rosetta, no Wine —
with a Rust launcher (the `cs16-native` command) that installs the engine,
hosts multiplayer lobbies as Docker dedicated servers, and starts the game.
Just playing? Grab **CS16.dmg** from
[Releases](../../releases) — no repo, Homebrew or Docker needed.

This repo is **private**: its DMG and releases carry the owner's own game
data for personal use. The publishable, Valve-data-free build is
`cs16-native dmg --public` (see [Game data](#game-data)). The launcher is
MIT; the engine and client it installs are GPL projects, credited below.

Built from:

- **[Xash3D FWGS](https://github.com/FWGS/xash3d-fwgs)** — the engine (GoldSrc-compatible, native arm64)
- **[CS16Client](https://github.com/Velaron/cs16-client)** — the reverse-engineered Counter-Strike game code
- A Rust launcher (this crate) that builds the engine once, manages lobbies and starts the game

The build recipe (pinned engine/client versions, macOS quirks like the
`filesystem_stdio` link) follows the proven
[7tg/cs16-macos-arm64](https://github.com/7tg/cs16-macos-arm64) setup.

## Use

```sh
cargo build --release
./target/release/cs16-native            # open (or join) the main lobby and play
```

| Command | What it does |
|---|---|
| `cs16-native` | Ensure engine + lobby exist, launch the game into it |
| `cs16-native play [slot]` | Launch into lobby *slot* |
| `cs16-native join <host[:port]>` | Connect to any CS 1.6 server (a friend's Mac) |
| `cs16-native menu` | Launch to the main menu, no server |
| `cs16-native lobbies` | List lobbies |
| `cs16-native create [name] [map] [players]` | Open a new lobby |
| `cs16-native close <slot>` | Close one lobby |
| `cs16-native stop` | Stop all CS servers/containers |
| `cs16-native setup` | Install the native engine (runs automatically when needed) |
| `cs16-native setup --source` | Build the engine from the pinned sources instead |
| `cs16-native dmg` | Package a double-clickable **CS 1.6.app** into `dist/CS16.dmg`, game data baked in — private sharing only |
| `cs16-native dmg --public` | Engine-only `dist/CS16-public.dmg`, no Valve data — publishable |

`setup` downloads the pinned, checksum-verified engine release (~21 MB, no
Valve data in it), unpacks it into `engine/` and links in your game data from
`../game` (see [Game data](#game-data)). After that, launching is instant.
`setup --source` compiles the same pinned engine and client versions from
source instead (installs cmake/sdl3/freetype/libpng via Homebrew; takes a few
minutes).

## Multiplayer

Each lobby is a native ARM64 dedicated server in Docker (image
`cs16-server:arm64`, UDP port `27100+slot`), with lag compensation and
100-tick rates preconfigured. Friends join over plain UDP:
`cs16-native join <your-ip>:<port>` if they have this repo, the F1 console
(`connect <ip>:<port>`) or `open -a "CS 1.6" --args +connect <ip>:<port>` if
they installed the DMG.

The lobbies also interoperate with a companion project of ours that serves the
same servers to **web browsers** (the game as WebAssembly behind a lobby page,
for friends without a Mac): both use the same container labels, ports and
`../game` mount, so lobbies made by either show up in both and native and
browser players fight on the same server.

## Layout

```
src/        the Rust launcher
vendor/     the downloaded engine release (and sources, with --source) (gitignored)
engine/     built arm64 engine + game libs, with symlinks into ../game (gitignored)
userdata/   everything the game writes: config.cfg, screenshots (gitignored)
../game/    valve/ + cstrike/ game data, shared with the Docker servers
```

In-game defaults live in `userdata/cstrike/userconfig.cfg` (console on **F1**,
static crosshair, 100-tick rates) — edit freely, it runs on every launch.

## DMG install (no repo needed to play)

`cs16-native dmg` builds `dist/CS16.dmg` (~300 MB): a double-clickable
**CS 1.6.app** for any Apple Silicon Mac (macOS 15+) — no Homebrew, Docker or
this repo needed, and zero first-run steps: the game data is baked in. That
means it contains your own Valve files — share it privately, never publish it.

It opens at the main menu; join a lobby from the F1 console with
`connect <host-ip>:<port>`, or launch connected directly:

```sh
open -a "CS 1.6" --args +connect <host-ip>:<port>
```

Settings, imported data and downloaded maps live in
`~/Library/Application Support/CS16`. The app is ad-hoc signed, so on first
open macOS may require **System Settings → Privacy & Security → Open Anyway**.

`cs16-native dmg --public` instead builds an engine-only
`dist/CS16-public.dmg` (~21 MB) with **no Valve files** — safe to publish: on
first launch it imports `valve/` + `cstrike/` once from the player's own copy
of Counter-Strike (a Steam install is found automatically — Counter-Strike
downloads in Steam even though Steam can't run it — or any Half-Life folder
copied from a PC, Mac or USB stick).

Either way the app is just the player side; hosting lobbies needs this repo
and Docker.

## Game data

The tooling expects your own Counter-Strike files in `../game` next to this
folder — the `valve/` and `cstrike/` directories from any Counter-Strike
install (Steam on this Mac, or copied from a PC). They are never committed to
this repo; the default DMG bakes them in (which is why the repo stays
private), while the `--public` DMG ships none and asks for them itself on
first launch.

## Performance

Everything is tuned for 100-tick play out of the box:

- **Server** — each lobby gets its own `server.cfg` (written to `lobbycfg/`,
  mounted over the image's): the lobby's real name in server browsers, and the
  image's proven settings — `sv_maxrate 100000`, `sv_maxupdaterate 101`, lag
  compensation (`sv_unlag 1`), `sys_ticrate 100`. Edit the template in
  `src/docker.rs` to change server behavior for new lobbies.
- **Client** — `userdata/cstrike/userconfig.cfg` runs every launch:
  `rate 100000`, `cl_updaterate 101`, `cl_cmdrate 100`, `ex_interp 0.01`,
  `gl_vsync 0`, `fps_max 200`. The engine caps at 200 fps; add
  `fps_override 1` there to go higher. If you prefer no tearing over minimum
  latency, set `gl_vsync 1`.
- The dedicated servers are native ARM64 (no emulation) and idle at well under
  1% CPU; the client engine is a native arm64 build, no Rosetta involved.
