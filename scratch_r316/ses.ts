// Rules of an editor session outside the canvas (plan P4-06, flow 14 §1–§2): the start screen's URL box and download, the recent
// files list, and what happens after a task action (Copy, Save, Print, Pin, Upload). Hosts call these; they never decide themselves.
import type { ImageEditorOptions } from "../../domain/models/index.js";
import type { HttpClient } from "../../interfaces/network.js";
import type { Signal } from "../../interfaces/common.js";
import { createTaskSettingsImage, type ApplicationConfig, type TaskSettings, type TaskSettingsImage } from "../../domain/models/index.js";
import { getFileName, getScreenshotsFolder, type NamingEnv, type ScreenshotsFolderEnv } from "../naming/file-names.js";
import { resolveImageFormat } from "../pipeline/encoding.js";
import { encodeAfterCapture } from "../../domain/flags/index.js";
import type { RgbaImage } from "../../domain/image-types.js";
import { encodeBmp, encodeGif, encodeJpeg, encodePng } from "../../formats/image/index.js";

/** Original: StartScreenDialogViewModel.SubmitUrl — `Uri.TryCreate(..., Absolute)` with an http or https scheme. */
export const isHttpUrl = (text: string): boolean => {
  // URL parsing throws on relative or malformed text
  try {
    const url = new URL(text.trim());
    // Only web addresses can be downloaded
    return (url.protocol === "http:" || url.protocol === "https:") && url.hostname !== "";
  } catch {
    return false;
  }
};

/** Original: PrepareStartScreenUrlInputAsync — the URL box is prefilled with the clipboard text when it is an http(s) URL. */
export const startScreenUrlFromClipboard = (clipboardText: string | undefined): string => {
  const text = clipboardText?.trim() ?? "";
  // Anything else leaves the box empty
  return text !== "" && isHttpUrl(text) ? text : "";
};

/** Original: CanSubmitUrl — Load is enabled while the box is shown, nothing is loading and the text is not blank. */
export const canSubmitStartScreenUrl = (url: string, loading: boolean): boolean => !loading && url.trim() !== "";

export type ImageDownloadResult =
  | { readonly kind: "ok"; readonly bytes: Uint8Array }
  | { readonly kind: "invalid-url" }
  | { readonly kind: "failed"; readonly message: string };

/** Original timeout of the editor's URL download (`HttpClient.Timeout = 30 s`). */
export const IMAGE_DOWNLOAD_TIMEOUT_MS = 30_000;

/**
 * Original: EditorView.OnLoadFromUrlRequested — GET with a 30 s timeout and the `ShareX` user agent; a non-success status is an
 * error ("Response status code does not indicate success: 404."). The caller decodes the bytes ("not a valid image").
 */
export const downloadEditorImage = async (http: HttpClient, url: string, signal?: Signal): Promise<ImageDownloadResult> => {
  const target = url.trim();
  // 1. The box is validated before any request (StartScreenView_InvalidURL)
  if (!isHttpUrl(target)) return { kind: "invalid-url" };
  // 2. Download; network errors and timeouts become the status message
  try {
    const response = await http.request<Uint8Array>(
      { method: "GET", url: target, headers: { "User-Agent": "ShareX" }, responseType: "bytes", timeoutMs: IMAGE_DOWNLOAD_TIMEOUT_MS, followRedirects: true },
      signal === undefined ? {} : { signal },
    );
    // 3. Original: EnsureSuccessStatusCode — only 2xx bodies are pictures
    if (response.status < 200 || response.status > 299) return { kind: "failed", message: `Response status code does not indicate success: ${response.status}.` };
    return { kind: "ok", bytes: response.body };
  } catch (error) {
    // The .NET message of the exception is shown after "Failed to download image: "
    return { kind: "failed", message: error instanceof Error ? error.message : String(error) };
  }
};

/** Original: ImageEditorOptions.AddRecentImageFile — newest first, no duplicates, at most `MaxRecentImageFiles`. */
export const addRecentImageFile = (options: ImageEditorOptions, path: string): ImageEditorOptions => {
  // A picture without a file (clipboard, URL, new image) is not remembered
  if (path.trim() === "") return options;
  const max = Math.max(0, options.maxRecentImageFiles);
  return { ...options, recentImageFiles: [path, ...options.recentImageFiles.filter((p) => p !== path)].slice(0, max) };
};

/** Original: MainViewModel.RemoveRecentImageFile — a recent file that no longer exists is dropped from the list. */
export const removeRecentImageFile = (options: ImageEditorOptions, path: string): ImageEditorOptions => {
  // Unknown paths leave the options untouched (nothing to save)
  if (!options.recentImageFiles.includes(path)) return options;
  return { ...options, recentImageFiles: options.recentImageFiles.filter((p) => p !== path) };
};

