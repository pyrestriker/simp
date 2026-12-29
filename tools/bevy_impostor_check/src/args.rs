//! Command line options for the headless imposter card WESL check.

use std::path::PathBuf;

pub struct Args {
    pub card: Option<PathBuf>,
    pub png_dir: Option<PathBuf>,
}

pub fn parse() -> Result<Args, String> {
    let mut card = None;
    let mut png_dir = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--card" => {
                let value = args.next().ok_or("--card needs a path")?;
                card = Some(PathBuf::from(value));
            }
            "--png" => {
                let value = args.next().ok_or("--png needs a directory")?;
                png_dir = Some(PathBuf::from(value));
            }
            "--help" | "-h" => {
                println!(
                    "Usage: bevy-impostor-check [--card <exported-card>] [--png <render-dir>]\n\
                     Without --card, exports the recipe 07 mushroom card (4x2, 128 px cells).\n\
                     Builds and runs the exported bevy_impostor example headlessly in Bevy 0.20.1,\n\
                     then compares every card check direction with the shipped WGSL card shader."
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other} (try --help)")),
        }
    }
    Ok(Args { card, png_dir })
}
