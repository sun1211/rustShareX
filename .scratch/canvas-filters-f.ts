// Filter effects drawn with a canvas, batch 5 (Original: ImageEffects/Filters/{StainedGlassBorder, StarfieldBorder, StripeOverlay, TornEdge,
// TrianglePixelate, WaveEdge, Windows11, ZigZagBorder}ImageEffect.cs). They need a Raster for anti-aliased shapes, gradients, clipping,
// image shaders and blur; the window title also needs a font from the host.
import type { Point } from "../../../domain/geometry.js";
import type { RgbaImage } from "../../../domain/image-types.js";
import type { Raster, RasterCanvas } from "../../../interfaces/raster.js";
import type { RgbaPixel } from "../../imaging/rgba.js";
import { defineEffect, num, bool, str } from "../define.js";
import { hsvToRgb } from "../helpers/analog.js";
import { clamp, clamp01, clampToByte, fractalNoise, hash01 } from "../helpers/pixels.js";
import { drawOnSurface } from "../helpers/raster-draw.js";
import { boolParam, colorParam, floatSlider, intNumeric, intSlider, textParam } from "../parameters.js";
import type { EffectContext, ImageEffectDefinition } from "../types.js";
import { blank, drawCircle, withAlpha } from "./canvas-filters-b.js";

type Rect = { x: number; y: number; width: number; height: number };

// ---------------------------------------------------------------------------------------------------------------------
// StainedGlassBorder

const JEWEL_HUES = [0, 30, 60, 120, 180, 210, 270, 300, 340] as const;
const LEAD: RgbaPixel = { r: 14, g: 10, b: 8, a: 255 };

/** Original: LightenColor / DarkenColor (StainedGlassBorder) — add or subtract int(amount * 255) per channel. */
const shiftColor = (c: RgbaPixel, delta: number): RgbaPixel => ({ r: clamp(c.r + delta, 0, 255), g: clamp(c.g + delta, 0, 255), b: clamp(c.b + delta, 0, 255), a: c.a });

/** Original: DrawGlassPanel — a glow, a light-to-dark gradient fill and a specular highlight. */
const drawGlassPanel = (raster: Raster, canvas: RasterCanvas, x1: number, y1: number, x2: number, y2: number, base: RgbaPixel, leadT: number, glow: boolean): void => {
  const w = x2 - x1;
  const h = y2 - y1;
  // Too small to see
  if (w < 1 || h < 1) return;
  // Glow bloom behind the glass
  if (glow) {
    const blur = raster.makeBlurFilter(leadT * 1.8, leadT * 1.8, "decal");
    const paint = raster.makePaint({ antiAlias: true, style: "fill", color: withAlpha(base, 60), imageFilter: blur });
    canvas.drawRect({ x: x1, y: y1, width: w, height: h }, paint);
    paint.dispose();
    blur.dispose();
  }
  // Glass fill, lit from the top-left
  const light = withAlpha(shiftColor(base, Math.trunc(0.25 * 255)), 245);
  const dark = withAlpha(shiftColor(base, -Math.trunc(0.15 * 255)), 235);
  const shader = raster.makeLinearGradient({ x: x1, y: y1 }, { x: x2, y: y2 }, [light, dark], undefined, "clamp");
  const fill = raster.makePaint({ antiAlias: true, style: "fill", shader });
  canvas.drawRect({ x: x1, y: y1, width: w, height: h }, fill);
  fill.dispose();
  shader.dispose();
  // Specular highlight near the top-left corner
  const spec = raster.makeRadialGradient({ x: x1 + w * 0.2, y: y1 + h * 0.2 }, Math.min(w, h) * 0.4, [{ r: 255, g: 255, b: 255, a: 90 }, { r: 0, g: 0, b: 0, a: 0 }], undefined, "clamp");
  const specPaint = raster.makePaint({ antiAlias: true, style: "fill", shader: spec });
  canvas.drawRect({ x: x1, y: y1, width: w, height: h }, specPaint);
  specPaint.dispose();
  spec.dispose();
};

