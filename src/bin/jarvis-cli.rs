use jarvis::{
    Target,
    disk::{self, Query, Shared},
};
use std::{env, path::PathBuf, process::ExitCode};
fn run() -> Result<bool, String> {
    let mut args = env::args().skip(1);
    if args.next().as_deref() != Some("q") {
        return Err(
            "jarvis-cli q [--in DIR] [--json] [--files | --folders] [--exact] [-n 1..1000] words"
                .into(),
        );
    }
    let mut roots = vec![];
    let mut json = false;
    let mut only = 0;
    let mut limit = 40;
    let mut exact = false;
    let mut words = vec![];
    while let Some(a) = args.next() {
        match a.as_str() {
            "--in" => {
                let d = PathBuf::from(args.next().ok_or("Missing directory")?);
                if !d.is_dir() {
                    return Err("Invalid directory".into());
                }
                roots.push(std::path::absolute(d).map_err(|e| e.to_string())?);
            }
            "--json" => json = true,
            "--files" => only = 1,
            "--folders" => only = 2,
            "--exact" => exact = true,
            "-n" => {
                limit = args
                    .next()
                    .and_then(|n| n.parse().ok())
                    .filter(|n| (1..=1000).contains(n))
                    .ok_or("Invalid limit")?
            }
            t if t.starts_with('-') => return Err(format!("Unknown option {t}")),
            _ => words.push(a),
        }
    }
    let mut query = Query::new(&words.join(" "));
    if query.text.is_empty() {
        return Err("Empty query".into());
    }
    query.limit = limit;
    query.only = only;
    query.exact = exact;
    if roots.is_empty() {
        roots = disk::drives()
    }
    let files = Shared::default();
    disk::crawl(roots, &files, || {});
    let out = files.read().unwrap().search(&query);
    let paths: Vec<_> = out
        .iter()
        .filter_map(|r| {
            if let Target::Open(s) = &r.target {
                Some(s)
            } else {
                None
            }
        })
        .collect();
    if json {
        println!("{}", serde_json::json!(paths))
    } else {
        for p in &paths {
            println!("{p}")
        }
    }
    Ok(!paths.is_empty())
}
fn main() -> ExitCode {
    match run() {
        Ok(hit) => ExitCode::from(u8::from(!hit)),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
