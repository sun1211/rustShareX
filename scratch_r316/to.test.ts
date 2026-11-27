import { describe, expect, it } from "vitest";
import {
  EditorCore, INITIAL_EDITOR_STYLE, applyStyleToAnnotation, createImageEditorOptions, loadStyleForTool, optionToolFor, optionsForTool, saveStyleForTool, strengthRange,
  type EditorStyle, type EditorTool, type ImageEditorOptions, type RgbaImage,
} from "../../src/index.js";

const picture = (): RgbaImage => ({ width: 200, height: 200, data: new Uint8ClampedArray(200 * 200 * 4).fill(255) });

describe("[F-ED-05..24][S-ED-01] tool options bar content", () => {
  it("each tool shows exactly the options of the design", () => {
    expect(optionsForTool("Rectangle")).toEqual(["borderColor", "fillColor", "thickness", "borderStyle", "cornerRadius", "shadow"]);
    expect(optionsForTool("Arrow")).toContain("arrowStyle");
    expect(optionsForTool("Cursor")).toEqual(["cursorType"]);
    // Text: text colour, outline, then background (rebuild addition), left to right
    expect(optionsForTool("Text").slice(0, 3)).toEqual(["textColor", "borderColor", "fillColor"]);
    expect(optionsForTool("Step")).toEqual(expect.arrayContaining(["stepType", "startNumber", "tail", "fontSize", "bold"]));
    // Tools without options
    expect(["Select", "Crop", "CutOut", "Image", "Emoji", "SmartEraser"].map((tool) => optionsForTool(tool as EditorTool))).toEqual([[], [], [], [], [], []]);
  });

  it("the strength slider belongs to blur, pixelate, magnify and spotlight; the ellipse switch to magnify and spotlight only", () => {
    const withOption = (id: string) => (["Blur", "Pixelate", "Magnify", "Spotlight", "Highlight", "Rectangle"] as EditorTool[]).filter((tool) => optionsForTool(tool).includes(id as never));
    expect([withOption("strength"), withOption("ellipse"), withOption("blurAmount")]).toEqual([["Blur", "Pixelate", "Magnify", "Spotlight"], ["Magnify", "Spotlight"], ["Spotlight"]]);
    expect([strengthRange("Blur"), strengthRange("Magnify"), strengthRange("Spotlight")]).toEqual([{ min: 1, max: 200 }, { min: 1, max: 10 }, { min: 1, max: 100 }]);
  });

  it("with the Select tool the selected annotation's tool decides", () => {
    // Scenario: Ellipse annotation selected with the Select tool
    const core = new EditorCore();
    core.loadImage(picture());
    core.setActiveTool("Ellipse");
    core.pointerDown({ point: { x: 10, y: 10 }, button: "left" });
    core.pointerMove({ point: { x: 80, y: 80 } });
    core.pointerUp({ point: { x: 80, y: 80 }, button: "left" });
    core.setActiveTool("Select");
    core.select(core.annotations[0]?.id);
    expect([optionToolFor("Select", core.selectedAnnotation), optionToolFor("Select", undefined), optionToolFor("Rectangle", core.selectedAnnotation)]).toEqual(["Ellipse", "Select", "Rectangle"]);
  });
});

