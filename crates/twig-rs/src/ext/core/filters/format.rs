use super::super::util::text;
use crate::error::Error;
use crate::runtime::{Call, Natives, Params};
use crate::value::{Value, php};

const MAX_FORMAT_WIDTH: usize = 1_048_576;

struct Spec {
    arg: Option<usize>,
    left: bool,
    plus: bool,
    pad: char,
    width: usize,
    precision: Option<usize>,
    conv: char,
}
fn parse_size(value: &str, kind: &str) -> Result<usize, Error> {
    if value.is_empty() {
        return Ok(0);
    }
    let size = value
        .parse::<usize>()
        .map_err(|_| Error::runtime(format!("Format {kind} exceeds the maximum allowed size.")))?;
    if size > MAX_FORMAT_WIDTH {
        return Err(Error::runtime(format!(
            "Format {kind} exceeds the maximum allowed size."
        )));
    }
    Ok(size)
}

fn exp_format(v: f64, prec: usize, upper: bool) -> String {
    let t = format!("{:.*e}", prec, v);
    let (m, e) = t.split_once('e').unwrap_or((&t, "0"));
    let e: i32 = e.parse().unwrap_or(0);
    let r = format!("{m}e{}{}", if e < 0 { '-' } else { '+' }, e.abs());
    if upper { r.to_uppercase() } else { r }
}

fn general(v: f64, prec: usize, upper: bool) -> String {
    let p = prec.max(1);
    if v == 0.0 {
        return "0".into();
    }
    let exp = v.abs().log10().floor() as i32;
    if exp < -4 || exp >= p as i32 {
        let t = exp_format(v, p - 1, upper);
        let (m, e) = t
            .split_once(if upper { 'E' } else { 'e' })
            .unwrap_or((&t, ""));
        let m = if m.contains('.') {
            m.trim_end_matches('0').trim_end_matches('.')
        } else {
            m
        };
        format!("{m}{}{e}", if upper { 'E' } else { 'e' })
    } else {
        let t = format!("{:.*}", (p as i32 - 1 - exp).max(0) as usize, v);
        if t.contains('.') {
            t.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            t
        }
    }
}

fn render(c: &Call<'_, '_>, spec: &Spec, v: &Value) -> Result<String, Error> {
    let max = c
        .interp
        .environment()
        .limits()
        .max_output_bytes
        .min(MAX_FORMAT_WIDTH);
    if spec.width > max || spec.precision.is_some_and(|p| p > max) {
        return Err(c.error("Format width or precision exceeds the maximum allowed size."));
    }
    let body = match spec.conv {
        'd' | 'i' => {
            let i = php::to_int(v);
            if spec.plus && i >= 0 { format!("+{i}") } else { i.to_string() }
        }
        'u' => (php::to_int(v) as u64).to_string(),
        'f' | 'F' => {
            let f = php::to_float(v);
            let t = format!("{:.*}", spec.precision.unwrap_or(6), f);
            if spec.plus && f >= 0.0 { format!("+{t}") } else { t }
        }
        'e' | 'E' => exp_format(php::to_float(v), spec.precision.unwrap_or(6), spec.conv == 'E'),
        'g' | 'G' => general(php::to_float(v), spec.precision.unwrap_or(6), spec.conv == 'G'),
        'x' => format!("{:x}", php::to_int(v) as u64),
        'X' => format!("{:X}", php::to_int(v) as u64),
        'o' => format!("{:o}", php::to_int(v) as u64),
        'b' => format!("{:b}", php::to_int(v) as u64),
        's' => {
            let t = text(c, v)?;
            match spec.precision {
                Some(p) => t.chars().take(p).collect(),
                None => t,
            }
        }
        other => return Err(c.error(format!("An exception has been thrown during the rendering of a template (\"Unknown format specifier \"{other}\"\")."))),
    };
    let len = body.chars().count();
    if len >= spec.width {
        return Ok(body);
    }
    let fill = spec.width - len;
    if spec.left {
        let pad = if spec.pad == '0' { '0' } else { spec.pad };
        return Ok(format!("{body}{}", pad.to_string().repeat(fill)));
    }
    if spec.pad == '0'
        && matches!(spec.conv, 'd' | 'i' | 'f' | 'F' | 'e' | 'E')
        && (body.starts_with('-') || body.starts_with('+'))
    {
        let (sign, rest) = body.split_at(1);
        return Ok(format!("{sign}{}{rest}", "0".repeat(fill)));
    }
    Ok(format!("{}{body}", spec.pad.to_string().repeat(fill)))
}