const stainedGlassBorder = defineEffect("filters", {
  id: "stained_glass_border",
  name: "Stained glass border",
  iconKey: "palette",
  description: "Adds a stained glass border with jewel-toned glass panels divided by dark lead came lines.",
  parameters: [
    intNumeric("border_size", "Border size", 20, 300, 60),
    floatSlider("panel_width", "Panel width", 10, 120, 40),
    floatSlider("lead_thickness", "Lead thickness", 1, 12, 3.5),
    floatSlider("glass_brightness", "Glass brightness", 30, 100, 75),
    boolParam("glow", "Glass glow", true),
    boolParam("inner_line", "Inner line", true),
  ],
  apply: (image, v, context) => {
    const border = clamp(num(v, "border_size"), 20, 300);
    const panelW = clamp(num(v, "panel_width"), 10, 120);
    const leadT = clamp(num(v, "lead_thickness"), 1, 12);
    const brightness = clamp(num(v, "glass_brightness"), 30, 100);
    const glow = bool(v, "glow");
    const newWidth = image.width + border * 2;
    const newHeight = image.height + border * 2;
    return drawOnSurface(blank(newWidth, newHeight), context, "stained_glass_border", false, ({ raster, canvas }) => {
      // 1. The four bands in lead colour
      const lead = raster.makePaint({ color: LEAD, style: "fill", antiAlias: false });
      canvas.drawRect({ x: 0, y: 0, width: newWidth, height: border }, lead);
      canvas.drawRect({ x: 0, y: newHeight - border, width: newWidth, height: border }, lead);
      canvas.drawRect({ x: 0, y: border, width: border, height: image.height }, lead);
      canvas.drawRect({ x: newWidth - border, y: border, width: border, height: image.height }, lead);
      lead.dispose();
      // 2. Rows of glass panels in each band; every panel gets a jewel hue and a slightly different width
      const panels = (rx: number, ry: number, rw: number, rh: number, horizontal: boolean, seed: number): void => {
        const primaryLen = horizontal ? rw : rh;
        const crossLen = horizontal ? rh : rw;
        const rows = Math.max(1, crossLen / panelW);
        const rowSize = crossLen / rows;
        canvas.save();
        canvas.clipRect({ x: rx, y: ry, width: rw, height: rh });
        let panelIndex = 0;
        // One row of panels across the band depth at a time
        for (let cr = 0; cr < rows; cr++) {
          const crossStart = cr * rowSize;
          let along = 0;
          // Panels along the row
          while (along < primaryLen) {
            const length = panelW * (0.65 + hash01(panelIndex, seed, seed ^ 0x7f) * 0.75);
            const panelEnd = Math.min(along + length, primaryLen);
            const hue = JEWEL_HUES[Math.trunc(hash01(panelIndex ^ (panelIndex * 7), seed ^ 0x33, seed) * JEWEL_HUES.length) % JEWEL_HUES.length] ?? 0;
            const saturation = 70 + hash01(panelIndex, seed ^ 0x55, seed) * 30;
            const px1 = horizontal ? rx + along + leadT * 0.5 : rx + crossStart + leadT * 0.5;
            const py1 = horizontal ? ry + crossStart + leadT * 0.5 : ry + along + leadT * 0.5;
            const px2 = horizontal ? rx + panelEnd - leadT * 0.5 : rx + crossStart + rowSize - leadT * 0.5;
            const py2 = horizontal ? ry + crossStart + rowSize - leadT * 0.5 : ry + panelEnd - leadT * 0.5;
            // Panels thinner than a pixel are skipped
            if (px2 > px1 + 1 && py2 > py1 + 1) {
              const [r, g, b] = hsvToRgb(hue / 360, saturation / 100, brightness / 100);
              drawGlassPanel(raster, canvas, px1, py1, px2, py2, { r: clampToByte(r * 255), g: clampToByte(g * 255), b: clampToByte(b * 255), a: 255 }, leadT, glow);
            }
            along = panelEnd;
            panelIndex++;
          }
        }
        canvas.restore();
      };
      panels(0, 0, newWidth, border, true, 0x1a);
      panels(0, newHeight - border, newWidth, border, true, 0x2b);
      panels(0, border, border, image.height, false, 0x3c);
      panels(newWidth - border, border, border, image.height, false, 0x4d);
      // 3. The picture and a thick lead line around it
      const picture = raster.fromRgba(image)!;
      canvas.drawImage(picture, border, border);
      picture.dispose();
      // Optional thick lead line around the picture
      if (bool(v, "inner_line")) {
        const line = raster.makePaint({ antiAlias: false, style: "stroke", strokeWidth: leadT * 1.5, color: LEAD });
        canvas.drawRect({ x: border, y: border, width: image.width, height: image.height }, line);
        line.dispose();
      }
    });
  },
});

// ---------------------------------------------------------------------------------------------------------------------
// StarfieldBorder

const STAR_SEED = 4207;

