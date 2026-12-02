// One-time setup: install the native arm64 engine and wire it up to the game data.
//
//   engine/    Xash3D FWGS (engine) + CS16Client (game libraries), plus symlinks
//              into ../game for the Valve/CS data — the read-only game tree
//   userdata/  everything the game writes: config, screenshots, downloads
//   vendor/    downloads / source checkouts (safe to delete after setup)
//
// The engine comes as a prebuilt, self-contained arm64 payload from the
// cs16-macos-arm64 project (Xash3D FWGS + CS16Client, no Valve data in it),
// pinned by version and checksum. `setup --source` compiles the same pinned
// versions from source instead (needs Homebrew: cmake pkgconf sdl3 freetype libpng).
use crate::util::*;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

// Prebuilt engine release (ad-hoc signed, arm64, macOS 15+).
const ENGINE_DMG_URL: &str = "https://github.com/7tg/cs16-macos-arm64/releases/download/v1.3/CS16.dmg";
const ENGINE_DMG_SHA256: &str = "e85cbf9f754a547d17bf2f03dee31a200164a8973b7666f4d9f45edea2634e7e";
const ENGINE_DMG_FILE: &str = "CS16-v1.3.dmg";

// Pinned sources for `setup --source` — the exact versions inside that release.
const XASH_REPO: &str = "https://github.com/FWGS/xash3d-fwgs.git";
const XASH_COMMIT: &str = "1414fc281b6dc986378ea7ae35086c62d782a865";
const CLIENT_REPO: &str = "https://github.com/Velaron/cs16-client.git";
const CLIENT_COMMIT: &str = "e30e27c3bd890f731ad7921d9c876d171aea4b32";
const BREW_DEPS: &[&str] = &["cmake", "pkgconf", "sdl3", "freetype", "libpng"];

pub fn engine_ready() -> bool {
    engine_dir().join("xash3d").exists()
        && engine_dir().join("cstrike").join("cl_dlls").exists()
        && engine_dir().join("valve").join("halflife.wad").exists()
}

pub fn ensure_engine() -> Result<()> {
    if engine_ready() {
        return Ok(());
    }
    setup(false)
}

pub fn setup(from_source: bool) -> Result<()> {
    ensure_game_data()?;
    if from_source {
        build_from_source()?;
    } else if !engine_dir().join("xash3d").exists() {
        fetch_prebuilt()?;
    }
    link_game_data()?;
    write_userdata()?;
    say("Setup complete. The native engine lives in engine/, your settings in userdata/.");
    Ok(())
}

/// Download the pinned engine release, verify its checksum, and copy the game
/// payload (engine + CS16Client libraries, no Valve data) into engine/.
fn fetch_prebuilt() -> Result<()> {
    let dmg_dir = vendor_dir().join("dmg");
    let dmg = dmg_dir.join(ENGINE_DMG_FILE);
    fs::create_dir_all(&dmg_dir).map_err(|e| e.to_string())?;
    if !dmg.exists() {
        say("Downloading the native engine (one time, ~21 MB)...");
        run("curl", &["-fsSL", "-o", dmg.to_str().unwrap(), ENGINE_DMG_URL])?;
    }
    let sum = run("shasum", &["-a", "256", dmg.to_str().unwrap()])?;
    let sum = sum.split_whitespace().next().unwrap_or("");
    if sum != ENGINE_DMG_SHA256 {
        let _ = fs::remove_file(&dmg);
        return Err(format!("Engine download checksum mismatch (got {sum}); deleted it, run setup again."));
    }
    say("Unpacking the engine...");
    let mnt = dmg_dir.join("mnt");
    run("hdiutil", &["attach", "-nobrowse", "-readonly", "-mountpoint", mnt.to_str().unwrap(), dmg.to_str().unwrap()])?;
    let payload = mnt.join("CS 1.6.app/Contents/Resources/game");
    let result = run("ditto", &[payload.to_str().unwrap(), engine_dir().to_str().unwrap()]);
    let _ = run("hdiutil", &["detach", mnt.to_str().unwrap()]);
    result?;
    Ok(())
}

/// The shared game data (valve/ + cstrike/). If it's missing, unpack the
/// browser version's gamefiles.zip.
fn ensure_game_data() -> Result<()> {
    let game = game_dir();
    if game.join("valve").join("halflife.wad").exists() && game.join("cstrike").join("liblist.gam").exists() {
        return Ok(());
    }
    let zip = browser_dir().join("gamefiles.zip");
    if !zip.exists() {
        return Err(format!(
            "No game data: neither {} nor {} exist.",
            game.display(),
            zip.display()
        ));
    }
    say("Unpacking game files (one time)...");
    fs::create_dir_all(&game).map_err(|e| e.to_string())?;
    run("ditto", &["-x", "-k", zip.to_str().unwrap(), game.to_str().unwrap()])?;
    Ok(())
}

