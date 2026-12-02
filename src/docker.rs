// Lobby management: each lobby is a native ARM64 CS 1.6 dedicated server in Docker.
// Uses the exact same image, labels, ports and game-data mount as the browser
// version, so lobbies made by either version show up in both.
use crate::util::*;
use std::{thread, time::Duration};

pub const IMAGE: &str = "cs16-server:arm64";
pub const UDP_BASE: u16 = 27100; // lobby n's game server listens on UDP 27100+n
pub const MAX_LOBBIES: u32 = 10;

pub const MAPS: &[&str] = &[
    "de_dust2", "de_dust", "de_inferno", "de_nuke", "de_train", "de_aztec", "de_cbble",
    "de_vertigo", "de_prodigy", "de_chateau", "de_storm", "de_piranesi", "de_survivor",
    "de_tuscan", "de_torn", "de_airstrip", "cs_assault", "cs_office", "cs_italy",
    "cs_militia", "cs_estate", "cs_havana", "cs_siege", "cs_backalley", "cs_747", "as_oilrig",
];

#[derive(Debug)]
pub struct Lobby {
    pub id: String,
    pub name: String,
    pub map: String,
    pub maxplayers: u32,
    pub running: bool,
    pub status: String,
    pub slot: u32,
}

impl Lobby {
    pub fn port(&self) -> u16 {
        UDP_BASE + self.slot as u16
    }
}

pub fn ensure_docker() -> Result<()> {
    if run("docker", &["info"]).is_ok() {
        return Ok(());
    }
    say("Starting Docker...");
    let _ = run("open", &["-a", "Docker"]).or_else(|_| run("orb", &["start"])).or_else(|_| run("open", &["-a", "OrbStack"]));
    for _ in 0..90 {
        if run("docker", &["info"]).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_secs(2));
    }
    Err("Docker did not start. Open Docker Desktop (or OrbStack) and run this again.".into())
}

pub fn ensure_image() -> Result<()> {
    if run("docker", &["image", "inspect", IMAGE]).is_ok() {
        return Ok(());
    }
    let tar = browser_dir().join("cs16-server-arm64.tar");
    if !tar.exists() {
        return Err(format!("Server image {IMAGE} not loaded and {} not found.", tar.display()));
    }
    say("Loading the game server image (one time)...");
    run("docker", &["load", "-i", tar.to_str().unwrap()])?;
    Ok(())
}

fn label<'a>(labels: &'a str, key: &str) -> &'a str {
    labels
        .split(',')
        .find_map(|kv| kv.strip_prefix(&format!("{key}=")))
        .unwrap_or("")
}

// Lobby names are stored percent-encoded in the container label (same as the
// browser version); only letters, digits, space, _ and - ever get encoded in.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

pub fn list_lobbies() -> Result<Vec<Lobby>> {
    let out = run(
        "docker",
        &["ps", "-a", "--filter", "label=cs.lobby=1", "--format", "{{.Names}}\t{{.State}}\t{{.Status}}\t{{.Labels}}"],
    )?;
    let mut lobbies = Vec::new();
    for line in out.lines().filter(|l| !l.is_empty()) {
        let mut parts = line.splitn(4, '\t');
        let (id, state, status, labels) = (
            parts.next().unwrap_or(""),
            parts.next().unwrap_or(""),
            parts.next().unwrap_or(""),
            parts.next().unwrap_or(""),
        );
        lobbies.push(Lobby {
            id: id.to_string(),
            name: percent_decode(label(labels, "cs.name")),
            map: label(labels, "cs.map").to_string(),
            maxplayers: label(labels, "cs.maxplayers").parse().unwrap_or(0),
            running: state == "running",
            status: status.to_string(),
            slot: label(labels, "cs.slot").parse().unwrap_or(0),
        });
    }
    lobbies.sort_by_key(|l| l.slot);
    Ok(lobbies)
}