const starfieldBorder = defineEffect("filters", {
  id: "starfield_border",
  name: "Starfield border",
  iconKey: "orbit",
  description: "Adds a cosmic starfield border with scattered stars, nebula wisps, and subtle color tints.",
  parameters: [
    intNumeric("border_size", "Border size", 12, 300, 60),
    colorParam("bg_color", "Background color", { r: 5, g: 5, b: 18, a: 255 }),
    colorParam("nebula_color", "Nebula tint", { r: 40, g: 10, b: 80, a: 255 }),
    floatSlider("star_density", "Star density", 10, 100, 65),
    floatSlider("nebula_intensity", "Nebula intensity", 0, 100, 45),
    boolParam("bright_stars", "Bright star glow", true),
  ],
  apply: (image, v, context) => {
    const border = clamp(num(v, "border_size"), 12, 300);
    const starDens = clamp(num(v, "star_density"), 10, 100) / 100;
    const nebulaStr = clamp(num(v, "nebula_intensity"), 0, 100) / 100;
    const bg = v.bg_color as RgbaPixel;
    const nebula = v.nebula_color as RgbaPixel;
    const newWidth = image.width + border * 2;
    const newHeight = image.height + border * 2;
    const nebulaScale = 0.012;
    const bands = blank(newWidth, newHeight);
    // Pixels of the four bands
    for (let y = 0; y < newHeight; y++) {
      for (let x = 0; x < newWidth; x++) {
        // The picture area is not part of the frame
        if (x >= border && x < border + image.width && y >= border && y < border + image.height) continue;
        let r = bg.r / 255;
        let g = bg.g / 255;
        let b = bg.b / 255;
        // Nebula: two slow noise fields tinted with the nebula colour
        const neb1 = fractalNoise(x * nebulaScale, y * nebulaScale, 4, 2, 0.5, STAR_SEED);
        const neb2 = fractalNoise(x * nebulaScale * 0.7 + 300, y * nebulaScale * 0.7 + 500, 3, 2, 0.5, STAR_SEED ^ 0x33);
        const nebMask = clamp01((neb1 + 0.3) * 0.7) * nebulaStr;
        const nebMask2 = clamp01((neb2 + 0.2) * 0.5) * nebulaStr * 0.5;
        r += (nebula.r / 255) * nebMask + 0.1 * nebMask2;
        g += (nebula.g / 255) * nebMask + 0.15 * nebMask2;
        b += (nebula.b / 255) * nebMask + 0.25 * nebMask2;
        // Tiny faint stars: single pixels where a hash exceeds a high threshold
        const starHash = hash01(x, y, STAR_SEED ^ 0xaa);
        const starThreshold = 1 - starDens * 0.015;
        // Stars exist where the hash is above the threshold
        if (starHash > starThreshold) {
          const starBright = ((starHash - starThreshold) / (1 - starThreshold)) ** 2;
          const hueShift = hash01(x ^ 0x55, y ^ 0x33, STAR_SEED ^ 0xbb);
          r += starBright * (0.7 + hueShift * 0.3);
          g += starBright * (0.7 + (1 - hueShift) * 0.3);
          b += starBright * 0.9;
        }
        bands.data.set([clampToByte(r * 255), clampToByte(g * 255), clampToByte(b * 255), 255], (y * newWidth + x) * 4);
      }
    }
    return drawOnSurface(bands, context, "starfield_border", true, ({ raster, canvas }) => {
      // Larger bright stars with a soft glow, only in the frame
      if (bool(v, "bright_stars")) {
        const blur = raster.makeBlurFilter(3, 3, "decal");
        const count = Math.trunc((newWidth + newHeight) * 0.15 * starDens);
        // One candidate star per index
        for (let i = 0; i < count; i++) {
          const sx = hash01(i, 0, STAR_SEED ^ 0xde) * newWidth;
          const sy = hash01(0, i, STAR_SEED ^ 0xef) * newHeight;
          // Stars over the picture are skipped
          if (!(sx < border || sx >= border + image.width || sy < border || sy >= border + image.height)) continue;
          const brightness = hash01(i, i, STAR_SEED ^ 0xf1);
          const size = 0.8 + brightness * 2.5;
          const temp = hash01(i ^ 0x77, i ^ 0x99, STAR_SEED ^ 0xf2);
          const color = { r: clampToByte(200 + 55 * brightness), g: clampToByte(190 + 55 * brightness * (0.9 + temp * 0.1)), b: clampToByte(180 + 75 * brightness * (0.5 + temp * 0.5)) };
          const alpha = clampToByte(160 + 95 * brightness);
          const glow = raster.makePaint({ antiAlias: true, style: "fill", imageFilter: blur, color: { ...color, a: Math.trunc(alpha / 2) } });
          drawCircle(canvas, sx, sy, size * 2.5, glow);
          glow.dispose();
          const star = raster.makePaint({ antiAlias: true, style: "fill", color: { ...color, a: alpha } });
          drawCircle(canvas, sx, sy, size, star);
          star.dispose();
        }
        blur.dispose();
      }
      const picture = raster.fromRgba(image)!;
      canvas.drawImage(picture, border, border);
      picture.dispose();
    });
  },
});

// ---------------------------------------------------------------------------------------------------------------------
// StripeOverlay

