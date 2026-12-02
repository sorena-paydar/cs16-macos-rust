// Package the game as a double-clickable "CS 1.6.app" in a DMG.
//
//   dmg                   -> dist/CS16.dmg: engine + CS16Client only, NO Valve
//                            data. Safe to publish. On first launch the app
//                            imports valve/ + cstrike/ from the player's own
//                            copy (Steam install, or a chosen folder).
//   dmg --with-game-data  -> dist/CS16-with-game-data.dmg: everything baked
//                            in, zero first-run steps. Contains your own game
//                            files: share privately, never publish it.
//
// Settings, screenshots and imported/downloaded files go to
// ~/Library/Application Support/CS16 on the machine the app runs on.
// Joining a server: the in-game console (F1) with `connect <ip>:<port>`, or
//   open -a "CS 1.6" --args +connect <ip>:<port>
use crate::setup::{self, USERCONFIG};
use crate::util::*;
use std::fs;
use std::path::Path;

const APP_NAME: &str = "CS 1.6";
const BUNDLE_ID: &str = "local.cs16-macos-rust";

pub fn make_dmg(with_data: bool) -> Result<()> {
    setup::ensure_engine()?;
    let dist = root().join("dist");
    let stage = dist.join("stage");
    let app = stage.join(format!("{APP_NAME}.app"));
    let res = app.join("Contents/Resources");
    let macos = app.join("Contents/MacOS");
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&macos).map_err(|e| e.to_string())?;
    fs::create_dir_all(&res).map_err(|e| e.to_string())?;

    // The game payload. In engine/ the binaries are real files and the Valve
    // data is symlinks into ../game, so resolving the links bakes the data in,
    // and skipping them gives a clean, publishable engine-only payload.
    if with_data {
        say("Copying the engine and game data into the app (~0.5 GB)...");
        run("cp", &["-RL", engine_dir().to_str().unwrap(), res.join("game").to_str().unwrap()])?;
    } else {
        say("Copying the engine into the app (no Valve game data)...");
        copy_skip_symlinks(&engine_dir(), &res.join("game"))?;
    }
    fs::write(res.join("game/cstrike/userconfig.cfg"), USERCONFIG).map_err(|e| e.to_string())?;

    // The launcher: read-only game tree inside the app, writable state in
    // ~/Library/Application Support/CS16 (plus the filesystem_stdio link the
    // CS game code dlopens from the working directory). Builds without game
    // data import valve/ + cstrike/ once, from the player's own copy; Valve's
    // x86 binaries are skipped since the app brings native arm64 builds.
    let script = r#"#!/bin/bash
set -e
RES="$(cd "$(dirname "$0")/../Resources" && pwd)"
GAME="$RES/game"
DATA="$HOME/Library/Application Support/CS16"
STEAM_HL="$HOME/Library/Application Support/Steam/steamapps/common/Half-Life"
mkdir -p "$DATA/cstrike"

valid() { [ -f "$1/valve/halflife.wad" ] && [ -f "$1/cstrike/liblist.gam" ]; }

