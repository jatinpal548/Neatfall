//! Command line front end, for testing and for people who prefer a terminal.

use neatfall_engine::{
    Config, Engine,
    engine::{Report, show},
    notify::{FolderWatch, wait_for_change},
};
use std::{error::Error, fs::File, path::PathBuf, process::ExitCode, time::Instant};

const HELP: &str = "\
Usage: neatfall-cli <command> [options]

Commands:
  preview          Show what would move. Changes nothing.
  sort             Sort the finished files already in the folder.
  watch            Keep sorting new downloads until stopped with Ctrl+C.
  undo [N | all]   Put back the last move, the last N, or all of them.
  history          List moves that can be undone.
  settings         Print the current settings as JSON.

Options:
  --folder <path>  Folder to sort (default: your Downloads folder)
  --data <path>    Where settings.json and history are kept";

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, Box<dyn Error>> {
    let (mut folder, mut data, mut words) = (None, None, Vec::new());
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--folder") => {
                folder = Some(PathBuf::from(args.next().ok_or("--folder needs a path")?))
            }
            Some("--data") => data = Some(PathBuf::from(args.next().ok_or("--data needs a path")?)),
            Some("-h" | "--help") => words = vec!["help".into()],
            Some(word) => words.push(word.to_owned()),
            None => return Err("unreadable argument".into()),
        }
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let undo_count = match words[..] {
        [] | ["help", ..] => {
            println!("{HELP}");
            return Ok(ExitCode::SUCCESS);
        }
        ["preview" | "sort" | "watch" | "history" | "settings"] | ["undo"] => 1,
        ["undo", "all"] => usize::MAX,
        ["undo", n] => n.parse().map_err(|_| format!("\"{n}\" is not a number"))?,
        _ => return Err(format!("unknown command \"{}\"\n\n{HELP}", words.join(" ")).into()),
    };

    let folder = folder
        .or_else(dirs::download_dir)
        .ok_or("could not find your Downloads folder")?;
    let data = (data.or_else(|| dirs::data_local_dir().map(|d| d.join("app.neatfall.desktop"))))
        .ok_or("could not find a place to keep history")?;
    let config = Config::load(&data.join("settings.json"))?;
    if words[0] == "settings" {
        println!("{}", serde_json::to_string_pretty(&config)?);
        return Ok(ExitCode::SUCCESS);
    }
    let mut engine = Engine::new(&folder, &data, config)?;

    match words[0] {
        "preview" => {
            let plans = engine.preview()?;
            for p in &plans {
                println!("{}  ->  {}", p.name, p.folder);
            }
            println!("{} file(s) would move. Nothing was changed.", plans.len());
        }
        "sort" => return Ok(print_report("Moved", &engine.sort_now()?)),
        "undo" => return Ok(print_report("Put back", &engine.undo(undo_count)?)),
        "history" => {
            let moves = engine.history()?.moves;
            for m in moves.iter().rev() {
                println!("{}  ->  {}", show(&m.from), show(&m.to));
            }
            println!("{} move(s) can be undone.", moves.len());
        }
        _ => watch(&mut engine, &data)?,
    }
    Ok(ExitCode::SUCCESS)
}

fn watch(engine: &mut Engine, data: &std::path::Path) -> Result<(), Box<dyn Error>> {
    let only_one = File::create(data.join("watch.lock"))?;
    only_one
        .try_lock()
        .map_err(|_| "already watching in another window")?;
    println!("Watching {}. Press Ctrl+C to stop.", show(engine.folder()));
    let start = Instant::now();
    let mut eye = None;
    let mut last_problem = String::new();
    loop {
        if eye.is_none() {
            eye = FolderWatch::new(engine.folder()).ok();
        }
        // A missing folder (say, an unplugged drive) may come back: keep going.
        let problem = match engine.tick(start.elapsed()) {
            Ok(report) => {
                for m in &report.moved {
                    println!("Moved {}  ->  {}", show(&m.from), show(&m.to));
                }
                let lines = report
                    .failed
                    .iter()
                    .map(|(p, e)| format!("Skipped {}: {e}", show(p)));
                lines.collect::<Vec<_>>().join("\n")
            }
            Err(e) => format!("Problem: {e}"),
        };
        if problem != last_problem && !problem.is_empty() {
            eprintln!("{problem}");
        }
        last_problem = problem;
        wait_for_change(&mut eye, engine.next_check(start.elapsed()));
    }
}

fn print_report(verb: &str, report: &Report) -> ExitCode {
    for m in &report.moved {
        println!("{verb} {}  ->  {}", show(&m.from), show(&m.to));
    }
    for (path, e) in &report.failed {
        eprintln!("Skipped {}: {e}", show(path));
    }
    println!(
        "{verb}: {}. Skipped: {}.",
        report.moved.len(),
        report.failed.len()
    );
    if report.failed.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
