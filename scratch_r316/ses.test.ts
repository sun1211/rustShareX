// Editor session rules (flow 14 §1–§2): URL box and download of the start screen, recent files, auto-close and auto-copy after task actions.
import { describe, expect, it } from "vitest";
import { createApplicationConfig, createImageEditorOptions, createPathApi, createSeededRandom, createTaskSettings } from "../../src/index.js";
import { createFakeClock, createRgbaOnlyRaster } from "../../src/testing/index.js";
import { createImagePipelineService } from "../../src/services/image-pipeline-service.js";
import {
  EditorCore, addRecentImageFile, editorDefaultSavePath, editorFormatSettings, encodeEditorImage, uploadOnlyTaskSettings, canSubmitStartScreenUrl, downloadEditorImage, isHttpUrl, removeRecentImageFile, shouldAutoCopy, startScreenUrlFromClipboard, taskActionOutcome,
} from "../../src/features/editor/index.js";
import type { HttpClient, HttpRequest } from "../../src/interfaces/network.js";

/** An HTTP client that records the request and answers with a fixed status, body or error. */
const fakeHttp = (answer: { status?: number; body?: Uint8Array; error?: Error }): HttpClient & { requests: HttpRequest[] } => {
  const requests: HttpRequest[] = [];
  return {
    requests,
    request: async <T,>(req: HttpRequest) => {
      requests.push(req);
      // A network failure or timeout
      if (answer.error !== undefined) throw answer.error;
      return { status: answer.status ?? 200, headers: {}, body: (answer.body ?? new Uint8Array([1, 2, 3])) as T, url: req.url };
    },
  };
};

describe("[F-ED-02] start screen: Load image from URL", () => {
  it("[F-ED-02] accepts only absolute http and https URLs", () => {
    // The original's Uri.TryCreate(Absolute) + scheme check
    expect(isHttpUrl("https://example.com/image.png")).toBe(true);
    expect(isHttpUrl("  http://example.com/a.jpg ")).toBe(true);
    expect(isHttpUrl("ftp://example.com/a.png")).toBe(false);
    expect(isHttpUrl("example.com/a.png")).toBe(false);
    expect(isHttpUrl("file:///Users/a.png")).toBe(false);
    expect(isHttpUrl("")).toBe(false);
  });

  it("[F-ED-02] prefills the URL box from the clipboard only with an http(s) URL", () => {
    expect(startScreenUrlFromClipboard(" https://example.com/x.png\n")).toBe("https://example.com/x.png");
    expect(startScreenUrlFromClipboard("hello")).toBe("");
    expect(startScreenUrlFromClipboard(undefined)).toBe("");
  });

  it("[F-ED-02] enables Load only with text and while nothing loads", () => {
    expect(canSubmitStartScreenUrl("https://a.b/c.png", false)).toBe(true);
    expect(canSubmitStartScreenUrl("   ", false)).toBe(false);
    expect(canSubmitStartScreenUrl("https://a.b/c.png", true)).toBe(false);
  });

  it("[F-ED-02] downloads with the ShareX user agent and a 30 s timeout", async () => {
    // A 200 answer returns the body for the editor to decode
    const http = fakeHttp({ body: new Uint8Array([9, 9]) });
    const result = await downloadEditorImage(http, " https://example.com/image.png ");
    expect(result).toEqual({ kind: "ok", bytes: new Uint8Array([9, 9]) });
    expect(http.requests[0]).toMatchObject({ method: "GET", url: "https://example.com/image.png", headers: { "User-Agent": "ShareX" }, responseType: "bytes", timeoutMs: 30_000 });
  });

  it("[F-ED-02] reports an invalid URL without any request", async () => {
    const http = fakeHttp({});
    expect(await downloadEditorImage(http, "not a url")).toEqual({ kind: "invalid-url" });
    expect(http.requests).toHaveLength(0);
  });

  it("[F-ED-02] turns a non-success status and a network error into the status message", async () => {
    // EnsureSuccessStatusCode: 404 is an error
    expect(await downloadEditorImage(fakeHttp({ status: 404 }), "https://a.b/c.png")).toEqual({ kind: "failed", message: "Response status code does not indicate success: 404." });
    // A thrown error keeps its message ("Failed to download image: {0}")
    expect(await downloadEditorImage(fakeHttp({ error: new Error("timeout") }), "https://a.b/c.png")).toEqual({ kind: "failed", message: "timeout" });
  });
});

