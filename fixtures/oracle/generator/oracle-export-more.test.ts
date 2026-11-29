// Oracle exporter, part 2 (R0-09 / C-31): pipeline plans. Run: ORACLE_OUT=<dir> npx vitest run test/oracle-export-more.test.ts
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, it } from "vitest";
import {
  AFTER_CAPTURE_TASKS, AFTER_UPLOAD_TASKS, planAfterCapture, planAfterUpload, prepareAfterCaptureFlags,
  applyUrlRegex, forceHttpsUrl, isUrlExpectedAfterUpload, TASK_JOBS,
  type AfterCaptureTask, type AfterUploadTask,
} from "../src/index.js";

const out = process.env["ORACLE_OUT"] ?? "/tmp/oracle";
// Writes one JSON file below the output folder (compact for the large tables).
const write = (rel: string, data: unknown, compact = false): void => {
  const path = join(out, rel);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `${JSON.stringify(data, null, compact ? 0 : 2)}\n`);
};

// The bit of each flag name is its index, as in the Rust `AfterCaptureTasks` / `AfterUploadTasks`.
const captureBits = (set: ReadonlySet<AfterCaptureTask>): number => AFTER_CAPTURE_TASKS.reduce((n, name, i) => (set.has(name) ? n | (1 << i) : n), 0);
const uploadBits = (set: ReadonlySet<AfterUploadTask>): number => AFTER_UPLOAD_TASKS.reduce((n, name, i) => (set.has(name) ? n | (1 << i) : n), 0);
const captureSet = (bits: number): Set<AfterCaptureTask> => new Set(AFTER_CAPTURE_TASKS.filter((_, i) => (bits & (1 << i)) !== 0));
const uploadSet = (bits: number): Set<AfterUploadTask> => new Set(AFTER_UPLOAD_TASKS.filter((_, i) => (bits & (1 << i)) !== 0));

describe("oracle export 2: pipeline plans", () => {
  it("after-capture plans", () => {
    // Only these 13 flags change the plan, so every subset of them is exported (2^13 x 2 x 2 rows)
    const planning: AfterCaptureTask[] = [
      "BeautifyImage", "AddImageEffects", "AnnotateImage", "CopyImageToClipboard", "PinToScreen", "SendImageToPrinter",
      "SaveImageToFile", "SaveImageToFileWithDialog", "SaveThumbnailImageToFile", "PerformActions", "DoOCR", "UploadImageToHost", "AnalyzeImage",
    ];
    const rows: unknown[] = [];
    // Every subset of the planning flags
    for (let mask = 0; mask < 1 << planning.length; mask++) {
      const flags = new Set(planning.filter((_, i) => (mask & (1 << i)) !== 0));
      for (const alreadyAnnotated of [false, true]) {
        for (const hasActiveActions of [false, true]) {
          const steps = planAfterCapture(flags, { alreadyAnnotated, hasActiveActions }).map((s) => s.kind);
          // [flag bits, alreadyAnnotated, hasActiveActions, steps]
          rows.push([captureBits(flags), alreadyAnnotated ? 1 : 0, hasActiveActions ? 1 : 0, steps.join(",")]);
        }
      }
    }
    // Full-width rows: each of the 21 flags alone, then all on (flags that plan nothing must not change the plan)
    const singles: unknown[] = [];
    for (let i = 0; i <= AFTER_CAPTURE_TASKS.length; i++) {
      const flags = captureSet(i === AFTER_CAPTURE_TASKS.length ? (1 << AFTER_CAPTURE_TASKS.length) - 1 : 1 << i);
      singles.push([captureBits(flags), 0, 1, planAfterCapture(flags, { hasActiveActions: true }).map((s) => s.kind).join(",")]);
    }
    write("pipeline/after-capture-plans.json", { columns: ["flagBits", "alreadyAnnotated", "hasActiveActions", "steps"], rows, singles }, true);
  });

  it("prepare flags", () => {
    const rows: unknown[] = [];
    // Flags that matter (Annotate bit 4, Effects bit 3), none, both and all
    for (const bits of [0, 1 << 3, 1 << 4, (1 << 3) | (1 << 4), (1 << 21) - 1]) {
      // Every combination of the three context booleans
      for (let c = 0; c < 8; c++) {
        const ctx = { allowAnnotation: (c & 1) !== 0, isRegionCapture: (c & 2) !== 0, imageEffectOnlyRegionCapture: (c & 4) !== 0 };
        rows.push([bits, c, captureBits(prepareAfterCaptureFlags(captureSet(bits), ctx))]);
      }
    }
    write("pipeline/prepare-flags.json", { columns: ["flagBits", "ctxBits(allowAnnotation=1,isRegion=2,effectOnlyRegion=4)", "resultBits"], rows }, true);
  });

  it("after-upload plans", () => {
    const rows: unknown[] = [];
    // Every flag subset x job x regex x https x URL length rule
    for (let mask = 0; mask < 1 << AFTER_UPLOAD_TASKS.length; mask++) {
      for (const job of TASK_JOBS) {
        for (const regex of [false, true]) {
          for (const https of [false, true]) {
            for (const [urlLength, auto] of [[10, 0], [10, 20], [50, 20], [20, 20]]) {
              const steps = planAfterUpload(uploadSet(mask), {
                job, urlRegexReplace: regex, urlRegexReplacePattern: "a(b)", urlRegexReplaceReplacement: "$1",
                resultForceHTTPS: https, urlLength: urlLength!, autoShortenURLLength: auto!,
              }).map((s) => s.kind);
              rows.push([uploadBits(uploadSet(mask)), job, regex ? 1 : 0, https ? 1 : 0, urlLength, auto, steps.join(",")]);
            }
          }
        }
      }
    }
    write("pipeline/after-upload-plans.json", { columns: ["flagBits", "job", "regex", "https", "urlLength", "autoShortenLength", "steps"], rows }, true);
  });

  it("url helpers", () => {
    const urls = ["http://a.b/c", "HTTP://A.B", "https://x", "ftp://x", "", "see http://x", "http://http://x"];
    // Includes an invalid pattern ("(") and an empty one
    const regexCases = [["a(b)", "$1"], ["(", "x"], ["^http://", "https://"], ["", "-"], ["b+", "[$&]"]];
    write("pipeline/url-helpers.json", {
      forceHttps: urls.map((u) => [u, forceHttpsUrl(u)]),
      applyRegex: ["abc", "http://a.b/c", "xabbbc"].flatMap((u) => regexCases.map(([p, r]) => {
        const res = applyUrlRegex(u, p!, r!);
        return [u, p, r, res.url, res.error === undefined ? 0 : 1];
      })),
      urlExpected: TASK_JOBS.map((j) => [j, isUrlExpectedAfterUpload(j) ? 1 : 0]),
    });
  });
});
