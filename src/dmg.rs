// Package the game as a double-clickable "CS 1.6.app" inside dist/CS16.dmg.
//
// The app is self-contained: engine, CS16Client libraries AND the Valve game
// data, so it includes your own copy of the game files — share it with friends,
// never publish it. Settings, screenshots and downloaded maps go to
// ~/Library/Application Support/CS16 on the machine it runs on.
//
// Joining a server: the in-game console (F1) with `connect <ip>:<port>`, or
//   open -a "CS 1.6" --args +connect <ip>:<port>
use crate::setup::{self, USERCONFIG};
use crate::util::*;
use std::fs;

const APP_NAME: &str = "CS 1.6";
const BUNDLE_ID: &str = "local.cs16-macos-rust";

pub fn make_dmg() -> Result<()> {
    setup::ensure_engine()?;
    let dist = root().join("dist");
    let stage = dist.join("stage");
    let app = stage.join(format!("{APP_NAME}.app"));
    let res = app.join("Contents/Resources");
    let macos = app.join("Contents/MacOS");
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&macos).map_err(|e| e.to_string())?;
    fs::create_dir_all(&res).map_err(|e| e.to_string())?;

    // The game payload: engine/ with its symlinks into ../game resolved to
    // real files, so the app carries everything (engine + Valve data).
    say("Copying the engine and game data into the app (~0.5 GB)...");
    run("cp", &["-RL", engine_dir().to_str().unwrap(), res.join("game").to_str().unwrap()])?;
    fs::write(res.join("game/cstrike/userconfig.cfg"), USERCONFIG).map_err(|e| e.to_string())?;

    // The launcher: read-only game tree inside the app, writable state in
    // ~/Library/Application Support/CS16 (and the filesystem_stdio link the
    // CS game code dlopens from the working directory).
    let script = format!(
        r#"#!/bin/bash
set -e
RES="$(cd "$(dirname "$0")/../Resources" && pwd)"
GAME="$RES/game"
DATA="$HOME/Library/Application Support/CS16"
mkdir -p "$DATA/cstrike"
ln -sf "$GAME/filesystem_stdio.dylib" "$DATA/filesystem_stdio.dylib"
[ -f "$DATA/cstrike/userconfig.cfg" ] || cp "$GAME/cstrike/userconfig.cfg" "$DATA/cstrike/"
cd "$GAME"
export XASH3D_BASEDIR="$DATA" XASH3D_RODIR="$GAME"
exec ./xash3d -game cstrike -console "$@"
"#
    );
    let exe = macos.join("CS16");
    fs::write(&exe, script).map_err(|e| e.to_string())?;
    run("chmod", &["+x", exe.to_str().unwrap()])?;

    fs::write(
        app.join("Contents/Info.plist"),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>{APP_NAME}</string>
  <key>CFBundleDisplayName</key><string>{APP_NAME}</string>
  <key>CFBundleIdentifier</key><string>{BUNDLE_ID}</string>
  <key>CFBundleExecutable</key><string>CS16</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>{version}</string>
  <key>LSMinimumSystemVersion</key><string>15.0</string>
  <key>LSArchitecturePriority</key><array><string>arm64</string></array>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>CS 1.6 uses the microphone for in-game voice chat.</string>
</dict></plist>
"#,
            version = env!("CARGO_PKG_VERSION"),
        ),
    )
    .map_err(|e| e.to_string())?;

    make_icon(&res);
    // Ad-hoc sign the bundle; the engine binaries inside keep their own signatures.
    run("codesign", &["-f", "-s", "-", app.to_str().unwrap()])?;

    say("Building the DMG...");
    let _ = std::os::unix::fs::symlink("/Applications", stage.join("Applications"));
    let dmg = dist.join("CS16.dmg");
    let _ = fs::remove_file(&dmg);
    run(
        "hdiutil",
        &["create", "-volname", APP_NAME, "-srcfolder", stage.to_str().unwrap(), "-format", "UDZO", "-ov", dmg.to_str().unwrap()],
    )?;
    let _ = fs::remove_dir_all(&stage);
    say(&format!("Built: {}", dmg.display()));
    println!("Contains your own game files — share privately, never publish it.");
    println!("Install: open the DMG, drag {APP_NAME} to Applications.");
    println!("Join a server: F1 console `connect <ip>:<port>`, or");
    println!("  open -a \"{APP_NAME}\" --args +connect <ip>:<port>");
    Ok(())
}

/// App icon from the game's own game.ico; purely cosmetic, skipped on failure.
fn make_icon(res: &std::path::Path) {
    let ico = game_dir().join("valve/game.ico");
    let dist = root().join("dist");
    let iconset = dist.join("AppIcon.iconset");
    let _ = fs::remove_dir_all(&iconset);
    if fs::create_dir_all(&iconset).is_err() {
        return;
    }
    let png = dist.join("icon-src.png");
    if run("sips", &["-s", "format", "png", ico.to_str().unwrap(), "--out", png.to_str().unwrap()]).is_err() {
        return;
    }
    for s in [16u32, 32, 128, 256, 512] {
        let _ = run("sips", &["-z", &s.to_string(), &s.to_string(), png.to_str().unwrap(), "--out", iconset.join(format!("icon_{s}x{s}.png")).to_str().unwrap()]);
        let d = s * 2;
        let _ = run("sips", &["-z", &d.to_string(), &d.to_string(), png.to_str().unwrap(), "--out", iconset.join(format!("icon_{s}x{s}@2x.png")).to_str().unwrap()]);
    }
    let _ = run("iconutil", &["-c", "icns", iconset.to_str().unwrap(), "-o", res.join("AppIcon.icns").to_str().unwrap()]);
    let _ = fs::remove_dir_all(&iconset);
    let _ = fs::remove_file(&png);
}
