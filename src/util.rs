// Small helpers shared by every module: paths, running programs, errors.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub type Result<T> = std::result::Result<T, String>;

/// Project root: the folder holding this crate. Resolved from the running
/// executable (target/<profile>/cs16-native), so renaming or moving the
/// folder keeps working; the compile-time path is only a fallback.
pub fn root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(r) = exe.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
            if r.join("Cargo.toml").exists() {
                return r.to_path_buf();
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The browser version's folder, which holds gamefiles.zip and the server image.
pub fn browser_dir() -> PathBuf {
    root().parent().unwrap().join("cs16-browser")
}

/// The shared game data (valve/ + cstrike/), also mounted into the Docker servers.
pub fn game_dir() -> PathBuf {
    root().parent().unwrap().join("game")
}

pub fn engine_dir() -> PathBuf {
    root().join("engine")
}

pub fn userdata_dir() -> PathBuf {
    root().join("userdata")
}

pub fn vendor_dir() -> PathBuf {
    root().join("vendor")
}

pub fn say(msg: &str) {
    println!("\x1b[1m{msg}\x1b[0m");
}

/// PATH with Homebrew first, so git/cmake/pkg-config/docker are found
/// no matter how this binary was started.
pub fn path_env() -> String {
    format!(
        "/opt/homebrew/bin:/opt/homebrew/opt/pkgconf/bin:/Applications/Docker.app/Contents/Resources/bin:/usr/local/bin:{}",
        std::env::var("PATH").unwrap_or_default()
    )
}

fn describe(program: &str, args: &[&str]) -> String {
    format!("{program} {}", args.join(" "))
}

/// Run a program, capture its output; error carries stderr.
pub fn run(program: &str, args: &[&str]) -> Result<String> {
    run_in(program, args, None, &[])
}

/// Run a program in a directory with extra environment variables.
pub fn run_in(program: &str, args: &[&str], dir: Option<&Path>, env: &[(&str, &str)]) -> Result<String> {
    let mut cmd = Command::new(program);
    cmd.args(args).env("PATH", path_env());
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("could not start `{}`: {e}", describe(program, args)))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let err = err.trim();
        let tail: Vec<&str> = err.lines().rev().take(15).collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        return Err(format!("`{}` failed:\n{}", describe(program, args), tail.join("\n")));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Run a program with its output streaming to the terminal (for long builds).
pub fn run_live(program: &str, args: &[&str], dir: &Path, env: &[(&str, &str)]) -> Result<()> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .env("PATH", path_env())
        .current_dir(dir)
        .stdin(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let status = cmd
        .status()
        .map_err(|e| format!("could not start `{}`: {e}", describe(program, args)))?;
    if !status.success() {
        return Err(format!("`{}` failed (exit {status}) in {}", describe(program, args), dir.display()));
    }
    Ok(())
}

/// The Mac's address on the local network: a private IPv4 address on a
/// Wi-Fi or Ethernet interface, never a VPN tunnel. Mirrors the browser version.
pub fn lan_ip() -> String {
    for iface in ["en0", "en1", "en2"] {
        if let Ok(ip) = run("ipconfig", &["getifaddr", iface]) {
            if !ip.is_empty() {
                return ip;
            }
        }
    }
    "127.0.0.1".into()
}