/** (tool, style patch, option key, expected) — one row per persisted tool-style key of ImageEditorOptions. */
const KEYS: readonly (readonly [EditorTool, Partial<EditorStyle>, keyof ImageEditorOptions, unknown])[] = [
  ["Rectangle", { selectedColor: "#112233" }, "borderColorHex", "#112233"], ["Rectangle", { fillColor: "#80445566" }, "fillColorHex", "#80445566"], ["Rectangle", { strokeWidth: 9 }, "thickness", 9],
  ["Rectangle", { cornerRadius: 12 }, "cornerRadius", 12], ["Rectangle", { shadowEnabled: true }, "shadow", true], ["Rectangle", { borderStyle: "Dash" }, "borderStyle", "Dash"],
  ["Arrow", { arrowStyle: "Modern" }, "arrowStyle", "Modern"], ["Cursor", { cursorType: "Hand" }, "cursorType", "Hand"],
  ["Text", { selectedColor: "#010203" }, "textBorderColorHex", "#010203"], ["Text", { textColor: "#FF0A0B0C" }, "textTextColorHex", "#FF0A0B0C"], ["Text", { strokeWidth: 3 }, "textThickness", 3],
  ["Text", { fontSize: 72 }, "textFontSize", 72], ["Text", { fontFamily: "Arial" }, "textFontFamily", "Arial"], ["Text", { textHorizontalAlignment: "Left" }, "textHorizontalAlignment", "Left"],
  ["Text", { textBold: false }, "textBold", false], ["Text", { textItalic: true }, "textItalic", true], ["Text", { textUnderline: true }, "textUnderline", true],
  ["SpeechBalloon", { selectedColor: "#0A0A0A" }, "speechBalloonBorderColorHex", "#0A0A0A"], ["SpeechBalloon", { fillColor: "#FFEEDD" }, "speechBalloonFillColorHex", "#FFEEDD"],
  ["SpeechBalloon", { textColor: "#FF111111" }, "speechBalloonTextColorHex", "#FF111111"], ["SpeechBalloon", { strokeWidth: 6 }, "speechBalloonThickness", 6], ["SpeechBalloon", { fontSize: 24 }, "speechBalloonFontSize", 24],
  ["SpeechBalloon", { fontFamily: "Verdana" }, "speechBalloonFontFamily", "Verdana"], ["SpeechBalloon", { textHorizontalAlignment: "Right" }, "speechBalloonTextHorizontalAlignment", "Right"],
  ["SpeechBalloon", { textBold: false }, "speechBalloonTextBold", false], ["SpeechBalloon", { textItalic: true }, "speechBalloonTextItalic", true], ["SpeechBalloon", { textUnderline: true }, "speechBalloonTextUnderline", true], ["SpeechBalloon", { tail: false }, "speechBalloonTail", false],
  ["Step", { selectedColor: "#222222" }, "stepBorderColorHex", "#222222"], ["Step", { fillColor: "#333333" }, "stepFillColorHex", "#333333"], ["Step", { textColor: "#FF444444" }, "stepTextColorHex", "#FF444444"],
  ["Step", { strokeWidth: 5 }, "stepThickness", 5], ["Step", { fontSize: 20 }, "stepFontSize", 20], ["Step", { textBold: false }, "stepTextBold", false], ["Step", { stepType: "UppercaseRoman" }, "stepType", "UppercaseRoman"],
  ["Step", { tail: false }, "stepTail", false], ["Highlight", { fillColor: "#AAFFFF00" }, "highlightFillColorHex", "#AAFFFF00"],
  ["Blur", { effectStrength: 77 }, "blurStrength", 77], ["Pixelate", { effectStrength: 44 }, "pixelateStrength", 44], ["Magnify", { effectStrength: 5 }, "magnifierStrength", 5], ["Magnify", { effectEllipse: true }, "magnifierEllipse", true],
  ["Spotlight", { effectStrength: 66 }, "spotlightStrength", 66], ["Spotlight", { spotlightBlur: 9 }, "spotlightBlur", 9], ["Spotlight", { effectEllipse: true }, "spotlightEllipse", true],
];

describe("[F-ED-05..24] persisted tool options (one row per key)", () => {
  it("every style change is saved into its key and loads back when the tool is selected again", () => {
    // Scenario: for each key, save the patched style, check the key, then load it into a fresh style
    for (const [tool, patch, key, expected] of KEYS) {
      const style = { ...loadStyleForTool(INITIAL_EDITOR_STYLE, tool, createImageEditorOptions()), ...patch };
      const saved = saveStyleForTool(createImageEditorOptions(), tool, style);
      expect(saved[key], `${tool}.${String(key)}`).toEqual(expected);
      // Loading the saved options restores the patched value
      const loaded = loadStyleForTool(INITIAL_EDITOR_STYLE, tool, saved);
      expect(Object.entries(patch).every(([field, value]) => loaded[field as keyof EditorStyle] === value), `${tool} round trip of ${String(key)}`).toBe(true);
    }
  });

  it("covers all 34 distinct tool-style keys of the design", () => {
    expect(new Set(KEYS.map(([, , key]) => key)).size).toBeGreaterThanOrEqual(34);
  });
});

