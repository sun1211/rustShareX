// Oracle exporter, part 3 (R0-09 / C-31): beautifier layout, options parsers, smart padding, tile scaling and thumbnail rules.
// Run: ORACLE_OUT=<dir> npx vitest run test/oracle-export-beautify.test.ts
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, it } from "vitest";
import {
  BACKGROUND_TYPES, DEFAULT_BEAUTIFY_OPTIONS, calculateOutputPadding, canvasShadowColor, detectSmartPaddingInsets, fitWithin,
  parseAspectRatio, parseBackgroundColor, parseBackgroundType, planBeautify, scaleToFit,
  shouldCreateThumbnail, thumbnailFileName, thumbnailSize,
} from "../src/index.js";

const out = process.env["ORACLE_OUT"] ?? "oracle-out";
// Writes one JSON file below the output folder.
const write = (rel: string, data: unknown): void => {
  const path = join(out, rel);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `${JSON.stringify(data)}\n`);
};

// Deterministic PRNG so the corpus is identical on every run.
const mulberry = (seed: number): (() => number) => {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
};
const hex = (data: Uint8ClampedArray): string => Array.from(data, (v) => v.toString(16).padStart(2, "0")).join("");

// Builds one small test picture: a flat border around a block, pure noise, one flat color, or a half transparent gradient.
const makeImage = (kind: string, width: number, height: number, seed: number): { width: number; height: number; data: Uint8ClampedArray } => {
  const rnd = mulberry(seed);
  const data = new Uint8ClampedArray(width * height * 4);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 4;
      const inBlock = x >= 2 && x < width - 3 && y >= 1 && y < height - 2;
      let px: number[];
      // Flat border colour (with a little jitter inside the tolerance) around a noisy block
      if (kind === "framed") px = inBlock ? [rnd() * 256, rnd() * 256, rnd() * 256, 255] : [200 + rnd() * 20, 200 + rnd() * 20, 200, 255];
      // Pure noise: no border to find
      else if (kind === "noise") px = [rnd() * 256, rnd() * 256, rnd() * 256, rnd() * 256];
      // One colour: nothing to crop
      else if (kind === "flat") px = [10, 20, 30, 255];
      // Transparent border around opaque content
      else px = inBlock ? [255, 0, 0, 255] : [0, 0, 0, 0];
      for (let c = 0; c < 4; c++) data[i + c] = Math.floor(px[c] ?? 0);
    }
  }
  return { width, height, data };
};

