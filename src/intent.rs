use crate::{Row, Target};
use std::path::PathBuf;
struct Math<'a>(&'a str);
impl Math<'_> {
    fn eat(&mut self, t: &str) -> bool {
        self.0 = self.0.trim_start();
        if let Some(rest) = self.0.strip_prefix(t) {
            self.0 = rest;
            true
        } else {
            false
        }
    }
    fn parse(&mut self, level: u8) -> Option<f64> {
        let mut x = if self.eat("-") {
            -self.parse(3)?
        } else if self.eat("(") {
            let x = self.parse(0)?;
            self.eat(")").then_some(x)?
        } else if self.eat("sqrt") {
            self.parse(4)?.sqrt()
        } else if self.eat("pi") {
            std::f64::consts::PI
        } else {
            let n = self
                .0
                .bytes()
                .take_while(|b| b.is_ascii_digit() || *b == b'.')
                .count();
            let v = self.0[..n].parse::<f64>().ok()?;
            self.0 = &self.0[n..];
            v
        };
        loop {
            if self.eat("%") {
                x /= 100.;
                continue;
            }
            let Some(op) = self.0.chars().next() else {
                break;
            };
            let power = match op {
                '+' | '-' => 1,
                '*' | '/' => 2,
                '^' => 3,
                _ => break,
            };
            if power < level {
                break;
            }
            self.0 = &self.0[1..];
            let y = self.parse(if op == '^' { 3 } else { power + 1 })?;
            x = match op {
                '+' => x + y,
                '-' => x - y,
                '*' => x * y,
                '/' => x / y,
                _ => x.powf(y),
            };
        }
        x.is_finite().then_some(x)
    }
}
fn scalar(x: f64) -> Option<String> {
    if !x.is_finite() {
        return None;
    }
    if x.abs() >= 1e14 || x != 0. && x.abs() < 1e-10 {
        return Some(x.to_string());
    }
    Some(
        format!("{x:.10}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into(),
    )
}
fn unit(s: &str) -> Option<(u8, f64)> {
    Some(match s {
        "km" => (1, 1000.),
        "m" => (1, 1.),
        "cm" => (1, 0.01),
        "mm" => (1, 0.001),
        "mi" => (1, 1609.344),
        "in" => (1, 0.0254),
        "ft" => (1, 0.3048),
        "kg" => (2, 1.),
        "g" => (2, 0.001),
        "lb" | "lbs" => (2, 0.45359237),
        "b" => (3, 1.),
        "kb" => (3, 1024.),
        "mb" => (3, 1048576.),
        "gb" => (3, 1073741824.),
        "tb" => (3, 1099511627776.),
        "s" => (4, 1.),
        "min" => (4, 60.),
        "h" => (4, 3600.),
        "day" => (4, 86400.),
        _ => return None,
    })
}
pub fn calculate(s: &str) -> Option<String> {
    if s.len() > 150 {
        return None;
    }
    let s = s.trim().to_ascii_lowercase().replace(',', ".");
    if let Some((from, to)) = s.split_once(" to ") {
        if let Ok(n) = from.parse::<u64>() {
            match to {
                "bin" => return Some(format!("0b{n:b}")),
                "hex" => return Some(format!("0x{n:X}")),
                "oct" => return Some(format!("0o{n:o}")),
                _ => {}
            }
        }
        let i = from.find(char::is_alphabetic)?;
        let x = from[..i].trim().parse::<f64>().ok()?;
        let src = &from[i..];
        let y = match (src, to) {
            ("c", "f") => x * 1.8 + 32.,
            ("f", "c") => (x - 32.) / 1.8,
            _ => {
                let (k, a) = unit(src)?;
                let (l, b) = unit(to)?;
                if k != l {
                    return None;
                }
                x * a / b
            }
        };
        return Some(format!("{} {to}", scalar(y)?));
    }
    for (p, base) in [("0x", 16), ("0b", 2), ("0o", 8)] {
        if let Some(n) = s.strip_prefix(p) {
            return Some(u64::from_str_radix(n, base).ok()?.to_string());
        }
    }
    if !s.contains(['+', '-', '*', '/', '^', '%', '(']) && s != "pi" {
        return None;
    }
    let mut math = Math(&s);
    let ans = math.parse(0)?;
    if !math.0.trim().is_empty() {
        return None;
    }
    scalar(ans)
}
fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
pub fn web(text: &str) -> Row {
    let (site, root, q) = match text.split_once(' ') {
        Some(("yt", t)) => (
            "YouTube",
            "https://www.youtube.com/results?search_query=",
            t,
        ),
        Some(("maps", t)) => (
            "Google Maps",
            "https://www.google.com/maps/search/?api=1&query=",
            t,
        ),
        Some(("gh", t)) => ("GitHub", "https://github.com/search?q=", t),
        Some(("wiki", t)) => (
            "Wikipedia",
            "https://vi.wikipedia.org/wiki/Special:Search?search=",
            t,
        ),
        _ => ("Google", "https://www.google.com/search?q=", text),
    };
    Row::link(
        &format!("{site} · {q}"),
        "Tìm trên web bằng trình duyệt",
        5,
        &format!("{root}{}", url_encode(q)),
    )
}
pub fn quick(t: &str) -> Option<Row> {
    if let Some(value) = calculate(t) {
        return Some(Row {
            title: value.clone(),
            detail: "Enter để sao chép kết quả".into(),
            symbol: 6,
            target: Target::Copy(value),
        });
    }
    if t.starts_with("https://") || t.starts_with("http://") || t.starts_with("www.") {
        let url = if t.starts_with("www.") {
            format!("https://{t}")
        } else {
            t.into()
        };
        return Some(Row::link(t, "Mở trong trình duyệt", 5, &url));
    }
    if t.split_once(' ')
        .is_some_and(|(k, _)| matches!(k, "maps" | "yt" | "gh" | "wiki"))
    {
        return Some(web(t));
    }
    let path = if t.starts_with('~') {
        t.replacen('~', &std::env::var("USERPROFILE").ok()?, 1)
    } else if let Some((var, tail)) = t.strip_prefix('%').and_then(|v| v.split_once('%')) {
        format!("{}{tail}", std::env::var(var).ok()?)
    } else {
        t.into()
    };
    if path.as_bytes().get(1) == Some(&b':')
        && PathBuf::from(&path).is_absolute()
        && PathBuf::from(&path).exists()
    {
        let symbol = if PathBuf::from(&path).is_file() { 1 } else { 2 };
        return Some(Row::link(&path, "Mở đường dẫn", symbol, &path));
    }
    None
}
#[test]
fn math() {
    for (q, a) in [
        ("200 * 15%", "30"),
        ("sqrt(144)", "12"),
        ("2^3^2", "512"),
        ("2.5 gb to mb", "2560 mb"),
        ("32 f to c", "0 c"),
        ("0xff", "255"),
        ("255 to hex", "0xFF"),
    ] {
        assert_eq!(calculate(q).as_deref(), Some(a))
    }
    assert_eq!(calculate("1/0"), None);
    assert_eq!(calculate("1 kg to km"), None);
    assert_eq!(url_encode("a & đ"), "a%20%26%20%C4%91");
}
