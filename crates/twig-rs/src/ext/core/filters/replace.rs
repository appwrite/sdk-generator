use super::super::util::{pairs, s, text};
use crate::runtime::{Natives, Params};

/// `strtr($str, $pairs)`: the longest key matching at each position wins, replacements are not rescanned.
pub(super) fn register(n: &mut Natives) {
    n.filter("replace", Params::new().req("value").req("from"), |c, a| {
        let Some(p) = pairs(c, &a[1]) else {
            return Err(c.error(format!(
                "The \"replace\" filter expects a sequence or a mapping, got \"{}\".",
                a[1].type_name()
            )));
        };
        let mut map: Vec<(String, String)> = Vec::new();
        for (k, v) in p {
            let key = text(c, &k)?;
            if !key.is_empty() {
                map.push((key, text(c, &v)?));
            }
        }
        map.sort_by_key(|(k, _)| std::cmp::Reverse(k.len()));
        let buckets = if map.len() >= 4 {
            let mut buckets: [Vec<usize>; 256] = std::array::from_fn(|_| Vec::new());
            for (index, (key, _)) in map.iter().enumerate() {
                buckets[key.as_bytes()[0] as usize].push(index);
            }
            Some(buckets)
        } else {
            None
        };
        let input = text(c, &a[0])?;
        let mut out = String::with_capacity(input.len());
        let mut i = 0;
        while i < input.len() {
            let rest = &input[i..];
            let replacement = if let Some(buckets) = &buckets {
                buckets[input.as_bytes()[i] as usize]
                    .iter()
                    .map(|&index| &map[index])
                    .find(|(key, _)| rest.starts_with(key.as_str()))
            } else {
                map.iter().find(|(key, _)| rest.starts_with(key.as_str()))
            };
            if let Some((k, v)) = replacement {
                out.push_str(v);
                i += k.len();
            } else if let Some(ch) = rest.chars().next() {
                out.push(ch);
                i += ch.len_utf8();
            }
        }
        Ok(s(out))
    });
}
