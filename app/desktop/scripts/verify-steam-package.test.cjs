const assert = require("node:assert/strict");
const test = require("node:test");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const asar = require("@electron/asar");
const vm = require("node:vm");
const { createRequire } = require("node:module");
const yaml = require("js-yaml");
const { verifySteamPackage } = require("./verify-steam-package.cjs");

test("configured file collection includes only the achievement catalog at its packaged path", async (t) => {
  const { getFileMatchers } = require("app-builder-lib/out/fileMatcher");
  const { computeFileSets, getDestinationPath } = require("app-builder-lib/out/util/appFileCopier");
  const desktopDir = path.resolve(__dirname, "..");
  const config = yaml.load(await fs.readFile(path.join(desktopDir, "electron-builder.yml"), "utf8"));
  const catalogMapping = config.files.find((entry) => typeof entry === "object" &&
    entry.from.includes("store/steam/achievements"));
  const destination = await fs.mkdtemp(path.join(os.tmpdir(), "tetrilaunch-catalog-mapping-"));
  t.after(() => fs.rm(destination, { recursive: true, force: true }));
  const matchers = getFileMatchers({ files: [catalogMapping] }, "files", destination, {
    defaultSrc: desktopDir, macroExpander: (value) => value, customBuildOptions: {}, globalOutDir: destination,
  });
  const fileSets = await computeFileSets(matchers, null, { info: { areNodeModulesHandledExternally: true } }, false);
  const collected = fileSets.flatMap((fileSet) => fileSet.files.map((file) =>
    path.relative(destination, getDestinationPath(file, fileSet)).split(path.sep).join("/")));
  assert.deepEqual(collected, ["steam-achievements/catalog.json"]);
});

async function packaged(t, change = {}) {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), "tetrilaunch-steam-package-"));
  t.after(() => fs.rm(root, { recursive: true, force: true }));
  const source = path.join(root, "source");
  const output = path.join(root, "linux-unpacked");
  const resources = path.join(output, "resources");
  const catalog = [{ apiName: "FIRST_CONTRACT", name: "First Contract" }];
  const files = {
    "main.js": "require('./steam-achievements.js')",
    "preload.js": "sandboxed preload",
    "steam-achievements.js": "main-process bridge",
    "steam-save.js": "account save storage",
    "steam-achievements/catalog.json": JSON.stringify(change.catalog ?? catalog),
    "package.json": JSON.stringify({ dependencies: { "steamworks.js": "0.4.0" }, steamBuild: true }),
    "node_modules/steamworks.js/index.js": "native loader",
    "node_modules/steamworks.js/dist/linux64/steamworksjs.linux-x64-gnu.node": "native module",
    "node_modules/steamworks.js/dist/linux64/libsteam_api.so": "redistributable",
    ...change.files,
  };
  if (change.omit) delete files[change.omit];
  for (const [relative, content] of Object.entries(files)) {
    const target = path.join(source, relative);
    await fs.mkdir(path.dirname(target), { recursive: true });
    await fs.writeFile(target, content);
  }
  await fs.mkdir(resources, { recursive: true });
  await asar.createPackageWithOptions(source, path.join(resources, "app.asar"), {
    unpack: "**/steamworks.js/dist/**/*",
  });
  await fs.writeFile(path.join(output, "libsteam_api.so"), "redistributable");
  const options = {
    appOutDir: output, platform: "linux", arch: "x64", productFilename: "Tetrilaunch",
    expectedCatalog: catalog, steamBuild: true,
  };
  return { output, resources, catalog, options, verify: () => verifySteamPackage(options) };
}

test("packaged bridge verifies actual archived payload and unpacked native dependencies", async (t) => {
  const built = await packaged(t);
  assert.deepEqual(built.verify(), { achievements: 1, platform: "linux", arch: "x64", steamBuild: true });
});

test("packaged bridge rejects an omitted native redistributable", async (t) => {
  const built = await packaged(t);
  await fs.unlink(path.join(built.resources, "app.asar.unpacked/node_modules/steamworks.js/dist/linux64/libsteam_api.so"));
  assert.throws(built.verify, /libsteam_api\.so/);
});

test("packaged bridge rejects stale or missing allowlist rows", async (t) => {
  const built = await packaged(t, { catalog: [{ apiName: "EXAMPLE" }] });
  assert.throws(built.verify, /catalog/);
});

test("packaged bridge rejects steam_appid.txt inside the archive or beside the executable", async (t) => {
  const archived = await packaged(t, { files: { "steam_appid.txt": "5270760" } });
  assert.throws(archived.verify, /steam_appid\.txt/);
  const loose = await packaged(t);
  await fs.writeFile(path.join(loose.output, "steam_appid.txt"), "5270760");
  assert.throws(loose.verify, /steam_appid\.txt/);
});

