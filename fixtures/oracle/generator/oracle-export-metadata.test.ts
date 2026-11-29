// Oracle exporter, part 4 (R0-09 / C-31): metadata readers, strippers, number and format helpers.
// Run (inside packages/core of the oracle worktree, with test/metadata/builders.ts present):
//   ORACLE_OUT=<dir> npx vitest run test/oracle-export-metadata.test.ts
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, it } from "vitest";
import {
  bytesSource, canStripMetadata, detectMetadataFormat, dotNetDouble, formatCustom, formatMetadataFileSize, metadataFormatName,
  metadataMimeType, planStripMetadata, readMetadata,
} from "../src/index.js";
import {
  aviWithMetadata, gifWithMetadata, jpegWithMetadata, mp4WithMetadata, pngWithMetadata, webmWithMetadata, webpWithMetadata, wmvWithMetadata,
} from "./metadata/builders.js";

const out = process.env["ORACLE_OUT"] ?? "oracle-out";
// Writes one JSON file below the output folder.
const write = (rel: string, data: unknown): void => {
  const path = join(out, rel);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `${JSON.stringify(data)}\n`);
};
const hex = (data: Uint8Array): string => Array.from(data, (v) => v.toString(16).padStart(2, "0")).join("");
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

const FILES: [string, Uint8Array][] = [
  ["a.jpg", jpegWithMetadata()], ["a.png", pngWithMetadata()], ["a.gif", gifWithMetadata()], ["a.webp", webpWithMetadata()],
  ["a.avi", aviWithMetadata()], ["a.mp4", mp4WithMetadata()], ["a.webm", webmWithMetadata()], ["a.wmv", wmvWithMetadata()],
];

// One read: the rows as "group | tag | value", or an error marker (the message is not compared across languages).
const readRows = async (data: Uint8Array, name: string): Promise<string[] | string> => {
  const extension = name.includes(".") ? name.slice(name.lastIndexOf(".")) : "";
  try {
    return (await readMetadata(bytesSource(data), { name, extension })).map((v) => `${v.group} | ${v.tag} | ${v.value}`);
  } catch (error) {
    // The message names the failure; only the fact of failing is compared, except for the known `formatCustom(NaN)` throw
    return (error as Error).message;
  }
};