describe("oracle export 3: beautifier and thumbnails", () => {
  it("options parsers", () => {
    const fallback = { r: 1, g: 2, b: 3, a: 4 };
    const colors = ["#FF00FF", "FF00FF", "#80FF00FF", "  #80ff00ff ", "#FFF", "#GG0000", "", "#12345678", "#1234567", "##FF0000", "#FF0000FF0"];
    const ratios = ["Auto", "auto", "", " 16:9 ", "1:1", "4:3", "0:1", "1:0", "-1:2", "a:b", "1:2:3", "16", "1.5:1", "1e1:2", " :1"];
    const types = ["Gradient", "gradient", "COLOR", "Transparent", "Image", "wallpaper", "", "Other", " Color"];
    const shadows = ["#80000000", "#FF112233", "#00000000", "#112233", "bad", "#FFFFFFFF", "#01000000"];
    write("beautify/parsers.json", {
      colors: colors.map((c) => [c, parseBackgroundColor(c, fallback)]),
      ratios: ratios.map((r) => [r, parseAspectRatio(r) ?? null]),
      types: types.map((t) => [t, parseBackgroundType(t)]),
      shadows: shadows.map((s) => [s, canvasShadowColor(s)]),
      typeNames: BACKGROUND_TYPES,
    });
  });

  it("output padding", () => {
    const rows: unknown[] = [];
    // Bases x viewports x ratios, including empty viewports and no ratio
    for (const base of [0, 10, 80]) {
      for (const [w, h] of [[0, 5], [5, 0], [1, 1], [100, 100], [300, 100], [100, 300], [1920, 1080], [37, 91]]) {
        for (const ratio of [undefined, 1, 4 / 3, 16 / 9, 9 / 16, 0.5, 2]) {
          const t = calculateOutputPadding(base, w!, h!, ratio);
          rows.push([base, w, h, ratio ?? null, t.left, t.top, t.right, t.bottom]);
        }
      }
    }
    write("beautify/output-padding.json", { columns: ["base", "viewW", "viewH", "ratio", "left", "top", "right", "bottom"], rows });
  });

  it("smart padding and layouts", () => {
    const images: unknown[] = [];
    const insets: unknown[] = [];
    const plans: unknown[] = [];
    let seed = 1;
    // Each kind in several sizes, including 1-pixel and thin pictures
    for (const kind of ["framed", "noise", "flat", "alpha"]) {
      for (const [w, h] of [[1, 1], [2, 7], [9, 6], [12, 9], [16, 4]]) {
        const image = makeImage(kind, w!, h!, seed++);
        const index = images.length;
        images.push({ width: w, height: h, data: hex(image.data) });
        const ins = detectSmartPaddingInsets(image);
        insets.push([index, ins.left, ins.top, ins.right, ins.bottom]);
        // Layouts: smart padding on/off x ratios x margin/padding/corner variants
        for (const smartPadding of [false, true]) {
          for (const outputRatio of ["Auto", "1:1", "16:9", "9:16"]) {
            for (const [margin, padding, roundedCorner] of [[80, 40, 20], [0, 0, 0], [-5, -3, -1], [12.5, 7.25, 3.5]]) {
              const layout = planBeautify(image, { ...DEFAULT_BEAUTIFY_OPTIONS, smartPadding, outputRatio, margin: margin!, padding: padding!, roundedCorner: roundedCorner! });
              const p = layout.canvasPadding;
              plans.push([index, smartPadding ? 1 : 0, outputRatio, margin, padding, roundedCorner, layout.width, layout.height,
                p.left, p.top, p.right, p.bottom, layout.viewport.x, layout.viewport.y, layout.viewport.width, layout.viewport.height, layout.cardWidth, layout.cardHeight, layout.cornerRadius]);
            }
          }
        }
      }
    }
    write("beautify/layouts.json", {
      images,
      insetColumns: ["image", "left", "top", "right", "bottom"], insets,
      planColumns: ["image", "smart", "ratio", "margin", "padding", "corner", "width", "height", "padL", "padT", "padR", "padB", "vx", "vy", "vw", "vh", "cardW", "cardH", "radius"], plans,
    });
  });

  it("tiles", () => {
    const fits: unknown[] = [];
    // Pictures smaller, equal, larger, thin and huge against a 320x240 box
    for (const [w, h] of [[1, 1], [100, 50], [320, 240], [321, 241], [640, 480], [4000, 10], [10, 4000], [1920, 1080], [7, 3]]) {
      const f = fitWithin(w!, h!, { width: 320, height: 240 });
      fits.push([w, h, f.width, f.height]);
    }
    const scaled: unknown[] = [];
    // Real downscales (area average) of small pictures into small boxes
    let seed = 100;
    for (const kind of ["noise", "alpha", "framed"]) {
      for (const [w, h, bw, bh] of [[12, 9, 5, 5], [16, 4, 8, 8], [9, 6, 20, 20], [7, 11, 3, 4]]) {
        const image = makeImage(kind, w!, h!, seed++);
        const result = scaleToFit(image, { width: bw!, height: bh! });
        scaled.push({ src: { width: w, height: h, data: hex(image.data) }, box: [bw, bh], width: result.width, height: result.height, data: hex(result.data) });
      }
    }
    write("beautify/tiles.json", { fits, scaled });
  });

  it("thumbnail rules", () => {
    const rows: unknown[] = [];
    // Sizes (including unset and negative) x check-size x picture sizes
    for (const [tw, th] of [[0, 0], [100, 0], [0, 100], [100, 100], [-5, 50], [50, -5], [640, 480]]) {
      for (const checkSize of [false, true]) {
        for (const [w, h] of [[50, 50], [100, 100], [101, 101], [640, 480], [800, 600], [3, 1000], [1000, 3]]) {
          const s = { thumbnailWidth: tw!, thumbnailHeight: th!, thumbnailName: "_t", thumbnailCheckSize: checkSize };
          const should = shouldCreateThumbnail(s, { width: w!, height: h! });
          // The size is only meaningful when a thumbnail is made (negative sizes are outside its contract)
          const size = should && tw! >= 0 && th! >= 0 ? thumbnailSize(s, { width: w!, height: h! }) : null;
          rows.push([tw, th, checkSize ? 1 : 0, w, h, should ? 1 : 0, size === null ? null : [size.width, size.height]]);
        }
      }
    }
    const names = ["a.png", "a.b.png", ".hidden", "noext", "dir.v2/file", "", "x."].map((n) => [n, thumbnailFileName(n, { thumbnailName: "_thumb" }), thumbnailFileName(n, { thumbnailName: "" })]);
    write("beautify/thumbnails.json", { columns: ["tw", "th", "check", "w", "h", "should", "size"], rows, names });
  });
});
