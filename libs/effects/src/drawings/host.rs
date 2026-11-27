//! The hook of the text effects: fonts and the clock/user environment.
//!
//! Deviation: `$TS` reads `context.typefaces` and `context.environment`; the Rust `EffectContext` has neither (it is shared
//! by every batch and libs hold no global state), so the drawings module takes them through this trait instead. The
//! built-in catalog uses [`NoHost`], whose text effects return the picture unchanged (like `$TS` without a typeface
//! resolver); the app builds its own catalog with [`crate::drawings::drawing_effects`] and a real host.

use sx_raster::Typeface;

/// The values the `%` variables of a text read: the clock, the localised names and the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextEnvironment {
    /// Four digit year.
    pub year: i32,
    /// Month 1..12.
    pub month: u32,
    /// Day of the month 1..31.
    pub day: u32,
    /// Hour 0..23.
    pub hour: u32,
    /// Minute 0..59.
    pub minute: u32,
    /// Second 0..59.
    pub second: u32,
    /// Millisecond 0..999.
    pub millisecond: u32,
    /// Weekday, 0 = Sunday.
    pub day_of_week: u32,
    /// Seconds since 1970-01-01 UTC.
    pub unix_seconds: i64,
    /// The month name in the user's language (`%mon`).
    pub month_name: String,
    /// The weekday name in the user's language (`%w`).
    pub day_name: String,
    /// The user (`%un`).
    pub user_name: String,
    /// The user's domain (`%uln`).
    pub user_domain_name: String,
    /// The machine (`%cn`).
    pub machine_name: String,
}

impl TextEnvironment {
    /// The environment of the epoch with no user, used when no host exists.
    pub fn epoch() -> Self {
        Self {
            year: 1970,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
            millisecond: 0,
            day_of_week: 4,
            unix_seconds: 0,
            month_name: "January".into(),
            day_name: "Thursday".into(),
            user_name: String::new(),
            user_domain_name: String::new(),
            machine_name: String::new(),
        }
    }
}

/// What the text effects need from the app.
pub trait DrawingHost: Send + Sync {
    /// The typeface of a family, weight and style, or `None` when text cannot be drawn.
    fn typeface(&self, family: &str, bold: bool, italic: bool) -> Option<Typeface>;
    /// The clock and user at the time of the call.
    fn environment(&self) -> TextEnvironment;
}

/// The host without fonts: the text effects leave the picture alone.
pub struct NoHost;

impl DrawingHost for NoHost {
    fn typeface(&self, _family: &str, _bold: bool, _italic: bool) -> Option<Typeface> {
        None
    }

    fn environment(&self) -> TextEnvironment {
        TextEnvironment::epoch()
    }
}
