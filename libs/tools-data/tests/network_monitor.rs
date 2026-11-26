//! Ported from `$TS packages/core/test/features/tools/network-monitor-model.test.ts`.
use sx_tools_data::network_monitor::*;

fn s(time: i64, ok: bool, latency: Option<f64>) -> MonitorSample {
    MonitorSample {
        time,
        ok,
        latency_ms: latency,
    }
}

fn ev(time: i64, status: MonitorStatus) -> MonitorEvent {
    MonitorEvent { time, status }
}

/// Covers: [F-T-30]
#[test]
fn offers_the_originals_targets_intervals_and_ranges() {
    // The option lists are the original's
    let t: Vec<(&str, usize)> = MONITOR_TARGETS
        .iter()
        .map(|t| (t.label, t.endpoints.len()))
        .collect();
    assert_eq!(
        t,
        [
            ("Automatic (recommended)", 3),
            ("Cloudflare (1.1.1.1)", 1),
            ("Google DNS (8.8.8.8)", 1),
            ("Quad9 (9.9.9.9)", 1)
        ]
    );
    let i: Vec<u64> = MONITOR_INTERVALS.iter().map(|i| i.ms).collect();
    assert_eq!(i, [1000, 2000, 5000, 10_000, 30_000]);
    let r: Vec<&str> = MONITOR_RANGES.iter().map(|r| r.label).collect();
    assert_eq!(
        r,
        [
            "Last 5 minutes",
            "Last 15 minutes",
            "Last hour",
            "Last 6 hours",
            "Session"
        ]
    );
}

/// Covers: [F-T-30]
#[test]
fn tiles_follow_the_range() {
    // Each range has its own tile counts
    let now = 1_000_000;
    let samples = [
        s(now - 600_000, false, None),
        s(now - 590_000, true, Some(100.0)),
        s(now - 60_000, true, Some(10.0)),
        s(now - 1000, true, Some(20.456)),
    ];
    let cur = samples.get(3);
    let five = summarize_samples(&samples, cur, Some(300_000), now);
    assert_eq!(
        (
            five.current_text.as_str(),
            five.average_text.as_str(),
            five.availability_text.as_str()
        ),
        ("20.46 ms", "15.23 ms", "100%")
    );
    let all = summarize_samples(&samples, cur, None, now);
    assert_eq!(
        (
            all.current_text.as_str(),
            all.average_text.as_str(),
            all.availability_text.as_str()
        ),
        ("20.46 ms", "43.49 ms", "75%")
    );
    assert_eq!(samples_in_range(&samples, Some(300_000), now).len(), 2);
    let empty = summarize_samples(&[], None, Some(300_000), now);
    assert_eq!(
        (
            empty.current_text.as_str(),
            empty.average_text.as_str(),
            empty.availability_text.as_str()
        ),
        ("—", "—", "—")
    );
    assert_eq!(
        summarize_samples(&samples, Some(&s(now, false, None)), Some(300_000), now).current_text,
        "—"
    );
    assert_eq!(
        (format_latency(3.0), format_availability(99.96)),
        ("3 ms".to_owned(), "100%".to_owned())
    );
}

/// Covers: [F-T-30]
#[test]
fn samples_older_than_24_hours_are_dropped() {
    let now = 90_000_000;
    let kept = trim_samples(
        &[
            s(now - 86_400_001, true, Some(1.0)),
            s(now - 86_400_000, true, Some(2.0)),
        ],
        now,
    );
    assert_eq!(kept, vec![s(now - 86_400_000, true, Some(2.0))]);
}

/// Covers: [F-T-30]
#[test]
fn events_are_newest_first_capped_counted_and_written_like_the_log() {
    // 2026-01-02 03:04:05 UTC
    let base = 1_767_323_045_000;
    let a = ev(base, MonitorStatus::Disconnected);
    let b = ev(base + 1000, MonitorStatus::Connected);
    assert_eq!(
        add_event(std::slice::from_ref(&a), b.clone()),
        vec![b.clone(), a.clone()]
    );
    let mut many: Vec<MonitorEvent> = Vec::new();
    // More events than the cap allows
    for i in 0..1005 {
        many = add_event(&many, ev(i, MonitorStatus::Connected));
    }
    assert_eq!((many.len(), many.first().map(|e| e.time)), (1000, Some(1004)));
    assert_eq!(disconnect_count(&[a.clone(), b.clone(), a.clone()]), 2);
    assert_eq!(event_log_text(&a, 120), "2026-01-02 05:04:05 - Disconnected.");
    assert_eq!(
        events_as_text(&[b, a], 0),
        "2026-01-02 03:04:05 - Disconnected.\n2026-01-02 03:04:06 - Connected."
    );
}

