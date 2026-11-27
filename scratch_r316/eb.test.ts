import { describe, expect, it } from "vitest";
import {
  EditorCore, MAX_RECENT_EFFECTS, OPERATION_EFFECTS, QUICK_EFFECT_IDS, buildEffectBrowser, createImageEditorOptions, effectCatalog, editorEffectsOf, pushRecent, removeRecent, searchableEffectCount, toggleFavorite,
  type ImageEditorOptions, type RgbaImage,
} from "../../src/index.js";

const picture = (): RgbaImage => ({ width: 8, height: 8, data: new Uint8ClampedArray(8 * 8 * 4).fill(200) });

describe("[F-ED-27][S-ED-07] effect browser data", () => {
  it("[FS-14-12] lists recent and favourites first, then the categories; legacy effects never appear", () => {
    // A grey 8×8 picture
    const groups = buildEffectBrowser(effectCatalog, ["sepia", "unknown_effect"], ["invert"], "");
    expect(groups.map((g) => g.id)).toEqual(["recent", "favorites", "adjustments", "manipulations", "drawings", "filters"]);
    expect([groups[0]?.effects.map((e) => e.id), groups[1]?.effects.map((e) => e.id)]).toEqual([["sepia"], ["invert"]]);
    const all = groups.flatMap((g) => g.effects);
    expect(all.some((e) => e.id.startsWith("legacy."))).toBe(false);
    expect(searchableEffectCount(effectCatalog)).toBe(editorEffectsOf(effectCatalog).length);
  });

  it("[FS-14-12] a search keeps the matching effects (name or description), hides empty groups and is case-insensitive", () => {
    const groups = buildEffectBrowser(effectCatalog, ["sepia"], [], "SEPIA");
    expect(groups.map((g) => g.id)).toContain("recent");
    expect(groups.flatMap((g) => g.effects).every((e) => (e.name + e.description).toLowerCase().includes("sepia"))).toBe(true);
    expect(buildEffectBrowser(effectCatalog, [], [], "zzzz no effect has this")).toEqual([]);
  });

  it("[FS-14-12] recent keeps ten, newest first, without duplicates; remove and favourites toggle", () => {
    let recent: readonly string[] = [];
    // Eleven applications of different effects, then the first one again
    for (let i = 0; i < 11; i++) recent = pushRecent(recent, `e${i}`);
    expect([recent.length, recent[0], recent.includes("e0")]).toEqual([MAX_RECENT_EFFECTS, "e10", false]);
    expect(pushRecent(recent, "E5")).toHaveLength(MAX_RECENT_EFFECTS);
    expect(pushRecent(recent, "E5")[0]).toBe("E5");
    expect(removeRecent(["a", "B"], "b")).toEqual(["a"]);
    expect([toggleFavorite(["a"], "b"), toggleFavorite(["a", "b"], "A")]).toEqual([["a", "b"], ["b"]]);
  });

  it("quick effects and operation effects exist in the catalog", () => {
    expect(QUICK_EFFECT_IDS.filter((id) => effectCatalog.get(id) === undefined)).toEqual([]);
    expect(Object.keys(OPERATION_EFFECTS).filter((id) => effectCatalog.get(id) === undefined)).toEqual([]);
  });
});

describe("[F-ED-27] effects on the editor", () => {
  it("apply is one undoable step; preview changes nothing; the lists are saved as options", async () => {
    // Scenario: invert a grey picture, preview, undo
    // then the lists are saved as options
    // Scenario: invert a grey picture, preview, undo, change the lists
    const core = new EditorCore();
    core.loadImage(picture());
    const saved: ImageEditorOptions[] = [];
    core.on("toolOptionsChanged", (options) => saved.push(options));
    const preview = await core.previewEffectById("invert", {});
    expect([preview?.data[0], core.sourceImage?.data[0], core.canUndo]).toEqual([55, 200, false]);
    expect(await core.applyEffectById("invert", {})).toBe(true);
    expect([core.sourceImage?.data[0], core.canUndo]).toEqual([55, true]);
    core.undo();
    expect(core.sourceImage?.data[0]).toBe(200);
    core.changeEffectLists({ recent: ["invert"], favorites: ["sepia", "invert"] });
    expect([saved.at(-1)?.recentEffects, saved.at(-1)?.favoriteEffects]).toEqual([["invert"], ["sepia", "invert"]]);
    expect(createImageEditorOptions().favoriteEffects).toContain("resize_image");
    expect(await new EditorCore().previewEffectById("invert", {})).toBeUndefined();
  });
});
