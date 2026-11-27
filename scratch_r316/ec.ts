// EditorCore: the editor's state machine without any UI (Original: Core/Editor/EditorCore.cs plus the behaviour of
// Presentation/Controllers/{EditorInputController,EditorSelectionController} and EditorView key handling). The host feeds it pointer and
// key input and listens to its events; it owns the annotation list, the selection, the interaction in progress, the crop session and
// the history. Annotations are immutable data: every change replaces the list, so history snapshots share the objects safely.
import type { RgbaImage } from "../../domain/image-types.js";
import { applyEffect, effectCatalog } from "../image-effects/index.js";
import type { EffectContext } from "../image-effects/types.js";
import type { Signal } from "../../interfaces/common.js";
import { cropRect } from "../image-effects/legacy/surface.js";
import { createAnnotation, DEFAULT_SHADOW_BLUR_RADIUS, DEFAULT_SHADOW_OFFSET_X, DEFAULT_SHADOW_OFFSET_Y, DEFAULT_SHADOW_OPACITY, LEGACY_SHADOW } from "./annotations/defaults.js";
import { balloonHasTailPoint, balloonEffectiveTailPoint, cloneAnnotation, getBounds, hitTest, moveBy, transformPoints, type AnnotationEnv } from "./annotations/behavior.js";
import { adjustAnnotationForCutOut } from "./annotations/cut-out.js";
import { ensureCurveActivated, setCurvePoint, setEndpoints, supportsCurve, type CurvedAnnotation } from "./annotations/curved-segment.js";
import { boxHeight, boxMidX, boxMidY, boxWidth } from "./annotations/geometry.js";
import { configureSmartEraserFill } from "./annotations/smart-eraser.js";
import type { Annotation, AnnotationType, BlurAnnotation, Box, CursorAnnotation, EffectAnnotation, FreehandAnnotation, NumberAnnotation, Pt, SmartEraserAnnotation, SpeechBalloonAnnotation, SpotlightAnnotation, TextAnnotation } from "./annotations/types.js";
import { createImageEditorOptions, type ImageEditorOptions } from "../../domain/index.js";
import { EditorEmitter, type EditorEventName, type EditorEvents } from "./events.js";
import { balloonTailFromPointer, cropResizeBounds, getHandles, handleDirection, hitHandle, isRotatable, resizeRect, resizeRotated, resizeSquare, rotationFromPointer, snapTo45Degrees, withResizedBounds, type CropHandleTag, type Handle, type HandleKind, type RectXYWH } from "./handles.js";
import { findToolbarItemForHotkey, NO_MODIFIERS, type KeyModifiers } from "./hotkeys.js";
import { EditorHistory, type EditorMemento } from "./history.js";
import { autoCropRegion, cropToContentBounds, cutOutImage, findContentBounds, flipAnnotations, rotateAnnotationsArbitrary, rotateAnnotationsOrthogonal, scaleAnnotations, translateAnnotations } from "./image-operations.js";
import { changedPaintRegion } from "./render/region.js";
import { BALLOON_TEXT_PADDING, finishedText, textBoxAround, textInset, textOriginOf } from "./render/text.js";
import { INITIAL_EDITOR_STYLE, clampEffectStrength, loadStyleForTool, maxEffectStrength, type EditorStyle } from "./style.js";
import { beautifyOptionsFromEditor, type BeautifyOptions } from "../beautifier/options.js";
import { applyStyleToAnnotation, optionToolFor, saveStyleForTool } from "./tool-options.js";
import { createDefaultToolbar, isSizeBasedTool, toolOfAnnotation, type EditorTool, type ToolbarItem } from "./tools.js";
import { addRecentImageFile, removeRecentImageFile } from "./session.js";

/** Original: EditorInputController.MinShapeSize — a drag below this in both directions creates nothing. */
export const MIN_SHAPE_SIZE = 5;
/** A speech balloon placed by a click (no drag) gets this box, in multiples of its font size. */
const BALLOON_CLICK_WIDTH_EM = 8;
const BALLOON_CLICK_HEIGHT_EM = 3;

/** Original: the direction threshold of the cut-out overlay in pixels. */
const CUT_OUT_DIRECTION_THRESHOLD = 15;

export interface PointerInput {
  readonly point: Pt;
  readonly button?: "left" | "right" | "middle";
  readonly shift?: boolean;
  readonly ctrl?: boolean;
  readonly alt?: boolean;
  /** 2 for a double click. */
  readonly clickCount?: number;
}

export interface EditorCoreOptions {
  readonly toolOptions?: ImageEditorOptions;
  /** Makes annotation ids (core makes none itself); defaults to a counter. */
  readonly newId?: () => string;
  /** Text metrics for the step number radius. */
  readonly env?: AnnotationEnv;
  /** Pixels of a cursor image (Windows cursors in the original); without it the cursor tool draws nothing. */
  readonly cursorImage?: (type: CursorAnnotation["cursorType"]) => RgbaImage | undefined;
  /** Context for the effects behind the image operations (a Raster is only needed by effects that draw). */
  readonly effectContext?: EffectContext;
}

/** What the pointer is doing between press and release. */
type Interaction =
  | { readonly kind: "none" }
  | { readonly kind: "draw"; readonly annotation: Annotation; readonly start: Pt; readonly last: Pt; readonly ctrlHeld: boolean; readonly movingShape: boolean; readonly cutOutVertical: boolean | undefined }
  | { readonly kind: "drag"; readonly last: Pt }
  | { readonly kind: "handle"; readonly handle: HandleKind; readonly last: Pt }
  | { readonly kind: "cropDrag"; readonly tag: CropHandleTag; readonly start: Pt; readonly rect: RectXYWH }
  | { readonly kind: "cropDraw"; readonly start: Pt };

const isLight = (colorHex: string): boolean => {
  const hex = colorHex.replace("#", "");
  // Unreadable colors count as light, like the original
  if (!/^[0-9a-fA-F]{6}([0-9a-fA-F]{2})?$/.test(hex)) return true;
  const rgb = hex.length === 8 ? hex.slice(2) : hex;
  const [r, g, b] = [0, 2, 4].map((i) => Number.parseInt(rgb.slice(i, i + 2), 16));
  return (0.299 * (r as number) + 0.587 * (g as number) + 0.114 * (b as number)) / 255 > 0.5;
};

/** Size of a text's glyphs (widest line × lines) in a font, measured by the host; with `maxWidth` the lines wrap at that width. */
export type TextBoxMeasurer = (text: string, style: { readonly fontFamily: string; readonly fontSize: number; readonly bold: boolean; readonly italic: boolean }, maxWidth?: number) => { readonly width: number; readonly height: number };

export class EditorCore {
  // ── State ─────────────────────────────────────────────────────────────────────────────────────────────────────
  readonly events = new EditorEmitter();
  private image: RgbaImage | undefined;
  private annotationList: readonly Annotation[] = [];
  private selectedId: string | undefined;
  /** The text or balloon whose text box is open; its text is drawn by the box, not the canvas. */
  private editingTextId: string | undefined;
  /** Sizes a text in a font (the host measures, as the original's text box did); used to refit a text box after a style change. */
  private textMeasurer: TextBoxMeasurer | undefined;
  private tool: EditorTool = "Select";
  private currentStyle: EditorStyle = INITIAL_EDITOR_STYLE;
  private options: ImageEditorOptions;
  private toolbar: readonly ToolbarItem[] = createDefaultToolbar();
  private interaction: Interaction = { kind: "none" };
  private cropRegion: RectXYWH | undefined;
  private cropIsActive = false;
  private cutOutRegion: { readonly rect: RectXYWH; readonly vertical: boolean | undefined } | undefined;
  private idCounter = 0;
  private startNumber = 1;
  /** Original: EditorCore.NumberCounter — the number the next step gets. */
  numberCounter = 1;
  zoom = 1;
  private readonly history: EditorHistory;
  private readonly newId: () => string;
  private readonly env: AnnotationEnv;
  private cursorImage: EditorCoreOptions["cursorImage"];
  private effectContext: EffectContext;

  constructor(options: EditorCoreOptions = {}) {
    // 1. The history works on the editor through these three callbacks
    const saved = options.toolOptions ?? createImageEditorOptions();
    // Settings saved with the original's untouched shadow values move to the subtler defaults; any value the user changed is kept
    const untouched = saved.shadowBlurRadius === LEGACY_SHADOW.blurRadius && saved.shadowOpacity === LEGACY_SHADOW.opacity && saved.shadowOffsetX === LEGACY_SHADOW.offsetX && saved.shadowOffsetY === LEGACY_SHADOW.offsetY;
    this.options = untouched ? { ...saved, shadowBlurRadius: DEFAULT_SHADOW_BLUR_RADIUS, shadowOpacity: DEFAULT_SHADOW_OPACITY, shadowOffsetX: DEFAULT_SHADOW_OFFSET_X, shadowOffsetY: DEFAULT_SHADOW_OFFSET_Y } : saved;
    this.newId = options.newId ?? ((): string => `annotation-${++this.idCounter}`);
    this.env = options.env ?? {};
    this.cursorImage = options.cursorImage;
    this.effectContext = options.effectContext ?? { isPreview: false };
    this.history = new EditorHistory({
      snapshotAnnotations: (excludeId) => this.snapshotAnnotations(excludeId),
      snapshotCanvas: () => this.snapshotCanvas(),
      restore: (memento) => this.restoreState(memento),
    });
    this.currentStyle = loadStyleForTool(INITIAL_EDITOR_STYLE, this.tool, this.options);
  }

  // ── Read access ───────────────────────────────────────────────────────────────────────────────────────────────
  get sourceImage(): RgbaImage | undefined {
    return this.image;
  }

  get canvasSize(): { readonly width: number; readonly height: number } {
    return { width: this.image?.width ?? 0, height: this.image?.height ?? 0 };
  }

  get annotations(): readonly Annotation[] {
    return this.annotationList;
  }

  /** The annotation being drawn right now (not yet in the list), for the host to render a live preview. */
  get drawingAnnotation(): Annotation | undefined {
    return this.interaction.kind === "draw" ? this.interaction.annotation : undefined;
  }

  get selectedAnnotation(): Annotation | undefined {
    return this.annotationList.find((a) => a.id === this.selectedId);
  }

