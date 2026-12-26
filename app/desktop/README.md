# Desktop shell (Electron)

> The current workflows package Rust by default. See the [release checklist](../../docs/NATIVE.md) for testing, upload controls and outstanding migration work. The shell instructions below apply to the previous version.

Runs the built game in a real desktop window, including the Steam achievement
bridge. Steam publication and live persistence testing are separate steps.

```
npm --prefix desktop ci # from app/, once — this package's deps are its own,
                        # so `npm install` in app/ never provisions them
npm run desktop         # from app/ — runs the existing dist/
npm run desktop:build   # rebuilds dist/ in native mode first
npm run desktop:dist    # rebuilds, then packages for THIS platform
```

If the first launch dies with a missing-binary error, the provisioning step ran
but Electron's download didn't — see the postinstall gotcha below.

## Why its own package

Electron's binary is ~245 MB and lands **inside** `node_modules`, unlike
Playwright — the other heavyweight here — whose browsers live in a shared cache
outside it (`playwright` + `playwright-core` are only ~13 MB of `app/node_modules`).
Installing Electron into `app/` would take that tree from ~293 MB to ~670 MB, and
`app/node_modules` is the one worktrees junction and CI installs. So it lives in
`app/desktop/` with its own `package.json` and its own `node_modules`, which
`.gitignore`'s trailing-slash-free `node_modules` rule already covers at any depth.

npm has no real dependency *groups* — `optionalDependencies` installs by default,
and an optional `peerDependency` would keep the version out of the lockfile — so a
separate package is the honest mechanism, and it matches how `app/` already
relates to the repo root.

## Why a custom `app://` scheme rather than `file://`

Not stylistic. `file://` breaks two things, both quietly:

- **Sound.** Effects load through `fetch()` so they can reach `decodeAudioData`
  (`src/lib/audio.ts`), and Chromium blocks `fetch()` against `file://`. Music
  uses `new Audio()` and would have survived, so the failure mode is a game with
  a soundtrack and no effects — which reads as a mixing bug, not a protocol one.
- **The save.** Settings, player name and all meta-progression live in
  `localStorage` (`src/lib/store.ts`). `file://` documents get an opaque origin,
  so the store is unreliable across launches and can vanish.

A registered standard scheme gives the page a real, stable origin
(`app://tetrilaunch`) and restores both. The leaderboard then works with no
client change: `apiBase()` in `src/lib/api.ts` treats any non-worker host as
remote and points at production, whose `/api` responses are CORS-open.

## Why the `--mode native` bundle

The same reason the Capacitor shell uses it (see `vite.config.ts`): a service
worker inside a shell that already ships every asset caches local files against
local files and buys nothing, while adding a stale-code hazard that has already
shipped the previous build twice on Android. On Steam the argument is sharper —
Steam owns updating, and a worker outliving a depot update would silently run old
code with nothing to evict it.

## Packaging

`electron-builder.yml` produces three desktop packages. Release CI signs and
notarizes the macOS package; Windows remains unsigned and Linux has no platform
code-signing step:

| Platform | Target | Artifact |
| --- | --- | --- |
| Windows | NSIS, per-user, x64 | `Tetrilaunch-<version>-win-x64-setup.exe` |
| macOS | dmg + zip, x64 and arm64 | `Tetrilaunch-<version>-mac-<arch>.dmg` / `.zip` |
| Linux | AppImage, x64 | `Tetrilaunch-<version>-linux-x86_64.AppImage` |

A fourth target, `dir`, is declared in each platform block and produces no
installer at all — just the **unpacked application directory** the installers
are made from, which is the artifact a Steam depot wants. `npm run
desktop:dist:steam` from `app/` builds only that (and runs the desktop
monetization check over the bundle first); `store/steam/README.md` pins the
per-platform paths. Measured on x64 Linux: `release/linux-unpacked/`, 71 files,
315 MB, `tetrilaunch` at the root, and no AppImage beside it.

Output goes to `release/` (gitignored). `npm run desktop:dist` from `app/`
builds the `--mode native` bundle first and then packages; `desktop:dist:win`,
`:mac` and `:linux` pin the platform. Cross-building is limited: a dmg needs
macOS, and a Windows installer built from Linux needs Wine — which is why CI
runs one runner per platform rather than three targets on one.

### Where the game bundle goes

`app/dist/` is a **sibling** of this package in the checkout and a **child** of
it once packaged. `files:` in `electron-builder.yml` maps `../dist` to `dist`
inside the asar; `main.js` branches on `app.isPackaged` and resolves one or the
other. Nothing is staged or copied into this directory, so `app/dist/` stays
the single build output the PWA and Capacitor also read.

