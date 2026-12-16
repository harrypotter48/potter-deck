//! Finds the link under a terminal cell: the text-only part, free of AppKit and of the grid.

const SCHEMES: [&str; 2] = ["http://", "https://"];

/// The `http(s)` URL that covers `column` (a char index) in `text`, without trailing punctuation.
pub fn url_at(text: &[char], column: usize) -> Option<String> {
    spans(text)
        .into_iter()
        .find(|(start, end)| (*start..*end).contains(&column))
        .map(|(start, end)| text[start..end].iter().collect())
}

/// Every `http(s)` URL in `text` as a `start..end` range of char indices, without trailing punctuation.
pub fn spans(text: &[char]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut start = 0;
    while start < text.len() {
        if is_break(text[start]) {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        while end < text.len() && !is_break(text[end]) {
            end += 1;
        }
        // A token can hold a prefix before the scheme (`(https://…`, `see:https://…`); look inside it.
        let token: String = text[start..end].iter().collect();
        if let Some(at) = SCHEMES.iter().filter_map(|scheme| token.find(scheme)).min() {
            let url = trim(&token[at..]);
            if SCHEMES.iter().any(|scheme| url.len() > scheme.len() && url.starts_with(scheme)) {
                let first = start + token[..at].chars().count();
                found.push((first, first + url.chars().count()));
            }
        }
        start = end;
    }
    found
}

/// Only these schemes are ever opened (INV-1).
pub fn is_openable(url: &str) -> bool {
    ["http://", "https://", "mailto:"].iter().any(|scheme| {
        url.len() > scheme.len() && url.is_char_boundary(scheme.len()) && url[..scheme.len()].eq_ignore_ascii_case(scheme)
    })
}

fn is_break(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '`' | '│' | '|')
}

fn trim(url: &str) -> &str {
    let mut url = url;
    while let Some(last) = url.chars().last() {
        let cut = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '*' => true,
            ')' => count(url, '(') < count(url, ')'),
            ']' => count(url, '[') < count(url, ']'),
            '}' => count(url, '{') < count(url, '}'),
            _ => false,
        };
        if !cut {
            break;
        }
        url = &url[..url.len() - last.len_utf8()];
    }
    url
}

fn count(text: &str, c: char) -> usize {
    text.chars().filter(|&x| x == c).count()
}
