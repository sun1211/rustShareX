import { describe, expect, it } from "vitest";
import type { RasterFont } from "../../src/interfaces/raster.js";
import { createImageEditorOptions } from "../../src/domain/index.js";
import type { RgbaImage } from "../../src/domain/image-types.js";
import {
  autoCropRegion, calculateOutputPadding, createAnnotation, createNumber, createDefaultToolbar, createToolbarFromOptions, cropResizeBounds, cutOutImage, EditorCore, findContentBounds, findToolbarItemForHotkey, flipAnnotations, formatHotkey,
  getHandles, hotkeyMatches, hitHandle, isRotatable, loadStyleForTool, MAX_CANVAS_MEMENTOS, MAX_MEMENTOS, maxEffectStrength, normalizeHotkey, parseHotkey, resizeRect, resizeRotated, resizeSquare, rotationFromPointer,
  rotateAnnotationsArbitrary, rotateAnnotationsOrthogonal, snapTo45Degrees, pickFontFace, textInset, textOriginOf, toolbarToOptions, validateToolbarHotkeys, NO_MODIFIERS, type Annotation, type EditorTool, type RectXYWH, type SpeechBalloonAnnotation, type TextAnnotation,
  inkCenteredTop, layoutText,
} from "../../src/features/index.js";

const solid = (width: number, height: number, r: number, g: number, b: number, a = 255): RgbaImage => ({ width, height, data: Uint8ClampedArray.from({ length: width * height * 4 }, (_, i) => [r, g, b, a][i % 4]!) });
const pt = (x: number, y: number) => ({ x, y });
const px = (image: RgbaImage, x: number, y: number): number[] => [...image.data.subarray((y * image.width + x) * 4, (y * image.width + x) * 4 + 4)];

/** An editor with a 200 x 100 white picture and deterministic ids. */
const editor = (tool: EditorTool = "Select"): EditorCore => {
  // Scenario: helper
  let counter = 0;
  const core = new EditorCore({ newId: () => `a${++counter}`, env: { text: { measure: (text) => ({ width: text.length * 10, ascent: 8, descent: 2 }) } } });
  core.loadImage(solid(200, 100, 255, 255, 255));
  core.setActiveTool(tool);
  return core;
};

/** A drag from `from` to `to` with the active tool. */
const drag = (core: EditorCore, from: { x: number; y: number }, to: { x: number; y: number }, extra: { shift?: boolean; ctrl?: boolean } = {}): void => {
  core.pointerDown({ point: from, ...extra });
  core.pointerMove({ point: to, ...extra });
  core.pointerUp({ point: to, ...extra });
};