The web bundle and audio stay inside the ASAR. The main-process Steam bridge,
sandboxed preload and achievement catalog are also archived. Native Steamworks
modules and their shared libraries live in `app.asar.unpacked`; each platform
also places its Steam redistributable beside the launch executable. The
afterPack verification hook checks the assembled artifact, including exact
catalog equality, and refuses any `steam_appid.txt`. Historical measurements
below describe the shell before Steamworks was added.

### Signing

What each platform does about it:

- **Windows.** SmartScreen shows "Windows protected your PC" on first run of
  the installer. More info → Run anyway. Only an EV code-signing certificate
  removes this, and reputation is per-certificate, so it will come back on the
  first build after buying one.
- **macOS release CI.** The app and dmg are signed with a **Developer ID
  Application** certificate, use the hardened runtime, and are notarized by
  Apple. Their bundle ID is `com.tetrilaunch.game`, matching the Apple-team App
  ID used by iOS. Local builds intentionally fall back to the ad-hoc signature
  described below rather than requiring release credentials on every Mac.
- **Linux.** AppImages have no signing story to fail. `chmod +x` and run.

One subtlety worth not undoing: `mac.identity` is `"-"`, not `null`. `null`
skips `codesign` entirely, and an *unsigned* arm64 Mach-O will not exec at all
on Apple Silicon — the build would be dead on arrival on every recent Mac.
`"-"` is the ad-hoc identity: no certificate, no authority, but a real
signature, which is what arm64 requires.

The macOS workflow requires these six secrets, and they live in the
**`desktop-build` environment** — not at repository level. Same reasoning as
`android-build` and `ios-build`: an environment can carry protection rules a
repo secret cannot. `desktop.yml`'s packaging job is bound to it with
`environment: desktop-build`; **a job without that binding reads every one of
these as the empty string** and fails at the guard as though nothing were ever
configured. That is not a hypothetical — it is how the v1.0.4 desktop build
failed.

| Secret | Value |
| --- | --- |
| `MACOS_CERTIFICATE` | Base64-encoded `.p12` containing the Developer ID Application certificate and private key |
| `MACOS_CERTIFICATE_PASSWORD` | Password used when exporting that `.p12` |
| `MACOS_SIGNING_IDENTITY` | The certificate name **without** the `Developer ID Application:` prefix, e.g. `Example Ltd (TEAMID)` — electron-builder prepends the cert type itself and errors if you include it |
| `ASC_API_KEY_P8` | Base64 of the App Store Connect API key (`.p8`) — **the same value `ios-build` holds** |
| `ASC_API_KEY_ID` | That key's ID, e.g. `2X9R4HXF34` — same as `ios-build` |
| `ASC_API_ISSUER_ID` | The issuer UUID from the same page — same as `ios-build` |

Only the first three are new. The last three are the credential `ios.yml`
already uses to upload to TestFlight: `notarytool` accepts an App Store Connect
API key in place of an Apple ID and app-specific password, so a Developer ID
release needs no second credential invented for it. Environment secrets are not
shared between environments, so the values still have to be *copied* into
`desktop-build` — but there is nothing new to create.

Preferring the API key is not only about reuse. An app-specific password hangs
off a personal Apple account and stops working the moment that password changes
or the entry is revoked, which surfaces as a release failing notarization months
after anyone touched this workflow.

`APPLE_ID`, `APPLE_APP_SPECIFIC_PASSWORD` and `APPLE_TEAM_ID` are **not** used
here, and adding the first two back would actively break things: app-builder-lib
tests for that pair before looking for an API key, so setting either one commits
it to a path it cannot then complete.

The certificate is a **Developer ID Application** one — the certificate type
for software shipped outside the Mac App Store, and *not* the Apple
Distribution certificate `ios-build` uses. Only the Apple Developer Program
**Account Holder** can create one; Admins cannot. The team is capped at five,
and revoking one invalidates the signature on builds already in the wild, so
treat it as long-lived.

#### Producing the `.p12` without a Mac

Keychain Access is the usual route and is not the only one — nothing here
needs a Mac. Everything Mac-only (`codesign`, `stapler`, the notarization
submission) happens on the CI runner; locally you only ever handle files.

