//! Extended grapheme cluster segmentation using Unicode 17.0 property data.

#[path = "grapheme_data.rs"]
mod grapheme_data;
use self::grapheme_data::RANGES;
use std::iter::Peekable;
use std::ops::Range;
use std::str::CharIndices;

const EXTEND: u16 = 1;
const SPACING_MARK: u16 = 2;
const CONTROL: u16 = 4;
const PREPEND: u16 = 8;
const REGIONAL_INDICATOR: u16 = 16;
const EXTENDED_PICTOGRAPHIC: u16 = 32;
const INCB_EXTEND: u16 = 64;
const INCB_LINKER: u16 = 128;
const INCB_CONSONANT: u16 = 256;

#[inline]
fn properties(ch: char) -> u16 {
    let code = ch as u32;
    let index = RANGES.partition_point(|range| (*range >> 32) as u32 <= code);
    if index == 0 {
        return 0;
    }
    let range = RANGES[index - 1];
    if code <= ((range >> 11) & 0x1f_ffff) as u32 {
        let flags = (range & 0x7ff) as u16;
        if flags & PREPEND != 0 {
            flags & !(INCB_EXTEND | INCB_LINKER | INCB_CONSONANT)
        } else {
            flags
        }
    } else {
        0
    }
}

#[derive(Debug)]
pub(super) struct Graphemes<'a> {
    value: &'a str,
    chars: Peekable<CharIndices<'a>>,
    cluster_start: usize,
    previous: Option<char>,
    ep_extend_suffix: bool,
    previous_zwj_after_ep: bool,
    regional_run: usize,
    incb_suffix: u8,
    ascii: bool,
    finished: bool,
}

impl<'a> Graphemes<'a> {
    pub(super) fn new(value: &'a str) -> Self {
        Self {
            value,
            chars: value.char_indices().peekable(),
            cluster_start: 0,
            previous: None,
            ep_extend_suffix: false,
            previous_zwj_after_ep: false,
            regional_run: 0,
            incb_suffix: 0,
            ascii: value.is_ascii(),
            finished: false,
        }
    }

    fn should_break(&self, left: char, right: char) -> bool {
        if left == '\r' && right == '\n' {
            return false;
        }
        let left_flags = properties(left);
        let right_flags = properties(right);
        if matches!(left, '\r' | '\n') || left_flags & CONTROL != 0 {
            return true;
        }
        if matches!(right, '\r' | '\n') || right_flags & CONTROL != 0 {
            return true;
        }
        let left_hangul = hangul_class(left);
        let right_hangul = hangul_class(right);
        if left_hangul == 1 && matches!(right_hangul, 1..=4) {
            return false;
        }
        if matches!(left_hangul, 2 | 3) && matches!(right_hangul, 2 | 5) {
            return false;
        }
        if matches!(left_hangul, 4 | 5) && right_hangul == 5 {
            return false;
        }
        if right_flags & (EXTEND | SPACING_MARK) != 0 || right == '\u{200d}' {
            return false;
        }
        if left_flags & PREPEND != 0 {
            return false;
        }
        if right_flags & INCB_CONSONANT != 0 && self.incb_suffix == 2 {
            return false;
        }
        if right_flags & EXTENDED_PICTOGRAPHIC != 0
            && left == '\u{200d}'
            && self.previous_zwj_after_ep
        {
            return false;
        }
        if left_flags & REGIONAL_INDICATOR != 0
            && right_flags & REGIONAL_INDICATOR != 0
            && !self.regional_run.is_multiple_of(2)
        {
            return false;
        }
        true
    }

    fn update_suffixes(&mut self, ch: char, joined: bool) {
        let flags = properties(ch);
        let prior_ep_extend = self.ep_extend_suffix;
        self.previous_zwj_after_ep = joined && ch == '\u{200d}' && prior_ep_extend;
        self.ep_extend_suffix = flags & EXTENDED_PICTOGRAPHIC != 0
            || (joined && flags & EXTEND != 0 && prior_ep_extend);
        self.regional_run = if flags & REGIONAL_INDICATOR != 0 {
            if joined { self.regional_run + 1 } else { 1 }
        } else {
            0
        };
        self.incb_suffix = if flags & INCB_CONSONANT != 0 {
            1
        } else if flags & (INCB_EXTEND | INCB_LINKER) != 0 && joined {
            if self.incb_suffix == 2 || flags & INCB_LINKER != 0 {
                2
            } else {
                1
            }
        } else {
            0
        };
    }
}

impl Iterator for Graphemes<'_> {
    type Item = Range<usize>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }
        if self.ascii {
            if self.cluster_start >= self.value.len() {
                self.finished = true;
                return None;
            }
            let start = self.cluster_start;
            let bytes = self.value.as_bytes();
            let end = if bytes[start] == b'\r' && bytes.get(start + 1) == Some(&b'\n') {
                start + 2
            } else {
                start + 1
            };
            self.cluster_start = end;
            return Some(start..end);
        }
        if self.previous.is_none() {
            let (offset, ch) = self.chars.next()?;
            self.cluster_start = offset;
            self.previous = Some(ch);
            self.update_suffixes(ch, false);
        }
        while let Some((offset, ch)) = self.chars.next() {
            let left = self.previous.unwrap_or(ch);
            let joined = !self.should_break(left, ch);
            if !joined {
                let range = self.cluster_start..offset;
                self.cluster_start = offset;
                self.update_suffixes(ch, false);
                self.previous = Some(ch);
                return Some(range);
            }
            self.update_suffixes(ch, true);
            self.previous = Some(ch);
        }
        self.finished = true;
        self.previous.map(|_| self.cluster_start..self.value.len())
    }
}

fn hangul_class(ch: char) -> u8 {
    let code = ch as u32;
    match code {
        0x1100..=0x115f | 0xa960..=0xa97c => 1,
        0x1160..=0x11a7 | 0xd7b0..=0xd7c6 => 2,
        0x11a8..=0x11ff | 0xd7cb..=0xd7fb => 5,
        0xac00..=0xd7a3 if (code - 0xac00).is_multiple_of(28) => 3,
        0xac00..=0xd7a3 => 4,
        _ => 0,
    }
}

pub(super) fn count(value: &str) -> usize {
    Graphemes::new(value).count()
}

pub(super) fn offset(value: &str, index: usize) -> usize {
    Graphemes::new(value)
        .nth(index)
        .map_or(value.len(), |range| range.start)
}
