//! Integration tests: the rules in `spec/index.md`, through the public API.

// RCA-EXC-5: test code may use plain operators, `unwrap` and `expect`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::string_slice,
    clippy::arithmetic_side_effects,
    clippy::default_numeric_fallback,
    reason = "RCA-EXC-5: test code may use plain operators, unwrap and expect"
)]

use hl7_core::v2::{Severity, Version};
use hl7_fake::{Generator, Kind};

/// The ER7 of `count` messages from a generator seeded with `seed`.
fn run(seed: u64, version: Version, count: usize) -> Vec<String> {
    let mut generator = Generator::new(seed, version);
    Kind::ALL
        .iter()
        .cycle()
        .take(count)
        .map(|&kind| generator.message(kind).unwrap().to_er7())
        .collect()
}

#[test]
fn the_same_seed_gives_the_same_messages() {
    assert_eq!(run(42, Version::V2_5, 25), run(42, Version::V2_5, 25));
    assert_ne!(run(42, Version::V2_5, 25), run(43, Version::V2_5, 25));
    // Each message is numbered by the generator that made it.
    let mut generator = Generator::new(1, Version::V2_5);
    assert_eq!(generator.count(), 0);
    generator.message(Kind::AdtA01).unwrap();
    generator.message(Kind::OruR01).unwrap();
    assert_eq!(generator.count(), 2);
}

#[test]
fn every_kind_validates_under_every_release() {
    for &version in hl7_core::v2::version::ALL {
        for text in run(7, version, 50) {
            let message = hl7_core::v2::parse(&text).unwrap();
            let errors: Vec<_> = message
                .validate()
                .into_iter()
                .filter(|diagnostic| diagnostic.severity == Severity::Error)
                .collect();
            assert!(errors.is_empty(), "{version}: {errors:?}\n{text}");
            assert_eq!(message.version(), version, "{text}");
        }
    }
}

#[test]
fn messages_are_marked_as_test_traffic_and_made_up() {
    let mut generator = Generator::new(0, Version::V2_5);
    for (number, kind) in (1..).zip(Kind::ALL.iter().cycle().take(20)) {
        let message = generator.message(*kind).unwrap();
        let get = |path: &str| message.get(path).unwrap().unwrap_or_default();
        assert_eq!(get("MSH-11"), "T");
        assert_eq!(get("MSH-3"), "HL7-FAKE");
        assert_eq!(get("MSH-4"), "SYNTHETIC");
        assert_eq!(get("MSH-5"), "RECEIVER");
        assert_eq!(get("MSH-6"), "SYNTHETIC");
        assert_eq!(get("MSH-10"), format!("SYN{number:08}"));
        assert_eq!(get("PID-3.4"), "SYNTHETIC");
        assert_eq!(get("PID-3.1").len(), 9);
        let phone = get("PID-13.1");
        assert!(phone.starts_with("(555)555-01"), "{phone}");
        let birth: u32 = get("PID-7")[..4].parse().unwrap();
        assert!((1930..=2020).contains(&birth), "{birth}");
        assert!(get("MSH-7").starts_with("2026"));
    }
}

#[test]
fn each_kind_has_its_structure_and_segments() {
    let mut generator = Generator::new(3, Version::V2_5);
    for kind in Kind::ALL {
        let message = generator.message(kind).unwrap();
        let names: Vec<String> = message
            .segments()
            .map(|segment| segment.name.clone())
            .collect();
        let (code, trigger) = kind.code_and_trigger();
        assert_eq!(message.get("MSH-9.1").unwrap().as_deref(), Some(code));
        assert_eq!(message.get("MSH-9.2").unwrap().as_deref(), Some(trigger));
        match kind {
            Kind::AdtA01 | Kind::AdtA04 | Kind::AdtA08 => {
                assert_eq!(names, ["MSH", "EVN", "PID", "PV1"]);
                assert_eq!(message.structure_id(), "ADT_A01");
            }
            Kind::OrmO01 => assert_eq!(names, ["MSH", "PID", "PV1", "ORC", "OBR"]),
            Kind::OruR01 => {
                assert_eq!(names[..4], ["MSH", "PID", "PV1", "OBR"]);
                assert!(names.len() > 4 && names[4..].iter().all(|name| name == "OBX"));
                assert_eq!(message.get("OBX-2").unwrap().as_deref(), Some("NM"));
                assert_eq!(message.get("OBX-3.3").unwrap().as_deref(), Some("LN"));
                let flag = message.get("OBX-8").unwrap().unwrap();
                assert!(["L", "N", "H"].contains(&flag.as_str()), "{flag}");
            }
        }
    }
}