```bash
# The private key. Apple never sees this file; losing it means a new cert.
openssl genrsa -out developerID.key 2048

# The CSR to upload at developer.apple.com → Certificates → + →
# Developer ID Application. Download the .cer it returns.
openssl req -new -key developerID.key -out developerID.certSigningRequest \
  -subj "/emailAddress=you@example.com/CN=Your Name/C=US"

# That .cer is the public half only, in DER. Convert it,
openssl x509 -inform DER -in developerID_application.cer -out developerID.pem

# fetch Apple's intermediate — see below for why,
curl -O https://www.apple.com/certificateauthority/DeveloperIDG2CA.cer
openssl x509 -inform DER -in DeveloperIDG2CA.cer -out DeveloperIDG2CA.pem

# and bundle key + leaf + chain together.
openssl pkcs12 -export -legacy \
  -inkey developerID.key \
  -in developerID.pem \
  -certfile DeveloperIDG2CA.pem \
  -out DeveloperIDApplication.p12 \
  -passout pass:CHOOSE_A_PASSWORD
```

Two flags in that last command are the ones that save a debugging session:

- **`-certfile`** puts Apple's intermediate in the bundle. Without it the
  `.p12` imports cleanly and then `codesign` cannot build a chain to a trusted
  root — an error that names neither the intermediate nor the cause. A `.p12`
  exported from Keychain Access on a Mac carries the chain already, which is
  why this trap is invisible in the usual instructions.
- **`-legacy`** picks the PKCS#12 encryption macOS's `security import` accepts.
  OpenSSL 3 defaults to AES-256, which it has been known to refuse.

Then encode it without line wraps:

```bash
base64 < DeveloperIDApplication.p12 | tr -d '\n'
```

`MACOS_SIGNING_IDENTITY` is the certificate's Common Name **with the
`Developer ID Application:` prefix stripped off**. electron-builder prepends
the certificate type itself and throws `InvalidConfigurationError: Please
remove prefix "Developer ID Application:"` if the prefix is present — so the
full CN, which is what a first attempt naturally reaches for, is exactly the
value that fails. From the PEM above:

```bash
openssl x509 -in developerID.pem -noout -subject
# subject=UID=ABCDE12345, CN=Developer ID Application: Example Ltd (ABCDE12345), ...
# -> MACOS_SIGNING_IDENTITY = Example Ltd (ABCDE12345)
```

Take the `CN=` value and drop the leading `Developer ID Application: `. Its
parenthesised suffix is also `APPLE_TEAM_ID`.

Setting all six, given the values above:

```bash
gh api -X PUT repos/:owner/:repo/environments/desktop-build   # once, if it does not exist

base64 < DeveloperIDApplication.p12 | tr -d '\n' |
  gh secret set MACOS_CERTIFICATE --env desktop-build
gh secret set MACOS_CERTIFICATE_PASSWORD       --env desktop-build
gh secret set MACOS_SIGNING_IDENTITY           --env desktop-build

# The App Store Connect trio, same values already in ios-build.
base64 < AuthKey_XXXXXXXXXX.p8 | tr -d '\n' |
  gh secret set ASC_API_KEY_P8 --env desktop-build
gh secret set ASC_API_KEY_ID                   --env desktop-build
gh secret set ASC_API_ISSUER_ID                --env desktop-build
```

Then rehearse with a `workflow_dispatch` of `desktop.yml` before tagging: it
builds and signs identically but creates no release, so a wrong certificate
costs a re-run rather than a half-published release.

The workflow fails before packaging if any secret is missing; it never silently
publishes an ad-hoc build as a signed release.

### Icons

Three committed sets, all generated by `npm --prefix desktop run icons` from
`app/resources/icon.png`, the flying television used in the mobile listings.
Regenerate when the source art changes. The Rust desktop packager reads
the 1024 px PNG for macOS, the 256 px PNG for Linux and the ICO for NSIS.

- `build/icon.png`, 1024² — the macOS source; electron-builder derives the
  `.icns` from it.
- `build/icon.ico`, seven frames (16–256) — hand-built rather than left to
  electron-builder's automatic conversion, which emits a lone 256px frame and
  leaves Explorer to downscale it to the 16px the taskbar draws.
- `build/icons/`, seven sized PNGs (16–512) — a directory, because
  electron-builder only fans a source out into sizes when converting an
  `.icns`. Pointing `linux.icon` at the 1024² png installed exactly
  `hicolor/1024x1024`, which is not a size the icon theme spec lists.

The generator wants `sharp`, which is a dependency of `app/`, not of this
package — run `npm ci` in `app/` first.

### Versioning

