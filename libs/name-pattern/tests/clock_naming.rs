//! Clock, seeded random and task file-name tests. Calendar and xorshift expectations come from independent
//! Node (`Date`, the `$TS` xorshift32 source) runs; week numbers follow .NET `CalendarWeekRule.FirstDay` by hand.

use proptest::prelude::*;
use sx_name_pattern::{
    BytesRandom, NameClock, NameParserType, NamingClock, NamingEnv, NamingMetadata, NamingSettings,
    PatternRandom, SeededRandom, get_file_name, name_clock_at, preview_name_pattern,
};

/// `(epoch_ms, offset_minutes)` → `(y, m, d, h, mi, s, ms, weekday, week_of_year, unix_seconds)`.
#[test]
fn name_clock_matches_the_calendar_for_epoch_leap_and_zone_edges() {
    let cases: [(i64, i32, [i64; 10]); 10] = [
        (0, 0, [1970, 1, 1, 0, 0, 0, 0, 4, 1, 0]),
        (
            1_709_996_645_007,
            0,
            [2024, 3, 9, 15, 4, 5, 7, 6, 10, 1_709_996_645],
        ),
        // +09:00 crosses midnight into Sunday 10 March; unix time stays UTC
        (
            1_709_996_645_007,
            540,
            [2024, 3, 10, 0, 4, 5, 7, 0, 10, 1_709_996_645],
        ),
        // One millisecond before the epoch
        (-1, 0, [1969, 12, 31, 23, 59, 59, 999, 3, 53, -1]),
        (-946_728_000_000, 0, [1940, 1, 1, 12, 0, 0, 0, 1, 1, -946_728_000]),
        // Leap day, last millisecond
        (
            951_868_799_999,
            0,
            [2000, 2, 29, 23, 59, 59, 999, 2, 10, 951_868_799],
        ),
        (
            1_704_067_200_000,
            0,
            [2024, 1, 1, 0, 0, 0, 0, 1, 1, 1_704_067_200],
        ),
        // 53-week year end
        (
            1_735_603_200_000,
            0,
            [2024, 12, 31, 0, 0, 0, 0, 2, 53, 1_735_603_200],
        ),
        // A Sunday that is the third day of its year: week 1 still holds Friday to Sunday
        (
            1_609_718_400_000,
            -300,
            [2021, 1, 3, 19, 0, 0, 0, 0, 1, 1_609_718_400],
        ),
        (
            4_102_444_800_000,
            0,
            [2100, 1, 1, 0, 0, 0, 0, 5, 1, 4_102_444_800],
        ),
    ];
    // Every instant must split into exactly the expected fields
    for (epoch, offset, e) in cases {
        let c = name_clock_at(epoch, offset).map(|c| {
            [
                i64::from(c.year),
                i64::from(c.month),
                i64::from(c.day),
                i64::from(c.hour),
                i64::from(c.minute),
                i64::from(c.second),
                i64::from(c.millisecond),
                i64::from(c.day_of_week),
                i64::from(c.week_of_year),
                c.unix_seconds,
            ]
        });
        assert_eq!(c, Ok(e), "{epoch} {offset}");
    }
}

#[test]
fn name_clock_rejects_instants_outside_the_calendar() {
    // Failure path: shifting past i64 is an error, not a panic or a wrap
    assert!(name_clock_at(i64::MAX, 60).is_err());
    assert!(name_clock_at(i64::MIN, -60).is_err());
    // Boundary: the extreme instants themselves still convert (their year, about 292 million, fits i32)
    assert!(name_clock_at(i64::MAX, 0).is_ok());
    assert!(name_clock_at(i64::MIN, 0).is_ok());
}

proptest! {
    /// Any representable instant gives in-range fields and a unix time that ignores the zone.
    #[test]
    fn name_clock_fields_stay_in_range(epoch in -10_000_000_000_000_000i64..10_000_000_000_000_000i64, offset in -840i32..=840) {
        let c = name_clock_at(epoch, offset).unwrap_or_default();
        prop_assert!((1..=12).contains(&c.month) && (1..=31).contains(&c.day));
        prop_assert!((0..24).contains(&c.hour) && (0..60).contains(&c.minute) && (0..60).contains(&c.second));
        prop_assert!((0..1000).contains(&c.millisecond) && (0..7).contains(&c.day_of_week));
        prop_assert!((1..=54).contains(&c.week_of_year));
        prop_assert_eq!(c.unix_seconds, epoch.div_euclid(1000));
    }
}

#[test]
fn seeded_random_reproduces_the_ts_xorshift_sequence() {
    // Node run of the `$TS` createSeededRandom(42): nextInt(1000) five times
    let mut r = SeededRandom::new(42);
    let drawn: Vec<usize> = (0..5).map(|_| r.next_int(1000)).collect();
    assert_eq!(drawn, [432, 348, 59, 16, 556]);
    // Seed 1 guid, and a zero seed behaves like seed 1
    assert_eq!(
        SeededRandom::new(1).guid(),
        "115f10a2-54b7-ae51-8819-39bf2954be74"
    );
    assert_eq!(SeededRandom::new(0).next_int(usize::MAX), 270_369);
    // An empty range has no value to draw
    assert_eq!(SeededRandom::new(7).next_int(0), 0);
}

