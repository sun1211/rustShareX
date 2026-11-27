//! Every catalog effect with default parameters on a 1080p picture (card R3-18).
//!
//! Original: none. Ported from: `$TS packages/canvaskit/bench/effects.bench.ts` (same size, same effect keys).
// Benchmarks may unwrap: a failure aborts the run, which is what we want.
#![allow(clippy::unwrap_used, missing_docs)]

use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sx_effects::{EffectContext, apply_effect, effect_catalog};
use sx_raster::RgbaImage;
use sx_test_support::bench::{FULL_HD, Seeded, test_picture};

/// A context whose random effects follow the seed-7 sequence, so every run does the same work.
fn context() -> EffectContext {
    let random = Mutex::new(Seeded::new(7));
    let mut context = EffectContext::new(false);
    context.random = Some(Arc::new(move || random.lock().map_or(0.5, |mut r| r.next_unit())));
    context
}

/// `effects 1080p cpu > <effect id>` for every effect that runs with its defaults.
fn effects(c: &mut Criterion) {
    let mut group = c.benchmark_group("effects 1080p cpu");
    // One short measurement per effect: the point is a per-effect budget table.
    group
        .sample_size(10)
        .warm_up_time(Duration::from_millis(50))
        .measurement_time(Duration::from_millis(100));
    let picture = RgbaImage::new(FULL_HD.0, FULL_HD.1, test_picture(FULL_HD.0, FULL_HD.1)).unwrap();
    let probe = RgbaImage::new(64, 48, test_picture(64, 48)).unwrap();
    // Every effect of the catalog, in catalog order.
    for effect in effect_catalog().definitions() {
        let id = effect.id().to_owned();
        // An effect that cannot run with defaults (it needs a file asset) is skipped, as in `$TS`.
        if apply_effect(effect_catalog(), &id, &probe, None, &context()).is_err() {
            continue;
        }
        group.bench_function(id.as_str(), |b| {
            b.iter(|| apply_effect(effect_catalog(), &id, black_box(&picture), None, &context()).unwrap());
        });
    }
    group.finish();
}

criterion_group!(benches, effects);
criterion_main!(benches);