/// Covers: [F-T-30]
#[test]
fn ping_argv_per_os() {
    assert_eq!(
        ping_args(PingPlatform::Windows, "1.1.1.1", 2000),
        ["-n", "1", "-w", "2000", "1.1.1.1"]
    );
    assert_eq!(
        ping_args(PingPlatform::Macos, "1.1.1.1", 2000),
        ["-c", "1", "-W", "2000", "1.1.1.1"]
    );
    assert_eq!(
        ping_args(PingPlatform::Linux, "1.1.1.1", 2000),
        ["-c", "1", "-W", "2", "1.1.1.1"]
    );
    assert_eq!(
        ping_args(PingPlatform::Linux, "1.1.1.1", 200),
        ["-c", "1", "-W", "1", "1.1.1.1"]
    );
}

/// Covers: [F-T-30]
#[test]
fn reads_the_round_trip_from_ping_output_in_several_languages() {
    // English, German and sub-millisecond outputs
    assert_eq!(
        parse_ping_latency("64 bytes from 1.1.1.1: icmp_seq=1 ttl=57 time=12.3 ms"),
        Some(12.3)
    );
    assert_eq!(
        parse_ping_latency("Reply from 1.1.1.1: bytes=32 time=12ms TTL=57"),
        Some(12.0)
    );
    assert_eq!(
        parse_ping_latency("Reply from 1.1.1.1: bytes=32 time<1ms TTL=57"),
        Some(1.0)
    );
    assert_eq!(
        parse_ping_latency("Antwort von 1.1.1.1: Bytes=32 Zeit=14ms TTL=57"),
        Some(14.0)
    );
    assert_eq!(
        parse_ping_latency("64 bytes from 8.8.8.8: icmp_seq=0 ttl=117 time=9,81 ms"),
        Some(9.81)
    );
    assert_eq!(parse_ping_latency("Request timed out."), None);
    assert_eq!(
        parse_ping_latency("1 packets transmitted, 0 packets received, 100.0% packet loss"),
        None
    );
    assert_eq!(parse_ping_latency(""), None);
}

/// Covers: [F-T-30]
#[test]
fn picks_tidy_axis_maximums() {
    let v: Vec<f64> = [1.0, 10.0, 11.0, 35.0, 51.0, 180.0, 2300.0]
        .iter()
        .map(|x| nice_max(*x))
        .collect();
    assert_eq!(v, [10.0, 10.0, 20.0, 50.0, 100.0, 200.0, 5000.0]);
}

/// Covers: [F-T-30]
#[test]
fn chart_lays_out_samples_and_breaks_the_line_at_failures() {
    let g = chart_geometry(
        &[
            s(0, true, Some(10.0)),
            s(25_000, true, Some(20.0)),
            s(50_000, false, None),
            s(75_000, true, Some(5.0)),
        ],
        100_000,
        Some(100_000),
        100.0,
        50.0,
    );
    assert_eq!(g.max_latency, 20.0);
    assert_eq!(g.path, "M0,25L25,0M75,37.5");
    assert_eq!(g.failures, vec![50.0]);
}

/// Covers: [F-T-30]
#[test]
fn session_range_starts_at_the_first_sample_and_empty_chart_has_no_path() {
    let g = chart_geometry(
        &[s(40_000, true, Some(10.0)), s(100_000, true, Some(10.0))],
        100_000,
        None,
        60.0,
        10.0,
    );
    assert_eq!(g.path, "M0,0L60,0");
    let e = chart_geometry(&[], 100_000, Some(60_000), 100.0, 50.0);
    assert_eq!((e.path.as_str(), e.failures.len(), e.max_latency), ("", 0, 10.0));
}