#[test]
fn bytes_random_sets_the_guid_version_bits_and_draws_in_range() {
    // All-0xFF bytes: version nibble forced to 4, variant to 10xx
    let mut r = BytesRandom::new(|b: &mut [u8]| b.fill(0xff));
    assert_eq!(r.guid(), "ffffffff-ffff-4fff-bfff-ffffffffffff");
    assert_eq!(r.next_int(10), 0xffff_ffff_usize % 10);
    assert_eq!(r.next_int(0), 0);
}

/// A clock with a fixed instant whose Asia/Tokyo offset comes from a table instead of a tz database.
struct FixedClock;

impl NamingClock for FixedClock {
    fn now_ms(&self) -> i64 {
        // 2024-05-05 10:30 UTC
        1_714_905_000_000
    }
    fn time_zone_offset_minutes(&self, _at_ms: i64, zone: Option<&str>) -> i32 {
        // Fixed zone table instead of a time-zone database
        if zone == Some("Asia/Tokyo") { 540 } else { 0 }
    }
}

fn env(clock: &FixedClock) -> NamingEnv<'_> {
    NamingEnv {
        clock,
        platform: sx_name_pattern::NamePlatform::Linux,
        user_name: None,
        user_domain_name: None,
        machine_name: None,
        new_line: None,
        read_random_line: None,
    }
}

/// Covers: [F-PIPE-31]
#[test]
fn name_pattern_time_zone_use_custom_time_zone_makes_h_read_the_chosen_zone() {
    // Scenario: the same instant named with the zone on and off
    let clock = FixedClock;
    let task = |use_custom_time_zone| NamingSettings {
        name_format_pattern: "%h".to_owned(),
        use_custom_time_zone,
        custom_time_zone: "Asia/Tokyo".to_owned(),
        ..NamingSettings::default()
    };
    let name = |s: &NamingSettings| {
        get_file_name(&env(&clock), s, 0, Some("png"), None, &mut SeededRandom::new(1)).map(|r| r.file_name)
    };
    assert_eq!(name(&task(true)).as_deref(), Ok("19.png"));
    assert_eq!(name(&task(false)).as_deref(), Ok("10.png"));
}

#[test]
fn file_name_uses_the_window_pattern_only_with_a_title_and_appends_one_dot() {
    let clock = FixedClock;
    let settings = NamingSettings {
        name_format_pattern: "plain".to_owned(),
        name_format_pattern_active_window: "%t".to_owned(),
        ..NamingSettings::default()
    };
    let with_title = NamingMetadata {
        window_title: Some("Win".to_owned()),
        ..NamingMetadata::default()
    };
    let run = |md: Option<&NamingMetadata>, ext: Option<&str>| {
        get_file_name(&env(&clock), &settings, 0, ext, md, &mut SeededRandom::new(1)).map(|r| r.file_name)
    };
    assert_eq!(run(Some(&with_title), Some(".png")).as_deref(), Ok("Win.png"));
    // No title: the plain pattern; an empty or missing extension adds no dot
    assert_eq!(run(None, Some("png")).as_deref(), Ok("plain.png"));
    assert_eq!(run(None, Some("")).as_deref(), Ok("plain"));
    assert_eq!(run(None, None).as_deref(), Ok("plain"));
}

#[test]
fn file_name_advances_the_counter_and_reports_it() {
    let clock = FixedClock;
    let settings = NamingSettings {
        name_format_pattern: "shot%i{3}".to_owned(),
        ..NamingSettings::default()
    };
    let r = get_file_name(
        &env(&clock),
        &settings,
        6,
        Some("png"),
        None,
        &mut SeededRandom::new(1),
    );
    assert_eq!(
        r.map(|r| (r.file_name, r.auto_increment_number)),
        Ok(("shot007.png".to_owned(), 7))
    );
}

#[test]
fn preview_uses_the_sample_window_and_a_stable_seed() {
    let out = preview_name_pattern("%pn-%t-%width", 0, 0, NameParserType::FileName);
    assert_eq!(out.as_deref(), Ok("explorer-Window_title-1920"));
    // Seeded: the same preview twice is identical
    let a = preview_name_pattern("%ra{6}", 0, 0, NameParserType::FileName);
    assert_eq!(a, preview_name_pattern("%ra{6}", 0, 0, NameParserType::FileName));
}

#[test]
fn clock_default_is_the_zero_value() {
    // Guard for struct-update users: the default clock renders month 0 as an empty name, never a panic
    let c = NameClock::default();
    assert_eq!((c.month, c.day_of_week), (0, 0));
}
