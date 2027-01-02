//! Runs ICU transliteration rules the way ICU's rule-based transliterator does: rules are
//! tried in file order at a cursor that moves through the text, contexts look at the text as
//! it is now, quantifiers are greedy and never give back.
//!
//! One thing differs. ICU's rules can take quadratic time on text built for it: a thousand
//! Greek vowels that each carry a rough breathing move every `h` to the front one at a time.
//! Slug input can come from anyone, so a call has a budget of set tests in proportion to its
//! text ([`WORK_PER_CHARACTER`]). Real text uses about two per character, the most expensive
//! single letter measured 42. When the budget is spent the rest of the text stays as it is.

use super::normalize::{nfc, nfd, nfkd};
use super::{Data, Script};

/// Set tests a call may spend per character of its text, on top of [`WORK_FLOOR`].
const WORK_PER_CHARACTER: u64 = 256;
const WORK_FLOOR: u64 = 4096;

/// The character ICU reads beyond the ends of the text; a set that holds it matches there.
const ETHER: char = '\u{FFFF}';

pub(in crate::ext::string) struct Transform {
    /// The set of characters the transform may touch; it works on each run of them.
    pub(super) filter: Option<usize>,
    pub(super) passes: Vec<Pass>,
}

pub(super) enum Pass {
    Rules(Vec<Rule>),
    Decompose,
    DecomposeCompatibility,
    Compose,
}

pub(super) struct Rule {
    pub(super) anchor_start: bool,
    pub(super) anchor_end: bool,
    pub(super) ante: Vec<Element>,
    pub(super) key: Vec<Element>,
    pub(super) post: Vec<Element>,
    pub(super) output: Vec<Output>,
    /// Where the cursor goes, as an index into `output`.
    pub(super) cursor: usize,
}

pub(super) enum Element {
    Literal(char),
    Set(usize),
    /// A segment, a quantified element, or both.
    Group {
        items: Vec<Element>,
        min: u32,
        max: u32,
        /// One-based segment number, zero for none.
        segment: usize,
    },
}

pub(super) enum Output {
    Literal(char),
    Segment(usize),
}

/// The text being transliterated, split at a gap that follows the cursor, so that replacing a
/// few characters does not move the rest of a long text.
pub(in crate::ext::string) struct Text {
    left: Vec<char>,
    /// The characters after the gap, last one first.
    right: Vec<char>,
}

impl Text {
    pub(in crate::ext::string) fn new(mut chars: Vec<char>) -> Self {
        chars.reverse();
        Self {
            left: Vec::with_capacity(chars.len()),
            right: chars,
        }
    }

    pub(in crate::ext::string) fn into_chars(mut self) -> Vec<char> {
        self.left.extend(self.right.drain(..).rev());
        self.left
    }

    pub(in crate::ext::string) fn len(&self) -> usize {
        self.left.len() + self.right.len()
    }

    fn get(&self, index: usize) -> Option<char> {
        match index.checked_sub(self.left.len()) {
            None => self.left.get(index).copied(),
            Some(offset) => {
                let last = self.right.len().checked_sub(1)?;
                self.right.get(last.checked_sub(offset)?).copied()
            }
        }
    }

    fn seek(&mut self, position: usize) {
        while self.left.len() > position {
            let Some(ch) = self.left.pop() else { break };
            self.right.push(ch);
        }
        while self.left.len() < position {
            let Some(ch) = self.right.pop() else { break };
            self.left.push(ch);
        }
    }

    fn copy(&self, start: usize, end: usize) -> Vec<char> {
        (start..end).filter_map(|index| self.get(index)).collect()
    }

    /// Puts `with` in place of `start..end`; the gap ends up at `start`.
    fn replace(&mut self, start: usize, end: usize, with: &[char]) {
        self.seek(start);
        let keep = self.right.len().saturating_sub(end - start);
        self.right.truncate(keep);
        self.right.extend(with.iter().rev());
    }
}

/// The text a segment matched, as a range of positions.
type Segments = [Option<(usize, usize)>; 9];

struct Matcher<'a> {
    data: &'a Data,
    text: &'a Text,
    segments: Segments,
    /// Set tests left; see the module documentation.
    budget: u64,
}

