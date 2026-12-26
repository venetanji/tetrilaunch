// Rebuild the Steam store and library kit from the unlettered illustration.
// The mint and amber title uses a seven-row alphabet at two character widths.
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const root = fileURLToPath(new URL("../../store/steam/art/", import.meta.url));
const dusk = root + "source/dusk.png";
const alphabet = {
  T: ["1111111", "1111111", "0011100", "0011100", "0011100", "0011100", "0011100"],
  E: ["111111", "111111", "110000", "111110", "110000", "111111", "111111"],
  R: ["111110", "111111", "110011", "111110", "111100", "110110", "110011"],
  I: ["11111", "11111", "01110", "01110", "01110", "11111", "11111"],
  L: ["110000", "110000", "110000", "110000", "110000", "111111", "111111"],
  A: ["011110", "111111", "110011", "111111", "111111", "110011", "110011"],
  U: ["110011", "110011", "110011", "110011", "110011", "111111", "011110"],
  N: ["110011", "111011", "111011", "111111", "110111", "110111", "110011"],
  C: ["011111", "111111", "110000", "110000", "110000", "111111", "011111"],
  H: ["110011", "110011", "110011", "111111", "111111", "110011", "110011"],
};
function line(text, x, y, step, palette, depth) {
  const rows = Array.from({ length: 7 }, (_, i) => [...text].map((c) => alphabet[c][i]).join("0"));
  let shadow = "",
    extrusion = "",
    face = "";
  const rect = (x, y, w, h, color) =>
    `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${color}"/>`;
  rows.forEach((row, j) =>
    [...row].forEach((cell, i) => {
      if (cell === "0") return;
      const a = x + i * step,
        b = y + j * 31;
      shadow += rect(a - 15, b - 15, step + 30, 88, "#0b0a20");
      extrusion += rect(a, b + 20, step + 0.25, 31.25, depth);
      face += rect(a, b, step + 0.25, 31.25, palette[j]);
      if (rows[j - 1]?.[i] !== "1") face += rect(a, b, step, 5, "#fff7df");
      if (rows[j + 1]?.[i] !== "1") face += rect(a, b + 24, step, 7, palette[7]);
    })
  );
  return shadow + extrusion + face;
}
const lettering =
  Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="2560" height="1440" viewBox="0 0 1280 720">
  <g transform="translate(109 91) scale(.946 1) skewX(-6)">
    ${line(
      "TETRI",
      0,
      0,
      33,
      ["#c6ffe7", "#a5ffe5", "#87efda", "#74e3cf", "#5dddc9", "#49cbbd", "#3fbfb9", "#2f91a4"],
      "#275071"
    )}
    ${line(
      "LAUNCH",
      0,
      263,
      29,
      ["#ffec99", "#ffe37e", "#ffda62", "#ffcc54", "#ffb947", "#ffa139", "#ff9034", "#e4582b"],
      "#932d3a"
    )}
  </g></svg>`);
const logo = await sharp(lettering).resize(1280, 720).png().toBuffer();
await sharp(logo).toFile(root + "library-logo.png");

// In portrait the illustration sits below the title. Paint the extra sky
// behind it and blend just the continuous upper edge into the original.
async function capsule(name, width, height, { brand = true, fade = false } = {}) {
  const vertical = height > width;
  const sceneHeight = Math.min(height, Math.round(width * (vertical ? 0.79 : 3 / 7)));
  const scene = vertical
    ? sharp(dusk).extract({ left: 1380, top: 0, width: 1701, height: 1344 })
    : sharp(dusk);
  const layers = [];
  if (sceneHeight === height) {
    // Preserve the complete launch in panoramic slots. Leave the left
    // side clear for the separate Steam library logo.
    const sceneWidth = Math.round((height * 7) / 3);
    const left = width - sceneWidth;
    const skyWidth = left + Math.round(sceneWidth * 0.23);
    const sky = sharp(dusk).extract({ left: 0, top: 0, width: 1200, height: 1344 });
    const alpha =
      Buffer.from(`<svg width="${sceneWidth}" height="${height}" xmlns="http://www.w3.org/2000/svg">
      <linearGradient id="a"><stop stop-opacity="0"/><stop offset=".04" stop-opacity="0"/><stop offset=".22" stop-opacity="1"/></linearGradient>
      <rect width="100%" height="100%" fill="url(#a)"/></svg>`);
    layers.push({
      input: await sky.resize(skyWidth, height, { fit: "fill" }).png().toBuffer(),
      top: 0,
      left: 0,
    });
    layers.push({
      input: await scene
        .resize(sceneWidth, height)
        .ensureAlpha()
        .composite([{ input: alpha, blend: "dest-in" }])
        .png()
        .toBuffer(),
      top: 0,
      left,
    });
  } else {
    const top = height - sceneHeight;
    const stars = Array.from({ length: 130 }, (_, i) => {
      const x = (i * 317) % 997,
        y = (i * i * 31) % 442;
      const opacity = (i % 9) * 0.065 + 0.1;
      return `<rect x="${x}" y="${y}" width="2" height="2" fill="#dfbfff" opacity="${opacity}"/>`;
    }).join("");
    const backdrop = Buffer.from(`<svg width="${width}" height="${height}" viewBox="0 0 1000 ${
      (height * 1000) / width
    }" xmlns="http://www.w3.org/2000/svg">
      <defs><linearGradient id="night" x2="0" y2="1"><stop stop-color="#11112d"/><stop offset=".6" stop-color="#30205f"/></linearGradient></defs>
      <rect width="100%" height="100%" fill="url(#night)"/>${stars}</svg>`);
    const alpha =
      Buffer.from(`<svg width="${width}" height="${sceneHeight}" xmlns="http://www.w3.org/2000/svg">
      <linearGradient id="a" x2="0" y2="1"><stop stop-opacity="0"/><stop offset=".15" stop-opacity="1"/></linearGradient>
      <rect width="100%" height="100%" fill="url(#a)"/></svg>`);
    layers.push({ input: backdrop, top: 0, left: 0 });
    layers.push({
      input: await scene
        .resize(width, sceneHeight)
        .ensureAlpha()
        .composite([{ input: alpha, blend: "dest-in" }])
        .png()
        .toBuffer(),
      top,
      left: 0,
    });
  }
  if (brand) {
    const w = Math.round(width * (vertical ? 0.96 : sceneHeight === height ? 0.5 : 0.46));
    const label = await sharp(logo).resize(w).png().toBuffer();
    const left = Math.round(width * (vertical ? 0.02 : 0.013));
    const top = Math.round(((vertical ? height - sceneHeight + width * 0.12 : height) - (w * 9) / 16) / 2);
    layers.push({ input: label, left, top });
  }
  if (fade) {
    layers.push({
      input: Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">
      <linearGradient id="fade" x2="0" y2="1"><stop stop-opacity=".42"/><stop offset=".65" stop-opacity=".48"/><stop offset="1" stop-opacity="1"/></linearGradient>
      <rect width="100%" height="100%" fill="url(#fade)"/></svg>`),
      top: 0,
      left: 0,
    });
  }
  await sharp({ create: { width, height, channels: 3, background: "#11112d" } })
    .composite(layers)
    .removeAlpha()
    .png()
    .toFile(root + name + ".png");
}
await capsule("main", 1232, 706);
await capsule("header", 920, 430);
await capsule("small", 462, 174);
await capsule("vertical", 748, 896);
await capsule("library-capsule", 600, 900);
await capsule("library-header", 920, 430);
await capsule("library-hero", 3840, 1240, { brand: false });
await capsule("page-background", 1438, 810, { brand: false, fade: true });
await capsule("event-header", 1920, 622);
await capsule("event-cover", 800, 450);

// Both PC icons use the same flying television as the phone launcher.
const icon = process.argv[2] || fileURLToPath(new URL("../../store/appstore/icon-1024.png", import.meta.url));
await sharp(icon)
  .resize(256, 256)
  .removeAlpha()
  .png()
  .toFile(root + "shortcut.png");
await sharp(icon)
  .resize(184, 184)
  .removeAlpha()
  .jpeg({ quality: 95, chromaSubsampling: "4:4:4" })
  .toFile(root + "community.jpg");
