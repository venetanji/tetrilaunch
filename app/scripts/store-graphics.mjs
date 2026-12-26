// Regenerate the Play assets from the full-resolution mobile and campaign art.
// Keep actual game captures separate. See docs/PLAY.md for capture settings.
import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, resolve, join } from "node:path";
import sharp from "sharp";

const STORE = resolve(dirname(fileURLToPath(import.meta.url)), "../../store");
const ART = join(STORE, "steam/art");
async function save(name, input, width, height, alpha = false) {
  const png = await input.png().toBuffer();
  const meta = await sharp(png).metadata();
  assert.equal(meta.width, width, name);
  assert.equal(meta.height, height, name);
  assert.equal(meta.hasAlpha, alpha, name);
  if (alpha) assert(png.length <= 1024 * 1024, "Play icon exceeds 1024 KB");
  await writeFile(join(STORE, "play", name), png);
  console.log(
    `store/play/${name}  ${width}x${height}  ${(png.length / 1024).toFixed(
      0
    )} kB`
  );
}

// Google Play's launcher listing uses 32-bit RGBA. Leave corner masking
// to the store. The feature graphic is 24-bit RGB.
await save(
  "icon-512.png",
  sharp(join(STORE, "appstore/icon-1024.png")).resize(512).ensureAlpha(),
  512,
  512,
  true
);
await save(
  "iap-full-game-512.png",
  sharp(join(STORE, "appstore/iap-full-game-1024.png")).resize(512),
  512,
  512
);
const title = await sharp(join(ART, "library-logo.png"))
  .resize(423)
  .png()
  .toBuffer();
const art = sharp(join(ART, "source/dusk.png"))
  .resize(1024, 500, { fit: "cover" })
  .composite([{ input: title, left: 47, top: 136 }])
  .removeAlpha();
await save("feature-graphic-1024x500.png", art, 1024, 500);
