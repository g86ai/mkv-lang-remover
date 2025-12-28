use clap::Parser;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Args {
    /// Input MKV file
    #[arg(value_name = "INPUT")]
    input: String,

    /// Language to remove (e.g. ru, rus, eng, ukr). Default: ru
    #[arg(short, long, default_value = "ru")]
    language: String,

    /// Dry run - print the ffmpeg command without executing it
    #[arg(long)]
    dry_run: bool,

    /// Overwrite output file if it exists
    #[arg(short = 'y', long)]
    overwrite: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    let input_path = Path::new(&args.input);
    if !input_path.exists() {
        eprintln!("Error: Input file '{}' does not exist", args.input);
        return Ok(());
    }

    if input_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("mkv"))
        != Some(true)
    {
        eprintln!("Error: Input file must be an MKV file");
        return Ok(());
    }

    let output_path = build_output_path(input_path);

    // Build ffmpeg args
    let mut ff_args: Vec<String> = Vec::new();

    if args.overwrite {
        ff_args.push("-y".into());
    } else {
        ff_args.push("-n".into()); // do not overwrite
    }

    ff_args.push("-i".into());
    ff_args.push(input_path.to_string_lossy().to_string());

    // ✅ SAFER MAPPING:
    // Take video + ALL audio first, then exclude audio by language.
    // This avoids accidentally dropping audio tracks that have no language tag.
    ff_args.push("-map".into());
    ff_args.push("0:v".into()); // all video streams

    ff_args.push("-map".into());
    ff_args.push("0:a".into()); // all audio streams

    // Optional: keep subtitles if present (won't error if none)
    ff_args.push("-map".into());
    ff_args.push("0:s?".into()); // subtitles (optional)

    // Optional: keep attachments (fonts etc.) if present
    ff_args.push("-map".into());
    ff_args.push("0:t?".into()); // attachments (optional, MKV specific)

    // Exclude audio tracks by language tag
    for lang in languages_to_exclude(&args.language) {
        ff_args.push("-map".into());
        ff_args.push(format!("-0:a:m:language:{}", lang));
    }

    // Remux (no re-encode)
    ff_args.push("-c".into());
    ff_args.push("copy".into());

    // Output file
    ff_args.push(output_path.to_string_lossy().to_string());

    println!("Input : {}", input_path.display());
    println!("Output: {}", output_path.display());
    println!(
        "Removing audio language tag(s): {:?}",
        languages_to_exclude(&args.language)
    );

    if args.dry_run {
        println!("\n[DRY RUN] ffmpeg {}", ff_args.join(" "));
        return Ok(());
    }

    // Execute ffmpeg
    let status = Command::new("ffmpeg")
        .args(&ff_args)
        .stdin(Stdio::null())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();

    match status {
        Ok(s) if s.success() => {
            println!("\nDone ✅");
        }
        Ok(s) => {
            eprintln!("\nffmpeg exited with status: {}", s);
            eprintln!("Tip: maybe the file has no language tags on audio tracks.");
        }
        Err(e) => {
            eprintln!("Failed to run ffmpeg: {}", e);
            eprintln!("Is ffmpeg installed and available in PATH?");
        }
    }

    Ok(())
}

fn build_output_path(input: &Path) -> PathBuf {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let parent = input.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!("{}_cleaned.mkv", stem))
}

/// If user gives "ru" we also try "rus" because MKV often uses 3-letter codes.
/// If user gives "rus" we also try "ru".
fn languages_to_exclude(lang: &str) -> Vec<String> {
    let l = lang.trim().to_lowercase();
    if l.len() == 2 {
        vec![l.clone(), to_iso639_2(&l)]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect()
    } else if l.len() == 3 {
        let two = to_iso639_1(&l);
        if two.is_empty() {
            vec![l]
        } else {
            vec![l, two]
        }
    } else {
        vec![l]
    }
}

// minimal mappings so ru<->rus works out of the box
fn to_iso639_2(two: &str) -> String {
    match two {
        "ru" => "rus".into(),
        "uk" => "ukr".into(),
        "en" => "eng".into(),
        _ => "".into(),
    }
}

fn to_iso639_1(three: &str) -> String {
    match three {
        "rus" => "ru".into(),
        "ukr" => "uk".into(),
        "eng" => "en".into(),
        _ => "".into(),
    }
}