describe("[F-ED-05..24] changing the style in the editor", () => {
  it("updates the selected annotation without a history entry, saves the options and tells the host", () => {
    // Scenario: one row per key
    // save, check, load back
    const core = new EditorCore();
    core.loadImage(picture());
    const saved: ImageEditorOptions[] = [];
    core.on("toolOptionsChanged", (options) => saved.push(options));
    core.setActiveTool("Rectangle");
    core.pointerDown({ point: { x: 10, y: 10 }, button: "left" });
    core.pointerMove({ point: { x: 90, y: 90 } });
    core.pointerUp({ point: { x: 90, y: 90 }, button: "left" });
    core.setActiveTool("Select");
    core.select(core.annotations[0]?.id);
    const historyBefore = core.canUndo;
    core.changeStyle({ selectedColor: "#00FF00", strokeWidth: 10, borderStyle: "Dash" });
    const rect = core.annotations[0] as unknown as { strokeColor: string; strokeWidth: number; borderStyle: string };
    expect([rect.strokeColor, rect.strokeWidth, rect.borderStyle, historyBefore, saved.at(-1)?.borderColorHex, saved.at(-1)?.thickness]).toEqual(["#00FF00", 10, "Dash", true, "#00FF00", 10]);
    // Undo removes the rectangle (the style edit made no entry of its own)
    core.undo();
    expect(core.annotations).toHaveLength(0);
  });

  it("with a drawing tool and no selection only the style and the saved options change", () => {
    // Scenario: the style edit makes no history entry
    const core = new EditorCore();
    core.loadImage(picture());
    const saved: ImageEditorOptions[] = [];
    core.on("toolOptionsChanged", (options) => saved.push(options));
    core.setActiveTool("Blur");
    core.changeStyle({ effectStrength: 120 });
    expect([core.style.effectStrength, saved.at(-1)?.blurStrength]).toEqual([120, 120]);
  });
});

describe("[F-ED-05..24] applying a style to annotation types", () => {
  const base = { id: "a", strokeColor: "#000000", strokeWidth: 1, fillColor: "#00000000", shadowEnabled: false, shadowColor: "#80000000", shadowBlurRadius: 4, shadowOpacity: 1, shadowOffsetX: 3, shadowOffsetY: 3, startPoint: { x: 0, y: 0 }, endPoint: { x: 10, y: 10 }, zIndex: 0, rotationAngle: 0 };
  it("text-like annotations take font values, highlights take the colour as fill, spotlights take strength as darkness", () => {
    const text = applyStyleToAnnotation({ ...base, type: "Text", text: "x", textColor: "#FF000000", fontSize: 10, fontFamily: "A", isBold: true, isItalic: false, horizontalAlignment: "Center" } as never, { fontSize: 48, textBold: false, textColor: "#FFFF0000" }) as unknown as Record<string, unknown>;
    expect([text["fontSize"], text["isBold"], text["textColor"]]).toEqual([48, false, "#FFFF0000"]);
    const highlight = applyStyleToAnnotation({ ...base, type: "Highlight", amount: 1, isFreehand: false, isEllipse: false } as never, { selectedColor: "#123456", fillColor: "#80FFFF00" }) as unknown as Record<string, unknown>;
    expect([highlight["strokeColor"], highlight["fillColor"]]).toEqual(["#000000", "#80FFFF00"]);
    const spot = applyStyleToAnnotation({ ...base, type: "Spotlight", darkenOpacity: 10, blurAmount: 0, isEllipse: false, canvasSize: { width: 1, height: 1 } } as never, { effectStrength: 50, spotlightBlur: 4, effectEllipse: true }) as unknown as Record<string, unknown>;
    expect([spot["darkenOpacity"], spot["blurAmount"], spot["isEllipse"]]).toEqual([127, 4, true]);
    // Values that do not apply to the type are ignored
    const arrow = applyStyleToAnnotation({ ...base, type: "Arrow", style: "Classic", curvePoint: { x: 0, y: 0 }, curvePointActivated: false } as never, { cornerRadius: 9, fontSize: 99, arrowStyle: "Double" }) as unknown as Record<string, unknown>;
    expect([arrow["cornerRadius"], arrow["fontSize"], arrow["style"]]).toEqual([undefined, undefined, "Double"]);
  });

  it("underline (rebuild addition) goes to Text and Speech balloon only", () => {
    // Scenario: the Underline toggle with a text, then with a step number selected
    const text = applyStyleToAnnotation({ ...base, type: "Text", text: "x", textColor: "#FF000000", fontSize: 10, fontFamily: "A", isBold: true, isItalic: false, isUnderline: false, horizontalAlignment: "Center" } as never, { textUnderline: true }) as unknown as Record<string, unknown>;
    const step = applyStyleToAnnotation({ ...base, type: "Number", number: 1, stepType: "Numeric", fontSize: 10, textColor: "#FF000000", isBold: true } as never, { textUnderline: true }) as unknown as Record<string, unknown>;
    expect([text["isUnderline"], step["isUnderline"]]).toEqual([true, undefined]);
  });
});