const stripeOverlay = defineEffect("filters", {
  id: "stripe_overlay",
  name: "Stripe overlay",
  iconKey: "blinds",
  description: "Overlays diagonal stripes on the image.",
  parameters: [
    intSlider("width", "Stripe width", 2, 50, 10),
    intSlider("gap", "Gap width", 2, 50, 10),
    intSlider("angle", "Angle", 0, 180, 45),
    floatSlider("opacity", "Opacity", 0, 100, 40),
    colorParam("color", "Color", { r: 0, g: 0, b: 0, a: 255 }),
  ],
  apply: (image, v, context) => {
    const alpha = clamp(num(v, "opacity") / 100, 0, 1);
    // Invisible stripes
    if (alpha <= 0) return image;
    const stripeWidth = num(v, "width");
    const period = Math.max(4, stripeWidth + num(v, "gap"));
    const { width: w, height: h } = image;
    const color = v.color as RgbaPixel;
    const diagonal = Math.sqrt(w * w + h * h);
    const count = Math.trunc(diagonal / period) + 2;
    return drawOnSurface(image, context, "stripe_overlay", true, ({ raster, canvas }) => {
      const paint = raster.makePaint({ color: withAlpha(color, Math.trunc(color.a * alpha)), antiAlias: true, style: "fill" });
      canvas.save();
      canvas.rotate(num(v, "angle"), w / 2, h / 2);
      const startX = -diagonal / 2 + w / 2;
      const startY = -diagonal / 2 + h / 2;
      // Long thin rectangles side by side, rotated as a whole
      for (let i = 0; i < count; i++) canvas.drawRect({ x: startX + i * period, y: startY, width: stripeWidth, height: diagonal * 2 }, paint);
      canvas.restore();
      paint.dispose();
    });
  },
});

// ---------------------------------------------------------------------------------------------------------------------
// TornEdge and WaveEdge (a polygon filled with the picture)

/** Draws the polygon `points` filled with the picture itself (image shader with clamped tiling), anti-aliased. */
const fillPolygonWithPicture = (image: RgbaImage, context: EffectContext, effect: string, points: readonly Point[], curved: boolean): RgbaImage =>
  drawOnSurface(blank(image.width, image.height), context, effect, false, ({ raster, canvas }) => {
    const picture = raster.fromRgba(image)!;
    const shader = raster.makeImageShader(picture, "clamp", "clamp", "nearest");
    const paint = raster.makePaint({ shader, antiAlias: true, style: "fill" });
    const path = raster.makePath();
    // Curved: quadratic curves through the edge midpoints with the polygon points as control points; otherwise straight segments
    if (curved) {
      const last = points[points.length - 1]!;
      const first = points[0]!;
      path.moveTo((last.x + first.x) / 2, (last.y + first.y) / 2);
      // Each point is the control point between two midpoints
      points.forEach((current, i) => {
        const next = points[(i + 1) % points.length]!;
        path.quadTo(current.x, current.y, (current.x + next.x) / 2, (current.y + next.y) / 2);
      });
    } else {
      path.moveTo(points[0]!.x, points[0]!.y);
      // Straight edges
      for (let i = 1; i < points.length; i++) path.lineTo(points[i]!.x, points[i]!.y);
    }
    path.close();
    canvas.drawPath(path, paint);
    path.dispose();
    paint.dispose();
    shader.dispose();
    picture.dispose();
  });

