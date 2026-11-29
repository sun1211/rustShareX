// Oracle exporter, part 6 (R0-09 / C-31): annotation defaults, geometry, arrows, tails, curves, step formatting.
// Run: ORACLE_OUT=<dir> npx vitest run test/oracle-export-annotations.test.ts
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, it } from "vitest";
import {
  arrowFigures, arrowHeadWidthMultiplier, boxContains, boxFromPoints, createAnnotation, curvedBounds, distance, distanceToPath, distanceToSegment,
  effectiveCurvePoint, ensureCurveActivated, formatStep, freehandArrowHead, hasCurve, inflateBox, offsetCurvePoint, pathPoints, quadraticControlPoint,
  resetCurvePoint, rotatePoint, setCurvePoint, setEndpoints, stepPreviewText, supportsCurve, tailBounds, tailHitTest, tangentAtEnd, tangentAtStart,
  unionBox, unrotatePoint, computeArrowCapPoints, computeModernArrowPoints, computeTriangleHeadPoints,
} from "../src/features/editor/annotations/index.js";

const out = process.env["ORACLE_OUT"] ?? "oracle-out";
// Writes one JSON file below the output folder.
const write = (rel: string, data: unknown): void => {
  const path = join(out, rel);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `${JSON.stringify(data)}\n`);
};

// mulberry32: a small seeded generator so every run gives the same corpus
const rng = (seed: number): (() => number) => {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
};
// A call that may throw: the result or a marker.
const safe = <T>(call: () => T): T | { throws: true } => {
  try {
    return call();
  } catch {
    return { throws: true };
  }
};
// Numbers JSON cannot carry become strings.
const num = (v: number): number | string => (Number.isFinite(v) ? v : String(v));

const TYPES = ["Arrow", "Blur", "Crop", "Cursor", "Ellipse", "Emoji", "Freehand", "Highlight", "Image", "Line", "Magnify", "Number", "Pixelate", "Rectangle", "SmartEraser", "SpeechBalloon", "Spotlight", "Text", "CutOut"] as const;
const STYLES = ["Classic", "Basic", "Line", "Double", "Modern"] as const;
const STEPS = ["Numeric", "UppercaseLetter", "LowercaseLetter", "UppercaseRoman", "LowercaseRoman"] as const;

