//! Argv that turns a camera into small raw RGBA pictures on standard output, for the live preview of the Studio.
//!
//! Original: none (deviation X19, plan v8 U-09).

/// Pictures a second.
const FPS: u32 = 15;

/// The arguments for the camera behind `input_args`: every picture arrives as width x height x 4 bytes, filled without
/// bars and mirrored, as people expect to see themselves.
pub fn build_camera_preview_args(input_args: &[String], (width, height): (u32, u32)) -> Vec<String> {
    // Fills the picture and mirrors it, as a mirror would
    let filter = format!(
        "fps={FPS},scale={width}:{height}:force_original_aspect_ratio=increase,crop={width}:{height},hflip"
    );
    let text = |parts: &[&str]| parts.iter().map(|part| (*part).to_owned()).collect::<Vec<_>>();
    let mut args = text(&["-v", "error", "-nostdin"]);
    args.extend_from_slice(input_args);
    args.extend(text(&[
        "-an", "-vf", &filter, "-f", "rawvideo", "-pix_fmt", "rgba", "-",
    ]));
    args
}