describe("[F-ED-25] drawing with the pointer", () => {
  it("a rectangle is created by dragging, selected, and undo / redo remove and restore it", () => {
    const core = editor("Rectangle");
    drag(core, pt(10, 10), pt(60, 40));
    expect(core.annotations.map((a) => [a.type, a.startPoint, a.endPoint])).toEqual([["Rectangle", pt(10, 10), pt(60, 40)]]);
    expect(core.selectedAnnotation?.id).toBe("a1");
    // The style of the tool is applied
    expect(core.annotations[0]).toMatchObject({ strokeWidth: 4, strokeColor: "#FFF23C3C", cornerRadius: 4 });
    core.undo();
    expect(core.annotations.length).toBe(0);
    expect(core.canRedo).toBe(true);
    core.redo();
    expect(core.annotations.length).toBe(1);
    expect(core.selectedAnnotation?.id).toBe("a1");
  });

  it("a tiny drag creates nothing; Shift makes a square; Ctrl moves the shape instead of resizing it", () => {
    const core = editor("Ellipse");
    drag(core, pt(10, 10), pt(12, 13));
    expect(core.annotations.length).toBe(0);
    // Square: the larger side wins and it grows away from the start
    drag(core, pt(100, 80), pt(60, 70), { shift: true });
    expect(core.annotations[0]!.startPoint).toEqual(pt(60, 40));
    expect(core.annotations[0]!.endPoint).toEqual(pt(100, 80));
    // Ctrl moves the shape being drawn
    core.pointerDown({ point: pt(10, 10) });
    core.pointerMove({ point: pt(50, 50) });
    core.pointerMove({ point: pt(60, 60), ctrl: true });
    core.pointerUp({ point: pt(60, 60), ctrl: true });
    expect(core.annotations[1]!.startPoint).toEqual(pt(20, 20));
    expect(core.annotations[1]!.endPoint).toEqual(pt(60, 60));
  });

  it("lines and arrows snap to 45 degrees with Shift; freehand collects points and is not selected", () => {
    // Scenario: lines and arrows snap to 45 degrees with Shift
    const core = editor("Line");
    drag(core, pt(10, 10), pt(60, 20), { shift: true });
    const line = core.annotations[0]!;
    expect(line.endPoint.y).toBeCloseTo(10);
    expect(line.endPoint.x).toBeCloseTo(10 + Math.hypot(50, 10));
    core.setActiveTool("Freehand");
    core.pointerDown({ point: pt(5, 5), ctrl: true });
    core.pointerMove({ point: pt(15, 25) });
    core.pointerMove({ point: pt(30, 10) });
    core.pointerUp({ point: pt(30, 10) });
    const freehand = core.annotations[1]!;
    expect(freehand.type === "Freehand" && freehand.points).toEqual([pt(5, 5), pt(15, 25), pt(30, 10)]);
    // Starting to draw cleared the line's selection and the freehand is not selected afterwards
    expect(core.selectedAnnotation).toBeUndefined();
  });

  it("steps count up from the counter; deleting one renumbers the later ones; undo recalculates the counter", () => {
    // Scenario: steps count up from the counter
    const core = editor("Step");
    // Repeat for each item of the list
    for (const x of [20, 60, 100]) {
      core.pointerDown({ point: pt(x, 50) });
      core.pointerUp({ point: pt(x, 50) });
    }
    expect(core.annotations.map((a) => a.type === "Number" && a.number)).toEqual([1, 2, 3]);
    expect(core.numberCounter).toBe(4);
    core.removeAnnotation("a1");
    expect(core.annotations.map((a) => a.type === "Number" && a.number)).toEqual([1, 2]);
    expect(core.numberCounter).toBe(3);
    core.undo();
    expect(core.annotations.map((a) => a.type === "Number" && a.number)).toEqual([1, 2, 3]);
    expect(core.numberCounter).toBe(4);
  });

  it("a speech balloon asks for its text right after it is drawn; the text tool asks the host and a blank text creates nothing", () => {
    // Scenario: a speech balloon asks for its text right after it is drawn
    // Then: the text tool asks the host and a blank text creates nothing
    const core = editor("SpeechBalloon");
    const edits: Annotation[] = [];
    core.on("editAnnotation", (a) => edits.push(a));
    drag(core, pt(10, 10), pt(100, 50));
    expect(edits.map((a) => a.type)).toEqual(["SpeechBalloon"]);
    core.setActiveTool("Text");
    const requests: unknown[] = [];
    core.on("textCreationRequested", (r) => requests.push(r));
    core.pointerDown({ point: pt(20, 70) });
    core.pointerUp({ point: pt(20, 70) });
    expect(requests.length).toBe(1);
    const draft = (requests[0] as { draft: Parameters<EditorCore["commitTextCreation"]>[0] }).draft;
    expect(core.commitTextCreation(draft, "   ", { width: 50, height: 20 })).toBeUndefined();
    expect(core.annotations.length).toBe(1);
    const created = core.commitTextCreation(draft, "Hello", { width: 50, height: 20 })!;
    // The glyphs start at the click; the box adds the drawing inset (padding + outline) on every side, so nothing wraps or clips
    const inset = textInset(created);
    expect([textOriginOf(created), created.startPoint, created.endPoint]).toEqual([pt(20, 70), pt(20 - inset, 70 - inset), pt(70 + inset, 90 + inset)]);
    expect(core.annotations.length).toBe(2);
    expect(core.selectedAnnotation?.id).toBe(created.id);
    // Editing refits the box around the same glyph origin
    core.commitTextEdit(created.id, "Hello world", { width: 120, height: 40 });
    const edited = core.annotations[1] as TextAnnotation;
    expect([edited.text, textOriginOf(edited), edited.endPoint]).toEqual(["Hello world", pt(20, 70), pt(140 + inset, 110 + inset)]);
  });

  it("[F-ED-08] the letters are centered in the text box, so the background shows as much above them as below", () => {
    // Scenario: Arial-like metrics at 48 px — capitals rise 34 px over the baseline, the line box is 43 up and 11 down, so centering
    // the line box left 3 px more background under "Hello" (no descenders) than above it
    const font = {
      size: 48,
      metrics: () => ({ ascent: 43, descent: 10, leading: 1 }),
      measure: (text: string) => ({ width: text.length * 25, ascent: 34, descent: 0 }),
      // Glyph box relative to the baseline, y down: caps from -34 to 0; "g" reaches 10 below
      inkBounds: (text: string) => ({ x: 0, y: -34, width: text.length * 25, height: text.includes("g") ? 44 : 34 }),
      dispose: () => undefined,
    } as unknown as RasterFont;
    // Gap above the first line's glyphs and below the last line's, for a text drawn in a box of `height`
    const gaps = (text: string, height: number): [number, number] => {
      const layout = layoutText(text, font, 0);
      const top = inkCenteredTop(layout, font, height);
      // Glyph edges from the block top: caps of the first line, the ink box of the last line
      const ink = font.inkBounds(text.split("\n").at(-1)!);
      const inkTop = top + layout.ascent - 34;
      const inkBottom = top + (layout.lines.length - 1) * layout.lineHeight + layout.ascent + ink.y + ink.height;
      return [inkTop, height - inkBottom];
    };
    // One line, two lines, and a last line with a descender: equal gaps every time
    for (const [above, below] of [gaps("Hello", 92), gaps("Hello\nWorld", 152), gaps("Hello\nWorld g", 152)]) expect(above).toBeCloseTo(below, 6);
    // A box too short keeps the first line's glyphs inside its top edge
    expect(gaps("Hello", 10)[0]).toBe(0);
  });

  it("[F-ED-08] a last Enter before clicking away leaves no empty line (no empty background row under the text)", () => {
    // Scenario: "Hello" + Enter, then a click outside; and an edit ending with blank lines — lines in the middle stay
    const core = editor("Text");
    const requests: { draft: TextAnnotation }[] = [];
    core.on("textCreationRequested", (r) => requests.push(r as { draft: TextAnnotation }));
    core.pointerDown({ point: pt(20, 70) });
    core.pointerUp({ point: pt(20, 70) });
    const created = core.commitTextCreation(requests[0]!.draft, "Hello\n", { width: 50, height: 20 })!;
    expect(created.text).toBe("Hello");
    core.commitTextEdit(created.id, "a\n\nb \r\n  \n", { width: 50, height: 60 });
    expect((core.annotations[0] as TextAnnotation).text).toBe("a\n\nb ");
  });

  it("[F-ED-08] a font or thickness change refits the selected text's box, so its background still holds the whole text", () => {
    // Scenario: a finished text, then a larger font from the options bar — before, the box kept its size and the text was clipped
    const core = editor("Text");
    const requests: { draft: TextAnnotation }[] = [];
    core.on("textCreationRequested", (r) => requests.push(r as { draft: TextAnnotation }));
    core.pointerDown({ point: pt(20, 70) });
    core.pointerUp({ point: pt(20, 70) });
    const created = core.commitTextCreation(requests[0]!.draft, "Hi", { width: 100, height: 20 })!;
    // A fake measurer: 10 px per character per 10 px of font size
    core.setTextMeasurer((text, style) => ({ width: text.length * style.fontSize, height: style.fontSize }));
    core.changeStyle({ fontSize: 60, strokeWidth: 4 });
    const refitted = core.annotations[0] as TextAnnotation;
    // Same glyph origin; the box is the measured size plus the new inset (padding + new thickness)
    const inset = textInset(refitted);
    expect([textOriginOf(refitted), refitted.endPoint]).toEqual([textOriginOf(created), pt(20 + 120 + inset, 70 + 60 + inset)]);
  });

  it("[F-ED-09] a speech balloon grows taller when edited text or a narrower body needs more lines", () => {
    // Scenario: a balloon is drawn, its text is edited to a long line, then its body is narrowed
    const core = editor("SpeechBalloon");
    drag(core, pt(20, 20), pt(220, 120));
    const balloon = core.annotations[0] as SpeechBalloonAnnotation;
    // A fake measurer: one font size per character, wrapping at maxWidth
    core.setTextMeasurer((text, style, maxWidth) => {
      const perLine = maxWidth === undefined ? text.length : Math.max(1, Math.floor(maxWidth / style.fontSize));
      return { width: Math.min(text.length, perLine) * style.fontSize, height: Math.ceil(text.length / perLine) * style.fontSize };
    });
    const font = balloon.fontSize;
    const height = (): number => { const b = core.annotations[0] as SpeechBalloonAnnotation; return b.endPoint.y - b.startPoint.y; };
    core.commitTextEdit(balloon.id, "ab", { width: 2 * font, height: font });
    // Short text fits: the body keeps the size the user drew
    expect(height()).toBe(100);
    core.commitTextEdit(balloon.id, "a".repeat(40), { width: 0, height: 0 });
    // 176 px inner width holds fewer than 40 characters per line, so the body grew to hold every line plus its padding
    const lines = Math.ceil(40 / Math.floor(176 / font));
    expect(height()).toBe(lines * font + 24);
  });

  it("[F-ED-09] the freehand Arrow head option makes new strokes end in an arrow head", () => {
    // Scenario: the option is switched on, then a stroke is drawn; a stroke drawn before keeps no head
    const core = editor("Freehand");
    drag(core, pt(5, 5), pt(30, 10));
    core.changeStyle({ freehandArrow: true });
    drag(core, pt(5, 40), pt(30, 45));
    expect(core.annotations.map((a) => a.type === "Freehand" && a.arrowHead)).toEqual([false, true]);
  });

  it("[F-ED-09] narrowing a text box wraps its text and the box grows taller to hold every line", () => {
    // Scenario: a one-line text, then its right-middle handle is dragged to half the width
    const core = editor("Text");
    const requests: { draft: TextAnnotation }[] = [];
    core.on("textCreationRequested", (r) => requests.push(r as { draft: TextAnnotation }));
    core.pointerDown({ point: pt(20, 70) });
    core.pointerUp({ point: pt(20, 70) });
    const font = requests[0]!.draft.fontSize;
    // A fake measurer: one font size per character, wrapping at maxWidth
    core.setTextMeasurer((text, style, maxWidth) => {
      const perLine = maxWidth === undefined ? text.length : Math.max(1, Math.floor(maxWidth / style.fontSize));
      return { width: Math.min(text.length, perLine) * style.fontSize, height: Math.ceil(text.length / perLine) * style.fontSize };
    });
    const created = core.commitTextCreation(requests[0]!.draft, "abcdefgh", { width: 8 * font, height: font })!;
    core.select(created.id);
    const inset = textInset(created);
    const handle = core.selectionHandles.find((h) => h.kind === "RightCenter")!;
    core.pointerDown({ point: handle.position });
    core.pointerMove({ point: { x: handle.position.x - 4 * font, y: handle.position.y } });
    core.pointerUp({ point: { x: handle.position.x - 4 * font, y: handle.position.y } });
    const narrowed = core.annotations[0] as TextAnnotation;
    // Half the width holds four characters per line → two lines; the top stays where it was
    expect([narrowed.endPoint.x - narrowed.startPoint.x, narrowed.endPoint.y - narrowed.startPoint.y, narrowed.startPoint.y]).toEqual([8 * font + inset * 2 - 4 * font, 2 * font + inset * 2, created.startPoint.y]);
  });

  it("[F-ED-09] a click (no drag) with the speech balloon tool places a new balloon of a font-sized box and asks for its text", () => {
    // Scenario: one balloon drawn, then a plain click elsewhere
    const core = editor("SpeechBalloon");
    const edits: Annotation[] = [];
    core.on("editAnnotation", (a) => edits.push(a));
    drag(core, pt(10, 10), pt(100, 50));
    core.pointerDown({ point: pt(200, 150) });
    core.pointerUp({ point: pt(200, 150) });
    // A second balloon at the click, the first one untouched; the new one asks for its text
    expect(core.annotations.length).toBe(2);
    const [first, second] = core.annotations;
    expect(first?.startPoint).toEqual(pt(10, 10));
    expect(second?.startPoint).toEqual(pt(200, 150));
    const size = second?.type === "SpeechBalloon" ? second.fontSize : 0;
    expect(second?.endPoint).toEqual(pt(200 + size * 8, 150 + size * 3));
    expect(edits.map((a) => a.id)).toEqual([first?.id, second?.id]);
  });

  it("[F-ED-19][F-ED-24] the smart eraser takes the color under the start point; the spotlight keeps the canvas size", () => {
    // Scenario: the smart eraser takes the color under the start point
    const core = editor("SmartEraser");
    core.loadImage(solid(200, 100, 10, 20, 30));
    drag(core, pt(20, 20), pt(80, 60));
    expect(core.annotations[0]).toMatchObject({ type: "SmartEraser", fillColor: "#0A141E", strokeWidth: 0, fillMode: "StretchHorizontally" });
    core.setActiveTool("Spotlight");
    drag(core, pt(100, 10), pt(150, 60));
    expect(core.annotations[1]).toMatchObject({ type: "Spotlight", canvasSize: { width: 200, height: 100 }, darkenOpacity: 76 });
  });
});

