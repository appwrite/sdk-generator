//! Numeric strings and float/int casts.

/// A PHP number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Num {
    Int(i64),
    Float(f64),
}

impl Num {
    pub fn to_f64(self) -> f64 {
        match self {
            Num::Int(i) => i as f64,
            Num::Float(f) => f,
        }
    }
}

const WS: [char; 6] = [' ', '\t', '\n', '\r', '\u{0b}', '\u{0c}'];

/// Parses the numeric prefix of a string. The flag is `true` when the whole string
/// is numeric (leading and trailing whitespace allowed), `false` for "leading-numeric"
/// strings such as `"5 apples"`. `None` when there is no numeric prefix at all.
pub fn parse_numeric_prefix(s: &str) -> Option<(Num, bool)> {
    let t = s.trim_start_matches(WS);
    let b = t.as_bytes();
    let mut i = 0;
    if matches!(b.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    let int_start = i;
    while b.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    let int_digits = i - int_start;
    let mut is_float = false;
    let mut frac_digits = 0;
    if b.get(i) == Some(&b'.') {
        let mut j = i + 1;
        while b.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        frac_digits = j - i - 1;
        if int_digits > 0 || frac_digits > 0 {
            is_float = true;
            i = j;
        }
    }
    if int_digits == 0 && frac_digits == 0 {
        return None;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(b.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        let ds = j;
        while b.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        if j > ds {
            is_float = true;
            i = j;
        }
    }
    let text = &t[..i];
    let whole = t[i..].trim_end_matches(WS).is_empty();
    let num = if is_float {
        Num::Float(text.parse::<f64>().ok()?)
    } else {
        match text.parse::<i64>() {
            Ok(v) => Num::Int(v),
            Err(_) => Num::Float(text.parse::<f64>().ok()?),
        }
    };
    Some((num, whole))
}

/// `is_numeric()` for strings.
pub fn is_numeric(s: &str) -> bool {
    matches!(parse_numeric_prefix(s), Some((_, true)))
}

/// `(int) $float` on a 64-bit platform: NaN and infinities are 0, out-of-range
/// values wrap modulo 2^64.
pub fn float_to_int(f: f64) -> i64 {
    if !f.is_finite() {
        return 0;
    }
    let t = f.trunc();
    if (-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&t) {
        return t as i64;
    }
    let two64 = 18_446_744_073_709_551_616.0_f64;
    let mut m = t % two64;
    if m < 0.0 {
        m += two64;
    }
    (m as u64) as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes() {
        assert_eq!(parse_numeric_prefix("12"), Some((Num::Int(12), true)));
        assert_eq!(parse_numeric_prefix(" 1 "), Some((Num::Int(1), true)));
        assert_eq!(
            parse_numeric_prefix("1e3"),
            Some((Num::Float(1000.0), true))
        );
        assert_eq!(parse_numeric_prefix(".5"), Some((Num::Float(0.5), true)));
        assert_eq!(parse_numeric_prefix("5."), Some((Num::Float(5.0), true)));
        assert_eq!(parse_numeric_prefix("5 apples"), Some((Num::Int(5), false)));
        assert_eq!(parse_numeric_prefix("1e"), Some((Num::Int(1), false)));
        assert_eq!(parse_numeric_prefix("-7"), Some((Num::Int(-7), true)));
        assert_eq!(parse_numeric_prefix("abc"), None);
        assert_eq!(parse_numeric_prefix(""), None);
        assert_eq!(parse_numeric_prefix("."), None);
        assert_eq!(parse_numeric_prefix("-"), None);
        assert_eq!(
            parse_numeric_prefix("9223372036854775808"),
            Some((Num::Float(9_223_372_036_854_775_808.0), true))
        );
        assert!(is_numeric("1.5e3") && !is_numeric("1x") && !is_numeric(""));
        assert_eq!(Num::Int(2).to_f64(), 2.0);
    }

    #[test]
    fn float_casts() {
        assert_eq!(float_to_int(1.9), 1);
        assert_eq!(float_to_int(-1.9), -1);
        assert_eq!(float_to_int(f64::NAN), 0);
        assert_eq!(float_to_int(f64::INFINITY), 0);
        assert_eq!(float_to_int(1e30), 5_076_964_154_930_102_272);
        assert_eq!(float_to_int(-1e30), -5_076_964_154_930_102_272);
        assert_eq!(float_to_int(9.223_372_036_854_776e18), i64::MIN);
    }
}
