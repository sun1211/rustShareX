// Generates `ts_cipher_blobs.json` by running the `$TS` backup cipher (`packages/node/src/node-secrets-cipher.ts` at
// commit 6f1119d1) under Node. The blobs are made by the TypeScript code, never by Rust code.
//
// Usage (run from any folder; needs Node 22.18 or newer, which runs `.ts` files directly):
//   git show 6f1119d1:packages/node/src/node-secrets-cipher.ts > <dir-a>/node-secrets-cipher.ts
//   # Same file, only the two random draws pinned (salt = bytes 0..15, iv = bytes 100..111), so a Rust `seal` with the same
//   # salt and iv can be compared byte for byte:
//   sed -e 's|^import { createCipheriv, createDecipheriv, randomBytes, scrypt } from "node:crypto";|import { createCipheriv, createDecipheriv, scrypt } from "node:crypto";\nconst randomBytes = (n: number): Buffer => Buffer.from(n === 16 ? Array.from({ length: 16 }, (_, i) => i) : Array.from({ length: 12 }, (_, i) => 100 + i));|' \
//       <dir-a>/node-secrets-cipher.ts > <dir-b>/node-secrets-cipher.ts
//   node make_ts_cipher_blobs.mjs <dir-a> <dir-b> > ts_cipher_blobs.json
import { pathToFileURL } from "node:url";
import { join } from "node:path";

const [, , realDir, pinnedDir] = process.argv;
// The unmodified `$TS` module (random salt and iv) and the pinned copy
const real = (await import(pathToFileURL(join(realDir, "node-secrets-cipher.ts")).href)).createNodeSecretsCipher();
const pinned = (await import(pathToFileURL(join(pinnedDir, "node-secrets-cipher.ts")).href)).createNodeSecretsCipher();
const hex = (bytes) => Buffer.from(bytes).toString("hex");
const text = (s) => new TextEncoder().encode(s);

// 1. Blobs from the unmodified code: an ASCII password, a non-ASCII password (UTF-8 bytes) and an empty plain text
const cases = [];
for (const [name, password, plain] of [
  ["ascii", "correct horse", '{"app.token":"s3cret"}'],
  ["unicode-password", "pässwörd ✓ 日本", '{"uploaders.Imgur.Token":"tokén-✓"}'],
  ["empty-plain", "pw", ""],
]) {
  const blob = await real.encrypt(text(plain), password);
  // The unmodified decrypt must open its own blob, or the fixture is worthless
  const back = new TextDecoder().decode(await real.decrypt(blob, password));
  if (back !== plain) throw new Error(`${name}: the $TS code did not open its own blob`);
  cases.push({ name, password, plainText: plain, blobHex: hex(blob) });
}

// 2. The pinned blob: salt 000102..0f, iv 646566..6f; the unmodified decrypt opens it too
const pinnedPlain = '{"app.token":"s3cret"}';
const pinnedBlob = await pinned.encrypt(text(pinnedPlain), "correct horse");
const opened = new TextDecoder().decode(await real.decrypt(pinnedBlob, "correct horse"));
if (opened !== pinnedPlain) throw new Error("the $TS code did not open the pinned blob");
const pinnedCase = {
  password: "correct horse",
  plainText: pinnedPlain,
  saltHex: hex(pinnedBlob.subarray(0, 16)),
  ivHex: hex(pinnedBlob.subarray(16, 28)),
  blobHex: hex(pinnedBlob),
};

process.stdout.write(
  JSON.stringify(
    {
      source: "git show 6f1119d1:packages/node/src/node-secrets-cipher.ts (createNodeSecretsCipher)",
      format: "salt(16) | iv(12) | tag(16) | ciphertext; AES-256-GCM; key = scrypt(N=2^15, r=8, p=1, 32 bytes) of the UTF-8 password",
      cases,
      pinned: pinnedCase,
    },
    null,
    2,
  ) + "\n",
);