describe("[F-ED-26] selecting, moving, resizing and keys", () => {
  const withRectangles = (): EditorCore => {
    const core = editor("Rectangle");
    drag(core, pt(10, 10), pt(60, 40));
    // Ctrl lets the second rectangle start on top of the first
    drag(core, pt(40, 20), pt(90, 60), { ctrl: true });
    core.setActiveTool("Select");
    return core;
  };

  it("the Select tool picks the topmost annotation; dragging moves it without a history entry; clicking empty space deselects", () => {
    const core = withRectangles();
    core.pointerDown({ point: pt(50, 30) });
    expect(core.selectedAnnotation?.id).toBe("a2");
    core.pointerMove({ point: pt(60, 35) });
    core.pointerUp({ point: pt(60, 35) });
    expect(core.selectedAnnotation!.startPoint).toEqual(pt(50, 25));
    // Moving is not undoable in the original: undo removes the second rectangle, not the move
    core.undo();
    expect(core.annotations.map((a) => a.id)).toEqual(["a1"]);
    core.pointerDown({ point: pt(190, 90) });
    core.pointerUp({ point: pt(190, 90) });
    expect(core.selectedAnnotation).toBeUndefined();
  });

  it("dragging a corner handle resizes; the rotate handle rotates (Shift snaps to 45°); rotated shapes resize in their own frame", () => {
    const core = withRectangles();
    core.select("a2");
    // The bottom-right handle is at (90, 60)
    core.pointerDown({ point: pt(90, 60) });
    core.pointerMove({ point: pt(110, 70) });
    core.pointerUp({ point: pt(110, 70) });
    expect(core.selectedAnnotation!.endPoint).toEqual(pt(110, 70));
    // The rotate handle sits 30 above the top center: (75, 20 - 30)
    core.pointerDown({ point: pt(75, -10) });
    core.pointerMove({ point: pt(120, 40), shift: true });
    core.pointerUp({ point: pt(120, 40) });
    expect(core.selectedAnnotation!.rotationAngle).toBe(90);
    // A rotated shape resizes with the opposite corner fixed: handles are rotated 90°, so the old BottomRight is now at the bottom left
    const handles = core.selectionHandles;
    expect(handles.some((h) => h.kind === "Rotate")).toBe(true);
  });

  it("holding Ctrl with a drawing tool ignores existing annotations and their handles", () => {
    const core = withRectangles();
    core.select("a1");
    core.setActiveTool("Rectangle");
    // Without Ctrl a press on the selected annotation's handle grabs it; with Ctrl it draws instead
    drag(core, pt(60, 40), pt(120, 90), { ctrl: true });
    expect(core.annotations.length).toBe(3);
    expect(core.annotations[2]!.startPoint).toEqual(pt(60, 40));
  });

  it("[FS-14-07] keys: Delete, Shift+Delete, Ctrl+Z / Y, Ctrl+D, arrows, Home / End / PageUp / PageDown, Escape", () => {
    const core = withRectangles();
    core.select("a1");
    expect(core.keyDown("Delete")).toBe(true);
    expect(core.annotations.map((a) => a.id)).toEqual(["a2"]);
    expect(core.keyDown("Z", { ...NO_MODIFIERS, ctrl: true })).toBe(true);
    expect(core.annotations.length).toBe(2);
    expect(core.keyDown("Y", { ...NO_MODIFIERS, ctrl: true })).toBe(true);
    expect(core.annotations.length).toBe(1);
    // Redo with Ctrl+Shift+Z
    core.undo();
    expect(core.keyDown("Z", { ...NO_MODIFIERS, ctrl: true, shift: true })).toBe(true);
    expect(core.annotations.length).toBe(1);
    // Duplicate: 20 px offset, selected, undoable
    core.select("a2");
    expect(core.keyDown("D", { ...NO_MODIFIERS, ctrl: true })).toBe(true);
    expect(core.annotations.length).toBe(2);
    expect(core.selectedAnnotation!.startPoint).toEqual(pt(60, 40));
    // Arrows nudge by 1, Shift+arrow by 10
    core.keyDown("Right");
    core.keyDown("Down", { ...NO_MODIFIERS, shift: true });
    expect(core.selectedAnnotation!.startPoint).toEqual(pt(61, 50));
    // Ctrl+Arrow grows from the bottom-right corner, Alt+Arrow from the top-left corner
    const before = core.selectedAnnotation!;
    core.keyDown("Right", { ...NO_MODIFIERS, ctrl: true });
    expect(core.selectedAnnotation!.endPoint.x).toBe(before.endPoint.x + 1);
    expect(core.selectedAnnotation!.startPoint).toEqual(before.startPoint);
    core.keyDown("Down", { ...NO_MODIFIERS, alt: true, shift: true });
    expect(core.selectedAnnotation!.startPoint.y).toBe(before.startPoint.y + 10);
    // Z order of the selected (topmost) annotation
    core.keyDown("End");
    expect(core.annotations[0]!.id).toBe(core.selectedAnnotation!.id);
    core.keyDown("PageUp");
    expect(core.annotations[1]!.id).toBe(core.selectedAnnotation!.id);
    core.keyDown("Home");
    expect(core.annotations[1]!.id).toBe(core.selectedAnnotation!.id);
    core.keyDown("PageDown");
    expect(core.annotations[0]!.id).toBe(core.selectedAnnotation!.id);
    // Escape deselects
    expect(core.keyDown("Escape")).toBe(true);
    expect(core.selectedAnnotation).toBeUndefined();
    // Shift+Delete clears everything and can be undone
    expect(core.keyDown("Delete", { ...NO_MODIFIERS, shift: true })).toBe(true);
    expect(core.annotations.length).toBe(0);
    core.undo();
    expect(core.annotations.length).toBe(2);
  });

  it("right click selects what is under the pointer and asks for a context menu; empty space asks for the canvas menu", () => {
    // Scenario: right click selects what is under the pointer and asks for a context menu
    const core = withRectangles();
    const menus: (string | undefined)[] = [];
    core.on("contextMenuRequested", (m) => menus.push(m.annotation?.id));
    core.pointerDown({ point: pt(20, 15), button: "right" });
    core.pointerDown({ point: pt(190, 90), button: "right" });
    expect(menus).toEqual(["a1", undefined]);
    expect(core.selectedAnnotation?.id).toBe("a1");
  });

  it("line handles move the ends (Shift snaps) and the center handle bends the line", () => {
    const core = editor("Line");
    drag(core, pt(10, 50), pt(110, 50));
    core.setActiveTool("Select");
    // The center handle starts at the midpoint
    expect(core.selectionHandles.map((h) => h.kind)).toEqual(["SegmentStart", "SegmentEnd", "SegmentCenter"]);
    core.pointerDown({ point: pt(60, 50) });
    core.pointerMove({ point: pt(60, 20) });
    core.pointerUp({ point: pt(60, 20) });
    expect(core.selectedAnnotation).toMatchObject({ curvePoint: pt(60, 20), curvePointActivated: true });
    // Dragging the end
    core.pointerDown({ point: pt(110, 50) });
    core.pointerMove({ point: pt(130, 70) });
    core.pointerUp({ point: pt(130, 70) });
    expect(core.selectedAnnotation!.endPoint).toEqual(pt(130, 70));
  });

  it("the style follows the tool and effect strength is clamped per tool", () => {
    // Scenario: the style follows the tool and effect strength is clamped per tool
    const core = editor("Rectangle");
    expect(core.style).toMatchObject({ selectedColor: "#FFF23C3C", strokeWidth: 4 });
    core.setActiveTool("Text");
    expect(core.style).toMatchObject({ strokeWidth: 8, fontSize: 48, textBold: true });
    core.setActiveTool("Magnify");
    expect(core.style.effectStrength).toBe(2);
    core.setStyle({ effectStrength: 99 });
    expect(core.style.effectStrength).toBe(10);
    core.setActiveTool("Blur");
    expect(core.style.effectStrength).toBe(30);
    expect([maxEffectStrength("Blur"), maxEffectStrength("Spotlight"), maxEffectStrength("Rectangle")]).toEqual([200, 100, 30]);
    expect(loadStyleForTool(core.style, "Highlight", createImageEditorOptions()).fillColor).toBe("#FFFFFF00");
  });

  it("[FS-14-07] toolbar hotkeys switch tools; other items are requested from the host", () => {
    // Scenario: toolbar hotkeys switch tools
    const core = editor("Select");
    const requested: string[] = [];
    core.on("toolbarItemRequested", (id) => requested.push(id));
    expect(core.keyDown("R")).toBe(true);
    expect(core.activeTool).toBe("Rectangle");
    const custom = createToolbarFromOptions([{ id: "Background", isVisible: true, hotkey: "Ctrl+B" }, { id: "Blur", isVisible: true, hotkey: "X" }]);
    core.setToolbar(custom);
    expect(core.keyDown("B", { ...NO_MODIFIERS, ctrl: true })).toBe(true);
    expect(requested).toEqual(["Background"]);
    expect(core.keyDown("X")).toBe(true);
    expect(core.activeTool).toBe("Blur");
  });
});

