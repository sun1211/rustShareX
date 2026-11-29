// Oracle exporter, part 7 (R0-09 / C-31): settings codec round-trips over damaged input, migrations, version rules.
// Run: ORACLE_OUT=<dir> npx vitest run test/oracle-export-settings.test.ts
import { createHash } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, it } from "vitest";
import { SETTINGS_SCHEMAS } from "../src/domain/models/generated/settings.js";
import type { ApplicationConfig, HotkeysConfig } from "../src/domain/models/index.js";
import type { ClassSchema, TypeSpec } from "../src/domain/models/schema.js";
import { compareVersions, isUpgrade, isUpgradeFrom } from "../src/features/settings/versions.js";
import { migrateApplicationConfig, migrateHotkeysConfig, type MigrationContext } from "../src/features/settings/migrations.js";
import { encodeSettingsClass, parseSettingsText, stringifySettings } from "../src/features/settings/codec.js";
import { ENUM_MEMBERS } from "../src/domain/models/generated/enums.js";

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

type Json = unknown;
type Obj = Record<string, Json>;
// The default of a class as plain JSON: floats lose their ".0" here, as in any hand-edited file.
const plain = (cls: string): Obj => JSON.parse(stringifySettings(cls, (SETTINGS_SCHEMAS[cls] as ClassSchema).create() as object)) as Obj;

// A damaged value for a field of the given type.
const damage = (type: TypeSpec, next: () => number): Json => {
  const pick = <T>(items: readonly T[]): T => items[Math.floor(next() * items.length)] as T;
  // Case-variant boolean strings ("True") and numeric enum values read differently in the original (Newtonsoft by value,
  // case-insensitive); the Rust reader follows the original, so they are left out of this corpus and tested by hand.
  const common: Json[] = [true, false, "text", "42", "3.5", " ", "true", "false", 7, -1, 2.5, 0, [], {}, [1, "a"], { Unknown: 1 }];
  const notNumeric: Json[] = [true, false, "text", " ", "true", [], {}, [1, "a"], { Unknown: 1 }];
  // Enum fields also get names and wrong-case names
  if (type.t === "enum") {
    const members = ENUM_MEMBERS[type.name] ?? [];
    return pick([...notNumeric, ...members.slice(0, 3), "NoSuchMember", members[0]?.toUpperCase() ?? "X"]);
  }
  // Flag fields: `$TS` accepts any text, the original (and Rust) reject unknown tokens, so only valid names and other JSON types
  if (type.t === "flags") return pick([true, false, [], {}, [1, "a"], { Unknown: 1 }, "None"]);
  // Fractional numbers are no integer for the original (Newtonsoft throws); `$TS` rounds them in, so only floats get them
  if (type.t === "int") return pick(common.filter((v) => v !== 2.5 && v !== "3.5"));
  return pick(common);
};

// Applies a few random mutations to an encoded class, guided by its schema.
const mutate = (cls: string, value: Obj, next: () => number, rate: number): Obj => {
  const schema = SETTINGS_SCHEMAS[cls] as ClassSchema;
  const result: Obj = { ...value };
  // Each field is damaged, removed, nulled or recursed into with a probability
  for (const field of schema.fields) {
    const here = result[field.key];
    const roll = next();
    // Damage the value
    if (roll < rate * 0.4) result[field.key] = damage(field.type, next);
    // Remove the key
    else if (roll < rate * 0.6) delete result[field.key];
    // Null the key; a nullable value type is left out (Rust keeps the null on write, `$TS` drops it: documented)
    else if (roll < rate * 0.75) {
      if (field.nullable !== true || field.type.t === "string") result[field.key] = null;
    }
    // Recurse into nested objects and the first list items
    else if (field.type.t === "object" && here !== null && typeof here === "object") result[field.key] = mutate(field.type.cls, here as Obj, next, rate);
    else if (field.type.t === "list" && field.type.of.t === "object" && Array.isArray(here)) {
      const of = field.type.of;
      result[field.key] = here.map((item, i) => (i < 3 && item !== null && typeof item === "object" ? mutate(of.cls, item as Obj, next, rate) : item));
    }
  }
  // Unknown keys must survive
  if (next() < 0.3) result[`FutureKey${Math.floor(next() * 100)}`] = pick3(next);
  return result;
};
// An unknown value of a random shape.
const pick3 = (next: () => number): Json => [1, "x", { Nested: [1, 2, { A: null }] }, [true, null], 2.0][Math.floor(next() * 5)];

