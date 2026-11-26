// Exports the byte output of the $TS encoders (the oracle for libs/codecs). Reproduce with:
//   git archive main packages/core/src/formats/image packages/core/src/domain/image-types.ts packages/core/src/formats/encoding | tar -x -C target/ts-oracle
//   (cd target/ts-oracle && npm i fflate esbuild)
//   target/ts-oracle/node_modules/.bin/esbuild libs/codecs/tests/data/oracle/export.mjs --bundle --platform=node --format=esm \
//     --alias:ts-formats=./target/ts-oracle/packages/core/src/formats/image/index.ts --outfile=target/ts-oracle/export.bundle.mjs
//   node target/ts-oracle/export.bundle.mjs > libs/codecs/tests/data/oracle/expected.json
import { encodeBmp, encodeGif, encodeJpeg } from "ts-formats";

// The picture the Rust test rebuilds: gradient, optionally with a diagonal of fully transparent pixels
const picture = (width, height, transparent) => {
  const data = new Uint8ClampedArray(width * height * 4);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 4;
      data[i] = (x * 7 + y * 3) & 255;
      data[i + 1] = (x * 5 + y * 11) & 255;
      data[i + 2] = (x * y + 13) & 255;
      data[i + 3] = transparent && (x + y) % 11 === 0 ? 0 : 255;
    }
  }
  return { width, height, data };
};

const hex = (bytes) => Buffer.from(bytes).toString("hex");
const out = {};
const withAlpha = picture(37, 23, true);
const opaque = picture(37, 23, false);
for (const quality of ["Adaptive", "Grayscale", "Bit4", "Default"]) out[`gif_${quality}`] = hex(encodeGif(withAlpha, quality));
for (const depth of ["bit24", "bit32", "automatic"]) out[`bmp_${depth}`] = hex(encodeBmp(withAlpha, depth));
for (const subsampling of ["420", "422", "444"]) {
  for (const quality of [30, 90]) out[`jpeg_${subsampling}_q${quality}`] = hex(encodeJpeg(opaque, { quality, subsampling }));
}
console.log(JSON.stringify(out, null, 1));