impl Matcher<'_> {
    fn set_matches(&self, set: usize, ch: Option<char>) -> bool {
        self.data.contains(set, ch.unwrap_or(ETHER))
    }

    /// Pays for one test of a character against a set; `false` when the budget is spent.
    /// Literals are free: a rule is given up at its first literal that does not fit, and
    /// only sets, which contexts and quantifiers are made of, can run far.
    fn spend(&mut self) -> bool {
        self.budget = self.budget.saturating_sub(1);
        self.budget > 0
    }

    /// Matches `items` from `*cursor` towards `limit`, which lies behind the last position.
    fn forward(&mut self, items: &[Element], cursor: &mut usize, limit: usize) -> bool {
        let mut at = *cursor;
        for item in items {
            match item {
                Element::Literal(ch) => {
                    if at < limit && self.text.get(at) == Some(*ch) {
                        at += 1;
                    } else {
                        return false;
                    }
                }
                Element::Set(set) => {
                    if !self.spend() {
                        return false;
                    }
                    if at >= limit {
                        if !self.set_matches(*set, None) {
                            return false;
                        }
                    } else if self.set_matches(*set, self.text.get(at)) {
                        at += 1;
                    } else {
                        return false;
                    }
                }
                Element::Group {
                    items,
                    min,
                    max,
                    segment,
                } => {
                    let start = at;
                    let mut count = 0;
                    while count < *max {
                        let before = at;
                        if !self.forward(items, &mut at, limit) {
                            break;
                        }
                        count += 1;
                        if at == before {
                            break;
                        }
                    }
                    if count < *min {
                        return false;
                    }
                    if let Some(slot) = segment
                        .checked_sub(1)
                        .and_then(|i| self.segments.get_mut(i))
                    {
                        *slot = Some((start, at));
                    }
                }
            }
        }
        *cursor = at;
        true
    }

    /// Matches `items` backwards. `*cursor` is the number of characters before the match, so
    /// the character looked at is `text[*cursor - 1]` and zero is the start of the text.
    fn backward(&mut self, items: &[Element], cursor: &mut usize) -> bool {
        let mut at = *cursor;
        for item in items.iter().rev() {
            match item {
                Element::Literal(ch) => {
                    if at > 0 && self.text.get(at - 1) == Some(*ch) {
                        at -= 1;
                    } else {
                        return false;
                    }
                }
                Element::Set(set) => {
                    if !self.spend() {
                        return false;
                    }
                    if at == 0 {
                        if !self.set_matches(*set, None) {
                            return false;
                        }
                    } else if self.set_matches(*set, self.text.get(at - 1)) {
                        at -= 1;
                    } else {
                        return false;
                    }
                }
                Element::Group {
                    items,
                    min,
                    max,
                    segment,
                } => {
                    let end = at;
                    let mut count = 0;
                    while count < *max {
                        let before = at;
                        if !self.backward(items, &mut at) {
                            break;
                        }
                        count += 1;
                        if at == before {
                            break;
                        }
                    }
                    if count < *min {
                        return false;
                    }
                    if let Some(slot) = segment
                        .checked_sub(1)
                        .and_then(|i| self.segments.get_mut(i))
                        && slot.is_none()
                    {
                        *slot = Some((at, end));
                    }
                }
            }
        }
        *cursor = at;
        true
    }
}

/// Tries `rule` at `*start`. On a match the key is replaced and `*start` and `*limit` move.
fn apply(
    data: &Data,
    rule: &Rule,
    text: &mut Text,
    start: &mut usize,
    limit: &mut usize,
    budget: &mut u64,
) -> bool {
    let mut matcher = Matcher {
        data,
        text,
        segments: [None; 9],
        budget: *budget,
    };
    let mut ante_start = *start;
    let mut at = *start;
    let text_len = matcher.text.len();
    let matched = matcher.backward(&rule.ante, &mut ante_start)
        && !(rule.anchor_start && ante_start != 0)
        && matcher.forward(&rule.key, &mut at, *limit);
    let key_limit = at;
    let matched = matched
        && matcher.forward(&rule.post, &mut at, text_len)
        && !(rule.anchor_end && at != text_len);
    *budget = matcher.budget;
    if !matched {
        return false;
    }
    let segments = matcher.segments;
    let mut replacement = Vec::with_capacity(rule.output.len());
    let mut cursor = None;
    for (index, item) in rule.output.iter().enumerate() {
        if index == rule.cursor {
            cursor = Some(replacement.len());
        }
        match item {
            Output::Literal(ch) => replacement.push(*ch),
            Output::Segment(number) => {
                let range = number
                    .checked_sub(1)
                    .and_then(|i| segments.get(i).copied().flatten());
                if let Some((from, to)) = range {
                    replacement.extend(text.copy(from, to));
                }
            }
        }
    }
    let new_start = *start + cursor.unwrap_or(replacement.len());
    let removed = key_limit - *start;
    let added = replacement.len();
    text.replace(*start, key_limit, &replacement);
    *limit = *limit + added - removed;
    let after = at + added - removed;
    *start = ante_start.max(after.min(*limit).min(new_start));
    true
}

