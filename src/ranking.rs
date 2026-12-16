use crate::{Row, Target, simplify};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn valid(query: &str, path: &str, symbol: usize) -> bool {
    symbol <= 2
        && query.len() <= 240
        && !query.contains(':')
        && (Path::new(path).is_absolute() || path.starts_with("shell:AppsFolder\\"))
}
pub fn record(v: &mut Value, q: &str, row: &Row, weight: u32, time: u64) {
    let Target::Open(path) = &row.target else {
        return;
    };
    let q = simplify(q.trim());
    if !valid(&q, path, row.symbol) || weight == 0 {
        return;
    }
    if !v.is_array() {
        *v = json!([])
    }
    let all = v.as_array_mut().unwrap();
    let prev = all
        .iter()
        .position(|e| e["path"] == *path && e["q"] == q)
        .map(|i| all.swap_remove(i));
    let score = prev.as_ref().map_or(0, |e| strength(e, time));
    if all.len() >= 512 {
        let i = all
            .iter()
            .enumerate()
            .min_by_key(|(_, e)| (strength(e, time), e["at"].as_u64()))
            .unwrap()
            .0;
        all.swap_remove(i);
    }
    all.push(json!({"path":path,"q":q,"symbol":row.symbol,"title":row.title,"at":time,"score":score.saturating_add(weight).min(64)}))
}
fn strength(e: &Value, time: u64) -> u32 {
    let days = time.saturating_sub(e["at"].as_u64().unwrap_or_default()) / 86400;
    let n = e["score"].as_u64().unwrap_or_default().min(64);
    (n * 30 / (30 + days)) as u32
}
#[derive(Default)]
pub struct Boost {
    files: HashMap<PathBuf, HashMap<String, u32>>,
    all: HashMap<String, u32>,
}
impl Boost {
    pub fn new(v: &Value, q: &str, time: u64) -> Self {
        let q = simplify(q.trim());
        let mut result = Self::default();
        for e in v.as_array().into_iter().flatten() {
            let Some(path) = e["path"].as_str() else {
                continue;
            };
            let points = strength(e, time);
            if points == 0 {
                continue;
            }
            let bonus = if q.is_empty() {
                points
            } else if e["q"] == q {
                points * 4
            } else {
                points.min(4)
            };
            let total = result.all.entry(path.to_string()).or_default();
            *total = (*total + bonus).min(90);
        }
        for (key, n) in &result.all {
            let path = Path::new(key);
            if let (Some(dir), Some(name)) =
                (path.parent(), path.file_name().and_then(|n| n.to_str()))
            {
                result
                    .files
                    .entry(dir.to_owned())
                    .or_default()
                    .insert(name.into(), *n);
            }
        }
        result
    }
    pub fn directory(&self, dir: &Path) -> Option<&HashMap<String, u32>> {
        self.files.get(dir)
    }
    pub fn merge(&self, rows: &mut [Row], query: &str) {
        let q = simplify(query);
        rows.sort_by_cached_key(|r| {
            let title = simplify(&r.title);
            let points = if let Target::Open(path) = &r.target {
                self.all.get(path).copied().unwrap_or_default()
            } else {
                0
            };
            let tier = if title == q {
                0
            } else if title.starts_with(&q) {
                1
            } else {
                2
            };
            (tier, std::cmp::Reverse(points))
        });
    }
    pub fn suggestions(v: &Value, en: bool, time: u64) -> Vec<Row> {
        let weights = Self::new(v, "", time);
        let mut rows = HashMap::new();
        for e in v.as_array().into_iter().flatten() {
            let Some(path) = e["path"].as_str() else {
                continue;
            };
            let Some(title) = e["title"].as_str() else {
                continue;
            };
            let symbol = e["symbol"].as_u64().unwrap_or(9) as usize;
            if !valid("", path, symbol) {
                continue;
            }
            let Some(n) = weights.all.get(path) else {
                continue;
            };
            let detail = if symbol == 0 {
                if en { "Application" } else { "Ứng dụng" }
            } else {
                Path::new(path)
                    .parent()
                    .and_then(Path::to_str)
                    .unwrap_or("")
            };
            let row = Row::link(title, detail, symbol, path);
            let at = e["at"].as_u64().unwrap_or(0);
            let score = (*n, at);
            let value = rows.entry(path).or_insert((score, row));
            value.0 = value.0.max(score);
        }
        let mut list: Vec<_> = rows.into_values().collect();
        list.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
        list.into_iter().take(4).map(|(_, r)| r).collect()
    }
}
#[test]
fn decays_and_does_not_learn_content() {
    let mut v = Value::Null;
    let row = Row::link("CV", "", 1, r"D:\CV.pdf");
    record(&mut v, "in: secret", &row, 4, 1);
    assert!(v.is_null());
    record(&mut v, "cv", &row, 4, 1);
    assert_eq!(Boost::suggestions(&v, true, 1).len(), 1);
    assert_eq!(Boost::suggestions(&v, true, 86400 * 365).len(), 0);
}

#[test]
fn stable_suggestions_and_exact_matches() {
    let mut v = Value::Null;
    let frequent = Row::link("resume-2026.pdf", "", 1, r"D:\resume-2026.pdf");
    let exact = Row::link("resume", "", 2, r"D:\resume");
    for _ in 0..5 {
        record(&mut v, "res", &frequent, 4, 1);
    }
    record(&mut v, "res", &exact, 4, 5);
    assert_eq!(Boost::suggestions(&v, true, 10)[0].title, frequent.title);
    let mut rows = [frequent, exact];
    Boost::new(&v, "resume", 10).merge(&mut rows, "resume");
    assert_eq!(rows[0].title, "resume");
}
