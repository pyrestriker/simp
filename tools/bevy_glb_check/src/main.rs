//! Headless Bevy 0.20 check for painted GLB exports.
//!
//! Builds the 1 m painted cube fixture, exports it with `io.export`, loads it
//! in Bevy 0.20.1, renders it offscreen and checks metre size, textures, UVs,
//! tangents and bump direction. Run it with `tools/bevy_glb_check/run.sh`.

mod bevy_check;
mod fixture;
mod render_check;

use bevy::app::AppExit;
use std::path::PathBuf;

struct Args {
    glb: Option<PathBuf>,
    png: Option<PathBuf>,
}

fn main() -> AppExit {
    let args = match parse_args() {
        Ok(args) => args,
        Err(error) => {
            eprintln!("bevy-glb-check: {error}");
            return AppExit::error();
        }
    };

    if let Some(glb) = &args.glb
        && !glb.is_file()
    {
        eprintln!("bevy-glb-check: GLB not found: {}", glb.display());
        return AppExit::error();
    }
    if let Some(png) = &args.png {
        if png.is_dir() {
            eprintln!("bevy-glb-check: PNG path is a directory: {}", png.display());
            return AppExit::error();
        }
        if let Some(parent) = png.parent().filter(|parent| !parent.as_os_str().is_empty())
            && !parent.is_dir()
        {
            eprintln!(
                "bevy-glb-check: PNG directory not found: {}",
                parent.display()
            );
            return AppExit::error();
        }
    }

    let mut temp_dir = None;
    let glb_path = match &args.glb {
        Some(path) => path.clone(),
        None => {
            let dir =
                std::env::temp_dir().join(format!("simp-bevy-glb-check-{}", std::process::id()));
            if let Err(error) = std::fs::create_dir_all(&dir) {
                eprintln!("bevy-glb-check: cannot create {}: {error}", dir.display());
                return AppExit::error();
            }
            let glb = dir.join("paint-cube.glb");
            if let Err(error) = fixture::build_fixture(&glb) {
                eprintln!("bevy-glb-check: cannot build fixture: {error}");
                let _ = std::fs::remove_dir_all(&dir);
                return AppExit::error();
            }
            temp_dir = Some(dir);
            glb
        }
    };

    let png_path = args.png.clone().unwrap_or_else(|| {
        std::env::temp_dir().join(format!("simp-bevy-glb-check-{}.png", std::process::id()))
    });
    let _ = std::fs::remove_file(&png_path);

    let exit = bevy_check::run_bevy(&glb_path, &png_path);

    if let Some(dir) = temp_dir {
        let _ = std::fs::remove_dir_all(dir);
    }
    if args.png.is_none() && matches!(exit, AppExit::Success) {
        let _ = std::fs::remove_file(&png_path);
    }
    if !matches!(exit, AppExit::Success) {
        if png_path.exists() {
            eprintln!(
                "bevy-glb-check: FAILED; render kept at {}",
                png_path.display()
            );
        } else {
            eprintln!("bevy-glb-check: FAILED");
        }
    }
    exit
}

fn parse_args() -> Result<Args, String> {
    let mut glb = None;
    let mut png = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--glb" => {
                let value = args.next().ok_or("--glb needs a path")?;
                glb = Some(PathBuf::from(value));
            }
            "--png" => {
                let value = args.next().ok_or("--png needs a path")?;
                png = Some(PathBuf::from(value));
            }
            "--help" | "-h" => {
                println!(
                    "Usage: bevy-glb-check [--glb <painted.glb>] [--png <render.png>]\n\
                     Without --glb, builds the 1 m painted cube fixture and exports it with io.export.\n\
                     With --glb, checks an existing export of the same fixture."
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other} (try --help)")),
        }
    }
    Ok(Args { glb, png })
}