if ! valid "$GAME" && ! valid "$DATA"; then
  SRC="${CS16_GAME_DATA:-}"
  [ -z "$SRC" ] && valid "$STEAM_HL" && SRC="$STEAM_HL"
  while [ -z "$SRC" ] || ! valid "$SRC"; do
    [ -n "$SRC" ] && osascript -e 'display dialog "That folder does not contain the game files (it needs both a valve and a cstrike folder)." with title "CS 1.6" buttons {"OK"} default button 1' >/dev/null 2>&1
    BTN=$(osascript -e 'button returned of (display dialog "CS 1.6 needs the game files from your own copy of Counter-Strike.\n\nInstall Counter-Strike in Steam (it downloads even though Steam cannot run it) and open CS 1.6 again, or choose a Half-Life folder copied from any PC or Mac — the one containing valve and cstrike." with title "CS 1.6" buttons {"Quit", "Choose Folder…"} default button 2)' 2>/dev/null) || exit 0
    [ "$BTN" = "Quit" ] && exit 0
    SRC=$(osascript -e 'POSIX path of (choose folder with prompt "Select your Half-Life folder (contains valve and cstrike):")' 2>/dev/null) || exit 0
    SRC="${SRC%/}"
  done
  osascript -e 'display notification "Importing game files from your Counter-Strike copy..." with title "CS 1.6"' 2>/dev/null || true
  for mod in valve cstrike; do
    rsync -a --ignore-existing \
      --exclude '*.dll' --exclude '*.so' --exclude 'dlls/' --exclude 'cl_dlls/' \
      --exclude '*.bak' --exclude 'logs/' --exclude '.xash_id' \
      "$SRC/$mod/" "$DATA/$mod/"
  done
fi

ln -sf "$GAME/filesystem_stdio.dylib" "$DATA/filesystem_stdio.dylib"
[ -f "$DATA/cstrike/userconfig.cfg" ] || cp "$GAME/cstrike/userconfig.cfg" "$DATA/cstrike/"
cd "$GAME"
export XASH3D_BASEDIR="$DATA" XASH3D_RODIR="$GAME"
exec ./xash3d -game cstrike -console "$@"
"#
    .to_string();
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

    // The icon comes from the game's own game.ico, which is Valve artwork:
    // personal builds only. Public builds keep the plain default icon.
    if with_data {
        make_icon(&res);
    }
    // Ad-hoc sign the bundle; the engine binaries inside keep their own signatures.
    run("codesign", &["-f", "-s", "-", app.to_str().unwrap()])?;

    if !with_data {
        verify_publishable(&res.join("game"))?;
    }

    say("Building the DMG...");
    let _ = std::os::unix::fs::symlink("/Applications", stage.join("Applications"));
    let dmg = dist.join(if with_data { "CS16-with-game-data.dmg" } else { "CS16.dmg" });
    let _ = fs::remove_file(&dmg);
    run(
        "hdiutil",
        &["create", "-volname", APP_NAME, "-srcfolder", stage.to_str().unwrap(), "-format", "UDZO", "-ov", dmg.to_str().unwrap()],
    )?;
    let _ = fs::remove_dir_all(&stage);
    say(&format!("Built: {}", dmg.display()));
    if with_data {
        println!("Contains your own game files — share privately, never publish it.");
    } else {
        println!("No Valve data inside: safe to publish. First launch imports the");
        println!("player's own game files (Steam install, or a chosen folder).");
    }
    println!("Install: open the DMG, drag {APP_NAME} to Applications.");
    println!("Join a server: F1 console `connect <ip>:<port>`, or");
    println!("  open -a \"{APP_NAME}\" --args +connect <ip>:<port>");
    Ok(())
}

/// Copy a tree, leaving out every symlink (in engine/ those are exactly the
/// Valve game data; everything real is our own arm64 payload).
fn copy_skip_symlinks(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let meta = fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let to = dst.join(entry.file_name());
        if meta.is_dir() {
            copy_skip_symlinks(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Refuse to build a public DMG if anything but our own binaries and configs
/// ended up in the payload (defense against ever publishing Valve files).
fn verify_publishable(game: &Path) -> Result<()> {
    fn walk(dir: &Path, bad: &mut Vec<String>) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk(&p, bad);
            } else {
                let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
                let ok = name.ends_with(".dylib")
                    || name == "xash3d"
                    || name == "extras.pk3"
                    || name == "userconfig.cfg";
                if !ok {
                    bad.push(p.display().to_string());
                }
            }
        }
    }
    let mut bad = Vec::new();
    walk(game, &mut bad);
    if !bad.is_empty() {
        return Err(format!("public DMG would contain unexpected files:\n{}", bad.join("\n")));
    }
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
