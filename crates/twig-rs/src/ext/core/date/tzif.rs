//! Minimal RFC 8536 TZif and POSIX-TZ reader used by the date extension.

use super::civil::{Local, civil_from_days};
use super::posix::{PosixTz, parse_posix};
use super::zone::OffsetInfo;

#[derive(Debug, Clone)]
pub(super) struct LocalType {
    pub(super) utoff: i32,
    pub(super) is_dst: bool,
    pub(super) abbr: String,
}
#[derive(Debug, Clone)]
pub(super) struct Tzif {
    transitions: Vec<i64>,
    transition_types: Vec<u8>,
    types: Vec<LocalType>,
    pre_transition_type: usize,
    posix: Option<PosixTz>,
}
#[derive(Clone, Copy)]
struct Counts {
    isut: usize,
    isstd: usize,
    leap: usize,
    time: usize,
    kind: usize,
    chars: usize,
}

impl Tzif {
    pub(super) fn parse(bytes: &[u8]) -> Result<Tzif, String> {
        let (version, counts) = header(bytes, 0)?;
        let (first, end) = parse_block(bytes, 44, counts, 4)?;
        if version == 0 {
            return Ok(first);
        }
        let (wide_version, wide_counts) = header(bytes, end)?;
        if wide_version != version {
            return Err("inconsistent TZif versions".to_owned());
        }
        let (mut tz, end) = parse_block(bytes, end + 44, wide_counts, 8)?;
        let footer = bytes
            .get(end..)
            .ok_or_else(|| "truncated TZif footer".to_owned())?;
        if footer.len() < 2 || footer.first() != Some(&b'\n') || footer.last() != Some(&b'\n') {
            return Err("invalid TZif footer".to_owned());
        }
        let footer = std::str::from_utf8(&footer[1..footer.len() - 1])
            .map_err(|_| "invalid TZif footer encoding".to_owned())?;
        tz.posix = if footer.is_empty() {
            None
        } else {
            Some(parse_posix(footer)?)
        };
        Ok(tz)
    }

    pub(super) fn utc() -> Tzif {
        Tzif {
            transitions: Vec::new(),
            transition_types: Vec::new(),
            types: vec![LocalType {
                utoff: 0,
                is_dst: false,
                abbr: "UTC".to_owned(),
            }],
            pre_transition_type: 0,
            posix: None,
        }
    }

    pub(super) fn offset_info(&self, timestamp: i64) -> OffsetInfo {
        if let Some(posix) = &self.posix
            && (self.transitions.is_empty()
                || self
                    .transitions
                    .last()
                    .is_some_and(|last| timestamp >= *last))
        {
            let (abbreviation, offset, dst) = posix.info_at(timestamp);
            return OffsetInfo {
                offset: i64::from(offset),
                dst,
                abbreviation,
            };
        }
        let index = self.transitions.partition_point(|time| *time <= timestamp);
        let kind = if index == 0 {
            self.pre_transition_type
        } else {
            usize::from(self.transition_types[index - 1])
        };
        let local_type = &self.types[kind];
        OffsetInfo {
            offset: i64::from(local_type.utoff),
            dst: local_type.is_dst,
            abbreviation: local_type.abbr.clone(),
        }
    }

    fn offset_at(&self, timestamp: i64) -> i64 {
        if let Some(posix) = &self.posix
            && (self.transitions.is_empty()
                || self
                    .transitions
                    .last()
                    .is_some_and(|last| timestamp >= *last))
        {
            return i64::from(posix.offset_at(timestamp));
        }
        let index = self.transitions.partition_point(|time| *time <= timestamp);
        let kind = if index == 0 {
            self.pre_transition_type
        } else {
            usize::from(self.transition_types[index - 1])
        };
        i64::from(self.types[kind].utoff)
    }