describe("[F-ED-02] recent image files", () => {
  it("[F-ED-02][FS-14-14] puts the newest file first without duplicates and keeps at most MaxRecentImageFiles", () => {
    // 1. Twelve files opened in order: the list keeps the ten newest
    let options = createImageEditorOptions();
    // Open /p/0.png … /p/11.png one after another
    for (let i = 0; i < 12; i++) options = addRecentImageFile(options, `/p/${i}.png`);
    expect(options.recentImageFiles).toHaveLength(10);
    expect(options.recentImageFiles[0]).toBe("/p/11.png");
    // 2. Reopening an older file moves it to the top
    options = addRecentImageFile(options, "/p/5.png");
    expect(options.recentImageFiles.slice(0, 2)).toEqual(["/p/5.png", "/p/11.png"]);
    expect(options.recentImageFiles.filter((p) => p === "/p/5.png")).toHaveLength(1);
    // 3. A picture without a path is not remembered
    expect(addRecentImageFile(options, "")).toBe(options);
  });

  it("[F-ED-02] removes a file that no longer exists and saves the options through the editor", () => {
    // The editor core emits toolOptionsChanged so the host saves the list
    const core = new EditorCore();
    const saved: string[][] = [];
    core.on("toolOptionsChanged", (o) => saved.push([...o.recentImageFiles]));
    core.addRecentImageFile("/a.png");
    core.addRecentImageFile("/b.png");
    core.removeRecentImageFile("/a.png");
    expect(saved).toEqual([["/a.png"], ["/b.png", "/a.png"], ["/b.png"]]);
    // Removing an unknown path saves nothing
    core.removeRecentImageFile("/zzz.png");
    expect(saved).toHaveLength(3);
    expect(removeRecentImageFile(core.toolOptions, "/zzz.png")).toBe(core.toolOptions);
  });
});

describe("[F-ED-04] after a task action", () => {
  it("[F-ED-04][FS-14-01] notifies, or closes without a notification when AutoCloseEditorOnTask is on", () => {
    expect(taskActionOutcome({ autoCloseEditorOnTask: false }, true)).toEqual({ notify: true, close: false });
    expect(taskActionOutcome({ autoCloseEditorOnTask: true }, true)).toEqual({ notify: false, close: true });
    // A cancelled save neither notifies nor closes (the picture stays)
    expect(taskActionOutcome({ autoCloseEditorOnTask: true }, false)).toEqual({ notify: false, close: false });
  });

  it("[F-ED-04] auto-copies only with the option on and a picture open", () => {
    expect(shouldAutoCopy({ autoCopyImageToClipboard: true }, true)).toBe(true);
    expect(shouldAutoCopy({ autoCopyImageToClipboard: true }, false)).toBe(false);
    expect(shouldAutoCopy({ autoCopyImageToClipboard: false }, true)).toBe(false);
  });
});

describe("[F-ED-03][FS-14-02] Save without a path", () => {
  // A fixed clock and a Linux path layout: <personal>/Screenshots/<%y-%mo>
  const env = {
    clock: createFakeClock(Date.UTC(2024, 2, 9, 15, 4, 5)), random: createSeededRandom(3), platform: "linux" as const,
    api: createPathApi("linux"), exeDir: "/opt/sx", personalFolder: "/home/me/ShareX", variables: { specialFolders: {} }, directoryExists: () => false,
  };
  const task = (pattern: string, imageFormat: string) => ({
    ...createTaskSettings(),
    uploadSettings: { ...createTaskSettings().uploadSettings!, nameFormatPattern: pattern },
    imageSettings: { ...createTaskSettings().imageSettings!, imageFormat },
  });

  it("[FS-14-02] uses the screenshots folder, the name pattern and the ImageFormat extension", () => {
    // PNG task: <folder>/<pattern>.png
    expect(editorDefaultSavePath(env, createApplicationConfig(), task("%y%mo%d", "PNG"), undefined).path).toBe("/home/me/ShareX/Screenshots/2024-03/20240309.png");
    // JPEG is written with the .jpg extension; %width/%height come from the picture
    expect(editorDefaultSavePath(env, createApplicationConfig(), task("img_%width", "JPEG"), { width: 320, height: 200 }).path).toBe("/home/me/ShareX/Screenshots/2024-03/img_320.jpg");
  });

  it("[FS-14-02] advances the auto-increment counter for the host to store", () => {
    // %i uses and advances NameParserAutoIncrementNumber
    const app = { ...createApplicationConfig(), nameParserAutoIncrementNumber: 4 };
    expect(editorDefaultSavePath(env, app, task("n%i", "PNG"), undefined)).toEqual({ path: "/home/me/ShareX/Screenshots/2024-03/n5.png", autoIncrementNumber: 5 });
  });
});

