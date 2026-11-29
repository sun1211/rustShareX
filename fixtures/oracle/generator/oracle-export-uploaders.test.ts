// Oracle exporter, part 5 (R0-09 / C-31): uploader registry table, file types, filters, URL helpers, Base58, XML text, Pastebin syntaxes.
// Run: ORACLE_OUT=<dir> npx vitest run test/oracle-export-uploaders.test.ts
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, it } from "vitest";
import {
  UPLOADER_META, basicAuthHeader, combineUrl, encodeBase58, forcePrefix, formatFilterExtensions,
  getPastebinSyntaxList, hasUrlPrefix, isValidFilter, lastSegmentOf, matchUploaderFilter,
  parseFilterExtensions, resolveFilterDestination, xmlTextOf,
} from "../src/index.js";
import { extensionOf, fileNameWithoutExtension as fnwe, isImageFileName as isImg, isTextFileName as isTxt, isVideoFileName as isVid } from "../src/features/uploaders/file-types.js";

// A call that may throw: the result or a marker (the message is not compared across languages).
const safe = <T>(call: () => T): T | { throws: true } => {
  try {
    return call();
  } catch {
    return { throws: true };
  }
};

const out = process.env["ORACLE_OUT"] ?? "oracle-out";
// Writes one JSON file below the output folder.
const write = (rel: string, data: unknown): void => {
  const path = join(out, rel);
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, `${JSON.stringify(data)}\n`);
};

const NAMES = [
  "a.png", "A.PNG", "photo.JPG", "archive.tar.gz", "noext", ".hidden", "dir.v2/file", "dir.v2\\file", "x.", "a b.mp4", "clip.WEBM", "notes.txt", "main.cpp",
  "", "a.b.c.log", "C:\\x\\y.bmp", "/tmp/z.ico", "weird.p%ng", "end.", "..", "a..png", "trail.png ", "dot.in/dir/", "x.ts", "Makefile",
];

describe("oracle export 5: uploaders", () => {
  it("registry table", () => {
    write("uploaders/registry.json", {
      columns: ["id", "kind", "name", "label", "feature", "card", "status", "needs", "https", "redirect", "custom"],
      rows: UPLOADER_META.map((m) => [m.id, m.kind, m.name, m.label, m.feature, m.card, m.status, m.needs, m.https ? 1 : 0, m.redirect === true ? 1 : 0, m.custom === true ? 1 : 0]),
      filterNames: ["imgur", "IMGUR", "FileUploader", "Dropbox", "pastebin", "", "nope", "CustomImageUploader", "ftp", "Bitly", "Gist", "customtextuploader"].map((n) => [n, resolveFilterDestination(n)?.id ?? null]),
      emptyFilter: resolveFilterDestination(undefined)?.id ?? null,
    });
  });

  it("file types and filters", () => {
    const names = NAMES.map((n) => [n, extensionOf(n), isImg(n) ? 1 : 0, isTxt(n) ? 1 : 0, isVid(n) ? 1 : 0, fnwe(n)]);
    const lists = [["png, jpg", ["png", "jpg"]], [".png,.JPG", [".png", ".JPG"]], ["", []], [" , ,a", ["a"]], ["..png", ["..png"]], ["txt", ["txt"]]] as const;
    const filters = lists.map(([text, extensions]) => ({ text, parsed: parseFilterExtensions(text), formatted: formatFilterExtensions({ uploader: "Imgur", extensions: [...extensions] }) }));
    const valid: unknown[] = [];
    // Every list against every name
    for (const [, extensions] of lists) for (const n of NAMES) valid.push([extensions, n, isValidFilter({ uploader: "Imgur", extensions: [...extensions] }, n) ? 1 : 0]);
    const table = [
      { uploader: "FileUploader", extensions: ["png"] }, { uploader: "Nope", extensions: ["png"] }, { uploader: "Imgur", extensions: ["png", "gif"] },
      { uploader: "Dropbox", extensions: [".txt"] }, { uploader: "Pastebin", extensions: ["txt"] },
    ];
    const matched = NAMES.map((n) => [n, matchUploaderFilter(table, n)?.destination.id ?? null]);
    write("uploaders/files.json", { names, filters, valid, table, matched });
  });

  it("url helpers, base58, xml, syntaxes", () => {
    const urls = ["", "http://a/b", "HTTPS://A/B", "ftp://x", "ftps://x/y", "file:///c", "//host/p", "host/p", "http:/x", "https://a/b/c?q=1#f", "a/b?x#y", "x//y", "/lead", "trail/"];
    const parts = [["a", "b"], ["a/", "/b"], ["", "b"], ["a", ""], ["a//", "//b"], ["http://h/", "/p/q"], ["", ""]];
    const keys = ["", "1", "a", "abc", "\u0000", "hello world"];
    const bytes = [[], [0], [0, 0, 1], [255], [1, 2, 3, 4, 5], [0xde, 0xad, 0xbe, 0xef], Array.from({ length: 32 }, (_, i) => i * 8)];
    const xml = "<root><a>1</a><b x=\"y\"><c>deep</c><c>second</c></b><e/><t>  spaced  </t></root>";
    const exprs = ["/root/a", "/root/b/c", "//c", "/root/b/@x", "/root/e", "/root/t", "/root/missing", "count(//c)", "string(/root/a)", "//c[2]", "/root/*[1]", "(", ""];
    const syntaxes = getPastebinSyntaxList();
    write("uploaders/helpers.json", {
      hasPrefix: urls.map((u) => [u, hasUrlPrefix(u) ? 1 : 0]),
      forcePrefix: urls.flatMap((u) => [[u, "https://", forcePrefix(u)], [u, "ftp://", forcePrefix(u, "ftp://")]]),
      lastSegment: urls.map((u) => [u, lastSegmentOf(u)]),
      combine: parts.map(([a, b]) => [a, b, combineUrl(a!, b!)]),
      basicAuth: keys.flatMap((u) => keys.map((p) => [u, p, basicAuthHeader(u, p)["Authorization"]])),
      base58: bytes.map((b) => [b, encodeBase58(new Uint8Array(b))]),
      xml: exprs.map((e) => [e, safe(() => xmlTextOf(xml, e) ?? null)]),
      xmlBroken: ["<a>", "", "text", "<a></b>"].map((t) => [t, safe(() => xmlTextOf(t, "/a") ?? null)]),
      syntaxes: syntaxes.map((s) => [s.name, s.value]),
    });
  });
});