  get activeTool(): EditorTool {
    return this.tool;
  }

  get style(): EditorStyle {
    return this.currentStyle;
  }

  get toolOptions(): ImageEditorOptions {
    return this.options;
  }

  get canUndo(): boolean {
    return this.history.canUndo;
  }

  get canRedo(): boolean {
    return this.history.canRedo;
  }

  /** The crop region while a crop session or drag is on (canvas pixels). */
  get cropOverlay(): RectXYWH | undefined {
    return this.cropRegion;
  }

  get isCropActive(): boolean {
    return this.cropIsActive;
  }

  /** The cut-out strip being drawn, and its direction once the pointer moved far enough (true = vertical). */
  get cutOutOverlay(): { readonly rect: RectXYWH; readonly vertical: boolean | undefined } | undefined {
    return this.cutOutRegion;
  }

  /** Ends a gesture in progress without committing it (a second finger touched down: the drawing was a pinch, not a stroke). */
  cancelInteraction(): void {
    // Nothing in progress
    if (this.interaction.kind === "none") return;
    this.interaction = { kind: "none" };
    this.cropRegion = this.cropIsActive ? this.cropRegion : undefined;
    this.invalidate();
  }

  /** True while the pointer is drawing, dragging or resizing (the host should not start other gestures). */
  get isInteracting(): boolean {
    return this.interaction.kind !== "none";
  }

  /** Handles of the selected annotation (empty when Ctrl suppresses selection or nothing is selected). */
  get selectionHandles(): readonly Handle[] {
    const selected = this.selectedAnnotation;
    return selected === undefined ? [] : getHandles(selected, this.env);
  }

  /** Annotations plus the one being drawn, in drawing order. */
  get renderList(): readonly Annotation[] {
    const drawing = this.drawingAnnotation;
    const list = this.editingTextId === undefined ? this.annotationList : this.annotationList.flatMap((a) => this.withoutEditedText(a));
    return drawing === undefined ? list : [...list, drawing];
  }

  /** The host's text measurer: a Text whose font or thickness changes is refitted so its box (and background) holds the text. */
  setTextMeasurer(measurer: TextBoxMeasurer | undefined): void {
    this.textMeasurer = measurer;
  }

  /** `after` (a restyled `before`) with its box refitted around the same glyph origin when it is a Text whose size can change. */
  private refitText(before: Annotation, after: Annotation): Annotation {
    // A balloon grows taller when its restyled text no longer fits
    if (after.type === "SpeechBalloon") return this.growBalloon(after);
    // Only text boxes follow their content; without a measurer the box is kept
    if (before.type !== "Text" || after.type !== "Text" || this.textMeasurer === undefined) return after;
    const measurer = this.textMeasurer;
    const beforeBox = getBounds(before);
    const innerWidth = boxWidth(beforeBox) - textInset(before) * 2;
    const unwrapped = measurer(before.text, { fontFamily: before.fontFamily, fontSize: before.fontSize, bold: before.isBold, italic: before.isItalic });
    // A box narrower than its own text was made narrower on purpose: it keeps its width and the text wraps inside it
    const wrapWidth = innerWidth + 1 < unwrapped.width ? Math.max(1, innerWidth) : undefined;
    const measured = measurer(after.text, { fontFamily: after.fontFamily, fontSize: after.fontSize, bold: after.isBold, italic: after.isItalic }, wrapWidth);
    const size = wrapWidth === undefined ? measured : { width: wrapWidth, height: measured.height };
    // The glyphs stay where they were (origin from the old inset); the new thickness sets the new inset
    return { ...after, ...textBoxAround(textOriginOf(before), size, after.strokeWidth) };
  }

  /**
   * A balloon whose text wraps to more lines than its body holds grows taller (top edge kept) so the whole text stays inside; it
   * never shrinks, because its size is the user's choice.
   */
  private growBalloon(balloon: SpeechBalloonAnnotation): SpeechBalloonAnnotation {
    const measurer = this.textMeasurer;
    // Without a measurer or text the body keeps its size
    if (measurer === undefined || balloon.text === "") return balloon;
    const bounds = getBounds(balloon);
    const inner = Math.max(1, boxWidth(bounds) - BALLOON_TEXT_PADDING * 2);
    const text = measurer(balloon.text, { fontFamily: balloon.fontFamily, fontSize: balloon.fontSize, bold: balloon.isBold, italic: balloon.isItalic }, inner);
    const needed = text.height + BALLOON_TEXT_PADDING * 2;
    // The text already fits
    if (needed <= boxHeight(bounds)) return balloon;
    return { ...balloon, startPoint: { x: bounds.left, y: bounds.top }, endPoint: { x: bounds.right, y: bounds.top + needed } };
  }

  /**
   * After a resize changed a text box's width the text wraps at the new width, so the box's height follows the wrapped lines
   * (a narrower box gets taller, a wider one shorter). A drag from a top handle keeps the bottom edge, any other keeps the top.
   */
  private refitWrappedText(id: string, previousWidth: number, handle: HandleKind): void {
    const measurer = this.textMeasurer;
    // Without a measurer the box keeps the height the drag gave it
    if (measurer === undefined) return;
    this.replace(id, (a) => {
      // A balloon wraps at its new width and grows to hold the lines
      if (a.type === "SpeechBalloon") return this.growBalloon(a);
      // Only text boxes wrap to their width
      if (a.type !== "Text") return a;
      const bounds = getBounds(a);
      // A drag that only changed the height leaves the box as the user sized it
      if (Math.abs(boxWidth(bounds) - previousWidth) < 0.5) return a;
      const inset = textInset(a);
      const size = measurer(a.text, { fontFamily: a.fontFamily, fontSize: a.fontSize, bold: a.isBold, italic: a.isItalic }, Math.max(1, boxWidth(bounds) - inset * 2));
      const height = size.height + inset * 2;
      const top = handle.startsWith("Top") ? bounds.bottom - height : bounds.top;
      return { ...a, startPoint: { x: bounds.left, y: top }, endPoint: { x: bounds.right, y: top + height } };
    });
  }

  /**
   * Marks the text or balloon whose text box the host opened (undefined when it closes). While it is open the canvas does not draw
   * that text under the box (Original: ShowTextEditor hides the text control; the balloon body stays).
   */
  setEditingText(id: string | undefined): void {
    // Nothing changes: no redraw
    if (this.editingTextId === id) return;
    this.editingTextId = id;
    this.invalidate();
  }

  /** One annotation as drawn while a text box is open: the edited text is left out, the edited balloon keeps only its body. */
  private withoutEditedText(annotation: Annotation): readonly Annotation[] {
    // Every other annotation is drawn as it is
    if (annotation.id !== this.editingTextId) return [annotation];
    // A text is fully replaced by its box; a balloon keeps its shape and tail
    if (annotation.type === "Text") return [];
    return annotation.type === "SpeechBalloon" ? [{ ...annotation, text: "" }] : [annotation];
  }

  /**
   * The part of the picture that differs between two render lists (an earlier `renderList` and the current one), measured with
   * this editor's text metrics: undefined when nothing changed, "all" when the whole picture must be redrawn.
   */
  changedRegion(previous: readonly Annotation[], next: readonly Annotation[]): Box | "all" | undefined {
    return changedPaintRegion(previous, next, this.env);
  }

  // ── Events ────────────────────────────────────────────────────────────────────────────────────────────────────
  on<K extends EditorEventName>(event: K, listener: (payload: EditorEvents[K]) => void): () => void {
    return this.events.on(event, listener);
  }

  private invalidate(): void {
    this.events.emit("invalidate");
  }

  // ── Loading ───────────────────────────────────────────────────────────────────────────────────────────────────
  /** Original: LoadImage — a new picture clears the annotations and the history. */
  loadImage(image: RgbaImage): void {
    this.image = image;
    this.clearAll(true);
    this.invalidate();
  }

  /** Original: UpdateSourceImage — swaps the picture without touching annotations or history. */
  updateSourceImage(image: RgbaImage): void {
    this.image = image;
    this.invalidate();
    this.events.emit("imageChanged");
  }

  /** Original: ClearAll. */
  clearAll(resetHistory = true): void {
    // Keeping the history: the cleared list can be undone
    if (!resetHistory) this.history.createAnnotationsMemento();
    this.annotationList = [];
    // A reset also forgets undo and redo
    if (resetHistory) this.history.clear();
    this.interaction = { kind: "none" };
    this.selectedId = undefined;
    this.numberCounter = this.startNumber;
    this.invalidate();
    this.events.emit("historyChanged");
  }

  /** The start value of the step counter (1..10) (Original: StepStartNumber). */
  setStepStartNumber(value: number): void {
    this.startNumber = Math.min(Math.max(Math.trunc(value), 1), 10);
    this.numberCounter = this.startNumber;
  }

  dispose(): void {
    this.history.clear();
    this.annotationList = [];
    this.image = undefined;
  }

  // ── Tool and style ────────────────────────────────────────────────────────────────────────────────────────────
  setActiveTool(tool: EditorTool): void {
    // Leaving the crop tool drops an unconfirmed crop region
    if (this.tool === "Crop" && tool !== "Crop") this.cancelCrop();
    this.tool = tool;
    this.currentStyle = loadStyleForTool(this.currentStyle, tool, this.options);
    this.events.emit("toolChanged", tool);
    this.invalidate();
  }

  setStyle(patch: Partial<EditorStyle>): void {
    this.currentStyle = { ...this.currentStyle, ...patch, effectStrength: patch.effectStrength === undefined ? this.currentStyle.effectStrength : clampEffectStrength(this.effectiveStrengthTool(), patch.effectStrength) };
  }

  /**
   * A change made in the tool options bar (Original: the On…Changed handlers): updates the style, the selected annotation (without a
   * history entry, like the original), and the saved options of the tool — then tells the host to persist them.
   */
  changeStyle(patch: Partial<EditorStyle>): void {
    this.setStyle(patch);
    const selected = this.selectedAnnotation;
    // The selected annotation takes the change too
    if (selected !== undefined) this.updateAnnotation(selected.id, (a) => this.refitText(a, applyStyleToAnnotation(a, patch)));
    // The options of the tool in use (the selected annotation's tool with the Select tool) are saved
    const tool = optionToolFor(this.tool, selected);
    this.options = saveStyleForTool(this.options, tool, this.currentStyle);
    this.events.emit("toolOptionsChanged", this.options);
    this.invalidate();
  }

