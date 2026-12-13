use regex::{Captures, Regex, RegexBuilder};

pub fn compile(pat: &str, icase: bool) -> Result<Regex, String> {
    RegexBuilder::new(pat).case_insensitive(icase).build().map_err(|e| e.to_string())
}

pub fn expand_replacement(rep: &str, caps: &Captures) -> String {
    let r: Vec<char> = rep.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let group = |n: usize, out: &mut String| {
        if let Some(m) = caps.get(n) {
            out.push_str(m.as_str());
        }
    };
    while i < r.len() {
        let c = r[i];
        if (c == '$' || c == '\\') && i + 1 < r.len() {
            let d = r[i + 1];
            if d.is_ascii_digit() {
                let mut j = i + 1;
                let mut n = 0;
                while j < r.len() && r[j].is_ascii_digit() && j < i + 3 {
                    n = n * 10 + r[j].to_digit(10).unwrap() as usize;
                    j += 1;
                }
                group(n, &mut out);
                i = j;
                continue;
            }
            if c == '$'
                && d == '{'
                && let Some(end) = r[i + 2..].iter().position(|&x| x == '}')
            {
                let n: String = r[i + 2..i + 2 + end].iter().collect();
                if let Ok(n) = n.parse::<usize>() {
                    group(n, &mut out);
                    i += 3 + end;
                    continue;
                }
            }
            if d == c {
                out.push(c);
                i += 2;
                continue;
            }
            if c == '\\' {
                match d {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    _ => {
                        out.push(d);
                    }
                }
                i += 2;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}