`desktop/package.json` and `app/package.json` must carry the same version;
`npm --prefix desktop run check:version` asserts it and every `dist` script
runs it first. In CI the tag is checked against that version rather than
written into the build, because electron-builder bakes the number into the NSIS
uninstall entry, the macOS `Info.plist` and the AppImage's desktop entry — so a
tag that disagreed with the committed version would ship an app that disagrees
with the repo. Bump both files, commit, then tag — in that order: the bump
commit has to be an ancestor of the tag, because the check fails the tag
outright when it names a version the tagged commit does not carry (v1.0.3 was
tagged against a committed 1.0.2 and all three OS jobs stopped there).

### CI

`.github/workflows/desktop.yml` builds all three on a matrix and publishes to a
GitHub Release. A `workflow_dispatch` is the dry run — same build, artifacts
attached to the run, never a release, however the dispatch was pinned. Only the
release job holds any write permission.

**THE THREE PLATFORMS ARE INDEPENDENT ON A TAG.** Pushing `v1.2.3` starts
desktop.yml, ios.yml and android.yml separately, each on its own `push: tags`
trigger, and none of them can cancel another. That is a change: android.yml had
no tag trigger of its own, and this workflow's release job ran
`gh workflow run android.yml --ref <tag> -f publish=true` to start it. The
dispatch worked, and it made the Play upload a downstream consequence of
packaging three desktop installers — the step sat inside a job that is
`needs: package` with no `always()`, so a single failed leg skipped it — no
release, no installers, **and no Android build at all**, while ios.yml shipped
the same tag to TestFlight and nothing anywhere reported that Play had been
left out. Eleven of this workflow's eighteen runs have failed (the last three
on macOS signing and notarization; run 18 needed three attempts), so the leg
that takes the Play upload down with it is the leg that fails most. The tag is the one thing all three platforms genuinely share, so
the tag is what each of them now listens to. See android.yml's header for why
it could not simply keep the `release: published` trigger as well: there, two
events for one release is two `versionCode`s, and Play never gives one back.

A release still starts one of two ways, and this workflow handles both:

- **Someone pushes a `v*` tag.** This workflow creates the release and uploads
  the installers into it.
- **A human publishes a release** from the GitHub UI, which creates the tag on
  the way. Both `push` and `release: published` are listed as triggers, so one
  release may run this workflow twice; the publish step is create-or-upload, so
  the second run attaches the same assets to the release the first one made.

  A UI publish reaches android.yml and ios.yml too, through the tag it creates
  rather than through `release: published`. The run history is unambiguous about
  this: runs 11 and 12 of this workflow are one v1.0.4 release, a `push` and a
  `release` one second apart, and v1.0.5 — a plain `git push` of the tag — is
  run 16 with no `release` twin. Both paths raise the tag `push`, which is why
  one tag trigger per workflow is enough, and why android.yml must not also
  carry `release: published`: that would make a UI publish two Android runs and
  two `versionCode`s for one release.

The `.aab` lands as a workflow artifact for a human to upload to Play, exactly
as it did before; it is not attached to the public release.

### When a leg fails on a tag

**Re-run the failed job on the tag's own run.** Actions → the red run → *Re-run
failed jobs*. A re-run keeps the original event, so `event_name` is still `push`
and the release job's gate still passes.

**A fresh `workflow_dispatch` cannot rescue a tag**, however carefully it is
pinned: the release job is `if: github.event_name != 'workflow_dispatch' && …`,
which is deliberate ("a dispatch never publishes, however it was started") and
means a dispatch will package everything and publish nothing. If the run itself
is gone — deleted, or past its retention — re-tag rather than dispatch: delete
the tag and the release, fix the cause, and push the tag again.

Android and iOS need nothing from you here. They ran off the same tag and are
unaffected by whatever the desktop matrix did, which is the entire point of the
paragraph above. Their own recovery is the same shape — re-run the failed job on
the tag run — with one wrinkle: android.yml's publish gate accepts a dispatch
whose `publish` box is ticked, so a lost Android run *can* be re-driven by hand
from the Actions tab at the tag ref. That spends a second `versionCode`, which
is why it is a box and not a default.

**Before tagging, rehearse the macOS leg.** It is the leg with the failure
record, the six secrets and the 45-minute clock, and a `workflow_dispatch` of
this workflow builds and signs identically while creating nothing. Confirm the
six `desktop-build` secrets are populated the same way — nothing else in the
repo will tell you they are missing until a tag does.

## Known gotchas