  /** The shadow popup (right click on the shadow toggle): colour, blur, opacity and offset of new and selected annotations. */
  changeShadow(patch: { readonly color?: string; readonly blurRadius?: number; readonly opacity?: number; readonly offsetX?: number; readonly offsetY?: number }): void {
    this.options = {
      ...this.options,
      ...(patch.color === undefined ? {} : { shadowColorHex: patch.color }),
      ...(patch.blurRadius === undefined ? {} : { shadowBlurRadius: patch.blurRadius }),
      ...(patch.opacity === undefined ? {} : { shadowOpacity: patch.opacity }),
      ...(patch.offsetX === undefined ? {} : { shadowOffsetX: patch.offsetX }),
      ...(patch.offsetY === undefined ? {} : { shadowOffsetY: patch.offsetY }),
    };
    const selected = this.selectedAnnotation;
    // The selected annotation takes the change too
    if (selected !== undefined) {
      this.updateAnnotation(selected.id, (a) => ({
        ...a,
        ...(patch.color === undefined ? {} : { shadowColor: patch.color }),
        ...(patch.blurRadius === undefined ? {} : { shadowBlurRadius: patch.blurRadius }),
        ...(patch.opacity === undefined ? {} : { shadowOpacity: patch.opacity }),
        ...(patch.offsetX === undefined ? {} : { shadowOffsetX: patch.offsetX }),
        ...(patch.offsetY === undefined ? {} : { shadowOffsetY: patch.offsetY }),
      }));
    }
    this.events.emit("toolOptionsChanged", this.options);
    this.invalidate();
  }

  setToolOptions(options: ImageEditorOptions): void {
    this.options = options;
  }

  /** The Background panel's output ratio (Auto, 1:1, 4:3, …): a view setting, not stored in the options. */
  backgroundRatio = "Auto";

  /** The Background panel's options as the beautifier uses them. */
  get beautifyOptions(): BeautifyOptions {
    return beautifyOptionsFromEditor(this.options, this.backgroundRatio);
  }

  /** A change in the Background panel: the matching `ImageEditorOptions` keys are saved. The ratio is kept in the editor only. */
  changeBackground(patch: Partial<BeautifyOptions>): void {
    const o = this.options;
    this.options = {
      ...o,
      ...(patch.margin === undefined ? {} : { backgroundMargin: patch.margin }),
      ...(patch.padding === undefined ? {} : { backgroundPadding: patch.padding }),
      ...(patch.smartPadding === undefined ? {} : { backgroundSmartPadding: patch.smartPadding }),
      ...(patch.roundedCorner === undefined ? {} : { backgroundRoundedCorner: patch.roundedCorner }),
      ...(patch.shadowRadius === undefined ? {} : { backgroundShadowRadius: patch.shadowRadius }),
      ...(patch.type === undefined ? {} : { backgroundType: patch.type }),
      ...(patch.gradientColor1Hex === undefined ? {} : { backgroundGradientColor1Hex: patch.gradientColor1Hex }),
      ...(patch.gradientColor2Hex === undefined ? {} : { backgroundGradientColor2Hex: patch.gradientColor2Hex }),
      ...(patch.colorHex === undefined ? {} : { backgroundColorHex: patch.colorHex }),
      ...(patch.imagePath === undefined ? {} : { backgroundImagePath: patch.imagePath }),
    };
    // The ratio is not a stored option
    if (patch.outputRatio !== undefined) this.backgroundRatio = patch.outputRatio;
    this.events.emit("toolOptionsChanged", this.options);
    this.invalidate();
  }

  /** Applies a catalog effect to the picture (a destructive operation with a history entry; annotations stay where they are). */
  applyEffectById(id: string, values: Readonly<Record<string, unknown>>): Promise<boolean> {
    return this.applyImageOperation((img) => this.runEffect(id, values, img));
  }

  /** The picture with an effect applied for the live preview: the editor itself is not changed. */
  async previewEffectById(id: string, values: Readonly<Record<string, unknown>>, signal?: Signal): Promise<RgbaImage | undefined> {
    const image = this.image;
    // No picture, nothing to preview
    if (image === undefined) return undefined;
    return applyEffect(effectCatalog, id, image, values, { ...this.effectContext, isPreview: true, ...(signal === undefined ? {} : { signal }) });
  }

  /** Recent and favourite effects change in the effect browser; the options are saved like any other tool option. */
  changeEffectLists(lists: { readonly recent?: readonly string[]; readonly favorites?: readonly string[] }): void {
    this.options = { ...this.options, ...(lists.recent === undefined ? {} : { recentEffects: [...lists.recent] }), ...(lists.favorites === undefined ? {} : { favoriteEffects: [...lists.favorites] }) };
    this.events.emit("toolOptionsChanged", this.options);
  }

  /** A picture opened from a file joins the start screen's recent list (saved with the options). */
  addRecentImageFile(path: string): void {
    const next = addRecentImageFile(this.options, path);
    // Unchanged (no path): nothing to save
    if (next === this.options) return;
    this.options = next;
    this.events.emit("toolOptionsChanged", this.options);
  }

  /** A recent file that no longer exists leaves the list (saved with the options). */
  removeRecentImageFile(path: string): void {
    const next = removeRecentImageFile(this.options, path);
    // Not in the list: nothing to save
    if (next === this.options) return;
    this.options = next;
    this.events.emit("toolOptionsChanged", this.options);
  }

  /** Supplies the pixels of the cursor types (the host draws them); without it the Cursor tool draws nothing. */
  setCursorImage(provider: EditorCoreOptions["cursorImage"]): void {
    this.cursorImage = provider;
  }

  /** The raster the effects behind the image operations draw with; hosts set it once their backend has loaded. */
  setEffectContext(context: EffectContext): void {
    this.effectContext = context;
  }

  /** The toolbar items in order (visible or not): the host draws the visible ones. */
  get toolbarItems(): readonly ToolbarItem[] {
    return this.toolbar;
  }

  setToolbar(items: readonly ToolbarItem[]): void {
    this.toolbar = items;
  }

  /** Original: GetEffectiveStrengthTool — with the Select tool the selected annotation decides. */
  private effectiveStrengthTool(): EditorTool {
    const selected = this.selectedAnnotation;
    return this.tool === "Select" && selected !== undefined ? toolOfAnnotation(selected.type) : this.tool;
  }

  get effectStrengthMaximum(): number {
    return maxEffectStrength(this.effectiveStrengthTool());
  }

  // ── Snapshots and restore ─────────────────────────────────────────────────────────────────────────────────────
  private snapshotAnnotations(excludeId?: string): EditorMemento {
    return { annotations: excludeId === undefined ? this.annotationList : this.annotationList.filter((a) => a.id !== excludeId), canvasSize: this.canvasSize, ...(this.selectedId === undefined ? {} : { selectedAnnotationId: this.selectedId }) };
  }

  private snapshotCanvas(): EditorMemento {
    return { ...this.snapshotAnnotations(), ...(this.image === undefined ? {} : { image: this.image }) };
  }

  /** Original: RestoreState — the annotation list, the picture when the memento carries one, and the selection by id. */
  private restoreState(memento: EditorMemento): void {
    this.annotationList = memento.annotations;
    // A canvas memento brings the picture back
    if (memento.image !== undefined) {
      this.image = memento.image;
      this.events.emit("imageChanged");
    }
    this.selectedId = memento.selectedAnnotationId !== undefined && this.annotationList.some((a) => a.id === memento.selectedAnnotationId) ? memento.selectedAnnotationId : undefined;
    this.recalculateNumberCounter();
    this.invalidate();
    this.events.emit("annotationsRestored");
  }

  /** Original: MainViewModel.RecalculateNumberCounter — one above the highest step number, at least the start number. */
  recalculateNumberCounter(): void {
    let max = 0;
    // The highest step number in use
    for (const annotation of this.annotationList) if (annotation.type === "Number") max = Math.max(max, annotation.number);
    this.numberCounter = Math.max(max + 1, this.startNumber);
  }

  undo(): void {
    this.history.undo();
    this.events.emit("historyChanged");
  }

  redo(): void {
    this.history.redo();
    this.events.emit("historyChanged");
  }

  // ── Annotation list operations ────────────────────────────────────────────────────────────────────────────────
  private replace(id: string, update: (annotation: Annotation) => Annotation): void {
    this.annotationList = this.annotationList.map((a) => (a.id === id ? update(a) : a));
  }

  /** Original: AddAnnotation — history first (undo returns to the list without it), then add. */
  addAnnotation(annotation: Annotation): void {
    this.history.createAnnotationsMemento();
    this.annotationList = [...this.annotationList, annotation];
    this.events.emit("historyChanged");
    this.invalidate();
  }

  /** Original: RemoveAnnotation — history first; removing a step renumbers the later steps. */
  removeAnnotation(id: string): void {
    const target = this.annotationList.find((a) => a.id === id);
    // Unknown annotation
    if (target === undefined) return;
    this.history.createAnnotationsMemento();
    let remaining = this.annotationList.filter((a) => a.id !== id);
    // Deleting step N lowers every higher step number by one
    if (target.type === "Number") {
      const deleted = target.number;
      remaining = remaining.map((a) => (a.type === "Number" && a.number > deleted ? { ...a, number: a.number - 1 } : a));
    }
    this.annotationList = remaining;
    // The selection goes away with its annotation
    if (this.selectedId === id) this.setSelected(undefined);
    this.recalculateNumberCounter();
    this.events.emit("historyChanged");
    this.invalidate();
    // Renumbering needs the host to refresh its views
    if (target.type === "Number") this.events.emit("annotationsRestored");
  }

  deleteSelected(): void {
    // Nothing selected
    if (this.selectedId !== undefined) this.removeAnnotation(this.selectedId);
  }

  /** Changes properties of an annotation (toolbar edits, text edits). The original records no history for these. */
  updateAnnotation<T extends Annotation>(id: string, update: (annotation: T) => T): void {
    this.replace(id, (a) => update(a as T));
    this.invalidate();
  }