pub fn create_lobby(name: &str, map: &str, maxplayers: u32) -> Result<Lobby> {
    let name: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '_' || *c == '-')
        .take(32)
        .collect();
    let name = if name.trim().is_empty() { "Lobby".to_string() } else { name.trim().to_string() };
    if !MAPS.contains(&map) {
        return Err(format!("Unknown map `{map}`. Maps: {}", MAPS.join(", ")));
    }
    let maxplayers = maxplayers.clamp(2, 32);
    let used: Vec<u32> = list_lobbies()?.iter().map(|l| l.slot).collect();
    let slot = (1..).find(|s| !used.contains(s)).unwrap();
    if slot > MAX_LOBBIES {
        return Err(format!("At most {MAX_LOBBIES} lobbies at a time"));
    }
    let game = game_dir();
    let cfg = write_lobby_cfg(slot, &name)?;
    say(&format!("Opening lobby {slot}: \"{name}\" on {map} ({maxplayers} players)..."));
    run(
        "docker",
        &[
            "run", "-d",
            "--name", &format!("cslobby-{slot}"),
            "--platform", "linux/arm64",
            "--pull", "never",
            "--restart", "unless-stopped",
            "--log-opt", "max-size=5m", "--log-opt", "max-file=2",
            "--label", "cs.lobby=1",
            "--label", &format!("cs.slot={slot}"),
            "--label", &format!("cs.name={}", percent_encode(&name)),
            "--label", &format!("cs.map={map}"),
            "--label", &format!("cs.maxplayers={maxplayers}"),
            "-p", &format!("{}:27015/udp", UDP_BASE + slot as u16),
            "-v", &format!("{}:/gamedata:ro", game.display()),
            // server.cfg is exec'd on every map start, so it's the only place
            // settings stick; mount ours over the image's to name the server
            // after the lobby (the image's own cfg calls every lobby
            // "CS 1.6 Lobby") while keeping its tuned rates.
            "-v", &format!("{}:/xash/cstrike/server.cfg:ro", cfg.display()),
            IMAGE, "+maxplayers", &maxplayers.to_string(), "+map", map,
        ],
    )?;
    Ok(Lobby {
        id: format!("cslobby-{slot}"),
        name,
        map: map.to_string(),
        maxplayers,
        running: true,
        status: "starting".into(),
        slot,
    })
}

/// The per-lobby server.cfg, mounted over the image's own. Same tuned values
/// as the image ships (100-tick rates, lag compensation), plus the lobby's
/// name as the hostname shown in server browsers.
fn write_lobby_cfg(slot: u32, name: &str) -> Result<std::path::PathBuf> {
    let dir = root().join("lobbycfg");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("lobby-{slot}.cfg"));
    std::fs::write(
        &path,
        format!(
            r#"// Written by cs16-native for lobby {slot}; mounted over /xash/cstrike/server.cfg.
// Tuned for smooth play on a home network and over the internet.
hostname "{name}"
sv_lan 0
sys_ticrate 100
fps_max 100
sv_maxrate 100000
sv_minrate 25000
sv_maxupdaterate 101
sv_minupdaterate 30
sv_unlag 1
sv_maxunlag 0.5
sv_unlagsamples 1
mp_friendlyfire 0
mp_autoteambalance 1
mp_limitteams 2
mp_timelimit 30
mp_freezetime 3
mp_roundtime 3
mp_buytime 0.5
sv_allowupload 0
sv_allowdownload 0
"#
        ),
    )
    .map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn close_lobby(slot: u32) -> Result<()> {
    run("docker", &["rm", "-f", &format!("cslobby-{slot}")])?;
    Ok(())
}

/// Stop every CS container (ours and the browser version's).
pub fn stop_all() -> Result<()> {
    let mut ids: Vec<String> = Vec::new();
    for filter in [
        "label=cs.lobby=1",
        &format!("ancestor={IMAGE}"),
        "ancestor=cs16-web-server:local",
        "ancestor=ghcr.io/balintsoos/cs16-web-server:latest",
    ] {
        if let Ok(out) = run("docker", &["ps", "-aq", "--filter", filter]) {
            ids.extend(out.lines().map(|s| s.to_string()));
        }
    }
    ids.sort();
    ids.dedup();
    if !ids.is_empty() {
        say(&format!("Stopping {} CS container(s)...", ids.len()));
        let mut args = vec!["rm", "-f"];
        args.extend(ids.iter().map(|s| s.as_str()));
        run("docker", &args)?;
    }
    Ok(())
}
