// Rebuild the Steam store and library kit from the three launch illustrations.
// The mint and amber title uses a seven-row alphabet at two character widths.
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const root = fileURLToPath(new URL("../../store/steam/art/", import.meta.url));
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

// The panoramic illustration centers the television inside the library
// crop. Steam draws the transparent title independently at lower left.
// The portrait crop keeps sky above the antenna for the stacked title.
async function capsule(name, width, height, titleWidth = 0, titleY = 0.5) {
  const vertical = height > width;
  const art = vertical
    ? "launch-portrait"
    : width / height > 3
    ? "launch-wide"
    : "launch";
  const scene = sharp(root + "source/" + art + ".png").resize(width, height, {
    position: name === "vertical" ? "top" : "center",
  });
  const layers = [];
  if (titleWidth) {
    const w = Math.round(width * titleWidth);
    const label = await sharp(lettering).resize(w).png().toBuffer();
    layers.push({
      input: label,
      left: vertical ? Math.round((width - w) / 2) : 0,
      top: Math.round(height * titleY - (w * 9) / 32),
    });
  }
  if (name === "page-background") {
    layers.push({
      input:
        Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}">
      <linearGradient id="fade" x2="0" y2="1"><stop stop-opacity=".42"/><stop offset=".65" stop-opacity=".48"/><stop offset="1" stop-opacity="1"/></linearGradient>
      <rect width="100%" height="100%" fill="url(#fade)"/></svg>`),
      top: 0,
      left: 0,
    });
  }
  await scene
    .composite(layers)
    .png()
    .toFile(root + name + ".png");
}
await capsule("main", 1232, 706, 0.46, 0.46);
await capsule("header", 920, 430, 0.46, 0.47);
await capsule("small", 462, 174, 0.455);
await capsule("vertical", 748, 896, 0.97, 0.256);
await capsule("library-capsule", 600, 900, 1, 0.2);
await capsule("library-header", 920, 430, 0.46, 0.47);
await capsule("library-hero", 3840, 1240);
await capsule("page-background", 1438, 810);
await capsule("event-header", 1920, 622, 0.405);
await capsule("event-cover", 800, 450, 0.46, 0.46);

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