  private setSelected(id: string | undefined): void {
    const changed = this.selectedId !== id;
    this.selectedId = id;
    // Only a real change notifies
    if (changed) this.events.emit("selectionChanged", this.selectedAnnotation);
  }

  select(id: string | undefined): void {
    this.setSelected(id);
    this.invalidate();
  }

  deselect(): void {
    this.select(undefined);
  }

  /** Original: DuplicateSelectedAnnotation — a deep copy moved by 20 px, added with history and selected. */
  duplicateSelected(): Annotation | undefined {
    const selected = this.selectedAnnotation;
    // Nothing selected
    if (selected === undefined) return undefined;
    const copy = { ...moveBy(cloneAnnotation(selected), 20, 20), id: this.newId() } as Annotation;
    this.addAnnotation(copy);
    this.setSelected(copy.id);
    return copy;
  }

  /** Original: MoveSelectedShape (arrow keys) — no history, like drag moves. */
  nudgeSelected(dx: number, dy: number): void {
    const selected = this.selectedAnnotation;
    // Nothing selected
    if (selected === undefined) return;
    this.replace(selected.id, (a) => moveBy(a, dx, dy));
    this.invalidate();
  }

  /** Arrow keys with Ctrl / Alt: resizes the selection from its bottom-right / top-left corner by (dx, dy), as a handle drag would. */
  resizeSelectedFromCorner(corner: "BottomRight" | "TopLeft", dx: number, dy: number): void {
    const selected = this.selectedAnnotation;
    // Nothing selected
    if (selected === undefined) return;
    const bounds = getBounds(selected, this.env);
    // The corner's current position is the drag start; the key delta moves it
    const from = corner === "BottomRight" ? { x: bounds.right, y: bounds.bottom } : { x: bounds.left, y: bounds.top };
    this.dragHandle(corner, { x: from.x + dx, y: from.y + dy }, false, from);
    this.invalidate();
  }

  // Z order: the list order is the drawing order (Original: MoveSelectedAnnotation)
  private moveSelectedTo(targetIndex: number): void {
    const selected = this.selectedAnnotation;
    // Out of range, or no selection
    if (selected === undefined || targetIndex < 0 || targetIndex >= this.annotationList.length) return;
    const index = this.annotationList.findIndex((a) => a.id === selected.id);
    // Already there
    if (index < 0 || index === targetIndex) return;
    this.history.createAnnotationsMemento();
    const list = this.annotationList.filter((a) => a.id !== selected.id);
    list.splice(targetIndex, 0, selected);
    this.annotationList = list;
    this.events.emit("annotationOrderChanged");
    this.events.emit("historyChanged");
    this.invalidate();
  }

  private selectedIndex(): number {
    return this.annotationList.findIndex((a) => a.id === this.selectedId);
  }

  bringToFront(): void {
    this.moveSelectedTo(this.annotationList.length - 1);
  }

  sendToBack(): void {
    this.moveSelectedTo(0);
  }

  bringForward(): void {
    // Needs a selection
    if (this.selectedId !== undefined) this.moveSelectedTo(this.selectedIndex() + 1);
  }

  sendBackward(): void {
    // Needs a selection
    if (this.selectedId !== undefined) this.moveSelectedTo(this.selectedIndex() - 1);
  }

  // ── Hit testing ───────────────────────────────────────────────────────────────────────────────────────────────
  /** Topmost annotation under the point (the list is drawn first to last). */
  hitTestAnnotation(point: Pt, tolerance = 5): Annotation | undefined {
    // Test from the top of the stack down
    for (let i = this.annotationList.length - 1; i >= 0; i--) {
      const annotation = this.annotationList[i] as Annotation;
      if (hitTest(annotation, point, tolerance, this.env)) return annotation;
    }
    return undefined;
  }

  /** Original: ShouldIgnoreSelection — with a drawing tool, holding Ctrl lets you draw over existing annotations. */
  private ignoresSelection(ctrl: boolean): boolean {
    return this.tool !== "Select" && ctrl;
  }

  // ── Pointer input ─────────────────────────────────────────────────────────────────────────────────────────────
  private clampToCanvas(point: Pt): Pt {
    return { x: Math.min(Math.max(point.x, 0), this.canvasSize.width), y: Math.min(Math.max(point.y, 0), this.canvasSize.height) };
  }

  /** Original: SampleCanvasColor — `#RRGGBB` of the pixel (the first pixel when the point is outside). */
  sampleCanvasColor(point: Pt): string | undefined {
    const image = this.image;
    // No picture to sample
    if (image === undefined) return undefined;
    let x = Math.round(point.x);
    let y = Math.round(point.y);
    // Outside the picture the top-left pixel is used
    if (x < 0 || y < 0 || x >= image.width || y >= image.height) {
      x = 0;
      y = 0;
    }
    const i = (y * image.width + x) * 4;
    const hex = (v: number): string => v.toString(16).toUpperCase().padStart(2, "0");
    return `#${hex(image.data[i] ?? 0)}${hex(image.data[i + 1] ?? 0)}${hex(image.data[i + 2] ?? 0)}`;
  }

  pointerDown(input: PointerInput): void {
    // The middle button pans; the host handles it
    if (input.button === "middle") return;
    const right = input.button === "right";
    // 1. Right click cancels a region being drawn, cancels an active crop, or opens the context menu
    if (right) {
      // A crop or cut-out region in progress is dropped
      if (this.interaction.kind === "cropDraw" || (this.interaction.kind === "draw" && this.interaction.annotation.type === "CutOut")) {
        this.cancelRegionDrawing();
        return;
      }
      // An unconfirmed crop is dropped
      if (this.cropIsActive && this.tool === "Crop") {
        this.cancelCrop();
        return;
      }
      const hit = this.hitTestAnnotation(input.point);
      // The annotation under the pointer is selected first
      if (hit !== undefined && hit.id !== this.selectedId) this.setSelected(hit.id);
      this.events.emit("contextMenuRequested", { annotation: hit, point: input.point });
      this.invalidate();
      return;
    }
    // 2. An active crop session takes the press: handles, move, double click confirms, anything else ends it
    if (this.cropIsActive && this.cropRegion !== undefined) {
      // A handled press stays in the crop session
      if (this.pressInCrop(input)) return;
      this.cancelCrop();
    }
    const ctrl = input.ctrl === true;
    // 3. Selection: handles of the selected annotation, then annotations of the active tool's kind (Select/Spotlight pick any)
    if (!this.ignoresSelection(ctrl) && this.pressForSelection(input)) return;
    // 4. Starting to draw clears the selection (except for Select, Image and Emoji)
    if (this.tool !== "Select" && this.tool !== "Image" && this.tool !== "Emoji") this.setSelected(undefined);
    const point = this.tool === "Crop" || this.tool === "CutOut" || this.tool === "SmartEraser" ? this.clampToCanvas(input.point) : input.point;
    this.startCreation(point, ctrl);
  }

  /** Selection part of a press; true when the press was used (handle, drag start, double click edit). */
  private pressForSelection(input: PointerInput): boolean {
    const selected = this.selectedAnnotation;
    // A handle of the selected annotation starts a resize / rotate / tail / curve drag
    if (selected !== undefined) {
      const handle = hitHandle(getHandles(selected, this.env), input.point);
      // A handle was hit
      if (handle !== undefined) {
        // Pressing the curve handle activates the curve so it can be dragged
        if (handle === "SegmentCenter" && (selected.type === "Line" || selected.type === "Arrow") && supportsCurve(selected)) this.replace(selected.id, (a) => ensureCurveActivated(a as CurvedAnnotation) as Annotation);
        this.interaction = { kind: "handle", handle, last: input.point };
        return true;
      }
    }
    const tool = this.tool;
    // Drawing tools (not Select, Spotlight, Freehand) pick shapes of their own kind only
    const ownKind = tool !== "Select" && tool !== "Spotlight" && tool !== "Freehand";
    // Select and Spotlight pick from all annotations (the Spotlight tool only spotlights)
    const pickAny = tool === "Select" || tool === "Spotlight";
    // Neither kind of selection applies to this tool
    if (!ownKind && !pickAny) return false;
    const hit = this.hitTestAnnotation(input.point);
    const eligible = hit !== undefined && (ownKind ? toolOfAnnotation(hit.type) === tool : tool === "Select" || hit.type === "Spotlight");
    // Nothing eligible under the pointer: Select/Spotlight clear the selection, drawing tools go on to create
    if (hit === undefined || !eligible) {
      if (pickAny) this.setSelected(undefined);
      return false;
    }
    // Double click on text-like annotations edits them
    if (input.clickCount === 2 && (hit.type === "Text" || hit.type === "SpeechBalloon")) {
      this.setSelected(hit.id);
      this.events.emit("editAnnotation", hit);
      return true;
    }
    this.setSelected(hit.id);
    this.interaction = { kind: "drag", last: input.point };
    this.invalidate();
    return true;
  }

  /** Creates the annotation (or starts the crop / cut-out overlay) for the active tool. */
  private startCreation(point: Pt, ctrl: boolean): void {
    const tool = this.tool;
    const style = this.currentStyle;
    // Tools that need the host first
    if (tool === "Image") {
      this.events.emit("imageRequested", { point });
      return;
    }
    // The emoji tool also needs the host to pick one
    if (tool === "Emoji") {
      this.events.emit("emojiRequested", { point });
      return;
    }
    // The select tool creates nothing
    if (tool === "Select") return;
    // Crop: a quick crop draws a region that commits on release, otherwise the overlay starts on the auto-crop region
    if (tool === "Crop") {
      // Quick crop commits on release; otherwise the region waits for confirmation
      if (this.options.quickCrop) {
        this.cropRegion = { x: point.x, y: point.y, width: 0, height: 0 };
        this.interaction = { kind: "cropDraw", start: point };
      } else if (!this.cropIsActive) {
        this.activateCropToContent();
      }
      this.invalidate();
      return;
    }
    // Text: the host shows an editor and calls commitTextCreation
    if (tool === "Text") {
      const textColor = style.textColor;
      this.events.emit("textCreationRequested", { draft: this.createTextDraft(point, textColor), point });
      return;
    }
    const annotation = this.createForTool(tool, point);
    // Cursor without pixels, or a tool with no annotation
    if (annotation === undefined) return;
    this.interaction = { kind: "draw", annotation, start: point, last: point, ctrlHeld: ctrl, movingShape: false, cutOutVertical: undefined };
    this.invalidate();
  }