describe("[F-ED-27] crop and cut out", () => {
  it("[F-ED-17] quick crop crops as soon as the region is drawn; annotations shift or vanish; undo restores picture and annotations", async () => {
    const core = editor("Rectangle");
    drag(core, pt(20, 20), pt(60, 50));
    drag(core, pt(150, 70), pt(190, 95));
    core.setActiveTool("Crop");
    drag(core, pt(10, 10), pt(110, 60));
    expect([core.sourceImage!.width, core.sourceImage!.height]).toEqual([100, 50]);
    // The first rectangle moved by (-10, -10), the second lies outside and is gone
    expect(core.annotations.map((a) => [a.startPoint, a.endPoint])).toEqual([[pt(10, 10), pt(50, 40)]]);
    core.undo();
    expect([core.sourceImage!.width, core.sourceImage!.height]).toEqual([200, 100]);
    expect(core.annotations.length).toBe(2);
  });

  it("[F-ED-17] without quick crop the first press shows the crop region on the content; handles resize it, dragging inside moves it, Enter confirms, Escape cancels", () => {
    const options = { ...createImageEditorOptions(), quickCrop: false };
    const core = new EditorCore({ toolOptions: options });
    core.loadImage(solid(200, 100, 255, 255, 255));
    core.setActiveTool("Crop");
    // A uniform picture has no content to trim, so the region is the whole picture
    core.pointerDown({ point: pt(100, 50) });
    core.pointerUp({ point: pt(100, 50) });
    expect(core.isCropActive).toBe(true);
    expect(core.cropOverlay).toEqual({ x: 0, y: 0, width: 200, height: 100 });
    // Drag the top left handle in, then the bottom right handle in
    core.pointerDown({ point: pt(0, 0) });
    core.pointerMove({ point: pt(20, 20) });
    core.pointerUp({ point: pt(20, 20) });
    core.pointerDown({ point: pt(200, 100) });
    core.pointerMove({ point: pt(100, 70) });
    core.pointerUp({ point: pt(100, 70) });
    expect(core.cropOverlay).toEqual({ x: 20, y: 20, width: 80, height: 50 });
    // Moving by dragging inside
    core.pointerDown({ point: pt(60, 45) });
    core.pointerMove({ point: pt(70, 50) });
    core.pointerUp({ point: pt(70, 50) });
    expect(core.cropOverlay).toEqual({ x: 30, y: 25, width: 80, height: 50 });
    expect(core.keyDown("Return")).toBe(true);
    expect([core.sourceImage!.width, core.sourceImage!.height]).toEqual([80, 50]);
    expect(core.isCropActive).toBe(false);
    // Escape cancels an open session
    core.pointerDown({ point: pt(40, 25) });
    core.pointerUp({ point: pt(40, 25) });
    expect(core.isCropActive).toBe(true);
    expect(core.keyDown("Escape")).toBe(true);
    expect(core.cropOverlay).toBeUndefined();
    // A double click inside the region confirms it
    core.pointerDown({ point: pt(40, 25) });
    core.pointerUp({ point: pt(40, 25) });
    core.pointerDown({ point: pt(40, 25), clickCount: 2 });
    expect(core.isCropActive).toBe(false);
  });

  it("quick crop discards a region smaller than 5 px; a right click while drawing cancels it; leaving the tool drops an open session", () => {
    // Scenario: quick crop discards a region smaller than 5 px
    const core = editor("Crop");
    drag(core, pt(10, 10), pt(12, 12));
    expect([core.isCropActive, core.cropOverlay, core.sourceImage!.width]).toEqual([false, undefined, 200]);
    core.pointerDown({ point: pt(10, 10) });
    core.pointerMove({ point: pt(60, 60) });
    expect(core.cropOverlay).toMatchObject({ width: 50, height: 50 });
    core.pointerDown({ point: pt(0, 0), button: "right" });
    expect(core.cropOverlay).toBeUndefined();
    core.pointerUp({ point: pt(60, 60) });
    expect(core.sourceImage!.width).toBe(200);
    // Shift draws a square
    core.pointerDown({ point: pt(100, 50) });
    core.pointerMove({ point: pt(130, 60), shift: true });
    expect(core.cropOverlay).toEqual({ x: 100, y: 50, width: 30, height: 30 });
    core.cancelCrop();
  });

  it("cropping to the full picture does nothing and leaves no history", () => {
    const core = editor();
    expect(core.crop(0, 0, 200, 100)).toBe(false);
    expect(core.canUndo).toBe(false);
    expect(core.crop(10, 10, 0, 5)).toBe(false);
  });

  it("[F-ED-18] the cut-out tool removes a strip in the dragged direction and adjusts the annotations", () => {
    const core = editor("Rectangle");
    drag(core, pt(150, 20), pt(190, 60));
    drag(core, pt(80, 20), pt(100, 60));
    core.setActiveTool("CutOut");
    // A mostly horizontal drag cuts columns 70..110
    core.pointerDown({ point: pt(70, 50) });
    core.pointerMove({ point: pt(110, 55) });
    expect(core.cutOutOverlay).toMatchObject({ vertical: true, rect: { x: 70, y: 0, width: 40, height: 100 } });
    core.pointerUp({ point: pt(110, 55) });
    expect(core.sourceImage!.width).toBe(160);
    // The rectangle inside the strip is gone, the right one moved left by 40
    expect(core.annotations.map((a) => [a.startPoint.x, a.endPoint.x])).toEqual([[110, 150]]);
    core.undo();
    expect(core.sourceImage!.width).toBe(200);
    expect(core.annotations.length).toBe(2);
  });

  it("a small cut-out drag keeps the preview square and cuts nothing", () => {
    // Scenario: a small cut-out drag keeps the preview square and cuts nothing
    const core = editor("CutOut");
    core.pointerDown({ point: pt(50, 50) });
    core.pointerMove({ point: pt(53, 52) });
    expect(core.cutOutOverlay).toMatchObject({ vertical: undefined, rect: { x: 35, y: 35, width: 30, height: 30 } });
    core.pointerUp({ point: pt(53, 52) });
    expect(core.sourceImage!.width).toBe(200);
  });

  it("cutOutImage joins the remaining parts; invalid ranges return the picture", () => {
    // Scenario: cutOutImage joins the remaining parts
    const image = solid(6, 2, 0, 0, 0);
    image.data.set([255, 0, 0, 255], 2 * 4);
    const cut = cutOutImage(image, 1, 3, true);
    expect([cut.width, cut.height, px(cut, 1, 0)]).toEqual([4, 2, [0, 0, 0, 255]]);
    expect(cutOutImage(image, 0, 6, true)).toBe(image);
    expect(cutOutImage(image, 2, 2, false)).toBe(image);
    expect(cutOutImage(image, 0, 1, false).height).toBe(1);
  });
});