describe("oracle export 4: metadata", () => {
  it("reads whole files and damaged copies", async () => {
    const files = FILES.map(([name, data]) => ({ name, data: hex(data) }));
    const whole: unknown[] = [];
    const damaged: unknown[] = [];
    // Whole files first
    for (let f = 0; f < FILES.length; f++) whole.push([f, await readRows(FILES[f]![1], FILES[f]![0])]);
    const rnd = mulberry(7);
    // Then truncations (every length of the first 48 bytes, then 24 spread over the rest), byte flips and zeroed tails
    for (let f = 0; f < FILES.length; f++) {
      const [name, data] = FILES[f]!;
      const lengths = new Set<number>();
      for (let n = 0; n <= Math.min(48, data.length); n++) lengths.add(n);
      for (let k = 1; k <= 24; k++) lengths.add(Math.floor((data.length * k) / 25));
      for (const n of lengths) damaged.push([f, "cut", n, 0, await readRows(data.slice(0, n), name)]);
      for (let k = 0; k < 60; k++) {
        const pos = Math.floor(rnd() * data.length);
        const value = Math.floor(rnd() * 256);
        const copy = new Uint8Array(data);
        copy[pos] = value;
        damaged.push([f, "set", pos, value, await readRows(copy, name)]);
      }
      for (let k = 0; k < 10; k++) {
        const pos = Math.floor(rnd() * data.length);
        const copy = new Uint8Array(data);
        const count = 1 + Math.floor(rnd() * 16);
        copy.fill(0, pos, Math.min(data.length, pos + count));
        damaged.push([f, "zero", pos, count, await readRows(copy, name)]);
      }
    }
    write("metadata/read.json", { files, whole, damagedColumns: ["file", "op", "pos", "value", "rows"], damaged });
  });

  it("strips", async () => {
    const rows: unknown[] = [];
    // Each file, whole and with a few cuts (broken files must fail with the same message)
    for (let f = 0; f < FILES.length; f++) {
      const [name, data] = FILES[f]!;
      const extension = name.slice(name.lastIndexOf("."));
      for (const cut of [data.length, data.length - 1, Math.floor(data.length / 2), 12, 0]) {
        const copy = data.slice(0, Math.max(0, cut));
        try {
          const outcome = await planStripMetadata(bytesSource(copy), extension);
          if (outcome.kind === "rewrite") rows.push([f, cut, "rewrite", outcome.output === undefined ? null : hex(outcome.output)]);
          else rows.push([f, cut, "patch", outcome.patches.map((p) => ("bytes" in p ? [p.offset, hex(p.bytes)] : [p.offset, p.zeros]))]);
        } catch (error) {
          rows.push([f, cut, "error", (error as Error).message]);
        }
      }
    }
    write("metadata/strip.json", { columns: ["file", "length", "kind", "result"], rows });
  });

  it("numbers and formats", () => {
    const values = [0, 1, -1, 0.5, 0.45455, 1.005, 2.5, 1234.5678, 1e21, 1e-7, 123456789.123456789, NaN, Infinity, -0.0001, 99.9999, 0.1 + 0.2];
    const custom: unknown[] = [];
    // Grid of decimal and integer digit counts (NaN and Infinity throw in `formatCustom`, so they are left out)
    for (const v of values.filter(Number.isFinite)) for (const [minDec, maxDec, minInt] of [[0, 0, 1], [0, 3, 1], [2, 2, 1], [1, 5, 3], [0, 8, 2]]) custom.push([String(v), minDec, maxDec, minInt, formatCustom(v, minDec!, maxDec!, minInt)]);
    const dots = values.map((v) => [String(v), dotNetDouble(v)]);
    const sizes = [0, 1, 1023, 1024, 1025, 1536, 1048576, 5_000_000, 1073741824, 2 ** 40, 2 ** 50].map((n) => [n, formatMetadataFileSize(n)]);
    const headers: [string, number[]][] = [
      ["jpeg", [0xff, 0xd8, 0xff]], ["png", [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]], ["gif", [0x47, 0x49, 0x46, 0x38, 0x39, 0x61]], ["bmp", [0x42, 0x4d]],
      ["tiff", [0x49, 0x49, 0x2a, 0x00]], ["webp", [0x52, 0x49, 0x46, 0x46, 0, 0, 0, 0, 0x57, 0x45, 0x42, 0x50]], ["avi", [0x52, 0x49, 0x46, 0x46, 0, 0, 0, 0, 0x41, 0x56, 0x49, 0x20]],
      ["ico", [0, 0, 1, 0]], ["mp4", [0, 0, 0, 0x18, 0x66, 0x74, 0x79, 0x70, 0x69, 0x73, 0x6f, 0x6d]], ["mkv", [0x1a, 0x45, 0xdf, 0xa3]], ["asf", [0x30, 0x26, 0xb2, 0x75, 0x8e, 0x66, 0xcf, 0x11]], ["none", [1, 2, 3]], ["empty", []],
    ];
    const formats: unknown[] = [];
    // Each header with several extensions (the extension is a fallback for formats without magic bytes)
    for (const [label, bytes] of headers) {
      for (const ext of [".jpg", ".png", ".heic", ".mov", ".mp3", ".ICO", ""]) {
        const format = detectMetadataFormat(new Uint8Array(bytes), ext);
        formats.push([label, ext, format, metadataFormatName(format, ext), metadataMimeType(format, ext), canStripMetadata(format, ext) ? 1 : 0]);
      }
    }
    write("metadata/formats.json", { customColumns: ["value", "minDec", "maxDec", "minInt", "text"], custom, dots, sizes, formats });
  });
});