  private shadowOf(): Pick<Annotation, "shadowEnabled" | "shadowColor" | "shadowBlurRadius" | "shadowOpacity" | "shadowOffsetX" | "shadowOffsetY"> {
    const o = this.options;
    return { shadowEnabled: this.currentStyle.shadowEnabled, shadowColor: o.shadowColorHex, shadowBlurRadius: o.shadowBlurRadius, shadowOpacity: o.shadowOpacity, shadowOffsetX: o.shadowOffsetX, shadowOffsetY: o.shadowOffsetY };
  }

  /** Original: HandleTextTool — an empty text annotation with the current style. A transparent text color falls back to the saved one. */
  private createTextDraft(point: Pt, textColor: string): TextAnnotation {
    const style = this.currentStyle;
    // Matches a fully transparent #AARRGGBB text color (alpha 00)
    const transparent = /^#00/.test(textColor) && textColor.length === 9;
    return {
      ...(createAnnotation("Text", this.newId()) as TextAnnotation),
      strokeColor: style.selectedColor,
      fillColor: style.fillColor,
      textColor: transparent ? this.options.textTextColorHex : textColor,
      strokeWidth: style.strokeWidth,
      fontSize: style.fontSize,
      fontFamily: style.fontFamily,
      horizontalAlignment: style.textHorizontalAlignment,
      isBold: style.textBold,
      isItalic: style.textItalic,
      isUnderline: style.textUnderline,
      startPoint: point,
      endPoint: point,
      ...this.shadowOf(),
    };
  }

  /** The new annotation of a tool at the press point, with the current style (Original: the switch in OnCanvasPointerPressed). */
  private createForTool(tool: EditorTool, point: Pt): Annotation | undefined {
    const style = this.currentStyle;
    const base = (type: AnnotationType): Annotation => ({ ...createAnnotation(type, this.newId()), startPoint: point, endPoint: point });
    // One branch per tool
    switch (tool) {
      case "Rectangle":
        return { ...base("Rectangle"), strokeColor: style.selectedColor, strokeWidth: style.strokeWidth, borderStyle: style.borderStyle, fillColor: style.fillColor, cornerRadius: style.cornerRadius, ...this.shadowOf() } as Annotation;
      case "Ellipse":
        return { ...base("Ellipse"), strokeColor: style.selectedColor, strokeWidth: style.strokeWidth, borderStyle: style.borderStyle, fillColor: style.fillColor, ...this.shadowOf() } as Annotation;
      case "Line":
        return { ...base("Line"), strokeColor: style.selectedColor, strokeWidth: style.strokeWidth, borderStyle: style.borderStyle, ...this.shadowOf() } as Annotation;
      case "Arrow":
        return { ...base("Arrow"), strokeColor: style.selectedColor, strokeWidth: style.strokeWidth, style: style.arrowStyle, ...this.shadowOf() } as Annotation;
      case "Freehand":
        return { ...base("Freehand"), points: [point], strokeColor: style.selectedColor, strokeWidth: style.strokeWidth, borderStyle: style.borderStyle, arrowHead: style.freehandArrow, ...this.shadowOf() } as FreehandAnnotation;
      case "Cursor": {
        const image = this.cursorImage?.(style.cursorType);
        // No cursor pixels: the tool does nothing
        if (image === undefined) return undefined;
        return { ...base("Cursor"), cursorType: style.cursorType, image, endPoint: { x: point.x + image.width, y: point.y + image.height } } as CursorAnnotation;
      }
      case "Spotlight":
        return { ...base("Spotlight"), canvasSize: this.canvasSize, darkenOpacity: Math.trunc(Math.min(Math.max((style.effectStrength / maxEffectStrength("Spotlight")) * 255, 0), 255)), blurAmount: style.spotlightBlur, isEllipse: style.effectEllipse } as SpotlightAnnotation;
      case "Blur":
        return { ...base("Blur"), amount: style.effectStrength } as BlurAnnotation;
      case "Pixelate":
        return { ...base("Pixelate"), amount: style.effectStrength } as Annotation;
      case "Magnify":
        return { ...base("Magnify"), amount: style.effectStrength, isEllipse: style.effectEllipse } as Annotation;
      case "Highlight":
        return { ...base("Highlight"), fillColor: style.fillColor } as Annotation;
      case "SpeechBalloon": {
        const transparent = style.fillColor === "" || style.fillColor === "#00000000" || style.fillColor === "Transparent";
        return {
          ...base("SpeechBalloon"),
          strokeColor: style.selectedColor,
          strokeWidth: style.strokeWidth,
          // A transparent fill would hide the text: pick black or white against the border color
          fillColor: transparent ? (isLight(style.selectedColor) ? "#FF000000" : "#FFFFFFFF") : style.fillColor,
          textColor: style.textColor,
          fontSize: style.fontSize,
          fontFamily: style.fontFamily,
          isBold: style.textBold,
          isItalic: style.textItalic,
          isUnderline: style.textUnderline,
          horizontalAlignment: style.textHorizontalAlignment,
          cornerRadius: style.cornerRadius,
          tailEnabled: style.tail,
          ...this.shadowOf(),
        } as SpeechBalloonAnnotation;
      }
      case "Step": {
        const number: NumberAnnotation = {
          ...(base("Number") as NumberAnnotation),
          strokeColor: style.selectedColor,
          strokeWidth: style.strokeWidth,
          fillColor: style.fillColor,
          textColor: style.textColor,
          fontSize: style.fontSize,
          isBold: style.textBold,
          stepType: style.stepType,
          tailEnabled: style.tail,
          number: this.numberCounter,
          ...this.shadowOf(),
        };
        this.numberCounter++;
        return number;
      }
      case "SmartEraser": {
        const sampled = this.sampleCanvasColor(point) ?? "#80FF0000";
        const eraser: SmartEraserAnnotation = { ...(base("SmartEraser") as SmartEraserAnnotation), strokeColor: sampled, fillColor: sampled, strokeWidth: 0 };
        return this.image === undefined ? eraser : configureSmartEraserFill(eraser, this.image);
      }
      case "CutOut":
        return base("CutOut");
      default:
        return undefined;
    }
  }

  pointerMove(input: PointerInput): void {
    const interaction = this.interaction;
    // Dragging the pointer with nothing started does nothing
    if (interaction.kind === "none") return;
    // Crop handles / region
    if (interaction.kind === "cropDrag") {
      const size = this.canvasSize;
      this.cropRegion = cropResizeBounds(interaction.tag, interaction.start, input.point, interaction.rect, size.width, size.height);
      this.invalidate();
      return;
    }
    // Drawing a crop region by dragging
    if (interaction.kind === "cropDraw") {
      this.cropRegion = this.squareIfShift(interaction.start, this.clampToCanvas(input.point), input.shift === true);
      this.invalidate();
      return;
    }
    // Dragging a selection handle
    if (interaction.kind === "handle") {
      this.dragHandle(interaction.handle, input.point, input.shift === true, interaction.last);
      this.interaction = { kind: "handle", handle: interaction.handle, last: input.point };
      this.invalidate();
      return;
    }
    // Dragging the selected annotation
    if (interaction.kind === "drag") {
      const selected = this.selectedAnnotation;
      // Move by the distance since the last event
      if (selected !== undefined) this.replace(selected.id, (a) => moveBy(a, input.point.x - interaction.last.x, input.point.y - interaction.last.y));
      this.interaction = { kind: "drag", last: input.point };
      this.invalidate();
      return;
    }
    this.drawMove(interaction, input);
  }

  /** The square or free rectangle between two corners (Original: the Shift rule of the drawing code). */
  private squareIfShift(start: Pt, current: Pt, shift: boolean): RectXYWH {
    let left = Math.min(start.x, current.x);
    let top = Math.min(start.y, current.y);
    let width = Math.abs(current.x - start.x);
    let height = Math.abs(current.y - start.y);
    // Shift makes it a square growing away from the start point
    if (shift) {
      width = Math.max(width, height);
      height = width;
      // Dragging left of the start grows the square leftwards
      if (current.x < start.x) left = start.x - width;
      // Dragging above the start grows the square upwards
      if (current.y < start.y) top = start.y - height;
    }
    return { x: left, y: top, width, height };
  }

