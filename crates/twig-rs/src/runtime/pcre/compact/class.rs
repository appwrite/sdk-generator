//! Character classes (`[...]`) and `\p{..}` properties.

use super::ast::{Class, Item, Kind, Node};
use super::parser::{Fail, Parser};

const ALPHA: &[(char, char)] = &[('a', 'z'), ('A', 'Z')];
const DIGIT: &[(char, char)] = &[('0', '9')];
const ALNUM: &[(char, char)] = &[('a', 'z'), ('A', 'Z'), ('0', '9')];
const UPPER: &[(char, char)] = &[('A', 'Z')];
const LOWER: &[(char, char)] = &[('a', 'z')];
const SPACE: &[(char, char)] = &[('\t', '\r'), (' ', ' ')];
const BLANK: &[(char, char)] = &[('\t', '\t'), (' ', ' ')];
const PUNCT: &[(char, char)] = &[('!', '/'), (':', '@'), ('[', '`'), ('{', '~')];
const XDIGIT: &[(char, char)] = &[('0', '9'), ('a', 'f'), ('A', 'F')];
const CNTRL: &[(char, char)] = &[('\0', '\u{1F}'), ('\u{7F}', '\u{7F}')];
const PRINT: &[(char, char)] = &[(' ', '~')];
const GRAPH: &[(char, char)] = &[('!', '~')];
const WORD: &[(char, char)] = &[('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')];
const ASCII: &[(char, char)] = &[('\0', '\u{7F}')];

fn posix(name: &str) -> Option<&'static [(char, char)]> {
    Some(match name {
        "alpha" => ALPHA,
        "digit" => DIGIT,
        "alnum" => ALNUM,
        "upper" => UPPER,
        "lower" => LOWER,
        "space" => SPACE,
        "blank" => BLANK,
        "punct" => PUNCT,
        "xdigit" => XDIGIT,
        "cntrl" => CNTRL,
        "print" => PRINT,
        "graph" => GRAPH,
        "word" => WORD,
        "ascii" => ASCII,
        _ => return None,
    })
}

pub(super) fn property(p: &mut Parser, negate: bool) -> Result<(Kind, bool), Fail> {
    let mut name = String::new();
    let mut negate = negate;
    if p.peek() == Some('{') {
        p.pos += 1;
        if p.peek() == Some('^') {
            p.pos += 1;
            negate = !negate;
        }
        loop {
            match p.next() {
                Some('}') => break,
                Some(c) => name.push(c),
                None => return Err(p.syntax("malformed \\P or \\p sequence")),
            }
        }
    } else if let Some(c) = p.next() {
        name.push(c);
    } else {
        return Err(p.syntax("malformed \\P or \\p sequence"));
    }
    let kind = match name.as_str() {
        "L" | "L&" | "Letter" => Kind::Letter,
        "Lu" | "Uppercase_Letter" => Kind::Upper,
        "Ll" | "Lowercase_Letter" => Kind::Lower,
        "N" | "Number" => Kind::Number,
        "Nd" | "Decimal_Number" => Kind::Digit,
        "Han" => Kind::Han,
        other => {
            return Err(Fail::Unsupported(format!(
                "Unicode property \\p{{{other}}} (supported: L, Lu, Ll, N, Nd, Han)"
            )));
        }
    };
    Ok((kind, negate))
}

enum Esc {
    Item(Item),
    Char(char),
}

fn class_escape(p: &mut Parser) -> Result<Esc, Fail> {
    let Some(c) = p.next() else {
        return Err(p.syntax("\\ at end of pattern"));
    };
    let kind = |k, neg| Ok(Esc::Item(Item::Kind(k, neg)));
    match c {
        'd' | 'D' => kind(Kind::Digit, c == 'D'),
        'w' | 'W' => kind(Kind::Word, c == 'W'),
        's' | 'S' => kind(Kind::Space, c == 'S'),
        'h' | 'H' => kind(Kind::HSpace, c == 'H'),
        'v' | 'V' => kind(Kind::VSpace, c == 'V'),
        'p' | 'P' => {
            let (k, neg) = property(p, c == 'P')?;
            kind(k, neg)
        }
        'b' => Ok(Esc::Char('\u{8}')),
        'E' => Ok(Esc::Char('E')),
        c => p.char_escape(c).map(Esc::Char),
    }
}

fn posix_item(p: &mut Parser) -> Result<Option<Item>, Fail> {
    let start = p.pos;
    p.pos += 1;
    let negated = p.peek() == Some('^');
    p.pos += usize::from(negated);
    let mut name = String::new();
    while let Some(c) = p.peek().filter(char::is_ascii_alphabetic) {
        name.push(c);
        p.pos += 1;
    }
    if p.peek() == Some(':') && p.chars.get(p.pos + 1) == Some(&']') {
        p.pos += 2;
        return match posix(&name) {
            Some(r) => Ok(Some(Item::Ranges(r, negated))),
            None => Err(p.syntax("unknown POSIX class name")),
        };
    }
    p.pos = start;
    Ok(None)
}

pub(super) fn parse_class(p: &mut Parser) -> Result<Node, Fail> {
    let negated = p.peek() == Some('^');
    p.pos += usize::from(negated);
    let mut items = Vec::new();
    let mut first = true;
    loop {
        let Some(c) = p.next() else {
            return Err(p.syntax("missing terminating ] for character class"));
        };
        if c == ']' && !first {
            break;
        }
        first = false;
        let lo = match c {
            '[' if p.peek() == Some(':') => {
                if let Some(item) = posix_item(p)? {
                    items.push(item);
                    continue;
                }
                '['
            }
            '\\' => match class_escape(p)? {
                Esc::Item(item) => {
                    items.push(item);
                    continue;
                }
                Esc::Char(ch) => ch,
            },
            c => c,
        };
        let dash = p.peek() == Some('-') && !matches!(p.chars.get(p.pos + 1), None | Some(']'));
        if !dash {
            items.push(Item::Range(lo, lo));
            continue;
        }
        p.pos += 1;
        let hi = match p.next() {
            Some('\\') => match class_escape(p)? {
                Esc::Char(ch) => ch,
                Esc::Item(item) => {
                    items.push(Item::Range(lo, lo));
                    items.push(Item::Range('-', '-'));
                    items.push(item);
                    continue;
                }
            },
            Some(h) => h,
            None => return Err(p.syntax("missing terminating ] for character class")),
        };
        if hi < lo {
            return Err(p.syntax("range out of order in character class"));
        }
        items.push(Item::Range(lo, hi));
    }
    Ok(Node::Class(Class {
        items,
        negated,
        icase: p.flags.i,
    }))
}
