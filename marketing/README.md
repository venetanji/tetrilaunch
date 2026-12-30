# Apex marketing artifact

Build from the repository root with `node scripts/build-marketing.mjs`. The
Worker output is **marketing/dist**. It is a separate, dependency-free
static site adapted from the existing branded landing page and real gameplay
screenshots. The explicit file allowlist is the distribution boundary: no game
bundle, audio, manifest, checkout, native installer, or hidden full-game route
is copied. Native/desktop game builds remain unchanged.

The existing Cloudflare Pages integration builds from `app/` and publishes
`app/dist`. Pages sets `CF_PAGES=1`, so `npm run build` there emits the same
marketing allowlist into that output directory. Local app builds still build
the full game; `npm run build:game` selects it explicitly. Native packaging
continues to use `build:native`.

The homepage and /about describe the game, show screenshots, and present store
availability. The separate browser demo reuses School plus the first bay of Tier 1 in its own
bounded artifact. It is not copied here or linked as play from this Steam-facing
landing page; an onward playable link has not been approved by the reviewer.

## Store readiness

Use the [Apple download badge](https://developer.apple.com/assets/elements/badges/download-on-the-app-store.svg)
first in the hero, followed by the inverse Steam logo from the games section of
[Valve’s branding assets](https://partner.steamgames.com/doc/marketing/branding).
The Steam SVG is the white horizontal mark from steam_brandAssets.eps exported as paths.
Keep both images local and preserve their proportions. The platform list leads with Steam.
Use https://store.steampowered.com/app/5270760/Tetrilaunch/ and the region-neutral
https://apps.apple.com/app/tetrilaunch/id6807063851 so Apple can select the storefront.
Android remains a non-interactive pending card
until its specific public listing is verified. Do not substitute a generic
store homepage or GitHub Releases (which would bypass the paid desktop store).

Existing TestFlight and Android closed-testing entry points remain under a
collapsed, explicitly labeled testing section. They are not public store links.
The original privacy and terms documents use the site’s reading styles and
home navigation. A build test checks that the policy text stays identical.
The marketing-specific support page
explains the browser transition, retained local saves, lack of automatic save
transfer, and the existing support email for prior web purchase/account help.
The native support source is unchanged.

Before deployment, the owner must confirm how previous web buyers can resolve
purchase access and account requests. Keeping backend APIs and local saves is
not itself a customer-access or entitlement migration plan. This draft makes no
refund, automatic store entitlement, or save-transfer promise.

## Old PWA migration

Keep /sw.js deployed at the historical root service-worker URL. The replacement
has no fetch handler and imports no game code. On activation it removes only the
exact Workbox default precache for that registration scope, unregisters itself,
and navigates its controlled tabs to the marketing site (preserving legal/help
pages). It never touches localStorage, IndexedDB, or unrelated caches. The tiny
first-party retire-pwa.js nudges an existing root /sw.js registration to update;
new visitors receive no service worker. The /sw.js response must not be cached
by a proxy; _headers specifies no-store.

A browser that stays offline cannot receive this replacement. Already downloaded
code cannot be retroactively revoked, and an old tab can still run until its
browser receives and activates the update. Verify this migration online with an
old PWA profile before any production rollout. No production deployment is part
of this change.

Every generated HTML document includes a tetrilaunch-build meta tag with the
full Git commit SHA. build.json exposes the same revision and artifact type for
staging smoke checks. Unknown routes return 404, not the game or an SPA fallback.

`node --test marketing/build.test.mjs` exercises the basic artifact boundary.
The repository-level marketing tests cover the detailed distribution and browser
migration behavior. Run the existing app validation gates before pushing.

## Website artwork

The homepage shares the transparent logo and flying TV icon with the Steam library.
The 7∶3 panorama and 1200 × 630 social card come from the same campaign artwork.
The four gallery panels are web copies of Steam PC captures sunset, 05, 06 and 09.
For replacements, export 1440 × 810 WebP files from those captures and check each
caption against the action shown. Keep the uncropped HUD and avoid annotations.

The bottom skyline comes from the native Launch Bay skyline. The Launch Pad
diagram uses the intact keyboard and bumper from the top of the native cargo
sheet, at (240, 0, 480, 120) and (720, 0, 360, 240). Its shape follows the
first room in the game's fit_rooms.rs. Revealing it only moves two pictures.
It runs without a game runtime, audio, an account or a gameplay session.
