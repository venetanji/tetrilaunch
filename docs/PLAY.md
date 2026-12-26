# Google Play — listing, Data safety, and store assets

For the Rust game, start with the [current release checklist](NATIVE.md),
[store assets](#store-assets) and [listing copy](#listing-copy). The earlier
Capacitor notes on accounts, data safety and paywall configuration describe
the old package. Review the current signed app and SDK disclosures before
making store declarations.

| | |
|---|---|
| Package name | `com.tetrilaunch.app` (`prototypes/native-bay/android/app/build.gradle`) |
| Category | Games → Puzzle |
| Orientation | Landscape only |
| Min / target SDK | 24 / 36 |
| Game manifest permissions | `INTERNET`, `VIBRATE` |
| Contact | gio@shicheng.com.hk |

---

## Google Play + RevenueCat purchase setup

The Rust game offers **Trial / Unlock** in the title menu. Android's
[`GameActivity`](../prototypes/native-bay/android/app/src/main/java/com/tetrilaunch/app/GameActivity.java)
looks up the current lifetime package, displays the local price in a native
confirmation and checks the `full_game` entitlement. The trial includes Tiers
1–3 and nine puzzles. The purchase lets the player progress through Tier 10 and
all 30 puzzles.

> The setup notes below cover the previous Capacitor release. Its hosted
> paywall, PWA, test key instructions and release triggers are historical.
> Use the [Rust build and purchase checks](NATIVE.md) for the current game.

### Identifiers that must agree

| Object | Value | Where it is consumed |
|---|---|---|
| Android package | `com.tetrilaunch.app` | Play app, RevenueCat app, release workflow |
| Play one-time product ID | `tetrilaunch_unlimited` | Play and RevenueCat only; permanent after creation |
| RevenueCat entitlement ID | `full_game` | **Exact, case-sensitive** lookup in `src/lib/purchases.ts` |
| RevenueCat offering ID | `default` | RevenueCat's current offering; the app asks for the current paywall |
| RevenueCat package | `$rc_lifetime` | Lifetime product shown on the paywall |

The product ID above is a convention chosen for this app, not
strings compiled into it. The entitlement is different: changing its spelling
in RevenueCat would let a payment succeed without unlocking the app.

The PWA uses the same entitlement through RevenueCat Web Billing. Configure a
web app and lifetime package in the same project, connect its supported payment
provider, and provide its public key as `VITE_REVENUECAT_WEB_KEY` when building
the deployed web bundle. Anonymous web identity is persisted locally; enable
Redemption Links or add account sign-in before advertising cross-device recovery.

### 1. Create the Play app and establish the package

1. In Play Console, create the app as **Tetrilaunch**, game, paid/free as
   intended (the current plan is a free app with a one-time in-app purchase), and
   accept the declarations.
2. Complete the payments profile/merchant setup. A product cannot be made
   available without it.
3. Create an **internal testing** release and upload a signed AAB for
   `com.tetrilaunch.app`. The easiest safe first upload is a manual dispatch of
   **Android build & release**, which builds a signed AAB artifact but does not
   publish it unless its publish box is ticked; download `tetrilaunch-release-bundle` from that run and upload
   `app-release.aab` in Play Console.
4. Finish the minimum blocking dashboard tasks Play reports for that internal
   release, add tester email accounts (or a Google Group), publish the release,
   and save its opt-in URL. A tester must accept that link and install from Play
   for a real Billing test; a sideloaded APK is only useful for the RevenueCat
   Test Store.

Uploading a bundle before wiring RevenueCat is intentional: it proves the
package exists in Play, registers the billing-enabled app/version with Play,
and gives testers a store-installed build. The workflow assigns a monotonically
increasing `versionCode`, so do not repeatedly publish old downloaded artifacts.

### 2. Give RevenueCat Play API access

RevenueCat needs a Google service-account JSON **in its dashboard** to import
products and validate purchases. `PLAY_SERVICE_ACCOUNT_JSON` in GitHub does not
automatically configure RevenueCat; GitHub only passes it to the action that
uploads an AAB.

Recommended: make a separate service account for RevenueCat, then invite its
email under Play Console **Users and permissions** with access limited to
Tetrilaunch and the permissions RevenueCat's credential checker requests. At
the time of setup these normally include viewing app/financial data and
managing orders. Download one JSON key, upload it at
RevenueCat **Project settings → Apps → Tetrilaunch Android → Service
credentials**, verify it, then securely delete the downloaded copy. Follow
RevenueCat's current
[Play service credential guide](https://www.revenuecat.com/docs/service-credentials/creating-play-service-credentials)
for the exact permission list rather than guessing from an old screenshot.

Using the existing upload service account is possible, but then it needs the
union of release and purchase-management permissions and one leaked credential
has a larger blast radius. Do not put a RevenueCat secret API key in GitHub or
the app: only the app-specific public `goog_…` SDK key belongs in the bundle.
Google permission changes can take time to propagate; if RevenueCat's check
fails immediately after a change, wait and retry before recreating everything.

### 3. Create and activate the Play one-time product

In Play Console open **Monetize with Play → Products → In-app products** (or
**One-time products**, depending on the current Console label):

1. Create product ID `tetrilaunch_unlimited` and name it **Tetrilaunch
   Unlimited**. Product IDs cannot be reused or renamed, so check the spelling
   before saving.
2. Configure it as a non-consumable/permanent entitlement, select the
   countries/regions, and set the price. Review Play's converted local prices.
3. Activate the product. A saved draft is not purchasable and commonly
   appears downstream as an empty offering.

The repo does not hard-code price text or currency. Google supplies localized
pricing to RevenueCat and the RevenueCat paywall renders it; paywall copy must
not contain a manually typed price that can disagree by territory.

### 4. Connect the product in RevenueCat

1. In the existing RevenueCat project, confirm the Android app package is
   exactly `com.tetrilaunch.app` and its Play service credentials pass the
   dashboard check.
2. Under **Product catalog → Products**, import
   `tetrilaunch_unlimited` from Google Play. If import cannot find
   it, re-check that the product is active, the package matches, and the
   service account has propagated.
3. Under **Entitlements**, create `full_game` exactly as shown and
   attach the imported product. This is the case-sensitive contract with the
   app.
4. Under **Offerings**, create or select `default`, make it the **Current**
   offering, add package `$rc_lifetime`, and attach the imported product.
5. Build and publish a RevenueCat Paywall for that offering. State clearly that
   this is a one-time purchase, list only the shipped benefits, and include the
   price, Terms and Privacy links, plus a restore path. The app calls RevenueCat's paywall UI rather than
   rendering product buttons itself.
6. In **Project settings → API keys**, copy the Android app-specific public key
   beginning `goog_`. Confirm it is the value already stored as the
   `VITE_REVENUECAT_ANDROID_KEY` secret in GitHub's `android-build`
   environment; replace the secret if the app/project changed. Never substitute
   a `test_` Test Store key in that environment—the bundle verifier rejects it.

### 5. Test the complete path before a production release

Use two distinct tests; passing one does not prove the other:

1. **RevenueCat wiring without Play:** put the Test Store public key in local
   `app/.env`, run `cd app && npm run android:apk:test`, install the debug APK,
   and exercise successful purchase, cancellation, failure, revocation and restore.
   This checks the entitlement spelling, offering and paywall without charging.
2. **Real Google Play sandbox:** publish a signed build to the internal track,
   add the purchasing account to both the internal-test tester list and Play
   Console **Settings → License testing**, accept the opt-in link, and install
   from Google Play. Confirm the paywall shows the expected local price, a test
   purchase activates Full Game, relaunch preserves it, **Restore purchases**
   works after reinstall, a refund/revocation removes it, and RevenueCat shows
   the event for the anonymous customer.

For the first automated internal upload after the manual bootstrap, push a `v*`
tag — that is the workflow's own trigger and the only automated path to the
track — or dispatch **Android build & release** on a `v*` tag with **Publish the
bundle…** enabled. A normal workflow dispatch only builds the AAB artifact. The automation intentionally targets `internal`; promotion to closed,
open or production testing remains a deliberate Play Console action.

### Launch checklist

- [ ] Play one-time product is **active** in every launch
      country, with prices reviewed.
- [ ] RevenueCat service credentials validate, and its Android package is
      `com.tetrilaunch.app`.
- [ ] Product is attached to entitlement `full_game` and package
      `$rc_lifetime` in the **Current** offering.
- [ ] The published paywall describes only benefits present in the release and
      includes required links/disclosures.
- [ ] `android-build` holds the matching public `goog_…` key; no `test_…` key is
      used by the release workflow.
- [ ] Purchase, restore and refund/revocation have been observed from
      a Play-installed internal-test build and in RevenueCat customer history.
- [ ] Play's Data safety, content rating, app access, privacy policy and
      in-app-product declarations are complete before production review.

---

## Store assets

| Placement | Image | File in `store/play/` |
|---|---|---|
| Store icon | 512 × 512 RGBA, opaque square | `icon-512.png` |
| Feature graphic | 1024 × 500 RGB | `feature-graphic-1024x500.png` |
| Full game purchase | 512 × 512 RGB | `iap-full-game-512.png` |
| Phone and tablet gallery | Eight 2400 × 1350 landscape JPEGs | `screenshots-16x9/` |
| Wide phone reference only | Six 2376 × 1080 landscape JPEGs | `screenshots/` |

Use the 16∶9 set for the [Play listing](https://support.google.com/googleplay/android-developer/answer/9866151).
Lead with the shot over Launch Bay, the row clear at Foundry and the Punch
Card puzzle. Keep the wide phone set for reviewing the layout.

The two square masters live in `store/appstore/`. The feature graphic uses
the shared illustration and lettering from `store/steam/art/`. From the
repository root, after installing the app dependencies, run

```bash
node app/scripts/rasterize-assets.mjs --native
npm --prefix app run store:graphics
npm --prefix app run store:copy
node tests/mobile-art.mjs
```

### Capturing screenshots

The galleries were rendered separately for each display in the Rust game
at `17bba11`. A disposable local build used the mobile interface on a virtual
display, with no simulated notch or OS bars. Each JPEG shows the full
framebuffer at its listed resolution. The stills use the regular physics
simulation and real controls, with no captions or device frames added.
These are simulated displays. Check hardware safe areas separately.

For new shots, start a disposable pilot and capture these scenes in order.
The two additional images at the end are for [iPhone and iPad](ios.md#listing-requirements).
The trial ends at Tier 3. Mark later tiers as part of the full game in the listing.

| Frame | Scene | Setup |
|---|---|---|
| 01 | Launch Bay | Tier 2, seed 145, aim after seven shots |
| 02 | Foundry | Tier 3, seed 218, catch the press after nine shots |
| 03 | Punch Card | Tier 4, puzzle 12, line up the opening shape |
| 04 | Cryo Bay | Tier 4, seed 448, nine shots |
| 05 | Workshop | Tier 4, select Bond Emitter |
| 06 | Gravity Well | Tier 4, seed 128, eight shots |
| 07 | Puzzle selection | Tier 4, Assembly Line |
| 08 | Freight Yard | Tier 3, seed 174, six shots |
| 09 | Tier elevator | Select the Foundry floor |
| 10 | Title | Trial player with a pilot licence |

The sample rig uses Launcher Coils I, Reactor Output II and Demolition Rack I.
The gallery shows a mix of trial and full game scenes. Keep the puzzle and
Workshop shots alongside action shots so players can see what they can do
between runs.

---

## Data safety

> Legacy Capacitor reference. Do not submit these answers or the old CSV for
> the Rust package without reviewing the current app and its dependencies.

Play's Data safety form is a **declaration you are held to** — a mismatch
between it and observed network behaviour is an enforcement matter, not a
correction. So these answers are derived from the code, with the source noted.

What actually leaves the device, exhaustively:

| | Where it goes | Code |
|---|---|---|
| Display name, score, level, lines, timestamp | our Worker → D1 | `worker/index.ts`, `lib/api.ts` |
| Purchase / entitlement traffic | Google Play + RevenueCat | `lib/purchases.ts` |
| App user ID — `provider:sub`, when signed in | RevenueCat | `lib/auth.ts`, `lib/purchases.ts` |

And what does not: settings, chosen name, best score and all meta-progression
live in `localStorage` (`lib/store.ts`) and are never transmitted. The playtest
recorder (`lib/telemetry.ts`) is off by default, must be switched on from a
developer console, and **contains no network call at all** — it writes to
`localStorage` and is exported by hand.

There is no analytics SDK, no advertising SDK, no attribution SDK, and since the
fonts were self-hosted there is no third-party request during play either.

### Suggested answers

**Does your app collect or share any of the required user data types?** — Yes.

| Data type | Collected | Shared | Purpose | Optional? |
|---|---|---|---|---|
| Personal info → **Name** | Yes | No | App functionality | **Yes** |
| Personal info → **User IDs** | Yes | No | App functionality + Analytics | **Yes** |
| App activity → **Other actions** | Yes | No | App functionality | **Yes** |
| Financial info → **Purchase history** | Yes | No | App functionality + Analytics | No |

- **Name** covers the leaderboard display name. Play defines Name as including a
  *nickname*, so a player-chosen handle belongs here even though the app never
  asks for a real one. It is sanitised to `[A-Z0-9 _-]` and 12 characters by
  `sanitizeName()`, and the privacy policy explicitly tells players not to use
  their real name.
- **User IDs** covers the RevenueCat app user ID. `appUserIdFor()` builds it as
  `provider:sub` — Google's or Apple's subject for the signed-in player — and
  `identifyPurchasesUser()` hands it to `Purchases.logIn()` on every signed-in
  launch, which is what makes a purchase survive a reinstall and reach a second
  device. That is a durable, non-resettable user identifier transmitted to a
  third party, so it is declared as one. It was missed when sign-in landed, and
  an undeclared collected type is an enforcement matter rather than a
  correction — the same reason this section derives its answers from the code.
  **Optional**, because a player who never signs in never sends it: RevenueCat
  stays on its own anonymous ID, which is not this and is not declarable as a
  user ID. Purposes follow purchase history's, below, since it is the same
  third party doing the same thing with it.
- **Other actions** covers score, level and lines — gameplay stats, submitted
  with the name.
- Both are **optional**: they are transmitted only when the player chooses to
  submit a score. Play has a specific control for this ("Users can choose
  whether this data is collected") and it applies.
- **Shared: No.** Displaying a name on the in-app leaderboard is publication by
  the app, not a transfer to a third party, which is what Play means by shared.
- **Purchase history** is RevenueCat's. Data collected by Google Play billing
  itself is out of scope for the form, but RevenueCat is a third party that
  receives purchase state, so declare it. Cross-checked against RevenueCat's
  Data safety page (2026-08-11): declare it **required** (can't be turned off),
  not ephemeral, with purposes **App functionality + Analytics** — the
  Analytics purpose is theirs (dashboard charts), and omitting it would
  under-declare.
- Nothing goes under **Device or other IDs**. Confirmed by the same RevenueCat
  page: that category applies only when integrations forward advertising
  identifiers (`gpsAdId`, `androidId`), and the app has no integrations. The
  app user ID above is not one of those — it is not resettable and not an
  advertising identifier, which is exactly why it belongs under **User IDs**
  and not here. The two are different questions and the answer to this one is
  still no.

### Account creation: declared as OAuth

`PSL_ACM_OAUTH` is `true`, `PSL_ACM_NONE` is cleared, and
`PSL_ACCOUNT_DELETION_URL` points at `https://tetrilaunch.com/privacy` — the
same page `PSL_DATA_DELETION_URL` uses. **The three rows move together**: Play
makes the deletion URL required the moment an account-creation method is
declared, so clearing one without filling the other is a rejected form.

THE OTHER READING WAS DEFENSIBLE AND LOST ON AUDIENCE. `lib/auth.ts` opens with
"There is no server session and no account database anywhere": no credential is
ever created, signing out leaves nothing behind, and on the architecture
`PSL_ACM_NONE` was literally true. But the declaration is read by a reviewer,
not by the architecture, and everything that reviewer can see says the opposite
— two OAuth buttons, a screen headed "Player Account" with "Sign In" under it,
an endpoint with `account` in its path, and a privacy page of our own with a
section called *Optional player accounts* telling players they can "sign out or
delete the account from Settings → Player Account". A defence that requires
reading `auth.ts` is not available at review time, and the cost of the honest
answer turned out to be zero: the page the required URL wants already existed
and already documented the in-app deletion path.

Nothing about this changes the data types above. Those are declared from what
the app transmits, and the app transmits the same bytes under either answer.

### Security section

- **Encrypted in transit** — Yes. `targetSdk 36` disables cleartext by default,
  the manifest sets no `usesCleartextTraffic` override and ships no
  `network_security_config.xml`, and `capacitor.config.ts` sets
  `androidScheme: "https"` with `allowMixedContent: false`.
- **Users can request deletion** — Yes. Both `/privacy.html` and `/support.html`
  commit to removing a leaderboard entry on request to the contact address.
  Honour it; the form is a commitment.
- **Committed to Play Families policy** — not applicable unless you target
  children; the app is not directed at them.

---

## Listing copy

**App name** (30 max): `Tetrilaunch`

**Short description** (80 max):

```
Fire a TV from a cannon. Stack the scrapyard and make quota by the last beat.
```

**Full description** (4000 max):

```
A television is in the cannon. A keyboard is balanced on the edge of the pile. Can you land the TV in the gap without bringing the whole stack down?

Pull back to aim, rotate your cargo and release to fire. Fill a row and the compactor pays out. Each shot costs money. Even when you hit your quota, one more launch could put you back in the red.

PLAY THE WHOLE SONG

Each of ten bays has its own track. Watch a train race through Freight Yard and the volcanoes wake up in Foundry. Finish the song at or above quota. Already there? Risk another shot for bonus points and scrap, or protect your lead.

BUILD YOUR RIG

Between bays, choose the next hazard. Rebar holds together under pressure. Frozen cargo needs a hit to thaw. A hard landing can set off a volatile piece and take half your pile with it.

Spend scrap on mid-run refits. Bring salvage to the Workshop for permanent upgrades. Fit a stronger reactor, take a demolition charge or save for another slot.

SOLVE 30 SHAPE PUZZLES

The press stops. The clock disappears. You get a fixed set of pieces and one outline to fill. Let the pile settle, undo a shot and try a different angle. Each new tier opens three more puzzles. You can climb the elevator without solving them.

START FREE

Play through Tier 3 and its nine puzzles for free. One purchase gives you access to all ten tiers and all 30 puzzles as you progress. Your pilot's progress is saved on this device.
```

**What's new** (500 max):

```
Launch whole TVs, keyboards and other breakable cargo into ten scrapyards that move to the music. Each bay lasts a full song. Meet your quota on the last beat to move on.

Try 30 optional shape puzzles with a fixed set of pieces and an undo button. New touch controls show where your shot will land. Feel the cannon signal when it's ready on supported devices.

Play through Tier 3 for free. One purchase opens the rest of the ladder as you progress.
```

**Full game purchase description**

```
Continue past Tier 3 and discover all 30 shape puzzles.
```

Run `npm --prefix app run store:copy` to check the four listing fields.
The App Store uses the same full description and release notes.

### Content rating

> The following answers relate to the previous Capacitor release.

The questionnaire is per-territory and generated by the IARC, so the answers
aren't stable enough to record verbatim. The substance:

- No violence, sexuality, profanity, gambling, or user-to-user communication.
- **Digital purchases: yes** — there is an in-app purchase.
- **Shares user location: no. Shares personal info: no.** The leaderboard name
  is user-entered and not tied to an identity; the questionnaire is asking about
  transmitting personal data to third parties, which the app does not do.

Expect an "Everyone" / PEGI 3 style outcome, plus the "In-app purchases" badge
that Play attaches automatically once a product exists.
