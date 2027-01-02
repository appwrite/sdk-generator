//! Float to string, the way PHP prints it (`precision=14`, `serialize_precision=-1`).

/// Appends a PHP-style decimal layout of `digits` to the output.
fn layout_into(
    out: &mut String,
    neg: bool,
    digits: &[u8],
    exp10: i32,
    ndigit: i32,
    zero_frac: bool,
) {
    use std::fmt::Write as _;

    let decpt = exp10 + 1;
    out.reserve(24);
    if neg {
        out.push('-');
    }
    let n = digits.len() as i32;
    let push_digits = |out: &mut String, digits: &[u8]| {
        for &digit in digits {
            out.push(char::from(digit));
        }
    };
    if decpt < -3 || decpt > ndigit {
        out.push(char::from(digits[0]));
        out.push('.');
        if n > 1 {
            push_digits(out, &digits[1..]);
        } else {
            out.push('0');
        }
        out.push('E');
        out.push(if exp10 < 0 { '-' } else { '+' });
        let _ = write!(out, "{}", exp10.abs());
    } else if decpt <= 0 {
        out.push_str("0.");
        for _ in 0..(-decpt) {
            out.push('0');
        }
        push_digits(out, digits);
    } else if n <= decpt {
        push_digits(out, digits);
        for _ in 0..(decpt - n) {
            out.push('0');
        }
        if zero_frac {
            out.push_str(".0");
        }
    } else {
        push_digits(out, &digits[..decpt as usize]);
        out.push('.');
        push_digits(out, &digits[decpt as usize..]);
    }
}

#[derive(Default)]
struct Scientific {
    digits: [u8; 32],
    len: usize,
    exp: i32,
    exp_negative: bool,
    exponent: bool,
}

impl std::fmt::Write for Scientific {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        for byte in text.bytes() {
            if byte == b'e' || byte == b'E' {
                self.exponent = true;
            } else if self.exponent {
                match byte {
                    b'-' => self.exp_negative = true,
                    b'+' => {}
                    b'0'..=b'9' => {
                        self.exp = self
                            .exp
                            .saturating_mul(10)
                            .saturating_add(i32::from(byte - b'0'));
                    }
                    _ => {}
                }
            } else if byte.is_ascii_digit() && self.len < self.digits.len() {
                self.digits[self.len] = byte;
                self.len += 1;
            }
        }
        Ok(())
    }
}

fn scientific(f: f64, precision: usize) -> Scientific {
    use std::fmt::Write as _;

    let mut parts = Scientific::default();
    let _ = write!(parts, "{f:.precision$e}");
    if parts.exp_negative {
        parts.exp = -parts.exp;
    }
    while parts.len > 1 && parts.digits[parts.len - 1] == b'0' {
        parts.len -= 1;
    }
    parts
}

fn split_sci(s: &str) -> (String, i32) {
    let (mant, exp) = s.split_once('e').unwrap_or((s, "0"));
    let digits: String = mant.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    (digits.to_owned(), exp.parse().unwrap_or(0))
}

fn special(f: f64) -> Option<String> {
    if f.is_nan() {
        Some("NAN".into())
    } else if f.is_infinite() {
        Some(if f < 0.0 { "-INF" } else { "INF" }.into())
    } else {
        None
    }
}

/// `(string) $float` with `precision=14`.
pub fn float_to_string(f: f64) -> String {
    let mut out = String::with_capacity(24);
    float_to_string_into(f, &mut out);
    out
}

/// Appends `(string) $float` with `precision=14` directly to an output buffer.
pub(crate) fn float_to_string_into(f: f64, out: &mut String) {
    if f.is_nan() {
        out.push_str("NAN");
    } else if f.is_infinite() {
        out.push_str(if f < 0.0 { "-INF" } else { "INF" });
    } else if f == 0.0 {
        out.push_str(if f.is_sign_negative() { "-0" } else { "0" });
    } else {
        let parts = scientific(f.abs(), 13);
        layout_into(
            out,
            f < 0.0,
            &parts.digits[..parts.len],
            parts.exp,
            14,
            false,
        );
    }
}

/// `var_export($float)` / `json_encode` with `serialize_precision=-1` (shortest
/// round-trip digits). `zero_frac` keeps `.0` on integral values (`var_export`).
pub fn float_repr(f: f64, zero_frac: bool) -> String {
    if let Some(s) = special(f) {
        return s;
    }
    if f == 0.0 {
        let z = if zero_frac { "0.0" } else { "0" };
        return if f.is_sign_negative() {
            format!("-{z}")
        } else {
            z.into()
        };
    }
    let (digits, exp) = split_sci(&format!("{:e}", f.abs()));
    let mut out = String::with_capacity(32);
    layout_into(&mut out, f < 0.0, digits.as_bytes(), exp, 17, zero_frac);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precision_14() {
        assert_eq!(float_to_string(1.5), "1.5");
        assert_eq!(float_to_string(1.0), "1");
        assert_eq!(float_to_string(0.1 + 0.2), "0.3");
        assert_eq!(float_to_string(1e14), "1.0E+14");
        assert_eq!(float_to_string(99_999_999_999_999.0), "99999999999999");
        assert_eq!(float_to_string(1e-5), "1.0E-5");
        assert_eq!(float_to_string(0.0001), "0.0001");
        assert_eq!(float_to_string(-0.0), "-0");
        assert_eq!(
            float_to_string(123_456_789_012_345_678.0),
            "1.2345678901235E+17"
        );
        assert_eq!(float_to_string(f64::NAN), "NAN");
        assert_eq!(float_to_string(f64::NEG_INFINITY), "-INF");
        assert_eq!(float_to_string(-2.5), "-2.5");
    }

    #[test]
    fn shortest_repr() {
        assert_eq!(float_repr(0.1 + 0.2, true), "0.30000000000000004");
        assert_eq!(float_repr(1e15, true), "1000000000000000.0");
        assert_eq!(float_repr(1e15, false), "1000000000000000");
        assert_eq!(float_repr(1e17, true), "1.0E+17");
        assert_eq!(float_repr(-0.0, true), "-0.0");
        assert_eq!(float_repr(0.0, false), "0");
        assert_eq!(float_repr(1.5, true), "1.5");
        assert_eq!(float_repr(f64::INFINITY, true), "INF");
        assert_eq!(float_repr(1e100, true), "1.0E+100");
    }
}
