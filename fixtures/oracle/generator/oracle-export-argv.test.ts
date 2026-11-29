// Oracle exporter, part 8 (R0-09 / C-31): converter, GIF palette, thumbnail and trimmer argv plus the thumbnailer planning.
// Run: ORACLE_OUT=<dir> npx vitest run test/oracle-export-argv.test.ts
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, it } from "vitest";
import { buildConverterArgs, CONVERTER_VIDEO_CODECS, converterExtension, isInputAnimationOnly } from "../src/formats/ffmpeg/converter-args.js";
import { buildGifPaletteFilter, gifPaletteArgs } from "../src/formats/ffmpeg/gif-args.js";
import { buildThumbnailArgs, timeSlice } from "../src/formats/ffmpeg/thumbnail-args.js";
import {
  buildTrimArguments, buildTrimCommand, checkTrim, parseTrimProgress, requiredTrimExtension, trimLogTail, trimTemporaryName, trimTimestamp,
} from "../src/features/tools/video-trimmer/plan.js";
import {
  formatTimeSpan, planThumbnailSheet, thumbnailDisplaySize, thumbnailFrameName, thumbnailOutputDirectory, thumbnailResultPaths, thumbnailSeekSeconds, thumbnailSheetName, videoInfoText,
} from "../src/features/tools/video-thumbnailer/plan.js";
import { createVideoThumbnailOptions } from "../src/domain/models/generated/settings.js";

const out = process.env["ORACLE_OUT"] ?? "oracle-out";
// Writes one JSON file below the output folder.
const write = (rel: string, data: unknown): void => {
  const path = join(out, rel);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `${JSON.stringify(data)}\n`);
};

