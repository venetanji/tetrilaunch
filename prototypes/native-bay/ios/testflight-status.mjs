// Read the uploaded build only. Do not change groups or submit for review.
import { sign } from "node:crypto";
import { readFileSync } from "node:fs";
import { homedir } from "node:os";
import { setTimeout as sleep } from "node:timers/promises";

const { ASC_API_KEY_ID: kid, ASC_API_ISSUER_ID: iss, GITHUB_RUN_NUMBER: build } = process.env;
const { version } = JSON.parse(readFileSync(new URL("../../../app/package.json", import.meta.url)));
const key = readFileSync(homedir() + "/private_keys/AuthKey_" + kid + ".p8");
const url = new URL("https://api.appstoreconnect.apple.com/v1/builds");
url.search = new URLSearchParams({
  "filter[app]": "6807063851",
  "filter[preReleaseVersion.version]": version,
  "filter[version]": build,
  include: "buildBetaDetail",
});

const encode = obj => Buffer.from(JSON.stringify(obj)).toString("base64url");
function authorization() {
  const iat = Math.floor(Date.now() / 1000);
  const header = encode({ alg: "ES256", kid, typ: "JWT" });
  const claims = encode({ iss, iat, exp: iat + 300, aud: "appstoreconnect-v1" });
  const input = header + "." + claims;
  const signature = sign("sha256", Buffer.from(input), { key, dsaEncoding: "ieee-p1363" });
  return "Bearer " + input + "." + signature.toString("base64url");
}

console.log("Checking TestFlight " + version + " (" + build + ")");
for (let attempt = 0; attempt < 25; attempt++) {
  if (attempt) await sleep(30000);
  const response = await fetch(url, {
    headers: { Authorization: authorization() }, redirect: "error", signal: AbortSignal.timeout(15000),
  });
  if (response.status === 429 || response.status >= 500) continue;
  if (!response.ok) {
    console.log("::warning::Uploaded. Unable to read Apple processing status (HTTP " + response.status + ").");
    break;
  }
  const { data, included } = await response.json();
  const item = data.find(b => b.attributes.version === build);
  if (!item) {
    console.log("Waiting for the uploaded build to appear in App Store Connect.");
    continue;
  }
  const detail = included?.find(d => d.id === item.relationships?.buildBetaDetail?.data?.id)?.attributes;
  const state = item.attributes.processingState;
  console.log("Processing", state, "Internal", detail?.internalBuildState, "External", detail?.externalBuildState);
  if (state === "INVALID" || state === "FAILED" || detail?.internalBuildState === "PROCESSING_EXCEPTION") {
    console.log("::error::Apple rejected the uploaded build. Check App Store Connect before retrying.");
    process.exitCode = 1;
    break;
  }
  if (state === "VALID" && detail?.internalBuildState && detail.internalBuildState !== "PROCESSING") break;
  if (attempt === 24) console.log("::warning::Apple processing is still pending. Do not upload a duplicate.");
}