  /** Pointer move while an annotation is being created. */
  private drawMove(interaction: Extract<Interaction, { kind: "draw" }>, input: PointerInput): void {
    let point = input.point;
    const annotation = interaction.annotation;
    // Region-like and eraser drawing stays inside the canvas
    if (annotation.type === "SmartEraser" || annotation.type === "CutOut") point = this.clampToCanvas(point);
    const ctrl = input.ctrl === true;
    // 1. Ctrl moves the whole shape instead of resizing it (shapes that can be moved while created)
    const canMove = ["Rectangle", "Ellipse", "SpeechBalloon", "Spotlight", "Freehand", "Line", "Arrow", "Blur", "Pixelate", "Highlight", "Magnify", "SmartEraser"].includes(annotation.type);
    // Ctrl+drag moves the shape being drawn instead of resizing it
    if (ctrl && canMove && (interaction.movingShape || !interaction.ctrlHeld)) {
      const dx = point.x - interaction.last.x;
      const dy = point.y - interaction.last.y;
      // No movement
      if (dx === 0 && dy === 0) {
        this.interaction = { ...interaction, last: point, ctrlHeld: true, movingShape: true };
        return;
      }
      this.interaction = { ...interaction, annotation: moveBy(annotation, dx, dy), start: { x: interaction.start.x + dx, y: interaction.start.y + dy }, last: point, ctrlHeld: true, movingShape: true };
      this.invalidate();
      return;
    }
    let updated: Annotation = annotation;
    let cutOutVertical = interaction.cutOutVertical;
    // 2. Resize / extend per type
    switch (annotation.type) {
      case "Freehand":
        updated = { ...annotation, points: [...annotation.points, point] };
        break;
      case "CutOut": {
        const dx = Math.abs(point.x - interaction.start.x);
        const dy = Math.abs(point.y - interaction.start.y);
        // Too close to the start: a small square preview with no direction yet
        if (dx < CUT_OUT_DIRECTION_THRESHOLD && dy < CUT_OUT_DIRECTION_THRESHOLD) {
          cutOutVertical = undefined;
          this.cutOutRegion = { rect: { x: interaction.start.x - 15, y: interaction.start.y - 15, width: 30, height: 30 }, vertical: undefined };
        } else {
          // The larger drag direction decides, vertical = columns (a horizontal drag)
          cutOutVertical = dx > dy;
          const size = this.canvasSize;
          this.cutOutRegion = cutOutVertical
            ? { rect: { x: Math.min(interaction.start.x, point.x), y: 0, width: dx, height: size.height }, vertical: true }
            : { rect: { x: 0, y: Math.min(interaction.start.y, point.y), width: size.width, height: dy }, vertical: false };
        }
        break;
      }
      case "Line":
      case "Arrow": {
        const end = input.shift === true ? snapTo45Degrees(interaction.start, point) : point;
        updated = setEndpoints(annotation as CurvedAnnotation, annotation.startPoint, end) as Annotation;
        break;
      }
      case "Cursor": {
        const width = Math.max(1, boxWidth(getBounds(annotation)));
        const height = Math.max(1, boxHeight(getBounds(annotation)));
        updated = { ...annotation, startPoint: point, endPoint: { x: point.x + width, y: point.y + height } };
        break;
      }
      case "Number":
        updated = { ...annotation, startPoint: point, endPoint: point };
        break;
      default: {
        const rect = this.squareIfShift(interaction.start, point, input.shift === true);
        updated = { ...annotation, startPoint: { x: rect.x, y: rect.y }, endPoint: { x: rect.x + rect.width, y: rect.y + rect.height } };
        // The smart eraser re-samples its edge while it grows
        if (updated.type === "SmartEraser" && this.image !== undefined) updated = configureSmartEraserFill(updated, this.image);
        // A spotlight always knows the canvas size
        if (updated.type === "Spotlight") updated = { ...updated, canvasSize: this.canvasSize };
      }
    }
    this.interaction = { ...interaction, annotation: updated, last: point, ctrlHeld: ctrl, movingShape: false, cutOutVertical };
    this.invalidate();
  }

  pointerUp(input: PointerInput): void {
    const interaction = this.interaction;
    this.interaction = { kind: "none" };
    // Nothing was in progress
    if (interaction.kind === "none") return;
    // Handle and drag gestures end without history, like the original
    if (interaction.kind === "handle" || interaction.kind === "drag") {
      this.invalidate();
      return;
    }
    // Crop handle drag stays in the session
    if (interaction.kind === "cropDrag") return;
    // A crop region just drawn
    if (interaction.kind === "cropDraw") {
      const region = this.cropRegion;
      // Big enough: quick crop commits now (the session ends), otherwise it waits for confirmation
      if (region !== undefined && region.width >= MIN_SHAPE_SIZE && region.height >= MIN_SHAPE_SIZE) {
        this.cropIsActive = true;
        if (this.options.quickCrop) this.confirmCrop();
      } else {
        this.cancelCrop();
      }
      return;
    }
    this.finishDrawing(interaction, input);
  }

  /** Original: the release branch of OnCanvasPointerReleased + EditorCore.OnPointerReleased. */
  private finishDrawing(interaction: Extract<Interaction, { kind: "draw" }>, input: PointerInput): void {
    let annotation = interaction.annotation;
    // Cut-out executes immediately from its overlay
    if (annotation.type === "CutOut") {
      const region = this.cutOutRegion;
      this.cutOutRegion = undefined;
      // Only with a direction decided and an area
      if (region !== undefined && region.vertical !== undefined && region.rect.width > 0 && region.rect.height > 0) {
        const start = Math.round(region.vertical ? region.rect.x : region.rect.y);
        const end = Math.round(region.vertical ? region.rect.x + region.rect.width : region.rect.y + region.rect.height);
        this.cutOut(start, end, region.vertical);
      }
      this.invalidate();
      return;
    }
    // Size based tools discard a tiny drag (the smart eraser measures its own box)
    if (isSizeBasedTool(this.tool)) {
      const bounds = getBounds(annotation);
      const width = annotation.type === "SmartEraser" ? boxWidth(bounds) : Math.abs(input.point.x - interaction.start.x);
      const height = annotation.type === "SmartEraser" ? boxHeight(bounds) : Math.abs(input.point.y - interaction.start.y);
      // A click without a drag: a speech balloon still opens at the click with a box sized to its font, so a click can start a new
      // comment (Original: OnPointerReleased never drops a balloon and always asks for its text); any other shape creates nothing
      if (width < MIN_SHAPE_SIZE && height < MIN_SHAPE_SIZE) {
        // The balloon's default box: room for about eight characters on two lines of its font
        if (annotation.type === "SpeechBalloon") annotation = { ...annotation, endPoint: { x: annotation.startPoint.x + annotation.fontSize * BALLOON_CLICK_WIDTH_EM, y: annotation.startPoint.y + annotation.fontSize * BALLOON_CLICK_HEIGHT_EM } };
        else {
          this.invalidate();
          return;
        }
      }
    }
    // Commit: history first, then the annotation joins the list
    this.history.createAnnotationsMemento();
    this.annotationList = [...this.annotationList, annotation];
    this.events.emit("historyChanged");
    // Freehand paths are not selected after drawing (they cannot be resized); everything else is
    if (annotation.type !== "Freehand") this.setSelected(annotation.id);
    // A new balloon asks for its text
    if (annotation.type === "SpeechBalloon") this.events.emit("editAnnotation", annotation);
    annotation = this.selectedAnnotation ?? annotation;
    this.invalidate();
  }

  /** Cancels a crop or cut-out region being drawn (Original: CancelActiveRegionDrawing). */
  private cancelRegionDrawing(): void {
    // Forget every half-finished region gesture
    this.interaction = { kind: "none" };
    this.cutOutRegion = undefined;
    this.cropRegion = undefined;
    this.cropIsActive = false;
    this.invalidate();
  }

  // ── Handle dragging ───────────────────────────────────────────────────────────────────────────────────────────
  /** Original: HandleResize — one drag step from `last` to `point` on the selected annotation. */
  private dragHandle(handle: HandleKind, point: Pt, shift: boolean, last: Pt): void {
    const selected = this.selectedAnnotation;
    // Nothing selected anymore
    if (selected === undefined) return;
    const deltaX = point.x - last.x;
    const deltaY = point.y - last.y;
    // 1. Segment handles of lines and arrows
    if ((selected.type === "Line" || selected.type === "Arrow") && (handle === "SegmentStart" || handle === "SegmentEnd" || handle === "SegmentCenter")) {
      this.replace(selected.id, (a) => {
        const segment = a as CurvedAnnotation;
        // Start moves against the fixed end, end against the fixed start; Shift snaps to 45°
        if (handle === "SegmentStart") return setEndpoints(segment, shift ? snapTo45Degrees(segment.endPoint, point) : point, segment.endPoint) as Annotation;
        if (handle === "SegmentEnd") return setEndpoints(segment, segment.startPoint, shift ? snapTo45Degrees(segment.startPoint, point) : point) as Annotation;
        return setCurvePoint(segment, point) as Annotation;
      });
      return;
    }
    // 2. Tails
    if (handle === "BalloonTail" && selected.type === "SpeechBalloon" && selected.tailEnabled) {
      this.replace(selected.id, (a) => ({ ...(a as SpeechBalloonAnnotation), tailPoint: balloonTailFromPointer(a as SpeechBalloonAnnotation, point), tailPointInitialized: true }));
      return;
    }
    // A step number's tail point follows the pointer
    if (handle === "StepTail" && selected.type === "Number" && selected.tailEnabled) {
      this.replace(selected.id, (a) => ({ ...(a as NumberAnnotation), tailPoint: point, tailPointInitialized: true }));
      return;
    }
    const bounds = getBounds(selected, this.env);
    // 3. Rotation
    if (handle === "Rotate" && isRotatable(selected)) {
      this.replace(selected.id, (a) => ({ ...a, rotationAngle: rotationFromPointer({ x: boxMidX(bounds), y: boxMidY(bounds) }, point, shift) }));
      return;
    }
    // 4. Resizing a rotated annotation works in its own frame
    if (isRotatable(selected) && selected.type !== "Emoji" && selected.rotationAngle !== 0) {
      const minimum = selected.type === "Text" ? 10 : 1;
      const resized = resizeRotated(bounds, selected.rotationAngle, point, handle, minimum, minimum);
      // A handle that cannot resize leaves the shape alone
      if (resized !== undefined) {
        this.replace(selected.id, (a) => withResizedBounds(a, resized));
        this.refitWrappedText(selected.id, boxWidth(bounds), handle);
        return;
      }
    }
    // 5. Emoji stay square
    if (selected.type === "Emoji") {
      const square = resizeSquare(bounds, selected.rotationAngle, point, handle, 16);
      // Not a resize handle
      if (square !== undefined) this.replace(selected.id, (a) => ({ ...a, startPoint: { x: square.x, y: square.y }, endPoint: { x: square.x + square.width, y: square.y + square.height } }));
      return;
    }
    // 6. Everything else: edge dragging with the minimum size of its kind (balloon 20, spotlight 10, others 1)
    const minimum = selected.type === "SpeechBalloon" ? 20 : selected.type === "Spotlight" ? 10 : 1;
    const rect: RectXYWH = { x: bounds.left, y: bounds.top, width: boxWidth(bounds), height: boxHeight(bounds) };
    // Only the eight rectangle handles resize
    if (handleDirection(handle) === undefined) return;
    this.replace(selected.id, (a) => {
      const next = resizeRect(rect, handle, { x: deltaX, y: deltaY }, minimum, minimum);
      return a.type === "Spotlight" ? { ...withResizedBounds(a, next), canvasSize: this.canvasSize } : withResizedBounds(a, next);
    });
    this.refitWrappedText(selected.id, boxWidth(bounds), handle);
  }