#[test]
fn kinds_read_with_a_caret_or_an_underscore() {
    for kind in Kind::ALL {
        assert_eq!(kind.name().parse::<Kind>().unwrap(), kind);
        assert_eq!(kind.name().replace('^', "_").parse::<Kind>().unwrap(), kind);
        assert_eq!(kind.name().to_lowercase().parse::<Kind>().unwrap(), kind);
        assert_eq!(kind.to_string(), kind.name());
    }
    let error = "ADT^A99".parse::<Kind>().unwrap_err();
    assert!(error.to_string().contains("ADT^A99"), "{error}");
}

#[test]
fn a_generator_reports_its_seed_and_release_and_iterates_kinds_in_turn() {
    let mut generator = Generator::new(77, Version::V2_4);
    assert_eq!(generator.seed(), 77);
    assert_eq!(generator.version(), Version::V2_4);
    let kinds = [Kind::OrmO01, Kind::AdtA04];
    let feed: Vec<_> = generator
        .messages(&kinds)
        .take(5)
        .collect::<Result<_, _>>()
        .unwrap();
    let codes: Vec<String> = feed
        .iter()
        .map(|message| message.get("MSH-9.2").unwrap().unwrap())
        .collect();
    assert_eq!(codes, ["O01", "A04", "O01", "A04", "O01"]);
    assert_eq!(generator.count(), 5);
    // The iterator draws from the same sequence as calling message() by hand.
    let mut by_hand = Generator::new(77, Version::V2_4);
    for (index, message) in feed.iter().enumerate() {
        let expected = by_hand.message(kinds[index % 2]).unwrap();
        assert_eq!(message.to_er7(), expected.to_er7());
    }
    // No kinds, no messages.
    assert_eq!(generator.messages(&[]).count(), 0);
}

#[test]
fn results_are_observed_no_later_than_they_are_sent() {
    for seed in 0..100 {
        let mut generator = Generator::new(seed, Version::V2_5);
        let message = generator.message(Kind::OruR01).unwrap();
        let sent = message.get("MSH-7").unwrap().unwrap();
        for path in ["OBR-7", "OBX-14"] {
            let observed = message.get(path).unwrap().unwrap();
            assert_eq!(observed.len(), 14, "seed {seed}: {path} {observed:?}");
            assert!(observed <= sent, "seed {seed}: {path} {observed} > {sent}");
        }
    }
}

#[test]
fn abnormal_flags_agree_with_the_value_and_reference_range() {
    // Enough seeds that values land on both ends of the reference ranges.
    let (mut on_low, mut on_high) = (false, false);
    for seed in 0..2000 {
        let mut generator = Generator::new(seed, Version::V2_5);
        let message = generator.message(Kind::OruR01).unwrap();
        let values = message.get_all("OBX-5").unwrap();
        let ranges = message.get_all("OBX-7").unwrap();
        let flags = message.get_all("OBX-8").unwrap();
        for ((value, range), flag) in values.iter().zip(&ranges).zip(&flags) {
            let value: f64 = value.parse().unwrap();
            let (low, high) = range.split_once('-').unwrap();
            let (low, high): (f64, f64) = (low.parse().unwrap(), high.parse().unwrap());
            let expected = if value < low {
                "L"
            } else if value > high {
                "H"
            } else {
                "N"
            };
            assert_eq!(flag, expected, "seed {seed}: {value} in {range}");
            on_low |= value.total_cmp(&low).is_eq();
            on_high |= value.total_cmp(&high).is_eq();
        }
    }
    assert!(on_low && on_high, "no value landed on a range boundary");
}

#[test]
fn zip_codes_have_five_digits() {
    let mut generator = Generator::new(0, Version::V2_5);
    for message in generator.messages(&[Kind::AdtA01]).take(500) {
        let zip = message.unwrap().get("PID-11.5").unwrap().unwrap();
        let digits = zip.chars().filter(char::is_ascii_digit).count();
        assert!(zip.len() == 5 && digits == 5, "{zip:?}");
    }
}
