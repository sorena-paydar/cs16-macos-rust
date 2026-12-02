// cs16-native: Counter-Strike 1.6 running natively on this Mac (no browser).
//
// The game engine is Xash3D FWGS + CS16Client, built once for Apple Silicon by
// `setup`. Lobbies are the same Docker dedicated servers the browser version
// uses, so both versions can play together on the same server.
mod dmg;
mod docker;
mod launch;
mod setup;
mod util;

use docker::UDP_BASE;
use std::time::Duration;
use util::*;

const HELP: &str = "\
cs16-native — Counter-Strike 1.6, native on this Mac

USAGE
  cs16-native                 Play: open (or join) the main lobby and launch the game
  cs16-native play [slot]     Launch into lobby <slot> (default: first running lobby)
  cs16-native join <host[:port]>  Connect to any CS 1.6 server (e.g. a friend's Mac)
  cs16-native menu            Launch to the main menu, no server
  cs16-native lobbies         List lobbies (shared with the browser version)
  cs16-native create [name] [map] [players]   Open a new lobby (default de_dust2, 16)
  cs16-native close <slot>    Close one lobby
  cs16-native stop            Stop all CS servers/containers
  cs16-native setup           Install the native engine (runs automatically when needed)
  cs16-native setup --source  Build the engine from the pinned sources instead
  cs16-native dmg             Package CS 1.6.app into dist/CS16.dmg with the game
                              data baked in — zero first-run steps; contains your
                              game files: share privately, never publish it
  cs16-native dmg --public    Engine-only dist/CS16-public.dmg, no Valve data,
                              publishable; first launch imports the player's own files

Friends on the same Wi-Fi join with:  cs16-native join <your-ip>:<lobby-port>
(or in the browser version's lobby page, since lobbies are shared).";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let rest = if args.is_empty() { &[] } else { &args[1..] };
    let result = match cmd {
        "" => cmd_play(None),
        "play" => cmd_play(rest.first().map(|s| s.as_str())),
        "join" => cmd_join(rest),
        "menu" => setup::ensure_engine().and_then(|_| launch::menu(rest)),
        "lobbies" => cmd_lobbies(),
        "create" => cmd_create(rest),
        "close" => cmd_close(rest),
        "stop" => docker::ensure_docker().and_then(|_| docker::stop_all()),
        "setup" => setup::setup(rest.first().map(String::as_str) == Some("--source")),
        "dmg" => dmg::make_dmg(rest.first().map(String::as_str) != Some("--public")),
        "help" | "-h" | "--help" => {
            println!("{HELP}");
            Ok(())
        }
        other => Err(format!("Unknown command `{other}`.\n\n{HELP}")),
    };
    if let Err(e) = result {
        eprintln!("\x1b[31mError:\x1b[0m {e}");
        std::process::exit(1);
    }
}

/// Default flow: make sure the engine and a lobby exist, then play in it.
fn cmd_play(slot: Option<&str>) -> Result<()> {
    setup::ensure_engine()?;
    docker::ensure_docker()?;
    docker::ensure_image()?;
    let lobbies = docker::list_lobbies()?;
    let lobby = match slot {
        Some(s) => {
            let n: u32 = s.parse().map_err(|_| format!("`{s}` is not a lobby number"))?;
            lobbies
                .into_iter()
                .find(|l| l.slot == n && l.running)
                .ok_or(format!("No running lobby {n}. See `cs16-native lobbies`."))?
        }
        None => match lobbies.into_iter().find(|l| l.running) {
            Some(l) => l,
            None => docker::create_lobby("Main lobby", "de_dust2", 16)?,
        },
    };
    let port = lobby.port();
    say(&format!("Lobby {}: \"{}\" on {} (UDP port {port})", lobby.slot, lobby.name, lobby.map));
    print_share_info(port);
    if !launch::wait_for_server(port, Duration::from_secs(45)) {
        return Err(format!(
            "The lobby server never answered on UDP {port}. Check it with: docker logs {}",
            lobby.id
        ));
    }
    launch::play(&format!("127.0.0.1:{port}"), &[])
}

fn cmd_join(rest: &[String]) -> Result<()> {
    let addr = rest.first().ok_or("Usage: cs16-native join <host[:port]>")?;
    let addr = if addr.contains(':') {
        addr.clone()
    } else {
        format!("{addr}:{}", UDP_BASE + 1)
    };
    setup::ensure_engine()?;
    launch::play(&addr, &rest[1..])
}

fn cmd_lobbies() -> Result<()> {
    docker::ensure_docker()?;
    let lobbies = docker::list_lobbies()?;
    if lobbies.is_empty() {
        println!("No lobbies. Open one with: cs16-native create");
        return Ok(());
    }
    println!("{:<5} {:<24} {:<14} {:<8} {:<9} STATUS", "SLOT", "NAME", "MAP", "PLAYERS", "UDP");
    for l in &lobbies {
        println!(
            "{:<5} {:<24} {:<14} {:<8} {:<9} {}",
            l.slot,
            l.name,
            l.map,
            l.maxplayers,
            l.port(),
            if l.running { l.status.as_str() } else { "stopped" }
        );
    }
    let ip = lan_ip();
    println!("\nPlay here:            cs16-native play <slot>");
    println!("Friends on this Wi-Fi: cs16-native join {ip}:<udp>   (or the browser lobby page)");
    Ok(())
}

fn cmd_create(rest: &[String]) -> Result<()> {
    docker::ensure_docker()?;
    docker::ensure_image()?;
    let name = rest.first().map(String::as_str).unwrap_or("Lobby");
    let map = rest.get(1).map(String::as_str).unwrap_or("de_dust2");
    let players: u32 = rest.get(2).and_then(|s| s.parse().ok()).unwrap_or(16);
    let lobby = docker::create_lobby(name, map, players)?;
    say(&format!("Lobby {} is starting on UDP port {}.", lobby.slot, lobby.port()));
    print_share_info(lobby.port());
    println!("Play in it with: cs16-native play {}", lobby.slot);
    Ok(())
}

fn cmd_close(rest: &[String]) -> Result<()> {
    let slot: u32 = rest
        .first()
        .and_then(|s| s.parse().ok())
        .ok_or("Usage: cs16-native close <slot>")?;
    docker::ensure_docker()?;
    docker::close_lobby(slot)?;
    say(&format!("Lobby {slot} closed."));
    Ok(())
}

fn print_share_info(port: u16) {
    let ip = lan_ip();
    if ip != "127.0.0.1" {
        println!("Friends on this Wi-Fi join with: cs16-native join {ip}:{port}");
        println!("(or `connect {ip}:{port}` in any CS 1.6 console, or the browser lobby page)");
    }
}