/// The engine wants one game tree. engine/ holds the arm64 binaries; the Valve
/// data stays in ../game (shared with the Docker servers) and is symlinked in.
/// Valve's own x86 binaries (dlls/, cl_dlls/) are skipped: ours replace them.
fn link_game_data() -> Result<()> {
    let game = game_dir();
    let dest = engine_dir();
    for grp in ["valve", "cstrike"] {
        let src_grp = game.join(grp);
        let dst_grp = dest.join(grp);
        fs::create_dir_all(&dst_grp).map_err(|e| e.to_string())?;
        for entry in fs::read_dir(&src_grp).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name();
            let n = name.to_string_lossy();
            if n == "dlls" || n == "cl_dlls" || n.ends_with(".dll") || n.ends_with(".so") {
                continue; // Valve's x86/Windows binaries — the arm64 builds replace them
            }
            let link = dst_grp.join(&name);
            if fs::symlink_metadata(&link).is_ok() {
                continue;
            }
            symlink(entry.path(), &link).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// In-game defaults, executed on every launch; config.cfg stays the player's own.
pub const USERCONFIG: &str = r#"// cs16-native defaults (edit freely; runs on every launch)
bind "F1" "toggleconsole"
// static CS16Client crosshair
xhair_enable "1"
xhair_dynamic_scale "0"
xhair_dynamic_move "0"
cl_dynamiccrosshair "0"
// HUD laid out for 1280 px width, scaled up on bigger screens
hud_scale "1280"
// keep the plain nickname on GoldSrc servers
cl_advertise_engine_in_name "0"
// match 100-tick servers
cl_updaterate "101"
cl_cmdrate "100"
rate "100000"
ex_interp "0.01"
// uncapped rendering: vsync off, 200 fps (the engine's cap without fps_override)
gl_vsync "0"
fps_max "200"
"#;

fn write_userdata() -> Result<()> {
    let data = userdata_dir();
    fs::create_dir_all(data.join("cstrike")).map_err(|e| e.to_string())?;
    // The CS game code dlopens filesystem_stdio from the working directory
    // (which the engine sets to the writable dir); without this link the game
    // crashes on map load.
    let fslink = data.join("filesystem_stdio.dylib");
    let _ = fs::remove_file(&fslink);
    symlink(engine_dir().join("filesystem_stdio.dylib"), &fslink).map_err(|e| e.to_string())?;
    let usercfg = data.join("cstrike").join("userconfig.cfg");
    if !usercfg.exists() {
        fs::write(&usercfg, USERCONFIG).map_err(|e| e.to_string())?;
    }
    Ok(())
}

// ---- optional: build the same pinned versions from source ----

fn build_from_source() -> Result<()> {
    ensure_brew_deps()?;
    let xash = fetch_src(XASH_REPO, XASH_COMMIT, "xash3d-fwgs")?;
    let client = fetch_src(CLIENT_REPO, CLIENT_COMMIT, "cs16-client")?;
    build_engine(&xash)?;
    build_client(&client)?;
    Ok(())
}

fn ensure_brew_deps() -> Result<()> {
    let missing: Vec<&str> = BREW_DEPS
        .iter()
        .filter(|d| !Path::new(&format!("/opt/homebrew/opt/{d}")).exists())
        .copied()
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    say(&format!("Installing build dependencies with Homebrew: {}...", missing.join(", ")));
    let mut args = vec!["install"];
    args.extend(&missing);
    run_live("brew", &args, &root(), &[])?;
    Ok(())
}

/// Shallow-fetch one pinned commit (with submodules) into vendor/<name>.
fn fetch_src(repo: &str, commit: &str, name: &str) -> Result<std::path::PathBuf> {
    let dir = vendor_dir().join(name);
    if dir.join(".git").exists() {
        if let Ok(head) = run_in("git", &["rev-parse", "HEAD"], Some(&dir), &[]) {
            if head == commit {
                return Ok(dir);
            }
        }
    }
    say(&format!("Fetching {name} ({})...", &commit[..12]));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    run_in("git", &["init", "-q"], Some(&dir), &[])?;
    run_in("git", &["remote", "add", "origin", repo], Some(&dir), &[])?;
    if run_in("git", &["fetch", "-q", "--depth", "1", "origin", commit], Some(&dir), &[]).is_err() {
        // Some servers refuse fetch-by-sha; fall back to a full fetch.
        run_in("git", &["fetch", "-q", "origin"], Some(&dir), &[])?;
    }
    run_in("git", &["checkout", "-q", commit], Some(&dir), &[])?;
    if run_in("git", &["submodule", "update", "--init", "--recursive", "--depth", "1", "-q"], Some(&dir), &[]).is_err() {
        run_in("git", &["submodule", "update", "--init", "--recursive", "-q"], Some(&dir), &[])?;
    }
    Ok(dir)
}

fn build_engine(src: &Path) -> Result<()> {
    say("Building the Xash3D FWGS engine (a few minutes, one time)...");
    let dest = engine_dir();
    fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let env: &[(&str, &str)] = &[("PKG_CONFIG_PATH", "/opt/homebrew/opt/sdl3/lib/pkgconfig:/opt/homebrew/lib/pkgconfig")];
    run_live(
        "./waf",
        &["configure", "-o", "build", "-T", "release", "--64bits", "-3", "--sdl-use-pkgconfig", "--prefix=/"],
        src,
        env,
    )?;
    run_live("./waf", &["-o", "build", "build"], src, env)?;
    run_live("./waf", &["-o", "build", "install", "--destdir", dest.to_str().unwrap()], src, env)?;
    Ok(())
}

fn build_client(src: &Path) -> Result<()> {
    say("Building CS16Client (the Counter-Strike game code)...");
    let dest = engine_dir();
    run_live(
        "cmake",
        &[
            "-S", ".",
            "-B", "build",
            "-DCMAKE_BUILD_TYPE=Release",
            &format!("-DCMAKE_INSTALL_PREFIX={}", dest.display()),
        ],
        src,
        &[],
    )?;
    run_live("cmake", &["--build", "build", "-j8"], src, &[])?;
    run_live("cmake", &["--install", "build"], src, &[])?;
    Ok(())
}
