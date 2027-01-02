//! Unicode normalization forms D, KD and C over the tables in `data.bin`.
//!
//! Hangul syllables, which Unicode composes and decomposes by arithmetic, are left as they
//! are: the slugger has no rules for Hangul.

use super::{Data, lookup};

impl Data {
    fn combining_class(&self, ch: char) -> u8 {
        self.combining_class
            .binary_search_by_key(&u32::from(ch), |entry| entry.0)
            .ok()
            .and_then(|index| self.combining_class.get(index))
            .map_or(0, |entry| entry.1)
    }

    fn decompose(&self, text: &[char], compatibility: bool) -> Vec<char> {
        let mut result = Vec::with_capacity(text.len() + text.len() / 4);
        for &ch in text {
            if ch.is_ascii() {
                result.push(ch);
                continue;
            }
            let mapped = if compatibility {
                lookup(&self.compatibility, ch).or_else(|| lookup(&self.canonical, ch))
            } else {
                lookup(&self.canonical, ch)
            };
            match mapped {
                Some(chars) => result.extend_from_slice(chars),
                None => result.push(ch),
            }
        }
        // Canonical ordering: marks between two starters sort by combining class, stably.
        let mut start = 0;
        while start < result.len() {
            if self.combining_class(result[start]) == 0 {
                start += 1;
                continue;
            }
            let mut end = start;
            while end < result.len() && self.combining_class(result[end]) != 0 {
                end += 1;
            }
            result[start..end].sort_by_key(|&ch| self.combining_class(ch));
            start = end;
        }
        result
    }

    fn primary_composite(&self, first: char, second: char) -> Option<char> {
        let key = (u32::from(first), u32::from(second));
        self.compositions
            .binary_search_by_key(&key, |entry| (entry.0, entry.1))
            .ok()
            .and_then(|index| self.compositions.get(index))
            .map(|entry| entry.2)
    }
}

/// Normalization form D.
pub(in crate::ext::string) fn nfd(data: &Data, text: &[char]) -> Vec<char> {
    data.decompose(text, false)
}

/// Normalization form KD.
pub(in crate::ext::string) fn nfkd(data: &Data, text: &[char]) -> Vec<char> {
    data.decompose(text, true)
}

/// Normalization form C.
pub(super) fn nfc(data: &Data, text: &[char]) -> Vec<char> {
    let decomposed = data.decompose(text, false);
    let mut result: Vec<char> = Vec::with_capacity(decomposed.len());
    let mut starter: Option<usize> = None;
    // The combining class of the last character kept after the starter; `None` right after it.
    let mut last_class: Option<u8> = None;
    for ch in decomposed {
        let class = data.combining_class(ch);
        if let Some(index) = starter {
            let blocked = last_class.is_some_and(|last| last == 0 || last >= class);
            if !blocked && let Some(composite) = data.primary_composite(result[index], ch) {
                result[index] = composite;
                continue;
            }
        }
        if class == 0 {
            starter = Some(result.len());
            last_class = None;
        } else {
            last_class = Some(class);
        }
        result.push(ch);
    }
    result
}
