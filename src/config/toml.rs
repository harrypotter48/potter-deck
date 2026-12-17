//! Minimal TOML subset: tables, strings, numbers, booleans and string lists.
//!
//! PotterDeck's file is small and flat, so a tolerant reader that reports every
//! problem with its line number is worth more than a full TOML dependency.

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(f64),
    Flag(bool),
    List(Vec<String>),
}

#[derive(Debug)]
pub struct Entry {
    pub line: usize,
    pub section: String,
    pub key: String,
    pub value: Value,
}

/// Reads every valid entry; each malformed line becomes one warning and is skipped.
pub fn parse(text: &str) -> (Vec<Entry>, Vec<String>) {
    let mut entries = Vec::new();
    let mut warnings = Vec::new();
    let mut section = String::new();
    let mut lines = text.lines().enumerate();
    while let Some((index, raw)) = lines.next() {
        let number = index + 1;
        let line = strip_comment(raw).trim().to_owned();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            let name = rest.strip_suffix(']').map(str::trim);
            match name {
                Some(name) if !name.starts_with('[') && valid_name(name) => {
                    section = name.to_owned();
                }
                _ => warnings.push(format!("línea {number}: tabla inválida «{line}»")),
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            warnings.push(format!("línea {number}: se esperaba «clave = valor»"));
            continue;
        };
        let key = key.trim();
        if !valid_name(key) {
            warnings.push(format!("línea {number}: clave inválida «{key}»"));
            continue;
        }
        let mut value = value.trim().to_owned();
        // Lists may continue on following lines until their closing bracket.
        while value.starts_with('[') && !list_closed(&value) {
            let Some((_, next)) = lines.next() else { break };
            value.push(' ');
            value.push_str(strip_comment(next).trim());
        }
        match parse_value(&value) {
            Ok(value) => entries.push(Entry {
                line: number,
                section: section.clone(),
                key: key.to_owned(),
                value,
            }),
            Err(error) => warnings.push(format!("línea {number}: {error}")),
        }
    }
    (entries, warnings)
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    let mut escaped = false;
    for (index, c) in line.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[..index],
            _ => {}
        }
    }
    line
}

fn list_closed(value: &str) -> bool {
    let mut quoted = false;
    let mut escaped = false;
    for c in value.chars() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ']' if !quoted => return true,
            _ => {}
        }
    }
    false
}

fn parse_value(text: &str) -> Result<Value, String> {
    if text.starts_with('"') {
        let (value, rest) = parse_string(text)?;
        return if rest.trim().is_empty() {
            Ok(Value::Text(value))
        } else {
            Err(format!("texto inesperado tras la cadena: «{}»", rest.trim()))
        };
    }
    if let Some(inner) = text.strip_prefix('[') {
        let mut rest = inner.trim_start();
        let mut items = Vec::new();
        loop {
            if let Some(after) = rest.strip_prefix(']') {
                return if after.trim().is_empty() {
                    Ok(Value::List(items))
                } else {
                    Err("texto inesperado tras la lista".into())
                };
            }
            if !rest.starts_with('"') {
                return Err("las listas solo admiten cadenas entre comillas".into());
            }
            let (item, after) = parse_string(rest)?;
            items.push(item);
            rest = after.trim_start();
            if let Some(after) = rest.strip_prefix(',') {
                rest = after.trim_start();
            } else if !rest.starts_with(']') {
                return Err("faltan comas o el corchete de cierre en la lista".into());
            }
        }
    }
    match text {
        "true" => return Ok(Value::Flag(true)),
        "false" => return Ok(Value::Flag(false)),
        _ => {}
    }
    text.parse::<f64>()
        .ok()
        .filter(|number| number.is_finite())
        .map(Value::Number)
        .ok_or_else(|| format!("valor no reconocido «{text}»"))
}

/// Parses a leading quoted string and returns it with the unread remainder.
fn parse_string(text: &str) -> Result<(String, &str), String> {
    let mut out = String::new();
    let mut chars = text.char_indices().skip(1);
    while let Some((index, c)) = chars.next() {
        match c {
            '"' => return Ok((out, &text[index + 1..])),
            '\\' => match chars.next().map(|(_, c)| c) {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                _ => return Err("secuencia de escape no admitida en la cadena".into()),
            },
            c => out.push(c),
        }
    }
    Err("cadena sin comilla de cierre".into())
}