  // ── Text, images and emoji supplied by the host ───────────────────────────────────────────────────────────────
  /** Finishes the text tool: a blank text creates nothing; otherwise the annotation is added (with history) and selected. */
  commitTextCreation(draft: TextAnnotation, text: string, size: { readonly width: number; readonly height: number }): TextAnnotation | undefined {
    // Blank text creates nothing
    if (text.trim() === "") return undefined;
    // The typed text starts at the clicked point; its box adds the drawing inset around it
    const annotation: TextAnnotation = { ...draft, text: finishedText(text), ...textBoxAround(draft.startPoint, size, draft.strokeWidth) };
    this.addAnnotation(annotation);
    this.setSelected(annotation.id);
    return annotation;
  }

  /** Finishes editing an existing text or balloon: a text box grows or shrinks to `size` around where its glyphs start; a balloon keeps its box. */
  commitTextEdit(id: string, text: string, size: { readonly width: number; readonly height: number }): void {
    this.updateAnnotation(id, (a) => {
      // A text annotation is refitted so nothing wraps or clips
      if (a.type === "Text") return { ...a, text: finishedText(text), ...textBoxAround(textOriginOf(a), size, a.strokeWidth) };
      // A balloon keeps its width and grows taller when the new text needs more lines
      if (a.type === "SpeechBalloon") return this.growBalloon({ ...a, text: finishedText(text) });
      return { ...a, text: finishedText(text) };
    });
  }

  /** Original: HandleImageTool — the picture centered on the point. */
  insertImage(image: RgbaImage, center: Pt, imagePath = ""): Annotation {
    const annotation = { ...createAnnotation("Image", this.newId()), image, imagePath, startPoint: { x: center.x - image.width / 2, y: center.y - image.height / 2 }, endPoint: { x: center.x + image.width / 2, y: center.y + image.height / 2 } } as Annotation;
    this.addAnnotation(annotation);
    this.setSelected(annotation.id);
    return annotation;
  }

  /** Original: InsertEmojiAnnotation — a 160 px square at the position (centered on the canvas when no position is given). */
  insertEmoji(unicodeSequence: string, displayName: string, image: RgbaImage | undefined, position?: Pt): Annotation {
    const size = 160;
    const x = position?.x ?? this.canvasSize.width / 2 - size / 2;
    const y = position?.y ?? this.canvasSize.height / 2 - size / 2;
    const annotation = { ...createAnnotation("Emoji", this.newId()), unicodeSequence, displayName, ...(image === undefined ? {} : { image }), startPoint: { x, y }, endPoint: { x: x + size, y: y + size } } as Annotation;
    this.addAnnotation(annotation);
    // The original returns to the Select tool after placing an emoji
    this.setActiveTool("Select");
    this.setSelected(annotation.id);
    return annotation;
  }

  // ── Crop ──────────────────────────────────────────────────────────────────────────────────────────────────────
  /** Original: ActivateCropToFullImage — the overlay starts on the auto-crop region (the whole picture when nothing to trim). */
  private activateCropToContent(): void {
    const size = this.canvasSize;
    this.cropRegion = autoCropRegion(this.image, size.width, size.height);
    this.cropIsActive = true;
  }

  /** Which crop handle (or the inside) a press hits; handle zones are the original's 40 px corners and 40 x 28 edges. */
  private cropHandleAt(region: RectXYWH, point: Pt): CropHandleTag | undefined {
    const right = region.x + region.width;
    const bottom = region.y + region.height;
    const midX = region.x + region.width / 2;
    const midY = region.y + region.height / 2;
    const near = (cx: number, cy: number, w: number, h: number): boolean => Math.abs(point.x - cx) <= w / 2 && Math.abs(point.y - cy) <= h / 2;
    const zones: readonly (readonly [CropHandleTag, number, number, number, number])[] = [
      ["Crop_TopLeft", region.x, region.y, 40, 40],
      ["Crop_TopRight", right, region.y, 40, 40],
      ["Crop_BottomRight", right, bottom, 40, 40],
      ["Crop_BottomLeft", region.x, bottom, 40, 40],
      ["Crop_TopCenter", midX, region.y, 40, 28],
      ["Crop_BottomCenter", midX, bottom, 40, 28],
      ["Crop_RightCenter", right, midY, 28, 40],
      ["Crop_LeftCenter", region.x, midY, 28, 40],
    ];
    // Corners first, then edges
    for (const [tag, cx, cy, w, h] of zones) if (near(cx, cy, w, h)) return tag;
    return undefined;
  }

  /** A press while a crop session is active; true when it grabbed a handle, the region, or confirmed with a double click. */
  private pressInCrop(input: PointerInput): boolean {
    const region = this.cropRegion;
    // No region to interact with
    if (region === undefined) return false;
    const tag = this.cropHandleAt(region, input.point);
    // A handle starts resizing
    if (tag !== undefined) {
      this.interaction = { kind: "cropDrag", tag, start: input.point, rect: region };
      return true;
    }
    const inside = input.point.x >= region.x && input.point.x <= region.x + region.width && input.point.y >= region.y && input.point.y <= region.y + region.height;
    // Inside: double click confirms, a press moves the region
    if (inside) {
      // A double click inside the region confirms the crop
      if (input.clickCount === 2) {
        this.confirmCrop();
        return true;
      }
      this.interaction = { kind: "cropDrag", tag: "Crop_Move", start: input.point, rect: region };
      return true;
    }
    return false;
  }

  /** Original: TryConfirmCrop — crops to the region; false without an active session. */
  confirmCrop(): boolean {
    const region = this.cropRegion;
    // No active session
    if (!this.cropIsActive || region === undefined) return false;
    this.cropIsActive = false;
    this.cropRegion = undefined;
    // An empty region just ends the session
    if (region.width <= 0 || region.height <= 0) return true;
    this.crop(Math.round(region.x), Math.round(region.y), Math.round(region.width), Math.round(region.height));
    this.invalidate();
    return true;
  }

  /** Original: CancelCrop — false when there was nothing to cancel. */
  cancelCrop(): boolean {
    const had = this.cropIsActive || this.cropRegion !== undefined;
    this.cropIsActive = false;
    this.cropRegion = undefined;
    // Report whether anything was open
    if (had) this.invalidate();
    return had;
  }

  /** Original: EditorCore.Crop — crops the picture; annotations outside vanish, the rest shift. False when nothing changed. */
  crop(left: number, top: number, width: number, height: number): boolean {
    const image = this.image;
    // No picture
    if (image === undefined) return false;
    const x = Math.trunc(Math.max(0, left));
    const y = Math.trunc(Math.max(0, top));
    const w = Math.trunc(Math.min(image.width - x, width));
    const h = Math.trunc(Math.min(image.height - y, height));
    // Empty, or the whole picture: nothing to do
    if (w <= 0 || h <= 0 || (x === 0 && y === 0 && w === image.width && h === image.height)) return false;
    const cropped = cropRect(image, x, y, w, h);
    // The region does not fit the picture
    if (cropped === undefined) return false;
    this.history.createCanvasMemento();
    const kept: Annotation[] = [];
    // Annotations completely outside the region are dropped, the others shift and (spotlights) learn the new canvas size
    for (const annotation of this.annotationList) {
      const bounds = getBounds(annotation, this.env);
      // Completely outside
      if (bounds.right < x || bounds.left > x + w || bounds.bottom < y || bounds.top > y + h) continue;
      const moved = transformPoints(annotation, (p) => ({ x: p.x - x, y: p.y - y }));
      kept.push(moved.type === "Spotlight" ? { ...moved, canvasSize: { width: w, height: h } } : moved);
    }
    this.annotationList = kept;
    this.image = cropped;
    this.afterImageChange(true);
    return true;
  }

  /** Original: EditorCore.CutOut — removes the strip and joins the rest; annotations inside it are dropped. */
  cutOut(startPos: number, endPos: number, isVertical: boolean): boolean {
    const image = this.image;
    // No picture
    if (image === undefined) return false;
    let start = startPos;
    let end = endPos;
    // Normalise the order
    if (start > end) [start, end] = [end, start];
    const length = isVertical ? image.width : image.height;
    // Outside the picture or empty
    if (start < 0 || end > length || start >= end) return false;
    // The original records the memento before this check (a full-length cut leaves a no-op memento)
    this.history.createCanvasMemento();
    // Cutting the full length would leave no picture
    if (end - start >= length) {
      this.events.emit("historyChanged");
      return false;
    }
    this.image = cutOutImage(image, start, end, isVertical);
    const kept: Annotation[] = [];
    // Annotations are adjusted from the last to the first; dropped ones are gone
    for (const annotation of this.annotationList) {
      const adjusted = adjustAnnotationForCutOut(annotation, start, end, isVertical);
      if (adjusted !== undefined) kept.push(adjusted.type === "Spotlight" ? { ...adjusted, canvasSize: this.canvasSize } : adjusted);
    }
    this.annotationList = kept;
    this.afterImageChange(true);
    return true;
  }

  // ── Image operations ──────────────────────────────────────────────────────────────────────────────────────────
  /** Common tail of every image change: selection check, spotlight sizes, events. */
  private afterImageChange(restored: boolean): void {
    const size = this.canvasSize;
    this.annotationList = this.annotationList.map((a) => (a.type === "Spotlight" ? { ...a, canvasSize: size } : a));
    // A removed annotation cannot stay selected
    if (this.selectedId !== undefined && !this.annotationList.some((a) => a.id === this.selectedId)) this.selectedId = undefined;
    this.recalculateNumberCounter();
    // Hosts rebuild their annotation views after the list changed
    if (restored) this.events.emit("annotationsRestored");
    this.events.emit("imageChanged");
    this.events.emit("historyChanged");
    this.invalidate();
  }