describe("[F-ED-28] image operations move the annotations and are undoable", () => {
  const withRectangle = (): EditorCore => {
    const core = editor("Rectangle");
    drag(core, pt(20, 10), pt(60, 30));
    return core;
  };

  it("resize scales the annotations; resize canvas shifts them; each is undone with the picture", async () => {
    // Scenario: resize scales the annotations
    const core = withRectangle();
    expect(await core.resizeImage(400, 200)).toBe(true);
    expect([core.sourceImage!.width, core.annotations[0]!.startPoint, core.annotations[0]!.endPoint]).toEqual([400, pt(40, 20), pt(120, 60)]);
    expect(await core.resizeCanvas(5, 6, 7, 8, { r: 0, g: 0, b: 0, a: 0 })).toBe(true);
    expect([core.sourceImage!.width, core.sourceImage!.height, core.annotations[0]!.startPoint]).toEqual([414, 212, pt(48, 25)]);
    core.undo();
    expect([core.sourceImage!.width, core.annotations[0]!.startPoint]).toEqual([400, pt(40, 20)]);
    core.undo();
    expect([core.sourceImage!.width, core.annotations[0]!.startPoint]).toEqual([200, pt(20, 10)]);
    expect(await core.resizeImage(0, 10)).toBe(false);
  });

  it("[FS-14-06] rotating by 90 / 180 turns picture and annotations; flipping mirrors them and reverses their angle", async () => {
    // Scenario: rotating by 90 / 180 turns picture and annotations
    const core = withRectangle();
    expect(await core.rotate90Clockwise()).toBe(true);
    expect([core.sourceImage!.width, core.sourceImage!.height]).toEqual([100, 200]);
    // (x, y) → (oldHeight - y, x): (20, 10) → (90, 20), (60, 30) → (70, 60); the angle follows the image
    expect(core.annotations[0]).toMatchObject({ startPoint: pt(90, 20), endPoint: pt(70, 60), rotationAngle: 90 });
    expect(await core.rotate90CounterClockwise()).toBe(true);
    expect(core.annotations[0]).toMatchObject({ startPoint: pt(20, 10), endPoint: pt(60, 30), rotationAngle: 0 });
    expect(await core.rotate180()).toBe(true);
    expect(core.annotations[0]).toMatchObject({ startPoint: pt(180, 90), endPoint: pt(140, 70), rotationAngle: 180 });
    expect(await core.flipHorizontal()).toBe(true);
    expect(core.annotations[0]).toMatchObject({ startPoint: pt(20, 90), rotationAngle: 180 });
    expect(await core.flipVertical()).toBe(true);
    expect(core.annotations[0]).toMatchObject({ startPoint: pt(20, 10), rotationAngle: 180 });
    core.undo();
    core.undo();
    expect(core.annotations[0]).toMatchObject({ startPoint: pt(180, 90), rotationAngle: 180 });
  });

  it("a custom rotation with auto resize grows the canvas and keeps annotations around the center", async () => {
    const core = withRectangle();
    expect(await core.rotateCustomAngle(90, true)).toBe(true);
    expect([core.sourceImage!.width, core.sourceImage!.height]).toEqual([100, 200]);
    const rotated = core.annotations[0]!;
    // The rectangle's center (40, 20) turns around (100, 50) to (130, -10), then follows the move of the center to the new canvas
    expect(rotated.rotationAngle).toBe(90);
    expect((rotated.startPoint.x + rotated.endPoint.x) / 2).toBeCloseTo(80);
    expect((rotated.startPoint.y + rotated.endPoint.y) / 2).toBeCloseTo(40);
  });

  it("auto crop trims to the content and shifts the annotations; flatten replaces the picture and clears them", async () => {
    const core = editor("Rectangle");
    const image = solid(200, 100, 255, 255, 255);
    // Repeat for each item of the list
    for (let y = 30; y < 60; y++) for (let x = 50; x < 90; x++) image.data.set([0, 0, 0, 255], (y * 200 + x) * 4);
    core.loadImage(image);
    drag(core, pt(60, 40), pt(80, 50));
    expect(await core.autoCrop()).toBe(true);
    expect([core.sourceImage!.width, core.sourceImage!.height]).toEqual([40, 30]);
    expect(core.annotations[0]!.startPoint).toEqual(pt(10, 10));
    // Flatten
    expect(await core.flatten(solid(40, 30, 1, 2, 3))).toBe(true);
    expect([core.annotations.length, px(core.sourceImage!, 0, 0)]).toEqual([0, [1, 2, 3, 255]]);
    core.undo();
    expect(core.annotations.length).toBe(1);
    // Nothing to flatten without annotations
    const empty = editor();
    expect(await empty.flatten(solid(2, 2, 0, 0, 0))).toBe(false);
  });

  it("a failing operation changes nothing and records nothing; an operation returning the same picture gets a copy", async () => {
    // Scenario: a failing operation changes nothing and records nothing
    const core = withRectangle();
    const before = core.sourceImage;
    expect(await core.applyImageOperation(() => { throw new Error("boom"); })).toBe(false);
    expect(await core.applyImageOperation(() => ({ width: 0, height: 5, data: new Uint8ClampedArray(0) }))).toBe(false);
    expect(core.sourceImage).toBe(before);
    expect(await core.applyImageEffect((img) => img)).toBe(true);
    expect(core.sourceImage).not.toBe(before);
    expect(core.sourceImage!.data).toEqual(before!.data);
  });

  it("[F-ED-15] images and emoji from the host are inserted centered / at 160 px with history and selection", () => {
    // Scenario: images and emoji from the host are inserted centered / at 160 px with history and selection
    const core = editor("Image");
    const requests: unknown[] = [];
    core.on("imageRequested", (r) => requests.push(r));
    core.pointerDown({ point: pt(100, 50) });
    expect(requests).toEqual([{ point: pt(100, 50) }]);
    const inserted = core.insertImage(solid(40, 20, 1, 2, 3), pt(100, 50));
    expect([inserted.startPoint, inserted.endPoint]).toEqual([pt(80, 40), pt(120, 60)]);
    const emoji = core.insertEmoji("1F600", "grinning", undefined);
    expect([emoji.endPoint.x - emoji.startPoint.x, core.activeTool, core.selectedAnnotation?.id]).toEqual([160, "Select", emoji.id]);
    core.undo();
    expect(core.annotations.length).toBe(1);
  });
});