describe("oracle export: argv", () => {
  it("converter, gif, thumbnail, trimmer", () => {
    // 1. Converter: every codec, quality and bitrate mode, animated and plain inputs, custom arguments
    const inputs = ["/m/in put.mp4", "/m/a.GIF", "/m/b.webp", "/m/c.png", "/m/d.apng", "/m/e.mkv"];
    const converter: unknown[] = [];
    for (const videoCodec of CONVERTER_VIDEO_CODECS) {
      for (const videoQuality of [-5, 0, 1, 4, 18, 31, 51, 63, 99]) {
        for (const videoQualityUseBitrate of [false, true]) {
          // The bitrate only matters in bitrate mode (and for the hardware encoders)
          for (const videoQualityBitrate of videoQualityUseBitrate ? [1, 2500, 80000] : [4000]) {
            for (const inputFilePath of inputs) {
              const options = { inputFilePath, outputFilePath: "/o/out file.x", videoCodec, videoQuality, videoQualityUseBitrate, videoQualityBitrate };
              converter.push({ options, args: buildConverterArgs(options), animationOnly: isInputAnimationOnly(inputFilePath) });
            }
          }
        }
      }
    }
    for (const customArguments of ["", "-vf scale=640:-1 -y", '-metadata title="My Clip" "x y"', "  ", '"open']) {
      const options = { inputFilePath: "/m/in.mp4", outputFilePath: "/o/out.mp4", videoCodec: "x264", videoQuality: 23, videoQualityUseBitrate: false, videoQualityBitrate: 4000, useCustomArguments: true, customArguments };
      converter.push({ options, args: buildConverterArgs(options), animationOnly: false });
    }
    const extensions = CONVERTER_VIDEO_CODECS.map((codec) => ({ codec, extension: converterExtension(codec) }));
    // 2. GIF palette filters
    const gif: unknown[] = [];
    for (const statsMode of ["full", "diff", "single"]) for (const dither of ["none", "bayer", "sierra2_4a", "floyd_steinberg"]) for (const bayer of [0, 1, 2, 5]) gif.push({ statsMode, dither, bayer, filter: buildGifPaletteFilter(statsMode, dither, bayer), args: gifPaletteArgs(statsMode, dither, bayer) });
    // 3. Thumbnail frame argv and the time slice
    const thumbnailArgs = ["/m/my video.mp4", "C:\\my video.mp4", "/m/é ü.mkv"].flatMap((media) => [0, 1, 12, 3599, 86400].map((seconds) => ({ media, seconds, output: `/t/x-${seconds}.png`, args: buildThumbnailArgs(media, seconds, `/t/x-${seconds}.png`) })));
    const slices: unknown[] = [];
    for (const duration of [0, 0.4, 1, 59.9, 100, 3600.5, 86399.99]) for (const count of [1, 2, 3, 4, 9, 11, 100]) slices.push({ duration, count, slice: timeSlice(duration, count) });
    write("ffmpeg/converter.json", { converter, extensions, gif, thumbnailArgs, slices });

    // 4. Trimmer
    const trimArgs: unknown[] = [];
    for (const precise of [false, true]) for (const [start, end] of [[0, 1], [1.5, 10], [0.1234567, 3.9999996], [12.0000004, 99.5], [3600, 7200.25], [0.000001, 0.000002], [5, 5.0000005]] as const) {
      trimArgs.push({ input: "/m/in put.mkv", output: "/o/out.mp4", start, end, precise, args: buildTrimArguments("/m/in put.mkv", "/o/out.mp4", start, end, precise), command: buildTrimCommand("/m/in put.mkv", "/o/out.mp4", start, end, precise) });
    }
    const stamps = [0, -0, 1, 0.5, 0.1234565, 0.1234564, 1e-7, 5e-7, 1234.5678901, 3600, 1e21, 1.0000005, 2.5e-6].map((seconds) => ({ seconds, text: trimTimestamp(seconds) }));
    const checks: unknown[] = [];
    for (const [input, output] of [["/m/a.mkv", "/o/a.mkv"], ["/m/a.mkv", "/o/a.mp4"], ["/m/A.MKV", "/m/a.mkv"], ["/m/a.mp4", "/m/A.MP4"], ["/m/a", "/o/b"], ["/m.d/a", "/m.d/b.mp4"], ["C:\\v.d\\a.webm", "C:\\o\\b.WEBM"]] as const)
      for (const precise of [false, true]) for (const [start, end, duration] of [[0, 5, 10], [-1, 5, 10], [5, 5, 10], [6, 5, 10], [0, 11, 10], [0, 10, 10], [Number.NaN, 5, 10], [0, Number.POSITIVE_INFINITY, 10]] as const)
        checks.push({ input, output, start: Number.isNaN(start) ? "nan" : start, end: end === Number.POSITIVE_INFINITY ? "inf" : end, duration, precise, refusal: checkTrim(input, output, start, end, duration, precise) ?? null });
    const required = [["/m/a.MKV", false], ["/m/a.MKV", true], ["/m.d/a", false], ["a.tar.gz", false]].map(([input, precise]) => ({ input, precise, ext: requiredTrimExtension(input as string, precise as boolean) }));
    const progress = ["out_time_us=5000000", "out_time_us=N/A", "out_time_us=", "out_time_us= 2500000 ", "out_time_us=-100", "out_time_us=99999999999", "frame=3", "out_time_ms=1", "out_time_us=1e6", "out_time_us=0x10"].flatMap((line) => [10, 3.5].map((duration) => ({ line, duration, percent: parseTrimProgress(line, duration) ?? null })));
    const tails = [0, 5, 32768, 32769, 40000].map((length) => ({ length, tail: trimLogTail("x".repeat(length - Math.min(length, 3)) + "abc".slice(0, Math.min(length, 3))).length }));
    write("tools/trimmer.json", { trimArgs, stamps, checks, required, temp: trimTemporaryName("ID", ".mp4"), progress, tails });

    // 5. Thumbnailer planning
    const seeks: unknown[] = [];
    for (const [duration, count] of [[100, 4], [59.9, 9], [3600.5, 3], [10, 12], [0, 3]] as const) for (const random of [false, true]) for (const r of [0, 0.5, 0.999999]) for (let index = 0; index < count; index++)
      seeks.push({ index, count, duration, random, r, seconds: thumbnailSeekSeconds(index, count, duration, random, () => r) });
    const names = ["/m/clip.mp4", "C:\\v\\my.clip.mkv", "noext", "/m/.hidden", "/m/a.b.c"].flatMap((media) => ["PNG", "JPEG", "jpg", "Gif", "BMP", "tiff", "Webp", ""].map((format) => ({ media, format, seconds: 42, frame: thumbnailFrameName(media, 42, format), sheet: thumbnailSheetName(media, "_Thumbnail", format) })));
    const display = [[1920, 1080], [400, 300], [513, 7], [1000, 333], [3, 1000]].flatMap(([w, h]) => [0, 1, 512, 640, 1000, 2000].map((maxWidth) => ({ w, h, maxWidth, size: thumbnailDisplaySize({ width: w!, height: h! }, maxWidth) })));
    const spans = [0, 1, 59, 60, 3599, 3600, 86399, 86400, 90061, 1.9, 172800.5].map((seconds) => ({ seconds, text: formatTimeSpan(seconds) }));
    const infos = [
      { fileName: "a.mp4", durationSeconds: 3725.9, bitrateKbps: 1200 },
      { fileName: "b.mkv", durationSeconds: 59, bitrateKbps: 0, videoCodec: "h264", width: 1920, height: 1080, fps: 29.97 },
      { fileName: "c.webm", durationSeconds: 5, bitrateKbps: 64, videoCodec: "vp9", fps: 30, audioCodec: "opus" },
      { fileName: "d.mp3", durationSeconds: 90000, bitrateKbps: 320, videoCodec: "", audioCodec: "mp3" },
      { fileName: "e.mp4", durationSeconds: 1, bitrateKbps: 1, videoCodec: "av1", width: 640, height: 360, fps: 23.976024, audioCodec: "" },
    ].map((info) => ({ info, text: videoInfoText(info) }));
    const base = createVideoThumbnailOptions();
    const sheets: unknown[] = [];
    for (const columnCount of [0, 1, 3, 4]) for (const count of [1, 5, 9]) for (const overrides of [{}, { addVideoInfo: false, drawShadow: false, drawBorder: false, maxThumbnailWidth: 0 }, { padding: 0, spacing: 0, maxThumbnailWidth: 100 }]) {
      const options = { ...base, columnCount, ...overrides };
      const sizes = Array.from({ length: count }, (_, i) => ({ width: 1280 - i * 10, height: 720 - i * 5 }));
      const stamps2 = sizes.map((_, i) => (i + 1) * 61.5);
      for (const info of ["Filename: a", ""]) sheets.push({ options, sizes, stamps: stamps2, info, infoHeight: 17, plan: planThumbnailSheet(sizes, stamps2, options, info, 17) });
    }
    sheets.push({ options: base, sizes: [], stamps: [], info: "x", infoHeight: 17, plan: planThumbnailSheet([], [], base, "x", 17) });
    const results: unknown[] = [];
    for (const combineScreenshots of [false, true]) for (const keepScreenshots of [false, true]) for (const frames of [[], ["/t/a-1.png", "/t/a-2.png"]]) for (const folder of ["/t", "/t/", "C:\\t", "C:\\t\\", "", "C:\\a/b"]) {
      const options = { combineScreenshots, keepScreenshots, filenameSuffix: "_Thumbnail", imageFormat: "JPEG" };
      results.push({ folder, media: "/m/clip.mp4", frames, options, result: thumbnailResultPaths(folder, "/m/clip.mp4", frames, options) });
    }
    const dirs = ["DefaultFolder", "ParentFolder", "CustomFolder", "Other"].flatMap((outputLocation) => ["/m/clip.mp4", "C:\\v\\clip.mp4", "clip.mp4"].flatMap((media) => [undefined, "/d"].map((defaultOutputDirectory) => {
      const options = { outputLocation, customOutputDirectory: "%y/custom", defaultOutputDirectory };
      return { media, options, dir: thumbnailOutputDirectory(options as never, media, (p) => p.replaceAll("%y", "2024")) };
    })));
    write("tools/thumbnailer.json", { seeks, names, display, spans, infos, sheets, results, dirs });
  });
});