describe("[F-ED-05..24] shadow popup", () => {
  it("changes the shadow options of new annotations and of the selection, and saves them", () => {
    // Scenario: draw a rectangle, then edit the shadow colour, blur and offset
    const core = new EditorCore();
    core.loadImage(picture());
    const saved: ImageEditorOptions[] = [];
    core.on("toolOptionsChanged", (options) => saved.push(options));
    core.setActiveTool("Rectangle");
    core.pointerDown({ point: { x: 10, y: 10 }, button: "left" });
    core.pointerMove({ point: { x: 90, y: 90 } });
    core.pointerUp({ point: { x: 90, y: 90 }, button: "left" });
    core.setActiveTool("Select");
    core.select(core.annotations[0]?.id);
    core.changeShadow({ color: "#80112233", blurRadius: 20, opacity: 0.5, offsetX: -5, offsetY: 7 });
    const rect = core.annotations[0] as unknown as Record<string, unknown>;
    expect([rect["shadowColor"], rect["shadowBlurRadius"], rect["shadowOpacity"], rect["shadowOffsetX"], rect["shadowOffsetY"]]).toEqual(["#80112233", 20, 0.5, -5, 7]);
    expect([saved.at(-1)?.shadowColorHex, saved.at(-1)?.shadowBlurRadius, saved.at(-1)?.shadowOpacity, saved.at(-1)?.shadowOffsetX, saved.at(-1)?.shadowOffsetY]).toEqual(["#80112233", 20, 0.5, -5, 7]);
    // The toolbar items are exposed for the host to draw
    expect(core.toolbarItems.map((i) => i.id).slice(0, 3)).toEqual(["File", "Select", "Rectangle"]);
  });
});

describe("[F-ED-25] cancelling a gesture", () => {
  it("a stroke in progress is dropped without an annotation; nothing in progress does nothing", () => {
    // Scenario: press and move with the rectangle tool, then cancel (a second finger arrived)
    const core = new EditorCore();
    core.loadImage(picture());
    core.cancelInteraction();
    core.setActiveTool("Rectangle");
    core.pointerDown({ point: { x: 10, y: 10 }, button: "left" });
    core.pointerMove({ point: { x: 90, y: 90 } });
    expect(core.isInteracting).toBe(true);
    core.cancelInteraction();
    core.pointerUp({ point: { x: 90, y: 90 }, button: "left" });
    expect([core.isInteracting, core.annotations.length, core.drawingAnnotation]).toEqual([false, 0, undefined]);
  });
});