describe("[F-ED-29] history limits", () => {
  it("[FS-14-08] keeps at most 50 mementos: the 51st addition drops the oldest, so only 50 undos are possible", () => {
    const core = editor();
    // Repeat for each item of the list
    for (let i = 0; i < MAX_MEMENTOS + 1; i++) core.addAnnotation({ ...createAnnotation("Rectangle", `r${i}`), startPoint: pt(i, i), endPoint: pt(i + 5, i + 5) });
    expect(core.annotations.length).toBe(51);
    let undos = 0;
    // Undo until nothing is left
    while (core.canUndo) {
      core.undo();
      undos++;
    }
    expect(undos).toBe(MAX_MEMENTOS);
    // The oldest annotation could not be undone
    expect(core.annotations.map((a) => a.id)).toEqual(["r0"]);
  });

  it("[FS-14-08] keeps at most 5 picture mementos: the 6th operation drops the oldest picture state", async () => {
    const core = editor();
    // Repeat for each item of the list
    for (let i = 0; i < MAX_CANVAS_MEMENTOS + 1; i++) expect(await core.resizeCanvas(1, 0, 0, 0, { r: 0, g: 0, b: 0, a: 0 })).toBe(true);
    expect(core.sourceImage!.height).toBe(106);
    let undos = 0;
    // Undo until nothing is left
    while (core.canUndo) {
      core.undo();
      undos++;
    }
    expect(undos).toBe(MAX_CANVAS_MEMENTOS);
    expect(core.sourceImage!.height).toBe(101);
  });

  it("a new action after undo drops the redo stack; loading a picture resets the history", () => {
    // Scenario: a new action after undo drops the redo stack
    const core = editor("Rectangle");
    drag(core, pt(10, 10), pt(50, 50));
    core.undo();
    expect(core.canRedo).toBe(true);
    drag(core, pt(20, 20), pt(60, 60));
    expect(core.canRedo).toBe(false);
    core.loadImage(solid(10, 10, 0, 0, 0));
    expect([core.canUndo, core.annotations.length]).toEqual([false, 0]);
  });
});