    fn offsets(&self) -> impl Iterator<Item = i64> + '_ {
        self.types
            .iter()
            .map(|local_type| i64::from(local_type.utoff))
            .chain(self.posix.iter().flat_map(PosixTz::offsets))
    }

    pub(super) fn local_to_timestamp(&self, local: &Local) -> i64 {
        let wall = local.as_utc_seconds();
        let mut first = None;
        for offset in self.offsets() {
            let candidate = wall.saturating_sub(offset);
            if self.offset_at(candidate) == offset {
                first = Some(first.map_or(candidate, |old: i64| old.min(candidate)));
            }
        }
        if let Some(timestamp) = first {
            return timestamp;
        }
        for offset in self.offsets() {
            let index = self
                .transitions
                .partition_point(|time| *time < wall.saturating_sub(offset));
            for transition in [
                index.checked_sub(1),
                (index < self.transitions.len()).then_some(index),
            ]
            .into_iter()
            .flatten()
            {
                if let Some(timestamp) = self.transition_gap(wall, transition) {
                    return timestamp;
                }
            }
        }
        if let Some(posix) = &self.posix {
            let (year, _, _) = civil_from_days(wall.div_euclid(86_400));
            for candidate_year in [year.saturating_sub(1), year, year.saturating_add(1)] {
                if let Some(events) = posix.transitions_in(candidate_year) {
                    for (at, old, new, _) in events {
                        if let Some(timestamp) = gap_timestamp(wall, at, old, new)
                            && self
                                .transitions
                                .last()
                                .is_none_or(|last| timestamp >= *last)
                        {
                            return timestamp;
                        }
                    }
                }
            }
        }
        wall.saturating_sub(self.offset_at(wall))
    }

    fn transition_gap(&self, wall: i64, index: usize) -> Option<i64> {
        let at = *self.transitions.get(index)?;
        let old_index = if index == 0 {
            self.pre_transition_type
        } else {
            usize::from(*self.transition_types.get(index - 1)?)
        };
        let new_index = usize::from(*self.transition_types.get(index)?);
        gap_timestamp(
            wall,
            at,
            i64::from(self.types.get(old_index)?.utoff),
            i64::from(self.types.get(new_index)?.utoff),
        )
    }
}

fn gap_timestamp(wall: i64, at: i64, old: i64, new: i64) -> Option<i64> {
    (new > old && wall >= at.saturating_add(old) && wall < at.saturating_add(new))
        .then(|| wall.saturating_sub(old))
}

fn header(bytes: &[u8], at: usize) -> Result<(u8, Counts), String> {
    let end = at
        .checked_add(44)
        .ok_or_else(|| "invalid TZif header".to_owned())?;
    let header = bytes
        .get(at..end)
        .ok_or_else(|| "truncated TZif header".to_owned())?;
    if header.get(..4) != Some(b"TZif") {
        return Err("invalid TZif magic".to_owned());
    }
    let version = header[4];
    if !matches!(version, 0 | b'2' | b'3') {
        return Err("unsupported TZif version".to_owned());
    }
    let count = |index: usize| -> Result<usize, String> {
        let raw: [u8; 4] = header
            .get(index..index + 4)
            .ok_or_else(|| "truncated TZif counts".to_owned())?
            .try_into()
            .map_err(|_| "invalid TZif count".to_owned())?;
        usize::try_from(u32::from_be_bytes(raw)).map_err(|_| "invalid TZif count".to_owned())
    };
    let counts = Counts {
        isut: count(20)?,
        isstd: count(24)?,
        leap: count(28)?,
        time: count(32)?,
        kind: count(36)?,
        chars: count(40)?,
    };
    if counts.kind == 0
        || counts.kind > 256
        || counts.chars == 0
        || (counts.isstd != 0 && counts.isstd != counts.kind)
        || (counts.isut != 0 && counts.isut != counts.kind)
    {
        return Err("invalid TZif counts".to_owned());
    }
    Ok((version, counts))
}

