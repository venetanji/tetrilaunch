// A tag must describe the game and every package that can ship it, including
// the previous mobile shell that can still be selected for a recovery build.
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";

const HERE = dirname(fileURLToPath(import.meta.url));
const read = async (p) => JSON.parse(await readFile(resolve(HERE, "..", p), "utf8"));

const desktop = await read("package.json");
const app = await read("../package.json");

const fail = (message) => {
  // GitHub Actions renders this as an annotation on the run; a plain shell
  // shows it as an ordinary line. Both read fine.
  console.error(`::error::${message}`);
  process.exit(1);
};

if (desktop.version !== app.version) {
  fail(
    `desktop/package.json is ${desktop.version} but app/package.json is ${app.version}. ` +
      `They ship as one product — bump both.`,
  );
}

for (const prefix of ["", "../"]) {
  const lock = await read(prefix + "package-lock.json");
  if (lock.version !== app.version || lock.packages?.[""]?.version !== app.version) {
    fail(`${prefix}package-lock.json must match ${app.version} at both roots`);
  }
}

const rustFile = (file) => readFile(resolve(HERE, "../../../prototypes/native-bay", file), "utf8");
const packageFields = (toml) => Object.fromEntries(
  [...toml.matchAll(/^(name|version)\s*=\s*"([^"]+)"/gm)].map(([, key, value]) => [key, value])
);
const cargo = packageFields((await rustFile("Cargo.toml")).split(/^\[/m)[1]);
const locked = (await rustFile("Cargo.lock")).split("[[package]]")
  .map(packageFields).find((pkg) => pkg.name === "tetrilaunch-bay");
if (cargo.name !== "tetrilaunch-bay" || cargo.version !== app.version || locked?.version !== app.version) {
  fail(`Rust manifest and lockfile must match app version ${app.version}`);
}

const tag = process.env.RELEASE_TAG;
if (tag) {
  const expected = `v${app.version}`;
  // The suffix belongs only to an explicitly dispatched iOS beta. Keep
  // the marketing version numeric and leave all other tag checks exact.
  const prefix = expected + "-testflight.";
  const valid = process.env.TESTFLIGHT_BETA === "true"
    ? tag.startsWith(prefix) && /^[1-9][0-9]*$/.test(tag.slice(prefix.length))
    : tag === expected;
  if (!valid) {
    fail(
      `tag ${tag} does not match the committed version ${app.version} (expected ${expected}). ` +
        `Check the release commit and tag before publishing.`,
    );
  }
  console.log(`version ${app.version} matches tag ${tag}`);
} else {
  console.log(`version ${app.version} (Rust, app, desktop and lockfiles agree)`);
}
