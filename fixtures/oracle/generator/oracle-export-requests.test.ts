// Oracle exporter, part 9 (R0-09 / C-31): the requests every registered destination sends, over a fully filled configuration.
// Run: ORACLE_OUT=<dir> npx vitest run test/oracle-export-requests.test.ts
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, it } from "vitest";
import { bytesStream, createUploaderRegistry, registerDestinations, UPLOADER_META, type ApiKeys, type UploaderRegistry } from "../src/index.js";
import { createOAuthInfo, createUploadersConfig, SETTINGS_SCHEMAS } from "../src/domain/models/generated/settings.js";
import type { ClassSchema } from "../src/domain/models/schema.js";
import { stringifySettings } from "../src/features/settings/codec.js";
import { createRecordingHttp, createTestUploadContext } from "../src/testing/index.js";

const out = process.env["ORACLE_OUT"] ?? "oracle-out";
// Writes one JSON file below the output folder.
const write = (rel: string, data: unknown): void => {
  const path = join(out, rel);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `${JSON.stringify(data)}\n`);
};

type Obj = Record<string, unknown>;

// Every empty text of the configuration becomes a marker naming its path; numbers, booleans and lists stay as they are.
const fill = (value: unknown, path: string): unknown => {
  // A text: empty ones get the marker
  if (typeof value === "string") return value === "" ? `v_${path}` : value;
  // A nested object: fill each member
  if (value !== null && typeof value === "object" && !Array.isArray(value)) return Object.fromEntries(Object.entries(value as Obj).map(([k, v]) => [k, fill(v, `${path}_${k}`)]));
  return value;
};

// The dotted keys of a plain JSON object (lists are left out), numbers and booleans as .NET writes them.
const flatten = (value: unknown, prefix: string, into: Record<string, string>): void => {
  // A leaf is written as text
  if (value === null || typeof value !== "object") {
    if (typeof value === "string") into[prefix] = value;
    else if (typeof value === "boolean") into[prefix] = value ? "true" : "false";
    else if (typeof value === "number") into[prefix] = String(value);
    return;
  }
  // Lists are not part of the flat keys
  if (Array.isArray(value)) return;
  // One key per member
  for (const [k, v] of Object.entries(value as Obj)) flatten(v, prefix === "" ? k : `${prefix}.${k}`, into);
};

// The boundary of a multipart body is random: it is replaced by a marker.
const BOUNDARY = /-{20}[0-9a-f]{32}/g;

// The connected accounts: every optional OAuth 2 info gets a token, every optional OAuth 1 info its keys and tokens.
const withAccounts = (config: ReturnType<typeof createUploadersConfig>): ReturnType<typeof createUploadersConfig> => {
  const next: Obj = { ...(config as unknown as Obj) };
  // One account per member that names one (optional members are not own keys of the default, so the schema lists them)
  for (const { name: key } of (SETTINGS_SCHEMAS["UploadersConfig"] as ClassSchema).fields) {
    // OAuth 2: client, secret and a token that does not expire
    if (key.endsWith("OAuth2Info")) next[key] = { client_ID: `ID_${key}`, client_Secret: `SECRET_${key}`, token: { access_token: `AT_${key}`, refresh_token: `RT_${key}`, token_type: "bearer", expires_in: 0 } };
    // OAuth 1: consumer and user tokens
    else if (key.endsWith("OAuthInfo")) next[key] = { ...createOAuthInfo(), consumerKey: `CK_${key}`, consumerSecret: `CS_${key}`, authToken: `AT_${key}`, authSecret: `AS_${key}`, userToken: `UT_${key}`, userSecret: `US_${key}` };
  }
  return next as unknown as ReturnType<typeof createUploadersConfig>;
};

const API_KEY_NAMES = Object.keys({
  imgurClientId: 0, imgurClientSecret: 0, imageShackKey: 0, flickrKey: 0, flickrSecret: 0, photobucketConsumerKey: 0, photobucketConsumerSecret: 0, pastebinKey: 0, mediaFireAppId: 0, mediaFireApiKey: 0,
  sendSpaceKey: 0, pasteEeApplicationKey: 0, dropboxClientId: 0, dropboxClientSecret: 0, oneDriveClientId: 0, oneDriveClientSecret: 0, googleClientId: 0, googleClientSecret: 0, boxClientId: 0,
  boxClientSecret: 0, bitlyClientId: 0, bitlyClientSecret: 0, githubClientId: 0, githubClientSecret: 0, pushbulletClientId: 0, pushbulletClientSecret: 0, lithiioKey: 0, streamableKey: 0,
});

const ANSWERS = {
  json: JSON.stringify({ link: "https://e.x/y", id: "1", url: "https://e.x/y", access_token: "T", data: { link: "https://e.x/y", id: "1", url: "https://e.x/y" } }),
  text: "https://e.x/y",
} as const;

describe("oracle export: destination requests", () => {
  it("requests", async () => {
    const keys = Object.fromEntries(API_KEY_NAMES.map((k) => [k, `K_${k}`])) as unknown as ApiKeys;
    const registry: UploaderRegistry = createUploaderRegistry();
    registerDestinations(registry, keys);
    const config = withAccounts(fill(createUploadersConfig(), "c") as ReturnType<typeof createUploadersConfig>);
    const flat: Record<string, string> = {};
    flatten(JSON.parse(stringifySettings("UploadersConfig", config as never)), "", flat);
    const rows: unknown[] = [];
    for (const meta of UPLOADER_META) {
      const definition = registry.get(meta.id);
      // Destinations without an implementation (and the redirect rows) send nothing
      if (definition === undefined) continue;
      for (const answer of Object.keys(ANSWERS) as (keyof typeof ANSWERS)[]) {
        for (const input of meta.kind === "shortener" || meta.kind === "sharing" ? [{ name: "", data: "" }] : [{ name: "shot.png", data: "PIXELS" }, { name: "note.txt", data: "hello world" }]) {
          const { http, sent } = createRecordingHttp(Array.from({ length: 8 }, () => ({ body: ANSWERS[answer] })));
          const ctx = createTestUploadContext(http, { config });
          let error: string | null = null;
          let ready = false;
          let resultUrl: string | null = null;
          try {
            ready = definition.checkConfig(config);
            const uploader = definition.create(config, { dataType: input.name.endsWith(".txt") ? "text" : "image", textFormat: "text" });
            // A destination whose settings select nothing sends nothing
            if (uploader !== undefined) {
              const result = "upload" in uploader ? await uploader.upload(bytesStream(new TextEncoder().encode(input.data)), input.name, ctx)
                : "shorten" in uploader ? await uploader.shorten("https://example.com/a very/long?x=1&y=2", ctx) : await uploader.share("https://example.com/a very/long?x=1&y=2", ctx);
              resultUrl = result.shortenedUrl ?? result.url ?? null;
            }
          } catch (e) {
            error = (e as Error).name;
          }
          rows.push({
            id: meta.id, kind: meta.kind, answer, input, ready, error, resultUrl,
            requests: sent.map((r) => ({ method: r.method, url: r.url.replace(BOUNDARY, "BOUNDARY"), headers: Object.fromEntries(Object.entries(r.headers).map(([k, v]) => [k.toLowerCase(), v.replace(BOUNDARY, "BOUNDARY")])), body: r.body.replace(BOUNDARY, "BOUNDARY"), length: r.bytes.length })),
          });
        }
      }
    }
    write("uploaders/requests.json", { keys: API_KEY_NAMES.map((k) => [k, `K_${k}`]), config: flat, rows });
  });
});
