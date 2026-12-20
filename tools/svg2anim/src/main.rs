use std::path::{Path, PathBuf};
use std::process::ExitCode;
use svg2anim::Limits;

const USAGE: &str = "usage: svg2anim <input.svg> --out <folder> [--scale <pixels per unit>]
       svg2anim --check <folder>";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.first().map(String::as_str) {
        Some("--check") if arguments.len() == 2 => check(Path::new(&arguments[1])),
        Some(input) if !input.starts_with("--") => {
            let option = |name: &str| {
                let position = arguments.iter().position(|argument| argument == name)?;
                arguments.get(position + 1)
            };
            let scale = option("--scale").map_or(Ok(16.0), |text| text.parse::<f64>());
            match (option("--out"), scale) {
                (Some(out), Ok(scale)) if scale.is_finite() && scale > 0.0 => {
                    write(Path::new(input), Path::new(out), scale)
                }
                _ => Err(USAGE.into()),
            }
        }
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

type Outcome = Result<(), Box<dyn std::error::Error>>;

fn write(input: &Path, out: &Path, scale: f64) -> Outcome {
    let output = svg2anim::convert(
        &std::fs::read_to_string(input)?,
        scale,
        input.parent(),
        &Limits::default(),
    )?;
    std::fs::create_dir_all(out)?;
    for (name, png) in &output.images {
        std::fs::write(out.join(name), png)?;
    }
    std::fs::write(
        out.join("clip.json"),
        serde_json::to_string_pretty(&output.clip)?,
    )?;
    for warning in &output.warnings {
        eprintln!("warning: {warning}");
    }
    Ok(())
}

/// Converts every SVG in memory and prints what would be lost. Writes nothing.
fn check(folder: &Path) -> Outcome {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "svg"))
        .collect();
    files.sort();
    let mut clean = 0;
    for path in &files {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        match svg2anim::convert(
            &std::fs::read_to_string(path)?,
            4.0,
            Some(folder),
            &Limits::default(),
        ) {
            Ok(output) if output.warnings.is_empty() => {
                clean += 1;
                println!("ok    {name}");
            }
            Ok(output) => println!("warn  {name}: {}", output.warnings.join("; ")),
            Err(error) => println!("error {name}: {error}"),
        }
    }
    println!("{clean} of {} converted without warnings", files.len());
    Ok(())
}
