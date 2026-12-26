// Exercise the checked-in images consumed by the Rust packages and the
// two stores. No simulator, signing credentials or service access required.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { readFileSync, readdirSync } from "node:fs";

const sharp = createRequire(new URL("../app/package.json", import.meta.url))(
  "sharp"
);
const root = new URL("../", import.meta.url);
const path = (file) => fileURLToPath(new URL(file, root));
const bytes = (file) => readFileSync(path(file));
const ios = "app/ios/App/App/Assets.xcassets";
const android = "app/native/android/res";
const icon = "store/appstore/icon-1024.png";

async function check(file, width, height, alpha = false) {
  const image = sharp(path(file));
  const info = await image.metadata();
  assert.deepEqual(
    [info.width, info.height, info.format, info.hasAlpha],
    [width, height, file.endsWith(".jpg") ? "jpeg" : "png", alpha],
    file
  );
  return image;
}

await check(icon, 1024, 1024);
assert(bytes(icon).equals(bytes("app/resources/icon.png")));
assert(
  bytes(icon).equals(bytes(ios + "/AppIcon.appiconset/AppIcon-512@2x.png"))
);
const purchase = await check(
  "store/appstore/iap-full-game-1024.png",
  1024,
  1024
);
assert.equal((await purchase.metadata()).density, 72);
const play = await check("store/play/icon-512.png", 512, 512, true);
assert((await play.stats()).isOpaque, "Leave corner masking to Play");
assert(bytes("store/play/icon-512.png").length <= 1024 * 1024);
await check("store/play/feature-graphic-1024x500.png", 1024, 500);
await check("store/play/iap-full-game-512.png", 512, 512);

const splash = bytes("app/resources/splash.png");
await check("app/resources/splash.png", 2732, 2732);
const splashSet = ios + "/Splash.imageset";
const { images } = JSON.parse(bytes(splashSet + "/Contents.json"));
assert.equal(images.length, 6);
for (const { filename } of images) {
  assert(splash.equals(bytes(splashSet + "/" + filename)), filename);
}

// The XML applies a 16.7% inset, making the master span the visible 72dp.
// Every solid pixel on the television must survive the 66dp safe mask.
const foreground = await check(
  "app/resources/icon-foreground.png",
  1024,
  1024,
  true
);
const rgba = await foreground.raw().toBuffer();
let radius = 0;
for (let y = 0; y < 1024; y++) {
  for (let x = 0; x < 1024; x++) {
    if (rgba[4 * (1024 * y + x) + 3] > 128)
      radius = Math.max(radius, Math.hypot(x - 512, y - 512));
  }
}
assert(
  radius > 0 && radius <= (1024 * 33) / 72,
  "Android adaptive icon is missing or cropped"
);
for (const [density, scale] of Object.entries({
  ldpi: 0.75,
  mdpi: 1,
  hdpi: 1.5,
  xhdpi: 2,
  xxhdpi: 3,
  xxxhdpi: 4,
})) {
  const base = android + "/mipmap-" + density + "/ic_launcher";
  await check(base + ".png", 48 * scale, 48 * scale);
  await check(base + "_round.png", 48 * scale, 48 * scale, true);
  await check(base + "_background.png", 108 * scale, 108 * scale);
  await check(base + "_foreground.png", 108 * scale, 108 * scale, true);
  for (const axis of ["land", "port"]) {
    const file = (night) =>
      android +
      "/drawable-" +
      axis +
      (night ? "-night" : "") +
      "-" +
      density +
      "/splash.png";
    assert(bytes(file(false)).equals(bytes(file(true))), file(false));
  }
}
const scenes = [
  "launch-bay",
  "foundry",
  "puzzle",
  "cryo",
  "workshop",
  "gravity",
  "puzzles",
  "freight",
  "lift",
  "front",
];
for (const [folder, n, w, h] of [
  ["play/screenshots-16x9", 8, 2400, 1350],
  ["play/screenshots", 6, 2376, 1080],
  ["appstore/screenshots-6.9", 10, 2868, 1320],
  ["appstore/screenshots-13", 10, 2752, 2064],
]) {
  const dir = "store/" + folder;
  const names = scenes
    .slice(0, n)
    .map((scene, i) => String(i + 1).padStart(2, "0") + "-" + scene + ".jpg");
  assert.deepEqual(readdirSync(path(dir)).sort(), names, dir);
  for (const name of names) {
    const file = dir + "/" + name;
    const image = await check(file, w, h);
    assert(bytes(file).length <= 8 * 1024 * 1024, file);
    // A framebuffer read before the first presentation returns solid black.
    const sample = await image.resize(64).raw().toBuffer();
    assert(
      Math.max(...sample) - Math.min(...sample) > 64,
      "Blank frame in " + file
    );
  }
}
console.log(
  "Verified the mobile icons, launch catalogs, store graphics and 34 mobile captures."
);