const tornEdge = defineEffect("filters", {
  id: "torn_edge",
  name: "Torn edge",
  iconKey: "scissors_line_dashed",
  description: "Adds a torn edge border effect.",
  parameters: [
    intSlider("depth", "Depth", 1, 100, 20),
    intSlider("range", "Range", 1, 100, 20),
    boolParam("top", "Top", true),
    boolParam("right", "Right", true),
    boolParam("bottom", "Bottom", true),
    boolParam("left", "Left", true),
    boolParam("curved", "Curved edges", false),
  ],
  apply: (image, v, context) => {
    const depth = num(v, "depth");
    const range = num(v, "range");
    const [top, right, bottom, left] = [bool(v, "top"), bool(v, "right"), bool(v, "bottom"), bool(v, "left")];
    // Nothing to tear
    if (depth < 1 || range < 1 || (!top && !right && !bottom && !left)) return image;
    const { width, height } = image;
    const horizontalCount = Math.trunc(width / range);
    const verticalCount = Math.trunc(height / range);
    // Too small to tear
    if (horizontalCount < 2 && verticalCount < 2) return image;
    const random = context.random ?? Math.random;
    // Random.Next(0, depth + 1)
    const jitter = (): number => Math.floor(random() * (depth + 1));
    const points: Point[] = [];
    // Top edge, left to right (each torn edge needs room for at least two teeth); an untorn edge is a straight line
    if (top && horizontalCount > 1) {
      const startX = left && verticalCount > 1 ? depth : 0;
      const endX = right && verticalCount > 1 ? width - depth : width;
      // One point per `range` along the top edge
      for (let x = startX; x < endX; x += range) points.push({ x, y: jitter() });
    } else {
      points.push({ x: 0, y: 0 }, { x: width, y: 0 });
    }
    // Right edge, top to bottom
    if (right && verticalCount > 1) {
      const startY = top && horizontalCount > 1 ? depth : 0;
      const endY = bottom && horizontalCount > 1 ? height - depth : height;
      // One point per `range` down the right edge
      for (let y = startY; y < endY; y += range) points.push({ x: width - depth + jitter(), y });
    } else {
      points.push({ x: width, y: 0 }, { x: width, y: height });
    }
    // Bottom edge, right to left
    if (bottom && horizontalCount > 1) {
      const startX = right && verticalCount > 1 ? width - depth : width;
      const endX = left && verticalCount > 1 ? depth : 0;
      // One point per `range` along the bottom edge, going left
      for (let x = startX; x >= endX; x -= range) points.push({ x, y: height - depth + jitter() });
    } else {
      points.push({ x: width, y: height }, { x: 0, y: height });
    }
    // Left edge, bottom to top
    if (left && verticalCount > 1) {
      const startY = bottom && horizontalCount > 1 ? height - depth : height;
      const endY = top && horizontalCount > 1 ? depth : 0;
      // One point per `range` up the left edge
      for (let y = startY; y >= endY; y -= range) points.push({ x: jitter(), y });
    } else {
      points.push({ x: 0, y: height }, { x: 0, y: 0 });
    }
    // Drop consecutive duplicates and a closing point equal to the first
    const distinct = points.filter((p, i) => i === 0 || p.x !== points[i - 1]!.x || p.y !== points[i - 1]!.y);
    // A closing point equal to the first one is dropped
    if (distinct.length > 1 && distinct[distinct.length - 1]!.x === distinct[0]!.x && distinct[distinct.length - 1]!.y === distinct[0]!.y) distinct.pop();
    // A polygon needs three points
    if (distinct.length <= 2) return fillPolygonWithPicture(image, context, "torn_edge", [{ x: 0, y: 0 }, { x: 0, y: 0 }], false);
    return fillPolygonWithPicture(image, context, "torn_edge", distinct, bool(v, "curved"));
  },
});

const waveEdge = defineEffect("filters", {
  id: "wave_edge",
  name: "Wave edge",
  iconKey: "waves_ladder",
  description: "Adds a wavy edge to the image.",
  parameters: [
    intSlider("depth", "Depth", 1, 100, 15),
    intSlider("range", "Range", 1, 100, 20),
    boolParam("top", "Top", true),
    boolParam("right", "Right", true),
    boolParam("bottom", "Bottom", true),
    boolParam("left", "Left", true),
  ],
  apply: (image, v, context) => {
    const depth = num(v, "depth");
    const range = num(v, "range");
    const [top, right, bottom, left] = [bool(v, "top"), bool(v, "right"), bool(v, "bottom"), bool(v, "left")];
    // Nothing to wave
    if (depth < 1 || range < 1 || (!top && !right && !bottom && !left)) return image;
    const { width, height } = image;
    const horizontalWaves = Math.max(2, Math.trunc((Math.trunc(width / range) + 1) / 2) * 2) - 1;
    const verticalWaves = Math.max(2, Math.trunc((Math.trunc(height / range) + 1) / 2) * 2) - 1;
    const horizontalRange = Math.trunc(width / horizontalWaves);
    const verticalRange = Math.trunc(height / verticalWaves);
    const step = Math.min(Math.max(1, Math.trunc(range / depth)), 10);
    // Original: WaveFunction — a cosine half-wave scaled to the depth
    const wave = (t: number, max: number): number => ((1 - Math.cos((t * Math.PI) / max)) * depth) / 2;
    const points: Point[] = [];
    // Top edge, left to right
    if (top) {
      const startX = left ? depth : 0;
      const endX = right ? width - depth : width;
      // Points along the top wave
      for (let x = startX; x < endX; x += step) points.push({ x, y: wave(x, horizontalRange) });
      points.push({ x: endX, y: wave(endX, horizontalRange) });
    } else {
      points.push({ x: 0, y: 0 });
    }
    // Right edge, top to bottom
    if (right) {
      const startY = top ? depth : 0;
      const endY = bottom ? height - depth : height;
      // Points down the right wave
      for (let y = startY; y < endY; y += step) points.push({ x: width - depth + wave(y, verticalRange), y });
      points.push({ x: width - depth + wave(endY, verticalRange), y: endY });
    } else {
      points.push({ x: width, y: points[points.length - 1]!.y });
    }
    // Bottom edge, right to left
    if (bottom) {
      const startX = right ? width - depth : width;
      const endX = left ? depth : 0;
      // Points along the bottom wave, going left
      for (let x = startX; x >= endX; x -= step) points.push({ x, y: height - depth + wave(x, horizontalRange) });
      points.push({ x: endX, y: height - depth + wave(endX, horizontalRange) });
    } else {
      points.push({ x: points[points.length - 1]!.x, y: height });
    }
    // Left edge, bottom to top
    if (left) {
      const startY = bottom ? height - depth : height;
      const endY = top ? depth : 0;
      // Points up the left wave
      for (let y = startY; y >= endY; y -= step) points.push({ x: wave(y, verticalRange), y });
      points.push({ x: wave(endY, verticalRange), y: endY });
    } else {
      points.push({ x: 0, y: points[points.length - 1]!.y });
    }
    // Without a top edge the first point continues the left side
    if (!top) points[0] = { x: points[points.length - 1]!.x, y: 0 };
    // A polygon needs three points
    if (points.length <= 2) return image;
    return fillPolygonWithPicture(image, context, "wave_edge", points, false);
  },
});

