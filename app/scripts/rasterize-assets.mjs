// The Rust shells consume these same iOS and Android catalogs.
// node scripts/rasterize-assets.mjs --native can refresh them without
// generating a Capacitor app. npm run assets:generate remains supported.
import { copyFile, readdir, readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, resolve, join } from "node:path";
import sharp from "sharp";

const APP = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const RES = join(APP, "resources");
const ICON = resolve(APP, "../store/appstore/icon-1024.png");
const LOGO = resolve(APP, "../store/steam/art/library-logo.png");
const mark = await sharp(LOGO).resize(1140).png().toBuffer();
const splash = await sharp(join(RES, "splash.svg"))
  .composite([{ input: mark }])
  .removeAlpha()
  .png()
  .toBuffer();
await writeFile(join(RES, "splash.png"), splash);
await writeFile(join(RES, "splash-dark.png"), splash);
await copyFile(ICON, join(RES, "icon.png"));

// Both layers are inset by the launcher XML. Centre the TV itself within
// the 66dp safe circle of the 72dp visible canvas. Use the painted sky for
// the rear layer, covering the original TV under the foreground so a small
// parallax shift cannot reveal a duplicate bezel.
const mask = await readFile(join(RES, "icon.svg"));
const tv = await sharp(ICON)
  .composite([{ input: mask, blend: "dest-in" }])
  .png()
  .toBuffer();
const front = await sharp(tv).resize(914).png().toBuffer();
await sharp({
  create: { width: 1024, height: 1024, channels: 4, background: "#00000000" },
})
  .composite([{ input: front, left: 20, top: 106 }])
  .png()
  .toFile(join(RES, "icon-foreground.png"));
const sky =
  Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024">
  <defs><linearGradient id="d" x1="0" y1="0" x2="0" y2="1">
    <stop stop-color="#171437"/><stop offset=".25" stop-color="#342368"/>
    <stop offset=".55" stop-color="#9e3270"/><stop offset=".84" stop-color="#ec604e"/>
    <stop offset="1" stop-color="#ffc663"/>
  </linearGradient></defs>
  <rect width="1024" height="1024" fill="url(#d)"/>
  <path fill="#eb9054" d="M0 770 480 450 0 930Z"/>
  <path fill="#ffd369" d="M0 795 470 464 0 900Z"/>
  <path fill="#fff9bb" d="M0 825 480 450 0 870Z"/>
  <path stroke="#d65e8b" stroke-width="7" d="M56 220 166 148M742 173 904 75M865 304 1000 217"/>
</svg>`);
await sharp(sky).flatten().png().toFile(join(RES, "icon-background.png"));

if (process.argv.includes("--native")) {
  const ios = join(APP, "ios/App/App/Assets.xcassets");
  await copyFile(ICON, join(ios, "AppIcon.appiconset/AppIcon-512@2x.png"));
  const images = join(ios, "Splash.imageset");
  for (const { filename } of JSON.parse(
    await readFile(join(images, "Contents.json"), "utf8")
  ).images) {
    await writeFile(join(images, filename), splash);
  }
  const android = join(APP, "native/android/res");
  const circle = Buffer.from(
    '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024"><circle cx="512" cy="512" r="508"/></svg>'
  );
  const round = await sharp(ICON)
    .composite([{ input: circle, blend: "dest-in" }])
    .png()
    .toBuffer();
  for (const name of await readdir(android)) {
    for (const file of await readdir(join(android, name))) {
      if (!file.endsWith(".png")) continue;
      const path = join(android, name, file);
      const { width, height } = await sharp(path).metadata();
      const source = {
        "splash.png": splash,
        "ic_launcher.png": ICON,
        "ic_launcher_round.png": round,
        "ic_launcher_foreground.png": join(RES, "icon-foreground.png"),
        "ic_launcher_background.png": join(RES, "icon-background.png"),
      }[file];
      if (source) await sharp(source).resize(width, height).png().toFile(path);
    }
  }
}