fn parse_block(
    bytes: &[u8],
    start: usize,
    counts: Counts,
    width: usize,
) -> Result<(Tzif, usize), String> {
    let len = counts
        .time
        .checked_mul(width)
        .and_then(|length| length.checked_add(counts.time))
        .and_then(|length| length.checked_add(counts.kind.checked_mul(6)?))
        .and_then(|length| length.checked_add(counts.chars))
        .and_then(|length| length.checked_add(counts.leap.checked_mul(width + 4)?))
        .and_then(|length| length.checked_add(counts.isstd))
        .and_then(|length| length.checked_add(counts.isut))
        .ok_or_else(|| "oversized TZif block".to_owned())?;
    let end = start
        .checked_add(len)
        .ok_or_else(|| "oversized TZif block".to_owned())?;
    if bytes.get(start..end).is_none() {
        return Err("truncated TZif data block".to_owned());
    }
    let mut at = start;
    let mut transitions = Vec::with_capacity(counts.time);
    for _ in 0..counts.time {
        let raw = take(bytes, &mut at, width)?;
        transitions.push(if width == 4 {
            i64::from(i32::from_be_bytes(
                raw.try_into()
                    .map_err(|_| "invalid transition".to_owned())?,
            ))
        } else {
            i64::from_be_bytes(
                raw.try_into()
                    .map_err(|_| "invalid transition".to_owned())?,
            )
        });
    }
    if transitions.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err("unordered TZif transitions".to_owned());
    }
    let transition_types = take(bytes, &mut at, counts.time)?.to_vec();
    if transition_types
        .iter()
        .any(|index| usize::from(*index) >= counts.kind)
    {
        return Err("invalid TZif transition type".to_owned());
    }
    let mut raw_types = Vec::with_capacity(counts.kind);
    for _ in 0..counts.kind {
        let raw = take(bytes, &mut at, 6)?;
        let offset = i32::from_be_bytes(
            raw[..4]
                .try_into()
                .map_err(|_| "invalid local type".to_owned())?,
        );
        let dst = raw[4];
        let abbreviation = usize::from(raw[5]);
        if dst > 1 || abbreviation >= counts.chars {
            return Err("invalid TZif local type".to_owned());
        }
        raw_types.push((offset, dst == 1, abbreviation));
    }
    let chars = take(bytes, &mut at, counts.chars)?;
    let mut types = Vec::with_capacity(counts.kind);
    for (offset, is_dst, index) in raw_types {
        let suffix = chars
            .get(index..)
            .ok_or_else(|| "invalid TZif abbreviation index".to_owned())?;
        let size = suffix
            .iter()
            .position(|byte| *byte == 0)
            .ok_or_else(|| "unterminated TZif abbreviation".to_owned())?;
        let abbreviation = std::str::from_utf8(&suffix[..size])
            .map_err(|_| "invalid TZif abbreviation".to_owned())?;
        types.push(LocalType {
            utoff: offset,
            is_dst,
            abbr: abbreviation.to_owned(),
        });
    }
    let leap_len = counts
        .leap
        .checked_mul(width + 4)
        .ok_or_else(|| "oversized TZif leap table".to_owned())?;
    take(bytes, &mut at, leap_len)?;
    let standard = take(bytes, &mut at, counts.isstd)?;
    let utc = take(bytes, &mut at, counts.isut)?;
    if standard.iter().chain(utc).any(|flag| *flag > 1) {
        return Err("invalid TZif indicator".to_owned());
    }
    Ok((
        Tzif {
            transitions,
            transition_types,
            types,
            pre_transition_type: 0,
            posix: None,
        },
        end,
    ))
}