// ---------------------------------------------------------------------------------------------------------------------
// TrianglePixelate

const trianglePixelate = defineEffect("filters", {
  id: "triangle_pixelate",
  name: "Triangle pixelate",
  iconKey: "triangle",
  description: "Pixelates the image using triangular tiles.",
  parameters: [intSlider("size", "Size", 8, 100, 24)],
  apply: (image, v, context) => {
    const size = Math.max(8, num(v, "size"));
    const { width: w, height: h } = image;
    const halfSize = size / 2;
    return drawOnSurface(blank(w, h), context, "triangle_pixelate", false, ({ raster, canvas }) => {
      // Rows of triangles half a tile high; every other cell is flipped so up and down triangles alternate
      for (let row = 0; row * halfSize < h + size; row++) {
        // Columns of the row
        for (let col = 0; col * size < w + size; col++) {
          const x = col * size;
          const y = row * halfSize;
          const flipped = (row + col) % 2 === 0;
          const p1 = flipped ? { x, y } : { x, y: y + halfSize };
          const p2 = flipped ? { x: x + size, y } : { x: x + size, y: y + halfSize };
          const p3 = flipped ? { x: x + size / 2, y: y + halfSize } : { x: x + size / 2, y };
          // The tile takes the colour of the pixel at its centroid (clamped; the cast truncates)
          const cx = clamp(Math.trunc((p1.x + p2.x + p3.x) / 3), 0, w - 1);
          const cy = clamp(Math.trunc((p1.y + p2.y + p3.y) / 3), 0, h - 1);
          const o = (cy * w + cx) * 4;
          const path = raster.makePath();
          path.moveTo(p1.x, p1.y);
          path.lineTo(p2.x, p2.y);
          path.lineTo(p3.x, p3.y);
          path.close();
          const paint = raster.makePaint({ antiAlias: false, style: "fill", color: { r: image.data[o] ?? 0, g: image.data[o + 1] ?? 0, b: image.data[o + 2] ?? 0, a: image.data[o + 3] ?? 0 } });
          canvas.drawPath(path, paint);
          paint.dispose();
          path.dispose();
        }
      }
    });
  },
});

// ---------------------------------------------------------------------------------------------------------------------
// Windows11

const WIN_TITLE_BAR = 32;
const WIN_BUTTON_WIDTH = 46;
const WIN_BUTTON_HEIGHT = 32;