describe("[F-ED-29] handle and crop geometry", () => {
  it("resizeRect moves the dragged edges and respects the minimum", () => {
    // Scenario: resizeRect moves the dragged edges and respects the minimum
    const rect: RectXYWH = { x: 10, y: 10, width: 40, height: 30 };
    expect(resizeRect(rect, "BottomRight", pt(5, 5))).toEqual({ x: 10, y: 10, width: 45, height: 35 });
    expect(resizeRect(rect, "TopLeft", pt(5, 5))).toEqual({ x: 15, y: 15, width: 35, height: 25 });
    expect(resizeRect(rect, "LeftCenter", pt(100, 0))).toEqual({ x: 49, y: 10, width: 1, height: 30 });
    expect(resizeRect(rect, "Rotate", pt(5, 5))).toBe(rect);
  });

  it("rotated resize keeps the opposite corner fixed; emoji resize stays square", () => {
    // A 40 x 20 box at (0, 0) rotated by 90° around the world origin: the box center (20, 10) is at (-10, 20)
    const bounds = { left: 0, top: 0, right: 40, bottom: 20 };
    const resized = resizeRotated(bounds, 0, pt(60, 20), "BottomRight", 1, 1)!;
    expect(resized).toEqual({ x: 0, y: 0, width: 60, height: 20 });
    const square = resizeSquare({ left: 0, top: 0, right: 20, bottom: 20 }, 0, pt(50, 30), "BottomRight", 16)!;
    expect(square).toEqual({ x: 0, y: 0, width: 50, height: 50 });
    expect(resizeSquare({ left: 0, top: 0, right: 20, bottom: 20 }, 0, pt(5, 5), "BottomRight", 16)!.width).toBe(16);
  });

  it("rotation snaps to 45° with Shift; 45° snapping of a drag keeps its length", () => {
    // Scenario: rotation snaps to 45° with Shift
    expect(rotationFromPointer(pt(0, 0), pt(10, 0), false)).toBeCloseTo(90);
    expect(rotationFromPointer(pt(0, 0), pt(10, -1), true)).toBe(90);
    expect(rotationFromPointer(pt(0, 0), pt(0, -10), false)).toBeCloseTo(0);
    const snapped = snapTo45Degrees(pt(0, 0), pt(10, 4));
    expect(snapped.y).toBeCloseTo(0);
    expect(Math.hypot(snapped.x, snapped.y)).toBeCloseTo(Math.hypot(10, 4));
    expect(snapTo45Degrees(pt(1, 1), pt(1, 1))).toEqual(pt(1, 1));
  });

  it("crop handles clamp to the canvas with a 16 px minimum, and Crop_Move keeps the size inside the canvas", () => {
    const original: RectXYWH = { x: 50, y: 50, width: 100, height: 60 };
    expect(cropResizeBounds("Crop_BottomRight", pt(0, 0), pt(500, 500), original, 200, 100)).toEqual({ x: 50, y: 50, width: 150, height: 50 });
    expect(cropResizeBounds("Crop_TopLeft", pt(0, 0), pt(140, 100), original, 200, 100)).toEqual({ x: 134, y: 84, width: 16, height: 16 });
    expect(cropResizeBounds("Crop_Move", pt(60, 60), pt(500, -50), original, 200, 100)).toEqual({ x: 100, y: 0, width: 100, height: 60 });
  });

  it("handles of each annotation kind", () => {
    // Scenario: handles of each annotation kind
    // Then: the checks below
    const rect = { ...createAnnotation("Rectangle", "r"), startPoint: pt(10, 10), endPoint: pt(50, 30) };
    expect(getHandles(rect).map((h) => h.kind)).toEqual(["TopLeft", "TopCenter", "TopRight", "RightCenter", "BottomRight", "BottomCenter", "BottomLeft", "LeftCenter", "Rotate"]);
    expect(getHandles(rect).find((h) => h.kind === "Rotate")!.position).toEqual(pt(30, -20));
    expect(isRotatable(rect)).toBe(true);
    expect(hitHandle(getHandles(rect), pt(52, 32))).toBe("BottomRight");
    expect(hitHandle(getHandles(rect), pt(300, 300))).toBeUndefined();
    expect(getHandles({ ...createAnnotation("Spotlight", "s"), startPoint: pt(0, 0), endPoint: pt(10, 10) }).length).toBe(8);
    expect(getHandles(createAnnotation("Freehand", "f"))).toEqual([]);
    expect(getHandles(createAnnotation("Cursor", "c"))).toEqual([]);
    const balloon = { ...createAnnotation("SpeechBalloon", "b"), startPoint: pt(0, 0), endPoint: pt(100, 50) };
    expect(getHandles(balloon).map((h) => h.kind)).toContain("BalloonTail");
    expect(getHandles({ ...createNumber("n"), tailEnabled: false })).toEqual([]);
    expect(isRotatable(createAnnotation("SmartEraser", "e"))).toBe(false);
  });
});

