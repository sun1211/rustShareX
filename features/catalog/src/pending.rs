//! Jobs whose handler arrives with a later card. `jobs.status` reports them as "not yet ported" instead of
//! "unhandled"; the list must be empty at the R9 gate (R4-05). Remove a row in the card that adds its handler.

use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_kernel::Request;

/// Each card with the jobs it will handle.
pub const PENDING: &[(&str, &[JobKind])] = &[
    (
        "R9-05",
        &[
            JobKind::ImageComparer,
            JobKind::IconConverter,
            JobKind::ImageCombiner,
            JobKind::ImageSplitter,
            JobKind::ImageResizer,
            JobKind::ImageConverter,
            JobKind::ImageWatermark,
            JobKind::ImageThumbnailer,
        ],
    ),
    // The video tools have handlers once a composition root passes `VideoAdapters` (the desktop does, B-39); the rows
    // stay for compositions without them (the catalog tests), where the jobs are still not wired.
    (
        "R8-07",
        &[
            JobKind::VideoConverter,
            JobKind::VideoTrimmer,
            JobKind::VideoThumbnailer,
        ],
    ),
    ("R8-08", &[JobKind::AnimatedGifTrimmer]),
    (
        "R9-06",
        &[
            JobKind::ClipboardViewer,
            JobKind::BorderlessWindow,
            JobKind::ActiveWindowBorderless,
            JobKind::ActiveWindowTopMost,
            JobKind::InspectWindow,
            JobKind::NetworkMonitor,
            JobKind::MonitorTest,
        ],
    ),
    ("R5-09", &[JobKind::DisableHotkeys]),
];

/// One `jobs.mark_pending` request per card of [`PENDING`], dispatched by the composition root after start-up.
pub fn pending_requests(origin: Origin) -> Vec<Request> {
    PENDING
        .iter()
        .map(|(card, jobs)| {
            Request::new("jobs.mark_pending", origin)
                .params(serde_json::json!({ "jobs": jobs, "card": card }))
        })
        .collect()
}
