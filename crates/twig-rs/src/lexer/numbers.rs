//! Number literals (`Lexer::REGEX_NUMBER`).

use super::states::Run;
use crate::token::TokenValue;

impl Run<'_> {
    /// `[0-9]+(_[0-9]+)*` starting at `pos`; returns the end offset.
    fn scan_lnum(&self, pos: usize) -> Option<usize> {
        let digits = |from: usize| {
            self.bytes
                .get(from..)
                .map_or(0, |r| r.iter().take_while(|b| b.is_ascii_digit()).count())
        };
        let first = digits(pos);
        if first == 0 {
            return None;
        }
        let mut p = pos + first;
        while self.bytes.get(p) == Some(&b'_') {
            let more = digits(p + 1);
            if more == 0 {
                break;
            }
            p += 1 + more;
        }
        Some(p)
    }

    /// Matches `LNUM(.LNUM)?([eE][+-]?LNUM)?` at the cursor; returns the end offset.
    pub(super) fn match_number(&self) -> Option<usize> {
        let mut p = self.scan_lnum(self.cursor)?;
        if self.bytes.get(p) == Some(&b'.')
            && let Some(end) = self.scan_lnum(p + 1)
        {
            p = end;
        }
        if matches!(self.bytes.get(p), Some(b'e' | b'E')) {
            let mut q = p + 1;
            if matches!(self.bytes.get(q), Some(b'+' | b'-')) {
                q += 1;
            }
            if let Some(end) = self.scan_lnum(q) {
                p = end;
            }
        }
        Some(p)
    }
}

/// `0 + str_replace('_', '', $text)`: an integer when it has no fraction or
/// exponent and fits an `i64`, a float otherwise.
pub(super) fn number_value(text: &str) -> TokenValue {
    let clean: String = text.chars().filter(|&c| c != '_').collect();
    if !clean.contains(['.', 'e', 'E'])
        && let Ok(i) = clean.parse::<i64>()
    {
        return TokenValue::Int(i);
    }
    TokenValue::Float(clean.parse::<f64>().unwrap_or(f64::INFINITY))
}