describe("oracle export 6: annotations", () => {
  it("defaults", () => {
    write("annotations/defaults.json", { types: TYPES.map((t) => createAnnotation(t, "a1")) });
  });

  it("geometry", () => {
    const r = rng(11);
    const p = (): { x: number; y: number } => ({ x: Math.round((r() * 400 - 100) * 8) / 8, y: Math.round((r() * 400 - 100) * 8) / 8 });
    const rows: unknown[] = [];
    // Random pairs, and degenerate ones (equal points, a zero-length segment)
    for (let i = 0; i < 400; i++) {
      const a = p(), b = p(), c = i % 25 === 0 ? a : p();
      const box = boxFromPoints(a, b);
      const angle = Math.round(r() * 720 - 360);
      rows.push({
        a, b, c, angle, box,
        inflated: inflateBox(box, 3.5, -1), union: unionBox(box, boxFromPoints(c, a)),
        contains: [boxContains(box, c), boxContains(box, a), boxContains(box, b)].map((v) => (v ? 1 : 0)),
        distance: num(distance(a, b)), segment: num(distanceToSegment(c, a, i % 25 === 0 ? a : b)),
        rotate: rotatePoint(c, a, angle), unrotate: unrotatePoint(c, box, angle),
      });
    }
    write("annotations/geometry.json", { rows });
  });

  it("arrows, tails, heads", () => {
    const r = rng(23);
    const p = (): { x: number; y: number } => ({ x: Math.round((r() * 300) * 4) / 4, y: Math.round((r() * 300) * 4) / 4 });
    const heads: unknown[] = [];
    for (let i = 0; i < 200; i++) {
      const tip = p(), tangent = i % 20 === 0 ? { x: 0, y: 0 } : p(), half = i % 17 === 0 ? 0 : Math.round(r() * 40) / 4;
      heads.push({ tip, tangent, half, cap: computeArrowCapPoints(tip, tangent, half) ?? null, tri: computeTriangleHeadPoints(tip, tangent, half) ?? null, modern: computeModernArrowPoints(tip, tangent, half) ?? null });
    }
    const arrows: unknown[] = [];
    // Every style, straight and curved, several widths and a degenerate zero-length arrow
    for (let i = 0; i < 300; i++) {
      const start = p(), end = i % 30 === 0 ? start : p();
      const a = { ...createAnnotation("Arrow", "x"), style: STYLES[i % 5], strokeWidth: [1, 2, 4, 8, 16][i % 5], startPoint: start, endPoint: end, curvePoint: p(), curvePointActivated: i % 3 === 0 } as any;
      arrows.push({ arrow: a, figures: arrowFigures(a) });
    }
    const freehand: unknown[] = [];
    for (let i = 0; i < 100; i++) {
      const n = i % 10;
      const points = Array.from({ length: n }, () => p());
      freehand.push({ points, width: [1, 3, 6][i % 3], head: freehandArrowHead(points, [1, 3, 6][i % 3]) ?? null });
    }
    const tails: unknown[] = [];
    for (let i = 0; i < 200; i++) {
      const a = p(), t = p(), b = p(), q = p(), tol = [0, 2, 5][i % 3];
      tails.push({ a, t, b, q, tol, bounds: tailBounds(a, t, b), hit: tailHitTest(q, a, t, b, tol) ? 1 : 0 });
    }
    write("annotations/arrows.json", { multipliers: STYLES.map((s) => [s, arrowHeadWidthMultiplier(s)]), heads, arrows, freehand, tails });
  });

  it("curves", () => {
    const r = rng(37);
    const p = (): { x: number; y: number } => ({ x: Math.round((r() * 300) * 4) / 4, y: Math.round((r() * 300) * 4) / 4 });
    const rows: unknown[] = [];
    for (let i = 0; i < 300; i++) {
      const kind = i % 2 === 0 ? "Line" : "Arrow";
      const start = p(), end = i % 40 === 0 ? start : p();
      const a = { ...createAnnotation(kind, "c"), startPoint: start, endPoint: end, curvePoint: p(), curvePointActivated: i % 3 !== 0, style: kind === "Arrow" ? STYLES[(i >> 1) % 5] : undefined, strokeWidth: [1, 4, 9][i % 3] } as any;
      const q = p(), d = p();
      rows.push({
        a, point: q, delta: d,
        supports: supportsCurve(a) ? 1 : 0, has: hasCurve(a) ? 1 : 0, effective: effectiveCurvePoint(a), control: quadraticControlPoint(a),
        path: pathPoints(a, 24), path5: pathPoints(a, 5), distance: num(distanceToPath(a, q, 24)), bounds: curvedBounds(a),
        tangentStart: tangentAtStart(a), tangentEnd: tangentAtEnd(a),
        reset: resetCurvePoint(a), ensure: ensureCurveActivated(a), set: setCurvePoint(a, q), offset: offsetCurvePoint(a, d.x, d.y), endpoints: setEndpoints(a, q, d),
      });
    }
    write("annotations/curves.json", { rows });
  });

  it("step text", () => {
    const values = [-5, -1, 0, 1, 2, 3, 4, 9, 10, 25, 26, 27, 52, 53, 100, 255, 701, 702, 703, 1994, 3999, 4000, 4999, 5000];
    for (let i = 1; i <= 80; i++) values.push(i * 7);
    write("annotations/steps.json", {
      format: STEPS.flatMap((s) => values.map((v) => [s, v, safe(() => formatStep(v, s))])),
      preview: STEPS.map((s) => [s, stepPreviewText(s)]),
    });
  });
});
