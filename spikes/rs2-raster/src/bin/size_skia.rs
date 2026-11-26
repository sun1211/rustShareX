//! Binary-size probe: links the skia-safe path used by the effects and scene.

fn main() {
    let img = rs2_raster::common::synthetic(64, 64);
    let font = rs2_raster::common::font_bytes();
    let mut e = rs2_raster::effects::SkiaEngine { tf: rs2_raster::skia::typeface(&font) };
    let anns = rs2_raster::common::scene(64, 64, 4);
    let out = rs2_raster::effects::Engine::scene(&mut e, &img, &anns);
    let blurred = rs2_raster::effects::Engine::blur(&mut e, &out, 4.0, 4.0);
    std::process::exit(i32::from(blurred.data.is_empty()));
}