describe("oracle export: settings", () => {
  it("codec round-trips", () => {
    const next = rng(0xc0dec);
    const rows: unknown[] = [];
    // Each class: defaults, light and heavy damage
    for (const cls of Object.keys(SETTINGS_SCHEMAS)) {
      const base = plain(cls);
      const inputs: string[] = [JSON.stringify(base), "{}" ];
      const rounds = ["ApplicationConfig", "TaskSettings", "HotkeysConfig", "UploadersConfig"].includes(cls) ? 40 : 8;
      // Random damage of growing strength
      for (let i = 0; i < rounds; i++) inputs.push(JSON.stringify(mutate(cls, base, next, 0.04 + (i % 4) * 0.08)));
      // Non-object tops and broken text
      if (cls === "ApplicationConfig" || cls === "TaskSettings") inputs.push("[]", "null", "5", "\"x\"", "{", "", "{\"A\":1,}", "// c\n{}");
      for (const text of inputs) {
        const parsed = safe(() => parseSettingsText(cls, text));
        // A throw is recorded as such
        if ("throws" in parsed) {
          rows.push({ cls, text, throws: true });
          continue;
        }
        const output = safe(() => stringifySettings(cls, parsed.value as object));
        rows.push({ cls, text, issues: parsed.issues.map((i) => [i.path, i.reason]), output });
      }
    }
    write("settings/codec.json", { rows });
  });

  it("migrations and versions", () => {
    const next = rng(0xface);
    const versions = ["", "13.0.0", "14.1.2", "14.1.3", "15.0.0", "15.0.1", "16.0.1", "16.0.2", "16.1.0", "21.0.0", "21.0.0.0", "99.0.0", "x"];
    const jobs = ["None", "UploadImageToHost", "CopyImageToClipboard, UploadImageToHost", "SaveImageToFile, UploadImageToHost, ShowAfterCaptureWindow", 0, 4];
    const sources = ["", "None", "none", "GDI grab", "gdi GRAB", "gdigrab", "dshow-device"];
    // The fields the migrations touch, read back from the written text
    const view = (task: Obj): unknown => {
      const cap = task["CaptureSettings"] as Obj | null;
      const ff = cap === null ? null : (cap["FFmpegOptions"] as Obj);
      return [task["AfterCaptureJob"], ff === null ? null : [ff["VideoSource"], ff["AudioSource"], ff["OverrideCLIPath"]], cap === null ? null : (cap["ScrollingCaptureOptions"] as Obj)["StartDelay"]];
    };
    const specs: unknown[] = [];
    const taskBase = (): Obj => {
      const json = plain("TaskSettings");
      json["AfterCaptureJob"] = jobs[Math.floor(next() * jobs.length)];
      const spec: Obj = { job: json["AfterCaptureJob"] };
      specs.push(spec);
      // A workflow may have its own capture settings
      if (next() < 0.8) {
        const cap = plain("TaskSettingsCapture");
        const ff = cap["FFmpegOptions"] as Obj;
        ff["VideoSource"] = sources[Math.floor(next() * sources.length)];
        ff["AudioSource"] = sources[Math.floor(next() * sources.length)];
        ff["CLIPath"] = next() < 0.5 ? "" : "C:\\ffmpeg\\ffmpeg.exe";
        ff["OverrideCLIPath"] = next() < 0.3;
        (cap["ScrollingCaptureOptions"] as Obj)["StartDelay"] = 5000;
        json["CaptureSettings"] = cap;
        spec["capture"] = { video: ff["VideoSource"], audio: ff["AudioSource"], cli: ff["CLIPath"], override: ff["OverrideCLIPath"] };
      } else json["CaptureSettings"] = null;
      return json;
    };
    const contexts: MigrationContext[] = [];
    for (const disableUpload of [false, true]) for (const is64Bit of [false, true]) contexts.push({ currentVersion: "21.0.0", disableUpload, is64Bit });
    contexts.push({ currentVersion: "16.0.2", disableUpload: false, is64Bit: true });
    const app: unknown[] = [];
    const hot: unknown[] = [];
    // Every version against random task settings and every context
    for (let i = 0; i < 400; i++) {
      const ctx = contexts[i % contexts.length] as MigrationContext;
      const config = plain("ApplicationConfig");
      config["ApplicationVersion"] = versions[i % versions.length];
      config["DefaultTaskSettings"] = taskBase();
      config["CheckPreReleaseUpdates"] = next() < 0.5;
      config["UpdateChannel"] = ["Release", "Dev", "PreRelease"][Math.floor(next() * 3)];
      config["HotkeyRepeatLimit"] = [0, 50, 199, 200, 201, 1000, -5][Math.floor(next() * 7)];
      const text = JSON.stringify(config);
      const parsed = parseSettingsText<ApplicationConfig>("ApplicationConfig", text);
      const migrated = migrateApplicationConfig(parsed.value, ctx);
      const written = stringifySettings("ApplicationConfig", migrated);
      const tree = JSON.parse(written) as Obj;
      app.push({
        ctx,
        input: { version: config["ApplicationVersion"], preRelease: config["CheckPreReleaseUpdates"], channel: config["UpdateChannel"], limit: config["HotkeyRepeatLimit"], task: specs.pop() },
        view: [view(tree["DefaultTaskSettings"] as Obj), tree["UpdateChannel"], tree["HotkeyRepeatLimit"]],
        sha: createHash("sha256").update(written).digest("hex"),
      });
      const hotkeys = plain("HotkeysConfig");
      hotkeys["ApplicationVersion"] = versions[(i * 7) % versions.length];
      hotkeys["Hotkeys"] = [0, 1, 2].map(() => ({ ...plain("HotkeySettings"), TaskSettings: taskBase() }));
      const htext = JSON.stringify(hotkeys);
      const hparsed = parseSettingsText<HotkeysConfig>("HotkeysConfig", htext);
      const hmigrated = migrateHotkeysConfig(hparsed.value, hparsed.value.applicationVersion, ctx);
      const hwritten = stringifySettings("HotkeysConfig", hmigrated);
      const htree = JSON.parse(hwritten) as Obj;
      hot.push({
        ctx,
        input: { version: hotkeys["ApplicationVersion"], tasks: specs.splice(0, 3) },
        view: (htree["Hotkeys"] as Obj[]).map((h) => view(h["TaskSettings"] as Obj)),
        sha: createHash("sha256").update(hwritten).digest("hex"),
      });
    }
    const pairs: unknown[] = [];
    // Version comparison and upgrade rules over every pair
    for (const a of [...versions, "1", "1.2", "1.2.3.4", "01.02", "1..2", "2.0.0.0.5"]) {
      for (const b of ["21.0.0", "14.1.2", "15.0.1", "1", "1.2.3.4", "0"]) {
        pairs.push({ a, b, compare: compareVersions(a, b), upgrade: isUpgrade(a === "" ? undefined : a, b), from: isUpgradeFrom(a === "" ? undefined : a, "21.0.0", b) });
      }
    }
    write("settings/migrations.json", { app, hot, pairs });
  });
});
