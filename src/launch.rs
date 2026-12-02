// Launch the native game, connected to a lobby on this Mac or any CS 1.6
// server address (a friend's Mac on the same network, for example).
use crate::util::*;
use std::net::UdpSocket;
use std::process::Command;
use std::time::{Duration, Instant};

/// Wait until the dedicated server answers on its UDP port (it needs a few
/// seconds after the container starts). A GoldSrc server replies to the A2S
/// info query; any reply means it's up.
pub fn wait_for_server(port: u16, timeout: Duration) -> bool {
    let query: &[u8] = b"\xff\xff\xff\xffTSource Engine Query\0";
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            let _ = sock.set_read_timeout(Some(Duration::from_millis(900)));
            if sock.send_to(query, ("127.0.0.1", port)).is_ok() {
                let mut buf = [0u8; 1500];
                if sock.recv_from(&mut buf).is_ok() {
                    return true;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(600));
    }
    false
}

/// The writable dir the engine runs in. The CS game code dlopens
/// filesystem_stdio from there, so refresh the link on every launch.
fn prepare_userdata() -> Result<()> {
    let data = userdata_dir();
    std::fs::create_dir_all(data.join("cstrike")).map_err(|e| e.to_string())?;
    let link = data.join("filesystem_stdio.dylib");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(engine_dir().join("filesystem_stdio.dylib"), &link)
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Start the game and connect to `address` ("host:port"). Blocks until the
/// player quits the game.
pub fn play(address: &str, extra_args: &[String]) -> Result<()> {
    prepare_userdata()?;
    let engine = engine_dir();
    let data = userdata_dir();
    let name = std::env::var("USER").unwrap_or_else(|_| "Player".into());
    say(&format!("Launching Counter-Strike 1.6 (native) -> {address}"));
    let mut cmd = Command::new(engine.join("xash3d"));
    cmd.current_dir(&engine)
        .env("PATH", path_env())
        .env("XASH3D_BASEDIR", &data)
        .env("XASH3D_RODIR", &engine)
        .args(["-game", "cstrike", "-console"])
        .args(["+name", &name])
        .args(["+connect", address])
        .args(extra_args);
    let status = cmd.status().map_err(|e| format!("could not start the game: {e}"))?;
    if !status.success() {
        return Err(format!("the game exited with {status}"));
    }
    Ok(())
}

/// Start the game at the main menu, no server.
pub fn menu(extra_args: &[String]) -> Result<()> {
    prepare_userdata()?;
    let engine = engine_dir();
    let data = userdata_dir();
    say("Launching Counter-Strike 1.6 (native)...");
    let status = Command::new(engine.join("xash3d"))
        .current_dir(&engine)
        .env("PATH", path_env())
        .env("XASH3D_BASEDIR", &data)
        .env("XASH3D_RODIR", &engine)
        .args(["-game", "cstrike", "-console"])
        .args(extra_args)
        .status()
        .map_err(|e| format!("could not start the game: {e}"))?;
    if !status.success() {
        return Err(format!("the game exited with {status}"));
    }
    Ok(())
}
