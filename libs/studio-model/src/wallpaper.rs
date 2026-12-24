//! What lies behind the recording: how the stored text of a background is read and written (RL-LK-01).

/// The most colours of a gradient (`$RL` `customGradients.ts:10`).
pub const GRADIENT_COLORS: usize = 5;
/// The direction of a gradient that does not name one, as in CSS: downwards.
const DOWNWARDS: f64 = 180.0;
/// The files that are videos (`$RL` `wallpapers.ts:11`).
pub const VIDEO_EXTENSIONS: [&str; 6] = ["avi", "m4v", "mkv", "mov", "mp4", "webm"];

/// Colours that go evenly into each other along a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    /// The direction in degrees: 0 upwards, 90 to the right.
    pub angle: f64,
    /// `#RRGGBB`, two to [`GRADIENT_COLORS`].
    pub colors: Vec<String>,
}

impl Gradient {
    /// The start and the end of its line on a canvas: the corners in its direction get the first and the last colour (the rule of CSS).
    pub fn line(&self, width: f64, height: f64) -> [(f64, f64); 2] {
        let (sin, cos) = self.angle.to_radians().sin_cos();
        // Half the shadow of the canvas on the line
        let half = (width * sin.abs() + height * cos.abs()) / 2.0;
        let (x, y) = (width / 2.0, height / 2.0);
        let (dx, dy) = (sin * half, -cos * half);
        [(x - dx, y - dy), (x + dx, y + dy)]
    }
}

/// A background.
#[derive(Clone, Debug, PartialEq)]
pub enum Wallpaper {
    /// One colour, `#RRGGBB`.
    Color(String),
    /// A gradient.
    Gradient(Gradient),
    /// The path of a picture.
    Picture(String),
    /// The path of a video that repeats.
    Video(String),
}

impl Wallpaper {
    /// Reads the stored text; `None` is no background.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        // Colours begin with their sign, a path never does
        if text.starts_with('#') {
            return Some(Self::Color(text.to_owned()));
        }
        // Everything in brackets that is not a colour is the direction
        if let Some((_, inner)) = text.split_once("gradient(") {
            return read_gradient(inner);
        }
        let ending = text.rsplit_once('.').map(|(_, ending)| ending.to_lowercase());
        let is_video = ending.is_some_and(|ending| VIDEO_EXTENSIONS.contains(&ending.as_str()));
        // The rest is a file
        (!text.is_empty()).then(|| {
            // By its ending
            if is_video {
                Self::Video(text.to_owned())
            } else {
                Self::Picture(text.to_owned())
            }
        })
    }

    /// The text to store.
    pub fn text(&self) -> String {
        // A gradient is written as CSS, the others are their own text
        match self {
            Self::Color(text) | Self::Picture(text) | Self::Video(text) => text.clone(),
            Self::Gradient(gradient) => {
                format!(
                    "linear-gradient({}deg, {})",
                    gradient.angle,
                    gradient.colors.join(", ")
                )
            }
        }
    }
}

/// Reads what stands in the brackets of a gradient; a single colour is no gradient.
fn read_gradient(inner: &str) -> Option<Wallpaper> {
    let parts = inner.split([',', ')', ' ']);
    let colors: Vec<String> = parts
        .filter(|part| part.starts_with('#'))
        .take(GRADIENT_COLORS)
        .map(str::to_owned)
        .collect();
    let angle = inner
        .split_once("deg")
        .and_then(|(angle, _)| angle.trim().parse::<f64>().ok());
    let angle = angle.filter(|angle| angle.is_finite()).unwrap_or(DOWNWARDS);
    // By the number of colours
    match colors.as_slice() {
        [] => None,
        [one] => Some(Wallpaper::Color(one.clone())),
        _ => Some(Wallpaper::Gradient(Gradient { angle, colors })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-RL-LK-01]
    #[test]
    fn a_background_is_read_and_written() {
        let gradient = |angle, colors: &[&str]| {
            let colors = colors.iter().map(|color| (*color).to_owned()).collect();
            Some(Wallpaper::Gradient(Gradient { angle, colors }))
        };
        let text = "linear-gradient(90deg, #112233, #445566, #778899)";
        let read = Wallpaper::read(text);
        assert_eq!(read, gradient(90.0, &["#112233", "#445566", "#778899"]));
        assert_eq!(read.map(|one| one.text()).as_deref(), Some(text));
        // The places of the colours, as the reference writes them
        let placed = Wallpaper::read("linear-gradient(135deg, #635bff 0%, #22d3ee 100%)");
        assert_eq!(placed, gradient(135.0, &["#635bff", "#22d3ee"]));
        assert_eq!(
            Wallpaper::read("linear-gradient(#111111, #222222)"),
            gradient(180.0, &["#111111", "#222222"])
        );
        // Damaged
        assert_eq!(Wallpaper::read("linear-gradient(90deg)"), None);
        assert_eq!(Wallpaper::read("  "), None);
        assert_eq!(
            Wallpaper::read("#102030"),
            Some(Wallpaper::Color("#102030".into()))
        );
        // A sign in the name of a file does not make it a colour
        let picture = "/tmp/a #1.png";
        assert_eq!(Wallpaper::read(picture), Some(Wallpaper::Picture(picture.into())));
        assert_eq!(
            Wallpaper::read("/tmp/sea.MP4"),
            Some(Wallpaper::Video("/tmp/sea.MP4".into()))
        );
    }

    /// 0 degrees go up, 90 to the right, 135 on a square from corner to corner. Covers: [F-RL-LK-01]
    #[test]
    fn a_gradient_follows_its_angle() {
        // Start x and y, end x and y
        let line = |angle, width, height| {
            let colors = Vec::new();
            let [from, to] = Gradient { angle, colors }.line(width, height);
            [from.0, from.1, to.0, to.1].map(f64::round)
        };
        assert_eq!(line(0.0, 200.0, 100.0), [100.0, 100.0, 100.0, 0.0]);
        assert_eq!(line(90.0, 200.0, 100.0), [0.0, 50.0, 200.0, 50.0]);
        assert_eq!(line(135.0, 100.0, 100.0), [0.0, 0.0, 100.0, 100.0]);
    }
}