fn take<'a>(bytes: &'a [u8], at: &mut usize, len: usize) -> Result<&'a [u8], String> {
    let end = at
        .checked_add(len)
        .ok_or_else(|| "oversized TZif field".to_owned())?;
    let slice = bytes
        .get(*at..end)
        .ok_or_else(|| "truncated TZif data block".to_owned())?;
    *at = end;
    Ok(slice)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ext::core::date::Zone;
    use crate::ext::core::date::tzif_test_support::tzif;

    #[test]
    fn utc_fixed_offset_and_transition_tables() {
        let utc = Tzif::utc();
        assert_eq!(
            (
                utc.offset_info(0).offset,
                utc.offset_info(0).abbreviation.as_str()
            ),
            (0, "UTC")
        );
        let fixed = tzif(0, &[], &[(3600, 0, 0)], b"FIX\0", None);
        let fixed = Tzif::parse(&fixed).expect("fixed TZif");
        assert_eq!(
            (
                fixed.offset_info(0).offset,
                fixed.offset_info(0).abbreviation.as_str()
            ),
            (3600, "FIX")
        );

        let transitions = tzif(
            0,
            &[(100, 1)],
            &[(0, 0, 0), (3600, 1, 4)],
            b"STD\0DST\0",
            None,
        );
        let zone = Tzif::parse(&transitions).expect("transition TZif");
        assert_eq!(zone.offset_info(99).offset, 0);
        assert_eq!(zone.offset_info(100).offset, 3600);
        assert_eq!(
            zone.local_to_timestamp(&Local::from_utc_seconds(200, 0)),
            200
        );
    }

    #[test]
    fn type_zero_is_used_before_transitions_and_without_transitions() {
        let types = [(7200, 1, 0), (3600, 0, 4)];
        let without_transitions = tzif(b'2', &[], &types, b"DST\0STD\0", None);
        let before_transitions = tzif(0, &[(100, 1)], &types, b"DST\0STD\0", None);
        for bytes in [&without_transitions, &before_transitions] {
            let zone = Tzif::parse(bytes).expect("TZif with type zero DST");
            let info = zone.offset_info(0);
            assert_eq!(
                (info.offset, info.dst, info.abbreviation.as_str()),
                (7200, true, "DST")
            );
        }
        let zone = Tzif::parse(&before_transitions).expect("TZif with first transition");
        assert_eq!(zone.offset_info(99).offset, 7200);
        assert_eq!(zone.offset_info(100).offset, 3600);
    }

    #[test]
    fn malformed_tzif_blocks_and_footer_are_rejected() {
        let valid = tzif(0, &[], &[(0, 0, 0)], b"UTC\0", None);
        let mut bad_magic = valid.clone();
        bad_magic[0] = b'X';
        let mut truncated = valid.clone();
        truncated.pop();
        let invalid_type_index = tzif(0, &[(100, 1)], &[(0, 0, 0)], b"UTC\0", None);
        let invalid_abbreviation_index = tzif(0, &[], &[(0, 0, 4)], b"UTC\0", None);
        let mut missing_footer_newline = tzif(b'2', &[], &[(0, 0, 0)], b"UTC\0", Some("UTC0"));
        missing_footer_newline.pop();
        let cases = [
            ("bad magic", bad_magic),
            ("truncated data block", truncated),
            ("transition type out of range", invalid_type_index),
            (
                "abbreviation index out of range",
                invalid_abbreviation_index,
            ),
            ("missing footer newline", missing_footer_newline),
        ];
        for (description, bytes) in cases {
            assert!(Tzif::parse(&bytes).is_err(), "{description}");
        }
    }

    #[test]
    fn real_zone_gap_and_fold_timestamps() {
        if !std::path::Path::new("/usr/share/zoneinfo").is_dir() {
            return;
        }
        let cases = [
            (
                "Europe/Berlin",
                Local::new(2024, 3, 31, 2, 30, 0, 0),
                1_711_848_600,
            ),
            (
                "Europe/Berlin",
                Local::new(2024, 10, 27, 2, 30, 0, 0),
                1_729_989_000,
            ),
            (
                "America/New_York",
                Local::new(2024, 3, 10, 2, 30, 0, 0),
                1_710_055_800,
            ),
            (
                "America/New_York",
                Local::new(2024, 11, 3, 1, 30, 0, 0),
                1_730_611_800,
            ),
            (
                "Australia/Lord_Howe",
                Local::new(2050, 10, 2, 2, 15, 0, 0),
                2_548_251_900,
            ),
            (
                "Australia/Lord_Howe",
                Local::new(2050, 4, 3, 1, 45, 0, 0),
                2_532_523_500,
            ),
        ];
        for (name, local, expected) in cases {
            let zone = Zone::parse(name).expect("installed test timezone");
            assert_eq!(
                zone.local_to_timestamp(&local),
                expected,
                "{name} {local:?}"
            );
        }
    }
}