async function useWindowsAsar(t) {
  const filename = require.resolve("@electron/asar/lib/filesystem");
  const moduleRequire = createRequire(filename);
  const moduleExports = {};
  vm.runInNewContext(await fs.readFile(filename, "utf8"), {
    exports: moduleExports, Buffer,
    require: (name) => name === "path" ? path.win32 : moduleRequire(name),
  }, { filename });
  const filesystemFor = (archive) => {
    const filesystem = Object.create(moduleExports.Filesystem.prototype);
    filesystem.header = asar.getRawHeader(archive).header;
    return filesystem;
  };
  t.mock.method(asar, "listPackage", (archive) => filesystemFor(archive).listFiles());
  t.mock.method(asar, "statFile", (archive, member) => filesystemFor(archive).getFile(member));
  const extractFile = asar.extractFile;
  t.mock.method(asar, "extractFile", (archive, member) => {
    filesystemFor(archive).getFile(member);
    return extractFile(archive, member.replaceAll("\\", "/"));
  });

  // Use Windows member paths while mapping absolute temp paths to this host.
  const windowsPath = {
    ...path.win32,
    join(...parts) {
      const joined = path.win32.join(...parts);
      return path.posix.isAbsolute(parts[0]) ? joined.replaceAll("\\", "/") : joined;
    },
  };
  const verifierFilename = require.resolve("./verify-steam-package.cjs");
  const verifierModule = { exports: {} };
  const verifierRequire = createRequire(verifierFilename);
  vm.runInNewContext(await fs.readFile(verifierFilename, "utf8"), {
    module: verifierModule, console, JSON, __dirname,
    require: (name) => name === "node:path" ? windowsPath : verifierRequire(name),
  }, { filename: verifierFilename });
  return verifierModule.exports.verifySteamPackage;
}

test("packaged bridge accepts Windows ASAR listings and nested native member lookups", async (t) => {
  const built = await packaged(t);
  const verifyWindows = await useWindowsAsar(t);
  assert.deepEqual({ ...verifyWindows(built.options) }, { achievements: 1, platform: "linux", arch: "x64", steamBuild: true });
});

test("Windows ASAR listings still reject missing required files", async (t) => {
  const verifyWindows = await useWindowsAsar(t);
  for (const missing of ["main.js", "preload.js", "steam-achievements/catalog.json"]) {
    const built = await packaged(t, { omit: missing });
    assert.throws(() => verifyWindows(built.options), (error) => error.message === `Steam package missing ${missing}`);
  }
});

test("Windows ASAR listings still reject a nested steam_appid.txt", async (t) => {
  const built = await packaged(t, { files: { "nested/steam_appid.txt": "5270760" } });
  const verifyWindows = await useWindowsAsar(t);
  assert.throws(() => verifyWindows(built.options), /steam_appid\.txt must not ship in archive/);
});

test("Windows ASAR member lookups still reject missing unpacked native libraries", async (t) => {
  const built = await packaged(t);
  const verifyWindows = await useWindowsAsar(t);
  await fs.unlink(path.join(built.resources, "app.asar.unpacked/node_modules/steamworks.js/dist/linux64/libsteam_api.so"));
  assert.throws(() => verifyWindows(built.options), /libsteam_api\.so/);
});

