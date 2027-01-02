pub(super) fn tzif(
    version: u8,
    transitions: &[(i64, u8)],
    types: &[(i32, u8, u8)],
    chars: &[u8],
    footer: Option<&str>,
) -> Vec<u8> {
    let mut bytes = Vec::new();
    if version == 0 {
        bytes.extend(header(
            version,
            4,
            transitions.len(),
            types.len(),
            chars.len(),
        ));
        bytes.extend(block(4, transitions, types, chars));
        return bytes;
    }

    bytes.extend(header(version, 4, 0, 1, 4));
    bytes.extend(block(4, &[], &[(0, 0, 0)], b"UTC\0"));
    bytes.extend(header(
        version,
        8,
        transitions.len(),
        types.len(),
        chars.len(),
    ));
    bytes.extend(block(8, transitions, types, chars));
    bytes.push(b'\n');
    if let Some(footer) = footer {
        bytes.extend(footer.as_bytes());
    }
    bytes.push(b'\n');
    bytes
}

fn header(version: u8, _width: usize, times: usize, kinds: usize, chars: usize) -> Vec<u8> {
    let mut bytes = b"TZif".to_vec();
    bytes.push(version);
    bytes.extend([0; 15]);
    for count in [0u32, 0, 0, times as u32, kinds as u32, chars as u32] {
        bytes.extend(count.to_be_bytes());
    }
    bytes
}

fn block(
    width: usize,
    transitions: &[(i64, u8)],
    types: &[(i32, u8, u8)],
    chars: &[u8],
) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (timestamp, _) in transitions {
        if width == 4 {
            bytes.extend((*timestamp as i32).to_be_bytes());
        } else {
            bytes.extend(timestamp.to_be_bytes());
        }
    }
    bytes.extend(transitions.iter().map(|(_, kind)| *kind));
    for (offset, dst, abbreviation) in types {
        bytes.extend(offset.to_be_bytes());
        bytes.extend([*dst, *abbreviation]);
    }
    bytes.extend(chars);
    bytes
}
