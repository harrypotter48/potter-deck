//! Matching for the command palette: ordered-letter search that ignores case and accents.

/// Lowercase text with the Spanish accents removed.
pub fn normalize(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// How well `query` matches `title`; `None` when its letters do not appear in order.
/// Higher is better: contiguous runs and word starts count more.
pub fn score(query: &str, title: &str) -> Option<u32> {
    let query: Vec<char> = normalize(query).chars().filter(|c| !c.is_whitespace()).collect();
    let title: Vec<char> = normalize(title).chars().collect();
    let mut total = 0;
    let mut next = 0;
    let mut run = 0;
    for wanted in query {
        let found = (next..title.len()).find(|&i| title[i] == wanted)?;
        let word_start = found == 0 || !title[found - 1].is_alphanumeric();
        run = if found == next && run > 0 { run + 1 } else { 1 };
        total += run * 2 + if word_start { 5 } else { 0 } + if found == 0 { 3 } else { 0 };
        next = found + 1;
    }
    Some(total)
}

/// Indices of `titles` that match `query`, best first; all of them, in order, for an empty query.
pub fn filter<T: AsRef<str>>(titles: &[T], query: &str) -> Vec<usize> {
    if query.trim().is_empty() {
        return (0..titles.len()).collect();
    }
    let mut hits: Vec<(u32, usize)> = titles
        .iter()
        .enumerate()
        .filter_map(|(index, title)| score(query, title.as_ref()).map(|score| (score, index)))
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().map(|(_, index)| index).collect()
}