const windows11 = defineEffect("filters", {
  id: "windows11_window",
  name: "Windows 11",
  iconKey: "monitor",
  description: "Wraps the image in a Windows 11-style window frame with a title bar and window controls.",
  parameters: [
    textParam("title", "Title", ""),
    intSlider("corner_radius", "Corner radius", 0, 16, 8),
    boolParam("dark_mode", "Dark mode", false),
    intSlider("shadow_size", "Shadow size", 0, 60, 16),
    intSlider("padding", "Padding", 0, 100, 20),
  ],
  apply: async (image, v, context) => {
    const cornerRadius = clamp(num(v, "corner_radius"), 0, 16);
    const shadowSize = clamp(num(v, "shadow_size"), 0, 60);
    const padding = clamp(num(v, "padding"), 0, 100);
    const dark = bool(v, "dark_mode");
    const title = str(v, "title");
    const windowWidth = image.width;
    const windowHeight = WIN_TITLE_BAR + image.height;
    const totalWidth = windowWidth + padding * 2 + shadowSize * 2;
    const totalHeight = windowHeight + padding * 2 + shadowSize * 2;
    const windowX = padding + shadowSize;
    const windowY = padding + shadowSize;
    const hasTitle = title.trim().length > 0;
    // The title needs a font from the host; without one the window has no title text
    const typeface = hasTitle ? await context.typefaces?.resolve("Segoe UI", false, false) : undefined;
    return drawOnSurface(blank(totalWidth, totalHeight), context, "windows11_window", false, ({ raster, canvas }) => {
      const windowRect: Rect = { x: windowX, y: windowY, width: windowWidth, height: windowHeight };
      // 1. Soft shadow
      if (shadowSize > 0) {
        const blur = raster.makeBlurFilter(shadowSize / 2.5, shadowSize / 2.5, "decal");
        const shadow = raster.makePaint({ antiAlias: true, style: "fill", color: { r: 0, g: 0, b: 0, a: 40 }, imageFilter: blur });
        canvas.drawRoundRect(windowRect, cornerRadius, cornerRadius, shadow);
        shadow.dispose();
        blur.dispose();
      }
      // 2. Everything else is clipped to the rounded window
      canvas.save();
      const clip = raster.makePath();
      clip.addRoundRect(windowRect, cornerRadius, cornerRadius);
      canvas.clipPath(clip, true);
      clip.dispose();
      const barColor: RgbaPixel = dark ? { r: 32, g: 32, b: 32, a: 255 } : { r: 243, g: 243, b: 243, a: 255 };
      const bar = raster.makePaint({ antiAlias: true, style: "fill", color: barColor });
      canvas.drawRect({ x: windowX, y: windowY, width: windowWidth, height: WIN_TITLE_BAR }, bar);
      bar.dispose();
      const rule = raster.makePaint({ antiAlias: true, style: "stroke", strokeWidth: 1, color: dark ? { r: 50, g: 50, b: 50, a: 255 } : { r: 229, g: 229, b: 229, a: 255 } });
      canvas.drawLine({ x: windowX, y: windowY + WIN_TITLE_BAR }, { x: windowX + windowWidth, y: windowY + WIN_TITLE_BAR }, rule);
      rule.dispose();
      // 3. Window controls on the right: close (red), maximize and minimize
      const iconColor: RgbaPixel = dark ? { r: 200, g: 200, b: 200, a: 255 } : { r: 90, g: 90, b: 90, a: 255 };
      const right = windowX + windowWidth;
      const button = (x: number, background: RgbaPixel, icon: RgbaPixel, kind: "close" | "maximize" | "minimize"): void => {
        const back = raster.makePaint({ antiAlias: true, style: "fill", color: background });
        canvas.drawRect({ x, y: windowY, width: WIN_BUTTON_WIDTH, height: WIN_BUTTON_HEIGHT }, back);
        back.dispose();
        const cx = x + WIN_BUTTON_WIDTH / 2;
        const cy = windowY + WIN_BUTTON_HEIGHT / 2;
        const pen = raster.makePaint({ antiAlias: true, style: "stroke", strokeWidth: 1, strokeCap: kind === "maximize" ? "butt" : "round", color: icon });
        // Icon: a cross, a square or a dash, 10 px in size
        if (kind === "close") {
          canvas.drawLine({ x: cx - 5, y: cy - 5 }, { x: cx + 5, y: cy + 5 }, pen);
          canvas.drawLine({ x: cx + 5, y: cy - 5 }, { x: cx - 5, y: cy + 5 }, pen);
        } else if (kind === "maximize") {
          canvas.drawRect({ x: cx - 5, y: cy - 5, width: 10, height: 10 }, pen);
        } else {
          canvas.drawLine({ x: cx - 5, y: cy }, { x: cx + 5, y: cy }, pen);
        }
        pen.dispose();
      };
      button(right - WIN_BUTTON_WIDTH, { r: 196, g: 43, b: 28, a: 255 }, { r: 255, g: 255, b: 255, a: 255 }, "close");
      button(right - WIN_BUTTON_WIDTH * 2, barColor, iconColor, "maximize");
      button(right - WIN_BUTTON_WIDTH * 3, barColor, iconColor, "minimize");
      // 4. Left aligned title text (skipped when the host has no font)
      if (hasTitle && typeface !== undefined) {
        const font = raster.makeFont(typeface, 12);
        const paint = raster.makePaint({ antiAlias: true, color: dark ? { r: 220, g: 220, b: 220, a: 255 } : { r: 50, g: 50, b: 50, a: 255 } });
        canvas.drawText(title, windowX + 12, windowY + WIN_TITLE_BAR / 2 + 12 / 3, font, paint);
        paint.dispose();
        font.dispose();
      }
      // 5. The picture below the title bar, then leave the clip
      const picture = raster.fromRgba(image)!;
      canvas.drawImage(picture, windowX, windowY + WIN_TITLE_BAR);
      picture.dispose();
      canvas.restore();
      // 6. Window outline and, in light mode, a faint mica highlight along the top
      const outline = raster.makePaint({ antiAlias: true, style: "stroke", strokeWidth: 1, color: dark ? { r: 60, g: 60, b: 60, a: 160 } : { r: 200, g: 200, b: 200, a: 160 } });
      canvas.drawRoundRect(windowRect, cornerRadius, cornerRadius, outline);
      outline.dispose();
      // The mica highlight exists in light mode only
      if (!dark) {
        const shader = raster.makeLinearGradient({ x: windowX, y: windowY }, { x: windowX, y: windowY + 2 }, [{ r: 255, g: 255, b: 255, a: 80 }, { r: 255, g: 255, b: 255, a: 0 }], undefined, "clamp");
        const mica = raster.makePaint({ antiAlias: true, style: "fill", shader });
        canvas.save();
        const clip2 = raster.makePath();
        clip2.addRoundRect(windowRect, cornerRadius, cornerRadius);
        canvas.clipPath(clip2, true);
        clip2.dispose();
        canvas.drawRect({ x: windowX, y: windowY, width: windowWidth, height: 2 }, mica);
        canvas.restore();
        mica.dispose();
        shader.dispose();
      }
    });
  },
});