describe("[F-BEA-01][S-ED-01] Background panel options", () => {
  it("changes save the matching ImageEditorOptions keys; the ratio stays in the editor", () => {
    // Scenario: edit every field, check the keys and the beautify options
    const core = new EditorCore();
    const saved: ImageEditorOptions[] = [];
    core.on("toolOptionsChanged", (options) => saved.push(options));
    core.changeBackground({ margin: 10, padding: 20, smartPadding: false, roundedCorner: 5, shadowRadius: 7, type: "Gradient", gradientColor1Hex: "#FF112233", gradientColor2Hex: "#FF445566", colorHex: "#FF778899", imagePath: "/bg.png", outputRatio: "16:9" });
    const o = saved.at(-1)!;
    expect([o.backgroundMargin, o.backgroundPadding, o.backgroundSmartPadding, o.backgroundRoundedCorner, o.backgroundShadowRadius, o.backgroundType, o.backgroundGradientColor1Hex, o.backgroundGradientColor2Hex, o.backgroundColorHex, o.backgroundImagePath]).toEqual([10, 20, false, 5, 7, "Gradient", "#FF112233", "#FF445566", "#FF778899", "/bg.png"]);
    expect([core.backgroundRatio, core.beautifyOptions.outputRatio, core.beautifyOptions.type, core.beautifyOptions.margin]).toEqual(["16:9", "16:9", "Gradient", 10]);
    // The ratio alone does not touch the saved options
    const before = saved.length;
    core.changeBackground({ outputRatio: "1:1" });
    expect([saved.length, saved.at(-1)?.backgroundMargin]).toEqual([before + 1, 10]);
  });
});

describe("[F-ED-13] text background colour (rebuild addition)", () => {
  it("is saved as TextFillColorHex, loads back, defaults to transparent and reaches a selected text", () => {
    const options = createImageEditorOptions();
    // 1. Default: transparent, so a new text has no background
    expect([options.textFillColorHex, loadStyleForTool(INITIAL_EDITOR_STYLE, "Text", options).fillColor]).toEqual(["#00000000", "#00000000"]);
    // 2. A chosen background round-trips through the settings
    const saved = saveStyleForTool(options, "Text", { ...loadStyleForTool(INITIAL_EDITOR_STYLE, "Text", options), fillColor: "#FF112233" });
    expect([saved.textFillColorHex, saved.fillColorHex]).toEqual(["#FF112233", options.fillColorHex]);
    expect(loadStyleForTool(INITIAL_EDITOR_STYLE, "Text", saved).fillColor).toBe("#FF112233");
  });
});

describe("[F-ED-05] subtler default shadow", () => {
  /** Draws one shadowed rectangle with the given saved shadow values and returns its shadow numbers. */
  const shadowOf = (values: Partial<ImageEditorOptions>): number[] => {
    // Scenario: shadow on, saved options carry the given values
    const core = new EditorCore({ toolOptions: { ...createImageEditorOptions(), shadow: true, ...values } });
    core.loadImage(picture());
    core.setActiveTool("Rectangle");
    core.pointerDown({ point: { x: 10, y: 10 }, button: "left" });
    core.pointerMove({ point: { x: 90, y: 90 } });
    core.pointerUp({ point: { x: 90, y: 90 }, button: "left" });
    const rect = core.annotations[0] as unknown as Record<string, number>;
    return [rect["shadowBlurRadius"], rect["shadowOpacity"], rect["shadowOffsetX"], rect["shadowOffsetY"]] as number[];
  };

  it("new settings start subtler, settings still holding the original values are moved over, tuned values are kept", () => {
    // 1. Defaults
    expect(shadowOf({})).toEqual([2, 0.6, 1, 1]);
    // 2. A file saved with the original's untouched values (4 / 1 / 3 / 3) takes the subtler look
    expect(shadowOf({ shadowBlurRadius: 4, shadowOpacity: 1, shadowOffsetX: 3, shadowOffsetY: 3 })).toEqual([2, 0.6, 1, 1]);
    // 3. Any value the user changed is respected
    expect(shadowOf({ shadowBlurRadius: 8, shadowOpacity: 1, shadowOffsetX: 3, shadowOffsetY: 3 })).toEqual([8, 1, 3, 3]);
  });
});
