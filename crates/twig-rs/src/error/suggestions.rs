/// PHP's `levenshtein()` with unit costs, over bytes.
pub fn levenshtein(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, &ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, &cb) in b.iter().enumerate() {
            let substitute = prev[j] + usize::from(ca != cb);
            cur.push(substitute.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Returns the text to append to a message, or `None` without close matches.
pub(super) fn suggestions(name: &str, items: &[&str]) -> Option<String> {
    // `$alternatives[$item] = $lev`: duplicate keys keep their first position.
    let mut alternatives: Vec<(&str, usize)> = Vec::new();
    for item in items {
        let lev = levenshtein(name, item);
        if lev as f64 <= name.len() as f64 / 3.0 || item.contains(name) {
            match alternatives.iter_mut().find(|(k, _)| k == item) {
                Some(existing) => existing.1 = lev,
                None => alternatives.push((item, lev)),
            }
        }
    }
    if alternatives.is_empty() {
        return None;
    }
    // asort() is stable in PHP 8.
    alternatives.sort_by_key(|&(_, lev)| lev);
    let names: Vec<&str> = alternatives.iter().map(|(k, _)| *k).collect();
    Some(format!(" Did you mean \"{}\"?", names.join("\", \"")))
}