// ---------------------------------------------------------------------------------------------------------------------
// ZigZagBorder

const zigZagBorder = defineEffect("filters", {
  id: "zigzag_border",
  name: "Zigzag border",
  iconKey: "waves",
  description: "Adds a border with decorative jagged zigzag inner teeth that bite into the image edges.",
  parameters: [
    intNumeric("border_size", "Border size", 8, 200, 36),
    floatSlider("teeth_height", "Teeth height", 5, 80, 40),
    floatSlider("teeth_width", "Teeth width", 4, 80, 24),
    colorParam("frame_color", "Frame color", { r: 40, g: 40, b: 50, a: 255 }),
    colorParam("accent_color", "Accent color", { r: 220, g: 180, b: 60, a: 255 }),
    boolParam("accent_stripe", "Accent stripe", true),
  ],
  apply: (image, v, context) => {
    const border = clamp(num(v, "border_size"), 8, 200);
    const teethH = clamp(num(v, "teeth_height"), 5, 80);
    const teethW = clamp(num(v, "teeth_width"), 4, 80);
    const newWidth = image.width + border * 2;
    const newHeight = image.height + border * 2;
    return drawOnSurface(blank(newWidth, newHeight), context, "zigzag_border", false, ({ raster, canvas }) => {
      // The outline of the picture area with teeth pointing into it, walked clockwise from the top-left
      const buildPath = (): ReturnType<Raster["makePath"]> => {
        const path = raster.makePath();
        const left = border;
        const top = border;
        const right = newWidth - border;
        const bottom = newHeight - border;
        path.moveTo(left, top);
        let x = left;
        // Top: left to right, teeth point down
        while (x < right) {
          const next = Math.min(x + teethW, right);
          const mid = x + teethW * 0.5;
          // A full tooth needs its tip inside the edge
          if (mid < right) {
            path.lineTo(mid, top + teethH);
            path.lineTo(next, top);
          } else {
            path.lineTo(next, top);
          }
          x = next;
        }
        let y = top;
        // Right: top to bottom, teeth point left
        while (y < bottom) {
          const next = Math.min(y + teethW, bottom);
          const mid = y + teethW * 0.5;
          // A full tooth needs its tip before the end of the edge
          if (mid < bottom) {
            path.lineTo(right - teethH, mid);
            path.lineTo(right, next);
          } else {
            path.lineTo(right, next);
          }
          y = next;
        }
        x = right;
        // Bottom: right to left, teeth point up
        while (x > left) {
          const next = Math.max(x - teethW, left);
          const mid = x - teethW * 0.5;
          // A full tooth needs its tip before the end of the edge
          if (mid > left) {
            path.lineTo(mid, bottom - teethH);
            path.lineTo(next, bottom);
          } else {
            path.lineTo(next, bottom);
          }
          x = next;
        }
        y = bottom;
        // Left: bottom to top, teeth point right
        while (y > top) {
          const next = Math.max(y - teethW, top);
          const mid = y - teethW * 0.5;
          // A full tooth needs its tip before the end of the edge
          if (mid > top) {
            path.lineTo(left + teethH, mid);
            path.lineTo(left, next);
          } else {
            path.lineTo(left, next);
          }
          y = next;
        }
        path.close();
        return path;
      };
      // 1. The whole canvas in the frame colour
      canvas.clear(v.frame_color as RgbaPixel);
      // 2. The picture, clipped to the zigzag shape
      canvas.save();
      const clip = buildPath();
      canvas.clipPath(clip, true);
      clip.dispose();
      const picture = raster.fromRgba(image)!;
      canvas.drawImage(picture, border, border);
      picture.dispose();
      canvas.restore();
      // 3. Accent stripe along the zigzag
      if (bool(v, "accent_stripe")) {
        const accent = buildPath();
        const paint = raster.makePaint({ antiAlias: true, style: "stroke", strokeWidth: Math.max(2, border * 0.1), color: v.accent_color as RgbaPixel });
        canvas.drawPath(accent, paint);
        paint.dispose();
        accent.dispose();
      }
    });
  },
});

export const canvasFiltersF: readonly ImageEffectDefinition[] = [stainedGlassBorder, starfieldBorder, stripeOverlay, tornEdge, trianglePixelate, waveEdge, windows11, zigZagBorder];