- **Electron's postinstall may not fire.** On npm 11 the binary download was
  skipped on first `npm install`, leaving `node_modules/electron` without its
  `dist/` or `path.txt`. Reproduced again on npm 10.9.7 during the packaging
  work, so it is not one npm's bug. Fix: `cd node_modules/electron && node
  install.js`. The CI workflow checks for `path.txt` and runs that itself,
  because packaged against a missing binary the failure surfaces minutes later
  and looks like an electron-builder problem.
- **Range requests are not honoured.** `protocol.handle` returns whole files, so
  `<audio>` seeking re-reads a track rather than seeking into it. Harmless for
  local playback; matters if anything ever resumes music mid-track.
- **One instance at a time when debugging.** A second launch with
  `--remote-debugging-port` will not bind the port and CDP silently attaches to
  the older window.

## Steam achievements

`steamworks.js` 0.4.0 is a pinned runtime dependency, used only in the main
process. The sandboxed preload exposes one method:

```ts
window.steam.unlockAchievement(apiName: string): Promise<boolean>
```

The handler validates the top-level `app://tetrilaunch` sender and catalog ID.
It returns true when Steam already records the achievement or accepts an
activation and StoreStats request. This is local SDK acceptance; the binding
has no server persistence acknowledgement callback. Failures return false and
are retried from local earned progress. The renderer retains context isolation
and has no Node access or generic IPC.

`desktop:dist:steam` uses `electron-builder.steam.yml` to mark its manifest
`steamBuild: true`; only that packaged channel can call RestartAppIfNecessary.
The desktop Actions workflow selects the same config only for a dispatch with
`steam_upload: true`, preserving all platform installer and signing options.
The regular installer scripts never request Steam relaunch. Missing Steam
leaves normal gameplay available. App ID `5270760` is supplied explicitly, so
no local app ID file is needed. The overlay is not enabled or performance
validated. Steam Auto-Cloud uses account JSON in explicit Steam builds (see
`../../docs/STEAM-AUTO-CLOUD.md`); live sync validation and configuration are still owed.
Auto-update remains unimplemented; `publish: null`
continues to suppress update manifests.

The Windows native addon imports `VCRUNTIME140.dll`; Electron's Windows x64
distribution does not supply it. Enable and publish Microsoft's Visual C++
2015-2022 x64 Common Redistributable in Steamworks **Installation >
Redistributables** before Windows playtesting. Direct-download installations
also need Microsoft's runtime for Steam achievement support. Loading without
that runtime returns an unavailable bridge and keeps normal gameplay available.
See the evidence and clean-Windows verification requirement in
[docs/STEAM.md](../../docs/STEAM.md).

Run `npm --prefix desktop test` from `app/` for IPC, retry, SDK acknowledgement
and real ASAR fixture checks. The packaging hook verifies the produced archive
and unpacked libraries on every desktop build. See
[docs/STEAM.md](../../docs/STEAM.md) for remaining live checks and
[the achievement assets](../../store/steam/achievements/) for CSVs and icons.

## Measured (2026-08-26, on the reference Windows box)

Frame pacing median **8.30 ms**, p95 **8.40 ms** (~120 fps, flat). SFX decode
0.9 s @ 48 kHz. Music track loads at 126.5 s. `localStorage` persists across
launches. Leaderboard returns live production JSON from the `app://` origin.
DualSense enumerates as `mapping: "standard"`, 18 buttons, 4 axes.

## Measured (2026-08-27, packaging, x64 Linux under Xvfb)

AppImage **157 MB**, asar **33.2 MB** around a 32 MB `app/dist/` — all 54 files
present and byte-identical, root holding only `main.js` and `package.json`.

The packaged app was launched and driven over CDP, which is what the two
paragraphs above about `file://` are ultimately for: it loads
`app://tetrilaunch/index.html` out of the asar (`readyState: complete`, 2
canvases, 9 font faces), `fetch()` of `/audio/fx/bombArm.mp3` returns
`200 audio/mpeg` and `decodeAudioData` yields 0.90 s @ 44.1 kHz, `localStorage`
is writable, and the containment check still answers `403` to
`/%2e%2e%2f%2e%2e%2fetc%2fpasswd` — the encoded form, which survives URL
normalisation and is the only kind that reaches the handler as `..`. The
unpackaged `npm run desktop` path was probed the same way and answers
identically, which is the point of the `app.isPackaged` branch.

Not tested here: the Windows and macOS packages. This container has no Wine and
no macOS, so NSIS and the dmg are built for the first time by CI.