fn run_rules(
    data: &Data,
    rules: &[Rule],
    text: &mut Text,
    start: usize,
    limit: usize,
    budget: &mut u64,
) -> usize {
    let mut at = start;
    let mut limit = limit;
    // ICU's guard against rules that move the cursor back forever.
    let mut rounds = (limit - start).saturating_mul(16);
    while at < limit && *budget > 0 {
        text.seek(at);
        let matched = rules
            .iter()
            .any(|rule| apply(data, rule, text, &mut at, &mut limit, budget));
        if !matched {
            at += 1;
        }
        if rounds == 0 {
            break;
        }
        rounds -= 1;
    }
    limit
}

/// Applies `transform` to `text[start..limit]` and returns the new limit. Contexts may look
/// at the text outside that range.
pub(in crate::ext::string) fn transliterate(
    data: &Data,
    transform: &Transform,
    text: &mut Text,
    start: usize,
    limit: usize,
) -> usize {
    let allowed = |ch: char| transform.filter.is_none_or(|set| data.contains(set, ch));
    let length = u64::try_from(limit - start).unwrap_or(u64::MAX);
    let mut budget = WORK_FLOOR.saturating_add(length.saturating_mul(WORK_PER_CHARACTER));
    let mut at = start;
    let mut limit = limit;
    loop {
        while at < limit && text.get(at).is_some_and(|ch| !allowed(ch)) {
            at += 1;
        }
        let mut run_limit = at;
        if transform.filter.is_some() {
            while run_limit < limit && text.get(run_limit).is_some_and(allowed) {
                run_limit += 1;
            }
        } else {
            run_limit = limit;
        }
        if run_limit == at {
            return limit;
        }
        let mut new_limit = run_limit;
        for pass in &transform.passes {
            if new_limit == at {
                break;
            }
            new_limit = match pass {
                Pass::Rules(rules) => run_rules(data, rules, text, at, new_limit, &mut budget),
                Pass::Decompose => {
                    let normalized = nfd(data, &text.copy(at, new_limit));
                    text.replace(at, new_limit, &normalized);
                    at + normalized.len()
                }
                Pass::DecomposeCompatibility => {
                    let normalized = nfkd(data, &text.copy(at, new_limit));
                    text.replace(at, new_limit, &normalized);
                    at + normalized.len()
                }
                Pass::Compose => {
                    let normalized = nfc(data, &text.copy(at, new_limit));
                    text.replace(at, new_limit, &normalized);
                    at + normalized.len()
                }
            };
        }
        limit = limit + new_limit - run_limit;
        at = new_limit;
        if transform.filter.is_none() {
            return limit;
        }
    }
}

/// ICU's `Any-Latin`: every run of one script, with the `Common` and `Inherited` characters
/// around it, goes through that script's transliterator. Scripts without one stay as they are.
pub(in crate::ext::string) fn any_latin(data: &Data, text: &mut Text) {
    let mut limit = 0;
    let mut text_limit = text.len();
    while limit < text_limit {
        let mut start = limit;
        while start > 0
            && text
                .get(start - 1)
                .is_some_and(|ch| data.script(ch) == Script::Shared)
        {
            start -= 1;
        }
        let mut run_script = None;
        while let Some(ch) = text.get(limit).filter(|_| limit < text_limit) {
            let script = data.script(ch);
            if script != Script::Shared {
                match run_script {
                    None => run_script = Some(script),
                    Some(current) if current != script => break,
                    Some(_) => {}
                }
            }
            limit += 1;
        }
        if let Some(transform) = run_script.and_then(|script| data.script_transform(script)) {
            let new_limit = transliterate(data, transform, text, start, limit);
            text_limit = text_limit + new_limit - limit;
            limit = new_limit;
        }
    }
}