test("workflow only marks explicit Steam uploads and preserves all macOS signing arguments", async (t) => {
  const workflow = yaml.load(await fs.readFile(path.resolve(__dirname, "../../../.github/workflows/desktop.yml"), "utf8"));
  const scenarios = [
    { event: "workflow_dispatch", upload: true, steam: true },
    { event: "workflow_dispatch", upload: false, steam: false },
    { event: "push", upload: true, steam: false },
    { event: "release", upload: true, steam: false },
  ];
  const { preview, package: release } = workflow.jobs;
  const build = release.steps.find(step => step.run?.endsWith("/package.sh"));
  const sign = release.steps.find(step => step.run?.endsWith("/macos.sh distribution"));
  assert.deepEqual(preview.steps.find(step => step.run === build.run), build);
  assert.equal(sign.if, "runner.os == 'macOS'");
  assert.equal(preview.environment, undefined);
  assert.equal(release.environment, "desktop-build");
  assert.equal(JSON.stringify(preview).includes("secrets."), false);
  const stage = release.steps.filter(step => step.name?.includes("depot") || step.name === "Archive Steam content");
  assert.equal(stage.length, 2);
  for (const scenario of [...scenarios, { event: "pull_request", upload: true, steam: false }]) {
    await t.test(scenario.event + " steam_upload=" + scenario.upload, () => {
      const context = { github: { event_name: scenario.event }, inputs: { steam_upload: scenario.upload } };
      const evaluate = expression => vm.runInNewContext(expression.replace(/^\$\{\{|\}\}$/g, ""), context);
      for (const step of [build, sign]) assert.equal(evaluate(step.env.STEAM_DEPOT_BUILD), scenario.steam);
      for (const step of stage) assert.equal(evaluate(step.if), scenario.steam);
      assert.equal(evaluate(release.steps.find(step => step.name === "Upload native installers").if), !scenario.steam);
    });
  }
  for (const key of ["MACOS_CERTIFICATE", "MACOS_CERTIFICATE_PASSWORD", "MACOS_SIGNING_IDENTITY",
    "ASC_API_KEY_P8", "ASC_API_KEY_ID", "ASC_API_ISSUER_ID"]) {
    assert.equal(sign.env[key], "$" + "{{ secrets." + key + " }}");
  }
  const script = await fs.readFile(path.resolve(__dirname, "../../../prototypes/native-bay/desktop/macos.sh"), "utf8");
  assert.match(script, /flags\+=\(--timestamp --options runtime\)/);
  assert.match(script, /codesign --sign "\$identity" "\$\{flags\[@\]\}" "\$app"/);
  assert.match(script, /codesign --force --sign "\$identity" --timestamp "\$dmg"/);
  assert.match(script, /notarytool submit[\s\S]*?--wait/);
  assert.match(script, /stapler validate/);
});
test('packaged payload rejects omitted Auto-Cloud save implementation',async t=>{
 const built=await packaged(t,{omit:'steam-save.js'});
 assert.throws(built.verify,/steam-save/);
});

test("TestFlight-only tags require explicit iOS dispatch and cannot trigger other packages", async () => {
  const { spawnSync } = require("node:child_process");
  const version = require("../package.json").version;
  const release = "v" + version;
  const beta = release + "-testflight.1";
  const readWorkflow = async name => yaml.load(await fs.readFile(
    path.resolve(__dirname, "../../../.github/workflows", name + ".yml"), "utf8"));
  const [desktop, android, ios] = await Promise.all(["desktop", "android", "ios"].map(readWorkflow));
  for (const workflow of [desktop, android, ios]) {
    assert.deepEqual(workflow.on.push.tags, ["v*", "!v*-testflight.*"]);
  }
  const flight = ios.jobs.testflight;
  assert.equal(flight.environment, "ios-build");
  const check = flight.steps.find(step => step.env?.RELEASE_TAG);
  const value = (expression, ref, event, publish, capacitor = false) => vm.runInNewContext(
    expression.replace(/^\$\{\{|\}\}$/g, ""), {
      github: { ref, event_name: event }, inputs: { publish, capacitor },
      startsWith: (text, prefix) => text.startsWith(prefix),
      contains: (text, part) => text.includes(part),
    });
  const tag = "refs/tags/" + beta;
  for (const job of [desktop.jobs.package, android.jobs.bundle]) {
    assert.equal(value(job.if, tag, "workflow_dispatch", true), false);
    assert.equal(value(job.if, "refs/tags/" + release, "push", false), true);
  }
  assert.equal(value(flight.env.PUBLISH, tag, "workflow_dispatch", true), true);
  assert.equal(value(flight.env.PUBLISH, tag, "workflow_dispatch", false), false);
  assert.equal(value(flight.env.PUBLISH, tag, "push", false), false);
  assert.equal(value(flight.env.PUBLISH, "refs/heads/main", "workflow_dispatch", true), false);
  assert.equal(value(flight.env.PUBLISH, "refs/tags/" + release, "push", false), true);
  assert.equal(value(check.env.TESTFLIGHT_BETA, tag, "workflow_dispatch", true), true);
  assert.equal(value(check.env.TESTFLIGHT_BETA, tag, "workflow_dispatch", true, true), false);
  for (const [ref, allow, ok] of [[beta, true, true], [beta, false, false], [release, false, true],
    [release + "-testflight.0", true, false], [beta + ".extra", true, false], ["v0.0.0-testflight.1", true, false]]) {
    const result = spawnSync(process.execPath, [path.join(__dirname, "check-version.mjs")], {
      env: { ...process.env, RELEASE_TAG: ref, TESTFLIGHT_BETA: String(allow) }, encoding: "utf8",
    });
    assert.equal(result.status, ok ? 0 : 1, ref + " " + result.stdout + result.stderr);
  }
});