export type EditorTaskAction = "copy" | "save" | "saveAs" | "print" | "pin" | "upload";

export interface TaskActionOutcome {
  /** Show the action's notification ("Image printed."). */
  readonly notify: boolean;
  /** Close the editor (a task gets Cancel, like the original's `TaskResult = Cancel`). */
  readonly close: boolean;
}

/**
 * Original: MainViewModel Copy/Save/SaveAs/Print/PinToScreen/Upload → ShowTaskActionNotification + CloseAfterTaskActionIfEnabled.
 * With `AutoCloseEditorOnTask` the editor closes and the notification is skipped. `done` is false when a save was cancelled: the
 * original also closes then, the rebuild stays open so an unsaved picture is never lost (convention §0.3).
 */
export const taskActionOutcome = (options: Pick<ImageEditorOptions, "autoCloseEditorOnTask">, done: boolean): TaskActionOutcome => {
  // Nothing happened (save dialog cancelled): no notification, no close
  if (!done) return { notify: false, close: false };
  return { notify: !options.autoCloseEditorOnTask, close: options.autoCloseEditorOnTask };
};

/** Original: QueueAutoCopyImageToClipboard — after the first load and after every history change, when a picture is open. */
export const shouldAutoCopy = (options: Pick<ImageEditorOptions, "autoCopyImageToClipboard">, hasImage: boolean): boolean => options.autoCopyImageToClipboard && hasImage;

/**
 * Original: TaskHelpers.AnnotateImageModern SaveImageRequested — a picture without a path is saved into the screenshots folder
 * under the name pattern with the `ImageFormat` extension (also the start path of Save as). The counter is written back by the host.
 */
export const editorDefaultSavePath = (
  env: NamingEnv & ScreenshotsFolderEnv,
  app: ApplicationConfig,
  task: TaskSettings,
  size: { readonly width: number; readonly height: number } | undefined,
): { readonly path: string; readonly autoIncrementNumber: number } => {
  // 1. Extension of the task's image format (JPEG is written .jpg like EImageFormat's description)
  const format = resolveImageFormat(task.imageSettings?.imageFormat ?? "PNG");
  const extension = format === "jpeg" ? "jpg" : format;
  // 2. Name from the pattern (%width/%height use the picture size), folder from the screenshots rules
  const named = getFileName(env, task, app.nameParserAutoIncrementNumber, extension, size === undefined ? undefined : { imageWidth: size.width, imageHeight: size.height });
  return { path: env.api.join(getScreenshotsFolder(env, app, task), named.fileName), autoIncrementNumber: named.autoIncrementNumber };
};

/** Original: UploadManager.UploadImage — the editor's Upload runs the image task with only "Upload image to host" after capture. */
export const uploadOnlyTaskSettings = (task: TaskSettings): TaskSettings => ({ ...task, useDefaultAfterCaptureJob: false, afterCaptureJob: encodeAfterCapture(new Set(["UploadImageToHost"])) });

/**
 * Review PS-04: the task image settings that make the imaging pipeline's `encodeImage` write the picture exactly as `encodeEditorImage(format)` does
 * (JPEG quality 90, the default GIF quantizer and BMP depth, PNG with the default options, never auto-JPEG). The desktop encodes Save as in the imaging
 * process with these, instead of calling the encoder on the main thread (a 1440p JPEG took ~135 ms there, a GIF far longer).
 */
export const editorFormatSettings = (format: string): TaskSettingsImage => {
  const base = { ...createTaskSettingsImage(), imageAutoUseJPEG: false };
  // One entry per format the Save as filter offers; anything else is PNG, like `encodeEditorImage`
  switch (format) {
    case "jpeg":
      return { ...base, imageFormat: "JPEG", imageJPEGQuality: 90 };
    case "gif":
      return { ...base, imageFormat: "GIF" };
    case "bmp":
      return { ...base, imageFormat: "BMP" };
    default:
      // The task default is compression level 1; the editor's own encoder has always used zlib's level 6 (smaller files), so Save as keeps it
      return { ...base, imageFormat: "PNG", imagePNGCompressionLevel: 6 };
  }
};

/** Original: SkiaImageHelpers.SaveImage — the editor writes the picture in the format of the file's extension (JPEG quality 90). */
export const encodeEditorImage = (image: RgbaImage, format: string): Uint8Array => {
  // One encoder per format the Save as filter offers; anything else is PNG
  switch (format) {
    case "jpeg":
      return encodeJpeg(image, { quality: 90 });
    case "gif":
      return encodeGif(image);
    case "bmp":
      return encodeBmp(image);
    default:
      return encodePng(image).bytes ?? new Uint8Array(0);
  }
};
