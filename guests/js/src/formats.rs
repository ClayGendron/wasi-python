//! TOML, YAML (`yaml-rust2`), glob matching, and semver helpers for `guests/js`.

use serde_json::{Map, Number, Value};
use yaml_rust2::{Yaml, YamlLoader};

pub fn parse_toml_to_json(src: &[u8]) -> Result<String, String> {
    let text = std::str::from_utf8(src).map_err(|e| format!("invalid UTF-8: {e}"))?;
    let val: toml::Value = toml::from_str(text).map_err(|e| e.to_string())?;
    serde_json::to_string(&val).map_err(|e| e.to_string())
}

fn yaml_to_json(doc: &Yaml) -> Value {
    match doc {
        Yaml::Null | Yaml::BadValue => Value::Null,
        Yaml::Boolean(b) => Value::Bool(*b),
        Yaml::Integer(i) => Value::Number(Number::from(*i)),
        Yaml::Real(s) => s
            .parse::<f64>()
            .ok()
            .and_then(Number::from_f64)
            .map(Value::Number)
            .unwrap_or_else(|| Value::String(s.clone())),
        Yaml::String(s) => Value::String(s.clone()),
        Yaml::Array(arr) => Value::Array(arr.iter().map(yaml_to_json).collect()),
        Yaml::Hash(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                let key = match k {
                    Yaml::String(s) => s.clone(),
                    Yaml::Integer(i) => i.to_string(),
                    Yaml::Boolean(b) => b.to_string(),
                    _ => format!("{k:?}"),
                };
                out.insert(key, yaml_to_json(v));
            }
            Value::Object(out)
        }
        Yaml::Alias(_) => Value::Null,
    }
}

pub fn parse_yaml_to_json(src: &[u8]) -> Result<String, String> {
    let text = std::str::from_utf8(src).map_err(|e| format!("invalid UTF-8: {e}"))?;
    let docs = YamlLoader::load_from_str(text).map_err(|e| e.to_string())?;
    let val = docs.first().map(yaml_to_json).unwrap_or(Value::Null);
    serde_json::to_string(&val).map_err(|e| e.to_string())
}

fn glob_step(p: &[char], t: &[char]) -> bool {
    if p.is_empty() {
        return t.is_empty();
    }
    if p.len() >= 2 && p[0] == '*' && p[1] == '*' {
        let rest = if p.get(2) == Some(&'/') {
            &p[3..]
        } else {
            &p[2..]
        };
        if glob_step(rest, t) {
            return true;
        }
        return !t.is_empty() && glob_step(p, &t[1..]);
    }
    match p[0] {
        '*' => {
            if glob_step(&p[1..], t) {
                return true;
            }
            !t.is_empty() && t[0] != '/' && glob_step(p, &t[1..])
        }
        '?' => !t.is_empty() && t[0] != '/' && glob_step(&p[1..], &t[1..]),
        c => !t.is_empty() && t[0] == c && glob_step(&p[1..], &t[1..]),
    }
}

pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    glob_step(&p, &t)
}

fn parse_ver(s: &str) -> Option<(u64, u64, u64)> {
    let clean = s.trim().trim_start_matches('v').split(['-', '+']).next()?;
    let mut parts = clean.split('.');
    let maj = parts.next()?.parse().ok()?;
    let min = parts.next().unwrap_or("0").parse().ok()?;
    let pat = parts.next().unwrap_or("0").parse().ok()?;
    Some((maj, min, pat))
}

pub fn semver_op(op: i32, a: &str, b: &str) -> i32 {
    let Some(va) = parse_ver(a) else {
        return 0;
    };
    if op == 0 {
        let Some(vb) = parse_ver(b) else {
            return 0;
        };
        return match va.cmp(&vb) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        };
    }
    // op == 1: satisfies range (supports ^, ~, >=, <=, >, <, =, exact, space-separated AND)
    for token in b.split_whitespace() {
        let ok = if let Some(rest) = token.strip_prefix('^') {
            parse_ver(rest).is_some_and(|v| va >= v && va.0 == v.0)
        } else if let Some(rest) = token.strip_prefix('~') {
            parse_ver(rest).is_some_and(|v| va >= v && va.0 == v.0 && va.1 == v.1)
        } else if let Some(rest) = token.strip_prefix(">=") {
            parse_ver(rest).is_some_and(|v| va >= v)
        } else if let Some(rest) = token.strip_prefix("<=") {
            parse_ver(rest).is_some_and(|v| va <= v)
        } else if let Some(rest) = token.strip_prefix('>') {
            parse_ver(rest).is_some_and(|v| va > v)
        } else if let Some(rest) = token.strip_prefix('<') {
            parse_ver(rest).is_some_and(|v| va < v)
        } else {
            let rest = token.strip_prefix('=').unwrap_or(token);
            parse_ver(rest).is_some_and(|v| va == v)
        };
        if !ok {
            return 0;
        }
    }
    1
}