  /**
   * Original: ApplyImageOperation — runs `operation` on the picture; on success a canvas memento is recorded, the picture replaced and
   * the annotations cleared or transformed. A failed operation (undefined, an empty picture, an exception) changes nothing.
   */
  async applyImageOperation(operation: (image: RgbaImage) => Promise<RgbaImage | undefined> | RgbaImage | undefined, options: { readonly clearAnnotations?: boolean; readonly transformAnnotations?: (annotations: readonly Annotation[]) => Annotation[] } = {}): Promise<boolean> {
    const source = this.image;
    // No picture or no operation
    if (source === undefined) return false;
    let result: RgbaImage | undefined;
    // A failing operation leaves everything as it was
    try {
      result = await operation(source);
    } catch {
      return false;
    }
    // Empty results are rejected
    if (result === undefined || result.width <= 0 || result.height <= 0) return false;
    // An operation that returns the same picture still gets its own copy
    const owned = result === source ? { width: source.width, height: source.height, data: new Uint8ClampedArray(source.data) } : result;
    this.history.createCanvasMemento();
    this.image = owned;
    // Clearing drops every annotation, otherwise the caller's transform moves them
    if (options.clearAnnotations === true) {
      this.annotationList = [];
      this.selectedId = undefined;
      this.numberCounter = this.startNumber;
      this.events.emit("annotationsRestored");
    } else if (options.transformAnnotations !== undefined) {
      this.annotationList = options.transformAnnotations(this.annotationList);
      this.events.emit("annotationsRestored");
    }
    this.afterImageChange(false);
    return true;
  }

  private async runEffect(id: string, values: Readonly<Record<string, unknown>>, image: RgbaImage): Promise<RgbaImage | undefined> {
    return applyEffect(effectCatalog, id, image, values, this.effectContext);
  }

  /** Original: ApplyImageEffect — annotations stay where they are. */
  applyImageEffect(effect: (image: RgbaImage) => Promise<RgbaImage | undefined> | RgbaImage | undefined): Promise<boolean> {
    return this.applyImageOperation(effect);
  }

  /** Original: ResizeImage — annotations scale with the picture. */
  resizeImage(newWidth: number, newHeight: number): Promise<boolean> {
    const image = this.image;
    // Nothing to resize to
    if (newWidth <= 0 || newHeight <= 0) return Promise.resolve(false);
    const scaleX = image === undefined ? 1 : Math.fround(newWidth / image.width);
    const scaleY = image === undefined ? 1 : Math.fround(newHeight / image.height);
    return this.applyImageOperation((img) => this.runEffect("resize_image", { width: newWidth, height: newHeight, maintain_aspect_ratio: false }, img), { transformAnnotations: (list) => scaleAnnotations(list, scaleX, scaleY) });
  }

  /** Original: ResizeCanvas — annotations shift by the left/top margin. */
  resizeCanvas(top: number, right: number, bottom: number, left: number, background: { readonly r: number; readonly g: number; readonly b: number; readonly a: number }): Promise<boolean> {
    return this.applyImageOperation((img) => this.runEffect("resize_canvas", { top, right, bottom, left, background_color: background }, img), { transformAnnotations: (list) => translateAnnotations(list, left, top) });
  }

  private rotateOrthogonal(effectId: string, angle: 90 | 180 | 270): Promise<boolean> {
    const oldW = this.image?.width ?? 0;
    const oldH = this.image?.height ?? 0;
    return this.applyImageOperation((img) => this.runEffect(effectId, {}, img), { transformAnnotations: (list) => rotateAnnotationsOrthogonal(list, angle, oldW, oldH) });
  }

  rotate90Clockwise(): Promise<boolean> {
    return this.rotateOrthogonal("rotate_90_clockwise", 90);
  }

  rotate90CounterClockwise(): Promise<boolean> {
    return this.rotateOrthogonal("rotate_90_counter_clockwise", 270);
  }

  rotate180(): Promise<boolean> {
    return this.rotateOrthogonal("rotate_180", 180);
  }

  /** Original: RotateCustomAngle — the new size comes from the result. */
  rotateCustomAngle(angle: number, autoResize = true): Promise<boolean> {
    // 1. Sizes before the rotation; the new size is known after the effect ran
    const oldW = this.image?.width ?? 0;
    const oldH = this.image?.height ?? 0;
    let newW = -1;
    let newH = -1;
    return this.applyImageOperation(
      async (img) => {
        const result = await this.runEffect("rotate_custom_angle", { angle, auto_resize: autoResize }, img);
        newW = result?.width ?? -1;
        newH = result?.height ?? -1;
        return result;
      },
      { transformAnnotations: (list) => rotateAnnotationsArbitrary(list, angle, oldW, oldH, newW, newH, autoResize) },
    );
  }

  flipHorizontal(): Promise<boolean> {
    const width = this.image?.width ?? 0;
    return this.applyImageOperation((img) => this.runEffect("flip_horizontal", {}, img), { transformAnnotations: (list) => flipAnnotations(list, true, false, width, 0) });
  }

  flipVertical(): Promise<boolean> {
    const height = this.image?.height ?? 0;
    return this.applyImageOperation((img) => this.runEffect("flip_vertical", {}, img), { transformAnnotations: (list) => flipAnnotations(list, false, true, 0, height) });
  }

  /** Original: AutoCrop — trims to the content (tolerance 10 by default); annotations shift by the trimmed margin. */
  autoCrop(tolerance = 10): Promise<boolean> {
    const image = this.image;
    // No picture
    if (image === undefined) return Promise.resolve(false);
    const bounds = findContentBounds(image, tolerance);
    const minX = bounds?.left ?? 0;
    const minY = bounds?.top ?? 0;
    return this.applyImageOperation((img) => cropToContentBounds(img, bounds), { transformAnnotations: (list) => translateAnnotations(list, -minX, -minY) });
  }

  /** Original: FlattenImage — the composite (picture with annotations) becomes the picture; annotations are cleared. */
  flatten(composite: RgbaImage): Promise<boolean> {
    // Nothing to flatten
    if (this.annotationList.length === 0) return Promise.resolve(false);
    return this.applyImageOperation(() => composite, { clearAnnotations: true });
  }

  // ── Keyboard ──────────────────────────────────────────────────────────────────────────────────────────────────
  /**
   * Original: EditorView.OnKeyDown / OnKeyUp for the editing keys. Returns true when the key was used. Keys are Avalonia names
   * ("Delete", "Z", "Up", "Home", "Return", "Escape", "D" …); typing in a text field is the host's to filter out.
   */
  keyDown(key: string, modifiers: KeyModifiers = NO_MODIFIERS): boolean {
    const ctrl = modifiers.ctrl;
    const shift = modifiers.shift;
    // Delete removes the selection; Shift+Delete clears all annotations (undoable)
    if (key === "Delete") {
      if (shift) {
        // Nothing to clear
        if (this.annotationList.length === 0) return false;
        this.clearAll(false);
      } else {
        this.deleteSelected();
      }
      return true;
    }
    const resizeArrow = ["Up", "Down", "Left", "Right"].includes(key) && (ctrl || modifiers.alt) && !modifiers.meta;
    // Ctrl+Arrow resizes from the bottom-right corner, Alt+Arrow from the top-left (Shift = 10 px)
    if (resizeArrow && this.selectedId !== undefined) {
      const step = shift ? 10 : 1;
      this.resizeSelectedFromCorner(ctrl ? "BottomRight" : "TopLeft", key === "Left" ? -step : key === "Right" ? step : 0, key === "Up" ? -step : key === "Down" ? step : 0);
      return true;
    }
    // Ctrl combinations: tool hotkeys first, then the editing shortcuts
    if (ctrl) {
      const item = findToolbarItemForHotkey(this.toolbar, key, modifiers);
      // A customized hotkey wins
      if (item !== undefined) return this.activateToolbarItem(item);
      // Plain Ctrl shortcuts (without Shift)
      if (!shift) {
        switch (key) {
          case "Z":
            this.undo();
            return true;
          case "Y":
            this.redo();
            return true;
          case "D":
            this.duplicateSelected();
            return true;
        }
      } else if (key === "Z") {
        this.redo();
        return true;
      }
      return false;
    }
    // Plain and Shift keys: a matching tool hotkey, nudging, z-order
    const item = findToolbarItemForHotkey(this.toolbar, key, modifiers);
    const arrow = ["Up", "Down", "Left", "Right"].includes(key);
    // Arrow keys nudge the selection when there is one (Shift = 10 px); otherwise a hotkey may use them
    if (arrow && !modifiers.alt && !modifiers.meta && this.selectedId !== undefined) {
      const step = shift ? 10 : 1;
      this.nudgeSelected(key === "Left" ? -step : key === "Right" ? step : 0, key === "Up" ? -step : key === "Down" ? step : 0);
      return true;
    }
    // A matching toolbar hotkey
    if (item !== undefined) return this.activateToolbarItem(item);
    // The z-order keys have no modifiers
    if (!shift && !modifiers.alt && !modifiers.meta) {
      switch (key) {
        case "Home":
          this.bringToFront();
          return true;
        case "End":
          this.sendToBack();
          return true;
        case "PageUp":
          this.bringForward();
          return true;
        case "PageDown":
          this.sendBackward();
          return true;
        case "Return":
        case "Enter":
          return this.confirmCrop();
        case "Escape": {
          // Escape cancels a crop first, then clears the selection
          if (this.cancelCrop()) return true;
          // Escape clears the selection when no crop was open
          if (this.selectedId !== undefined) {
            this.deselect();
            return true;
          }
          return false;
        }
      }
    }
    return false;
  }

  private activateToolbarItem(item: ToolbarItem): boolean {
    // Tools switch the active tool, other items are the host's to open
    if (item.tool !== undefined) this.setActiveTool(item.tool);
    else this.events.emit("toolbarItemRequested", item.id);
    return true;
  }

  // ── Effect annotations ────────────────────────────────────────────────────────────────────────────────────────
  /** Effect annotations present in the list (for hosts that cache effect bitmaps). */
  get effectAnnotations(): readonly EffectAnnotation[] {
    return this.annotationList.filter((a): a is EffectAnnotation => a.type === "Blur" || a.type === "Pixelate" || a.type === "Highlight" || a.type === "Magnify");
  }

  /** Whether the selected balloon needs its tail initialized (the original does it when the handles are first shown). */
  ensureBalloonTail(): void {
    const selected = this.selectedAnnotation;
    // Only a selected balloon with tails on and no tail point yet
    if (selected?.type === "SpeechBalloon" && selected.tailEnabled && !balloonHasTailPoint(selected)) this.replace(selected.id, (a) => ({ ...(a as SpeechBalloonAnnotation), tailPoint: balloonEffectiveTailPoint(a as SpeechBalloonAnnotation), tailPointInitialized: true }));
  }
}
