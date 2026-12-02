# cs16-macos-rust — Counter-Strike 1.6, native on macOS

The command itself keeps the short name `cs16-native`.

**You need your own copy of Counter-Strike's game files** — this repo and its
releases contain no Valve data (see [Game data](#game-data)). The launcher is
MIT; the engine and client it installs are GPL projects, credited below.

The native macOS (Apple Silicon) version of the CS 1.6 lobby setup in
`../cs16-browser`. Instead of running the game as WebAssembly in a browser tab,
the real engine runs as a native arm64 app — no browser, no Rosetta, no Wine —
with much better performance, raw mouse input and native fullscreen.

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
| `cs16-native dmg` | Package a double-clickable **CS 1.6.app** into `dist/CS16.dmg` |

`setup` downloads the pinned, checksum-verified engine release (~21 MB, no
Valve data in it), unpacks it into `engine/` and links in the game data from
`../game` (unpacking `../cs16-browser/gamefiles.zip` first if needed). After
that, launching is instant. `setup --source` compiles the same pinned engine
and client versions from source instead (installs cmake/sdl3/freetype/libpng
via Homebrew; takes a few minutes).

## Plays together with the browser version

Lobbies are the **same Docker dedicated servers** (`cs16-server:arm64`, UDP
`27100+slot`, same labels, same `../game` data mount) the browser version uses,
so:

- a lobby opened here shows up on the browser lobby page, and vice versa;
- native and browser players fight on the same server;
- friends on your Wi-Fi who have this folder join with
  `cs16-native join <your-ip>:<port>`, everyone else uses the browser link.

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

`cs16-native dmg` builds `dist/CS16.dmg` (~21 MB): a double-clickable
**CS 1.6.app** for any Apple Silicon Mac (macOS 15+) — no Homebrew, Docker or
this repo needed. It contains the engine and CS16Client only, **no Valve
files**, so it's safe to publish: on first launch it imports `valve/` +
`cstrike/` once from the player's own copy of Counter-Strike (a Steam install
is found automatically — Counter-Strike downloads in Steam even though Steam
can't run it — or any Half-Life folder copied from a PC, Mac or USB stick).

It opens at the main menu; join a lobby from the F1 console with
`connect <host-ip>:<port>`, or launch connected directly:

```sh
open -a "CS 1.6" --args +connect <host-ip>:<port>
```

Settings, imported data and downloaded maps live in
`~/Library/Application Support/CS16`. The app is ad-hoc signed, so on first
open macOS may require **System Settings → Privacy & Security → Open Anyway**.

`cs16-native dmg --with-game-data` instead bakes your game data in
(`dist/CS16-with-game-data.dmg`, ~300 MB, zero first-run steps) — that one
contains your own Valve files, so share it privately, never publish it.

Either way the app is just the player side; hosting lobbies needs this repo
and Docker.

## Game data

The tooling expects your own Counter-Strike files (`valve/` + `cstrike/`) in
`../game` next to this folder, or a `gamefiles.zip` of them in
`../cs16-browser` — they are never part of this repo or its releases.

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