describe("[F-ED-03] Upload from the editor", () => {
  it("[F-ED-03] runs the image task with only Upload image to host", () => {
    // Original: UploadManager.UploadImage sets UseDefaultAfterCaptureJob = false and AfterCaptureJob = UploadImageToHost
    const settings = uploadOnlyTaskSettings({ ...createTaskSettings(), afterCaptureJob: "CopyImageToClipboard, SaveImageToFile" });
    expect(settings.useDefaultAfterCaptureJob).toBe(false);
    expect(settings.afterCaptureJob).toBe("UploadImageToHost");
  });
});

describe("[F-ED-03] saved file format", () => {
  it("[F-ED-03] encodes by the extension's format: PNG, JPEG, GIF, BMP", () => {
    // A 2x2 opaque red picture; each format is recognised by its signature
    const image = { width: 2, height: 2, data: new Uint8ClampedArray(16).fill(255) };
    const head = (format: string): number[] => [...encodeEditorImage(image, format).slice(0, 3)];
    expect(head("png")).toEqual([0x89, 0x50, 0x4e]);
    expect(head("jpeg")).toEqual([0xff, 0xd8, 0xff]);
    expect(head("gif")).toEqual([0x47, 0x49, 0x46]);
    expect(head("bmp").slice(0, 2)).toEqual([0x42, 0x4d]);
  });
});

describe("[F-ED-03][PS-04] Save as through the imaging pipeline", () => {
  /** A picture with a gradient and some noise, so every encoder has real work; `alpha` makes the right half transparent. */
  const picture = (alpha: boolean) => {
    const width = 40;
    const height = 24;
    const data = new Uint8ClampedArray(width * height * 4);
    let seed = 3;
    // Every pixel: a gradient with a little deterministic noise
    for (let y = 0; y < height; y += 1) {
      for (let x = 0; x < width; x += 1) {
        seed = (seed * 1103515245 + 12345) & 0x7fffffff;
        data.set([(x * 6) & 255, (y * 10) & 255, (seed >> 16) & 255, alpha && x >= width / 2 ? 0 : 255], (y * width + x) * 4);
      }
    }
    return { width, height, data };
  };

  it("writes the same bytes as encodeEditorImage for JPEG, GIF, BMP and PNG, with and without transparency", async () => {
    // Scenario: the pipeline of the imaging process (core encoders here) with the settings the desktop now uses for Save as
    const pipeline = createImagePipelineService({ raster: createRgbaOnlyRaster({ decode: () => undefined, encode: () => undefined }) });
    // Each format, each picture: the bytes must be identical, not just similar
    for (const format of ["jpeg", "gif", "bmp", "png"]) {
      for (const alpha of [false, true]) {
        const image = picture(alpha);
        const viaPipeline = await pipeline.encodeImage(image, editorFormatSettings(format));
        expect([format, alpha, Buffer.from(viaPipeline.bytes).equals(Buffer.from(encodeEditorImage(image, format)))]).toEqual([format, alpha, true]);
      }
    }
  });

  it("an unknown format is PNG, like encodeEditorImage, and auto-JPEG never applies", async () => {
    // Scenario: a format name the Save as filter does not offer
    const pipeline = createImagePipelineService({ raster: createRgbaOnlyRaster({ decode: () => undefined, encode: () => undefined }) });
    const image = picture(false);
    const settings = editorFormatSettings("webp");
    const result = await pipeline.encodeImage(image, settings);
    // PNG signature, the same bytes as the direct encoder, and no automatic switch to JPEG whatever the size
    expect([result.format, settings.imageAutoUseJPEG, Buffer.from(result.bytes).equals(Buffer.from(encodeEditorImage(image, "webp")))]).toEqual(["png", false, true]);
  });
});