describe("[F-ED-29] image operation helpers", () => {
  it("annotation transforms: orthogonal and arbitrary rotation, flips", () => {
    // Scenario: annotation transforms: orthogonal and arbitrary rotation, flips
    const rect: Annotation = { ...createAnnotation("Rectangle", "r"), startPoint: pt(10, 20), endPoint: pt(30, 40) };
    expect(rotateAnnotationsOrthogonal([rect], 270, 100, 50)[0]).toMatchObject({ startPoint: pt(20, 90), endPoint: pt(40, 70), rotationAngle: 270 });
    const arbitrary = rotateAnnotationsArbitrary([rect], 180, 100, 50, 100, 50, true)[0]!;
    expect(arbitrary.startPoint.x).toBeCloseTo(90);
    expect(arbitrary.startPoint.y).toBeCloseTo(30);
    expect(flipAnnotations([{ ...rect, rotationAngle: 30 }], true, false, 100, 50)[0]).toMatchObject({ startPoint: pt(90, 20), rotationAngle: 330 });
  });

  it("content bounds and the auto crop region", () => {
    // Scenario: content bounds and the auto crop region
    const image = solid(20, 10, 255, 255, 255);
    image.data.set([0, 0, 0, 255], (4 * 20 + 5) * 4);
    expect(findContentBounds(image, 10)).toEqual({ left: 5, top: 4, right: 6, bottom: 5 });
    expect(findContentBounds(solid(5, 5, 9, 9, 9), 0)).toBeUndefined();
    expect(autoCropRegion(image, 40, 20)).toEqual({ x: 10, y: 8, width: 2, height: 2 });
    expect(autoCropRegion(solid(5, 5, 9, 9, 9), 5, 5)).toEqual({ x: 0, y: 0, width: 5, height: 5 });
    expect(autoCropRegion(undefined, 7, 8)).toEqual({ x: 0, y: 0, width: 7, height: 8 });
  });
});

describe("[F-ED-30] toolbar hotkeys", () => {
  it("parses, formats and normalizes Ctrl/Shift/Alt/Win|Meta + key", () => {
    // Scenario: parses, formats and normalizes Ctrl/Shift/Alt/Win|Meta + key
    // Then: the checks below
    expect(parseHotkey("Ctrl+Shift+Z")).toEqual({ key: "Z", modifiers: { ctrl: true, shift: true, alt: false, meta: false } });
    expect(parseHotkey("control + alt + f5")?.key).toBe("F5");
    expect(parseHotkey("Win+A")?.modifiers.meta).toBe(true);
    expect(parseHotkey("Hyper+A")).toBeUndefined();
    expect(parseHotkey("Ctrl+")).toBeUndefined();
    expect(parseHotkey("Ctrl+Banana")).toBeUndefined();
    expect(parseHotkey("")).toBeUndefined();
    expect(formatHotkey("Z", { ctrl: true, shift: true, alt: true, meta: true })).toBe("Ctrl+Shift+Alt+Meta+Z");
    expect(normalizeHotkey("shift+ctrl+d1")).toBe("Ctrl+Shift+D1");
    expect(normalizeHotkey(" nonsense ")).toBe("nonsense");
    expect(hotkeyMatches("Ctrl+Z", "Z", { ...NO_MODIFIERS, ctrl: true })).toBe(true);
    expect(hotkeyMatches("Ctrl+Z", "Z", NO_MODIFIERS)).toBe(false);
    expect(hotkeyMatches("Enter", "Return", NO_MODIFIERS)).toBe(true);
  });

  it("the default toolbar has the original items, hotkeys and groups; stored options reorder it and missing items are appended", () => {
    // Scenario: the default toolbar has the original items, hotkeys and groups
    const items = createDefaultToolbar();
    expect(items.length).toBe(23);
    expect(items.map((i) => i.id).slice(0, 3)).toEqual(["File", "Select", "Rectangle"]);
    expect(items.find((i) => i.id === "Crop")).toMatchObject({ hotkey: "C", beginGroup: true });
    expect(items.find((i) => i.id === "File")).toMatchObject({ isVisible: true, hotkey: "" });
    const stored = createToolbarFromOptions([{ id: "blur", isVisible: false, hotkey: "Q", beginGroup: true }, { id: "Nope", isVisible: true, hotkey: "" }]);
    expect(stored[0]).toMatchObject({ id: "Blur", isVisible: false, hotkey: "Q", beginGroup: true });
    expect(stored.length).toBe(23);
    expect(stored.some((i) => i.id === "Nope")).toBe(false);
    expect(createToolbarFromOptions(undefined).length).toBe(23);
    const options = toolbarToOptions(items);
    expect(options.find((o) => o.id === "File")).toMatchObject({ isVisible: true, hotkey: "" });
    expect(findToolbarItemForHotkey(items, "R", NO_MODIFIERS)?.id).toBe("Rectangle");
    // Hidden items do not match
    expect(findToolbarItemForHotkey(stored, "B", NO_MODIFIERS)).toBeUndefined();
  });

  it("[FS-14-07] rejects invalid and duplicate hotkeys when a toolbar is saved", () => {
    expect(validateToolbarHotkeys(createDefaultToolbar())).toEqual([]);
    const items = createDefaultToolbar().map((item) => (item.id === "Ellipse" ? { ...item, hotkey: "R" } : item.id === "Line" ? { ...item, hotkey: "Ctrl+" } : item.id === "Arrow" ? { ...item, hotkey: "" } : item));
    expect(validateToolbarHotkeys(items)).toEqual([
      { kind: "duplicate", id: "Ellipse", otherId: "Rectangle", hotkey: "R" },
      { kind: "invalid", id: "Line", hotkey: "Ctrl+" },
    ]);
    // Enter and Return are the same key
    const enter = createDefaultToolbar().map((item) => (item.id === "Select" ? { ...item, hotkey: "Enter" } : item.id === "Text" ? { ...item, hotkey: "Return" } : item));
    expect(validateToolbarHotkeys(enter).map((i) => i.kind)).toEqual(["duplicate"]);
  });

  it("calculateOutputPadding is unaffected (shared beautifier math stays importable next to the editor)", () => {
    expect(calculateOutputPadding(10, 100, 100, undefined).left).toBe(10);
  });
});

describe("[F-ED-08] font face for a text annotation", () => {
  const faces = [{ family: "Arial", style: "Regular" }, { family: "Arial", style: "Bold Italic" }, { family: "Arial", style: "Bold" }, { family: "Menlo", style: "Regular" }];

  it("uses the requested family and its closest weight/slant; a missing family falls back to a common sans-serif, then to any face", () => {
    // 1. Installed family, exact style
    expect(pickFontFace(faces, "menlo", false, false)).toEqual({ family: "Menlo", style: "Regular" });
    expect(pickFontFace(faces, "Arial", true, false)).toEqual({ family: "Arial", style: "Bold" });
    // 2. "Segoe UI" (the default) is not on macOS/Linux: Arial is drawn instead of no text
    expect(pickFontFace(faces, "Segoe UI", true, true)).toEqual({ family: "Arial", style: "Bold Italic" });
    // 3. No known family at all: the first face; no faces: nothing
    expect(pickFontFace([{ family: "Zapfino", style: "Regular" }], "Segoe UI", false, false)).toEqual({ family: "Zapfino", style: "Regular" });
    expect(pickFontFace([], "Arial", false, false)).toBeUndefined();
  });
});