/// PHP's `sprintf`. The result is bytes: `%c` emits a single raw byte, which may not be UTF-8.
pub(crate) fn sprintf(c: &Call<'_, '_>, fmt: &str, args: &[Value]) -> Result<Value, Error> {
    let chars: Vec<char> = fmt.chars().collect();
    let mut out: Vec<u8> = Vec::new();
    let mut max_missing: Option<usize> = None;
    let (mut i, mut next) = (0, 0usize);
    while i < chars.len() {
        if chars[i] != '%' {
            let mut buf = [0u8; 4];
            out.extend_from_slice(chars[i].encode_utf8(&mut buf).as_bytes());
            i += 1;
            continue;
        }
        i += 1;
        if chars.get(i) == Some(&'%') {
            out.push(b'%');
            i += 1;
            continue;
        }
        let mut spec = Spec {
            arg: None,
            left: false,
            plus: false,
            pad: ' ',
            width: 0,
            precision: None,
            conv: 's',
        };
        let start = i;
        let mut num = String::new();
        while chars.get(i).is_some_and(char::is_ascii_digit) {
            num.push(chars[i]);
            i += 1;
        }
        if chars.get(i) == Some(&'$') && !num.is_empty() {
            let n = num.parse::<usize>().unwrap_or(0);
            if n == 0 || n >= 2_147_483_647 {
                return Err(c.error("An exception has been thrown during the rendering of a template (\"Argument number specifier must be greater than zero and less than 2147483647\")."));
            }
            spec.arg = Some(n - 1);
            i += 1;
        } else {
            i = start;
        }
        loop {
            match chars.get(i) {
                Some('-') => spec.left = true,
                Some('+') => spec.plus = true,
                Some('0') => spec.pad = '0',
                Some(' ') => spec.pad = ' ',
                Some('\'') => {
                    i += 1;
                    spec.pad = chars.get(i).copied().unwrap_or(' ');
                }
                _ => break,
            }
            i += 1;
        }
        let mut w = String::new();
        while chars.get(i).is_some_and(char::is_ascii_digit) {
            w.push(chars[i]);
            i += 1;
        }
        spec.width = parse_size(&w, "width").map_err(|e| c.error(e.to_string()))?;
        if chars.get(i) == Some(&'.') {
            i += 1;
            let mut p = String::new();
            while chars.get(i).is_some_and(char::is_ascii_digit) {
                p.push(chars[i]);
                i += 1;
            }
            spec.precision = Some(parse_size(&p, "precision").map_err(|e| c.error(e.to_string()))?);
        }
        let Some(&conv) = chars.get(i) else {
            return Err(c.error("An exception has been thrown during the rendering of a template (\"Missing format specifier at end of string\")."));
        };
        spec.conv = conv;
        i += 1;
        let idx = spec.arg.unwrap_or_else(|| {
            let n = next;
            next += 1;
            n
        });
        let Some(v) = args.get(idx) else {
            // PHP reports the largest missing argument once the whole format was scanned.
            max_missing = Some(max_missing.map_or(idx, |m| m.max(idx)));
            continue;
        };
        if conv == 'c' {
            out.push(php::to_int(v) as u8);
            continue;
        }
        out.extend_from_slice(render(c, &spec, v)?.as_bytes());
    }
    if let Some(idx) = max_missing {
        return Err(c.error(format!(
            "An exception has been thrown during the rendering of a template (\"{} arguments are required, {} given\").",
            idx + 2,
            args.len() + 1
        )));
    }
    Ok(Value::from_bytes(&out))
}

pub(super) fn register(n: &mut Natives) {
    n.filter("format", Params::new().req("format").variadic(), |c, a| {
        let fmt = text(c, &a[0])?;
        let args: Vec<Value> = a[1]
            .as_array()
            .map(|x| x.values().cloned().collect())
            .unwrap_or_default();
        sprintf(c, &fmt, &args)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_huge_width_and_precision() {
        assert!(parse_size("9999999999", "width").is_err());
        assert!(parse_size("9999999999", "precision").is_err());
    }

    #[test]
    fn accepts_conventional_sizes() {
        assert_eq!(parse_size("1000", "width").unwrap(), 1000);
        assert_eq!(parse_size("1000", "precision").unwrap(), 1000);
    }
}
