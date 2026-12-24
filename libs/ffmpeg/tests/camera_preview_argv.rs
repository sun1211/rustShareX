//! U-U09-1: the argv of the camera preview (plan v8 U-09).

use sx_ffmpeg::build_camera_preview_args;

/// The device arguments of each OS stand before the filter and the raw output. Covers: [F-RL-REC-10]
#[test]
fn the_preview_reads_the_camera_of_each_system() {
    let tail = "-an -vf fps=15,scale=640:360:force_original_aspect_ratio=increase,crop=640:360,hflip \
                -f rawvideo -pix_fmt rgba -";
    // macOS, Windows and Linux
    for input in [
        "-f avfoundation -framerate 30 -video_size 1280x720 -i 0:none",
        "-f dshow -framerate 30 -video_size 1280x720 -i video=Cam",
        "-f v4l2 -framerate 30 -video_size 1280x720 -i /dev/video0",
    ] {
        let args: Vec<String> = input.split(' ').map(str::to_owned).collect();
        assert_eq!(
            build_camera_preview_args(&args, (640, 360)).join(" "),
            format!("-v error -nostdin {input} {tail}")
        );
    }
}
