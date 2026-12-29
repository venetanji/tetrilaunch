# Native scrapyard game implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let a player start from a fresh profile, master the complete original game in the native scrapyard and play a daily Skydeck run on a high-refresh Linux machine.

**Architecture:** Extend the working native bay. A session owns the route, profile and current run. It derives an immutable bay configuration for both the preview and simulation. The original TypeScript functions generate comparison cases at development time. Native play stays offline and does not require a second runtime.

**Tech Stack:** Current locked Rust project, winit, wgpu, Rapier 2D, CPAL, Symphonia, existing TypeScript game and simulation harness.

**Spec:** [Player journey, visual language and scope](../specs/2026-12-20-native-scrapyard.md)

## Global Constraints

- Reference revision [18b5bcf](https://github.com/venetanji/tetrilaunch/tree/18b5bcf/app) and [native 4376490](https://github.com/venetanji/tetrilaunch/tree/43764905d75bd63d15717cf0f0d5790fc84a2d93/prototypes/native-bay) in [PR #260](https://github.com/venetanji/tetrilaunch/pull/260). This planning branch is docs only. Start implementation in a fresh worktree from current staging. Verify the prototype is present or bring in the reviewed native changes as an explicit prerequisite. PR #260 already includes #259. Avoid applying the same changes twice.
- Preserve 1280×720 logical coordinates, 40 px cells, 120 Hz simulation and interpolated presentation. Target 144 FPS at 1920×1080 on the reference Linux machine. Keep music, rendering and cosmetic randomness independent of outcomes.
- Use `app/src/game/` for original rule filenames below, `prototypes/native-bay/src/` for new Rust module names and repo-relative paths elsewhere. Keep tests beside their Rust modules. All proposed filenames and interfaces describe future work.
- Keep normal progression separate from practice. Ship a runnable build for every milestone. No production profile writes, online scores, merges, store changes or deployments during prototype work.
- Preserve working themes, audio and art rights. Reuse the original assets and tests before commissioning more art. Validate new art without halos, with the FX toggle off and at handheld size.
- Recheck against current staging before each port. Record intentional divergences alongside measurements. Run each task's named test first red, then green. End each task with a scoped commit, a playable exercise and the checks in [Verification](#verification).

## Review Focus

1. Double-confirming the receipt or returning from pause must never pay twice, skip a draft or fire the next shot. See A2 and A3.
2. A rig upgrade shown in a preview must produce exactly those numbers in the next bay. Cancelling must leave both balances unchanged. See A3 and C1.
3. A full rack, legacy profile or interrupted save must never erase ownership or strand the player in school. See C1 and C2.
4. Retrying, restarting or changing date must never mint an extra reward, restore a spent seal opportunity or change an in-progress daily. See B1, C2 and E1.
5. The widest bay, smallest pattern, hottest pile and most violent chain reaction must remain legible, aimable and responsive. See B2, D1–D3 and F1.

---

## Delivery order

| Build | What the player can do | Stop and review |
| --- | --- | --- |
| **A · First refit** | Play Launch Bay → Cargo Dock → Freight Yard → Refit → Assembly Line | Does the upgrade change how bay 4 feels? Is the hazard choice clear? |
| **B · Full shift** | Finish Tier 1 through Compactor Core, with retries and a Final Inspection | Can careful play beat the run? Can spam still coast? |
| **C · Persistent rig** | Start fresh, learn, clear Contracts, buy hardware and open Tier 2 | Can a new player progress without cheats or a dead end? |
| **D · Entire ladder** | Play the remaining tiers, every system, special shipment, Final and Contract variant | Can each material be recognized and countered? Does each build have a reason to exist? |
| **E · Mastery** | Chase seals, play Skydeck and test combinations in Tier S | Do daily rules match across machines and stay separate from progression? |
| **F · Release candidate** | Play across desktop inputs, enjoy all 14 music roles and keep progress safely | Does it hold 144 Hz under pressure? Can an existing player move over safely? |

A → B → C establishes a real progression loop. D expands it in tier order. E requires a complete ladder. Start the art, audio, controller and performance checks in A and repeat as content arrives. Keep distribution work behind the offline game.

## A · First refit

**First playtest scope.** A separate four-bay route with a fresh stock Tier 1 rig, seed 140 available for reproduction and a clean return to the start. Keep quick play unchanged as a comparison. Use the existing palette, console, piston, ring, furnace and junk atlas. Do not build a second physics or rendering engine.

### A1 · Derive real bay rules

**Files.** Create `app/sim/native-reference.ts`, `rules.rs` and `run.rs`. Modify `main.rs`, `sim.rs` and `model.rs`. Use `level.ts`, `run.ts`, `upgrades.ts`, `hazards.ts`, `cannon.ts` and `compactor.ts`.

- [ ] Export deterministic cases from `makeBaseLevel` and `levelForRun` for 10 tiers × 10 bays with bare and stock rigs. Include the opening queue, gravity, launch envelope, wind, joint thresholds, press stops and timing, money, scrap, charges and thresholds. Encode unbounded values explicitly. Generate into temporary storage and compare normalized fields, keeping only small, reviewed expectations in source.
- [ ] Write `rules::tests::stock_openers`. A stock Tier 1 rig has Reactor I. For bays 1–4 assert targets `[1080,1260,1440,1620]`, base row values `[115,125,135,145]`, starting funds `220` before carry, `180` seconds, `20` launch price and zero free test charges. Run `cargo test --locked --release stock_openers` and verify the old single-bay model cannot satisfy it.
- [ ] Add `Run::new(seed: u32, tier: u8, rig: Rig) -> Run`, `level_for_run(run: &Run) -> BayConfig` and `Sim::from_config(seed: u32, cfg: &BayConfig) -> Sim`. Replace the boolean run toggles along this route with named tracks, levels and counters. Put the initial Rig type in run.rs and move it to rig.rs in C1. Keep the prototype controls in practice. Derive rules in original order.

```text
base bay and mark → Skydeck adjustments if applicable → mounted upgrades
→ accumulated hazards → final clause → active standing clauses
→ carry after bay 1 → remaining Bond and Thaw charges
```

- [ ] Port the seeded seven-bag, queue previews, bay wind and press speed normalization. Use one trajectory calculation for the guide and launched center. Isolate visual junk selection from the bag. Re-run the opening assertions and compare the first 28 draws on fixed seeds. Play through bay 4 with gusts and both rotation directions.

### A2 · Sell a bay once and draft the next risk

**Files.** Create `session.rs`, `draft.rs`, `ui.rs` and `ui/receipt.rs`. Modify `main.rs`, `run.rs`, `model.rs`, `art.rs` and `belt.rs`. Trace `app/src/main.ts` through `afterBayClear` and `onStageUpgrade`, plus `hazards.ts` and `preview.ts`.

- [ ] Write `settle_once`. From stock Tier 1, a $1,280 finish against $1,080 with ten lines earns 30 scrap and $150 carry. Two confirmations on the same receipt still produce one advance, one payment and no shot. Run `cargo test --locked --release settle_once`.
- [ ] Define `Session::dispatch(&mut self, action: Action) -> Vec<Event>` and `advance(run: &Run, result: &BayResult) -> Run`. Give each bay attempt an identity. Capture its result and hazard offers at the win boundary. Freeze simulation while the receipt is visible. Stage transitions to Refit when eligible, otherwise Draft, then launch the derived next configuration. Flush held launch inputs across transitions.
- [ ] Use `offers(run: &Run) -> Hand` from the cleared bay. Keep its index in the hand through the refit. In Tier 1 offer Fuel Levy and Shift Cut. Target Rise is retired from live drafts. Show the same two cards by pointer or keyboard. Preview by applying tentative changes to a copy and deriving both configurations. Never re-roll on hover.
- [ ] Pin the first three levy totals at $1, $2, $4 and first three shift cuts at 1, 3, 6 seconds. Compare the choice shown with the next actual shot price and timer. Replay `settle_once` and try focus loss, holding Space and clicking twice during the transition.

### A3 · Make the yard sell a real upgrade

**Files.** Create `refit.rs` and `ui/refit.rs`. Modify `ui.rs`, `session.rs`, `art.rs` and `belt.rs`. Mirror `refitShelf`, `stageTier`, `orderRungs`, `buyUpgrades` and `yardHasStock`.

- [ ] Write `first_refit_receipt` with the reference case below. Run `cargo test --locked --release first_refit_receipt`. Check rejected overspend, stowed hardware, undo, duplicate confirmation, leaving with no purchase and automatic skip at maximum rung.
- [ ] Implement `quote_refit(run: &Run, order: &Order) -> Result<Run, RefitError>`. Validate the entire order before spending. Offer mounted tracks only, Reactor alone at Tier 1. A refit raises I → II for 35 scrap and II → III for 55. Refuse to install from zero. Preserve the staged order until a single Confirm or Cancel.
- [ ] Reuse the HUD font and icon drawing for the workbench. Show mounted part, current and proposed rung, next-bay effect and remaining scrap. Use a single layout for draw, focus and hit testing. Show the next hazard separately, after the yard.
- [ ] Run the test again. Play all four bays for real using earned scrap. Compare the yard receipt to the next HUD. Save a short local recording of the decision and first upgraded sale. Ask for gameplay feedback here before scaling.

**Executable reference case.** I evaluated the original functions at `18b5bcf`. Feed three controlled results into the rules test, each ten rows and $200 over quota. Choose Fuel Levy on all three hands, with the third choice after the shop. Use `newRun(140, [], 0, stockTiers(), 1)`. This is a transaction test. A physical playthrough earns its own totals.

| Bay 4 result after draft | Scrap left | Funds | Base row | Launch | Target |
| --- | ---: | ---: | ---: | ---: | ---: |
| Leave Reactor I | 90 | $370 | $145 | $24 | $1,620 |
| Buy Reactor II | 55 | $430 | $160 | $24 | $1,620 |
| Buy Reactor III | 0 | $490 | $175 | $24 | $1,620 |

## B · Full shift

### B1 · The ten-bay run, retry and Final Inspection

**Files.** Extend `run.rs`, `session.rs`, `draft.rs`, `refit.rs` and `ui/receipt.rs`. Create `finals.rs` and `ui/results.rs`. Compare `run.ts`, `finals.ts`, `app/src/main.ts` and `app/sim/deeprun.ts`.

- [ ] Pin `route_ten_bays`. Expect ordinary decisions after 1–8, a final pair after 9, no draft or refit after 10. Stop at 3, 6, 9 only if stock exists. After a failed attempt the restored snapshot has the original wallet, queue and consumables. The retry counter persists. A retried win still counts toward the tier and cannot win a new seal.
- [ ] Implement `finish_bay(run: &Run, result: &BayResult) -> Transition` and `retry(attempt: &Attempt) -> Run`. Follow the original first-bay restart, loss, quit, pause and late-settling last-shot routes. Prevent duplicate filings with the original `filed` rule. Show the seal consequence before accepting a retry.
- [ ] Implement `final_pair(tier: u8) -> [Clause; 2]`. Start with Rush Order (+$875 target) or Rate Cut (−20% row value). Commit exactly one after the last eligible refit. Apply only to bay 10. Show score as `500 × cleared bays + 100 × lines + max(0, remaining funds)`.
- [ ] Run `cargo test --locked --release route_ten_bays`. Play both final choices, one clean run and one retry. Verify the end receipt matches the complete run, including the last bay.

### B2 · Fix geometry and input before selling larger rigs

**Files.** Extend `sim.rs`, `furnace.rs`, `art.rs`, `junk.rs`, `model.rs`, `belt.rs` and `main.rs`. Create `pieces.rs` and `controls.rs`. Use `pieces.ts`, `engine.ts`, `chute.ts`, `bindings.ts`, `input.ts` and `gamepad.ts`.

- [ ] Pin `geometry_matrix` for 6-, 8- and 10-cell narrow stops, up to 18 open columns, 2/4/5-cube shipments, four rotations and both preview positions. Check every column can be aimed at. Include the extreme open stop at x=560 where the old console occupies part of the field.
- [ ] Replace the shared 14-column assumption in simulation and heat with layout derived from `BayConfig`. Remove fixed four-body assumptions from spawn, seams, collision, removal, capacity, queue and preview. Derive the chute and HUD exclusion area from one layout. Compare the original hold/pull aiming, keyboard trim, controller and mouse bindings.
- [ ] Run `cargo test --locked --release geometry_matrix`. Capture the widest and narrowest stops, test angle/launch prediction in both winds, and check the furnace, aim line and controls at 1280×720, 1280×800 and 1920×1080.

## C · Persistent rig

### C1 · Workshop and profile

**Files.** Create `profile.rs`, `save.rs`, `rig.rs` and `ui/workshop.rs`. Wire into `session.rs` and `rules.rs`. Compare `meta.ts`, `upgrades.ts`, `app/src/lib/store.ts`, `app/src/lib/desktop-save.ts` and `app/sim/slots.ts`.

- [ ] Pin `workshop_round_trip`. A fresh rig has Reactor I, four slots and no salvage. Credit one 15-salvage first clear and spend it to reach Reactor II. The next stock Tier 1 run opens with $280 and $130 per base row. An unmounted purchase goes to the shed on a full rack. Cancelling, insufficient funds, a third permanent rung and an invalid save cannot grant power.
- [ ] Implement `buy(profile: &Profile, item: Purchase) -> Result<Profile, ShopError>`, `safe_rig(profile: &Profile) -> Rig` and `save_profile(profile: &Profile) -> Result<(), SaveError>`. Use the existing install gates, buyable uprates, slot costs 50/70/100/140/180/240 and build costs 20/35/55 against the mark budget. Check ownership before masking stowed tracks. Keep Weather Survey and Scrap Cache. Apply retired unlock refunds once on import.
- [ ] Use a versioned, separate test profile and local settings. Write through a temporary file with recovery from a last-good copy. Prevent a failed write from displaying a completed purchase. Preserve unknown newer saves. Keep the current absence of durable mid-run saves explicit.
- [ ] Run `cargo test --locked --release workshop_round_trip`. Terminate during save in a throwaway directory. Reload, stow and mount, replay a bay and compare the visible rig with the values used by `level_for_run`.

### C2 · Flight School, first Contracts and tier claims

**Files.** Create `school.rs`, `contracts.rs`, `patterns.rs`, `ui/hub.rs` and `ui/contracts.rs`. Modify `profile.rs`, `session.rs`, `sim.rs` and `main.rs`. Follow `school.ts`, `drills.ts`, `meta.ts`, `contracts.ts`, `buildable.ts` and `tiling.ts`.

- [ ] Pin `first_profile_to_tier_two`. Exercise four opening lessons → school Contract → Workshop → five remaining lessons → Final Exam, plus the original direct-entry path. Check the narrow school rescue rule if the Workshop is owed and nothing can be afforded. Do not make a repeatable salvage farm.
- [ ] Implement `board(day_utc: u32, tier: u8, claimed: &Claims, full: bool) -> [Contract; 3]`. Start with Tier 1 line and pattern goals. Use a launch budget or exact inventory, no shot charge or countdown. Prove tiling and playable order before offering a pattern. Let the last shipment resolve. Pin daily page order, cleared stamps, the school exception and replay.
- [ ] Implement `record_clear(profile: &Profile, event: Milestone) -> Award` and `claim_tier(profile: &Profile) -> Option<Profile>`. Count three distinct qualifying Contracts and one qualifying Deep Run win, in either order. Grant 15 salvage each, 60 total before spending. A repeated, off-tier or practice clear pays no extra milestone. Preserve the Tier 10 rollover rule. Keep seal eligibility independent.
- [ ] Run `cargo test --locked --release first_profile_to_tier_two`. Play from a clean profile, quit after each purchase and claim, then return. Confirm the lift offers Tier 2 only when earned and every screen identifies one useful next action.

## D · Entire ladder

### D1 · All ten systems and the industrial yard

**Files.** Extend `rig.rs`, `rules.rs`, `refit.rs`, `sim.rs` and `ui/workshop.rs`. Add `abilities.rs`, `materials.rs` and `ui/drill.rs`. Use `upgrades.ts`, `drills.ts`, `chute.ts`, `game.ts` and `lineClear.ts`.

- [ ] Write `system_matrix` for rungs 0–III. Compare each live, stowed and refitted track to the original, including combinations that hit floors and caps. Add each row below as a separate playable change with its drill or shortest real scenario. Expose a system for purchase only when its mechanic works.
- [ ] Implement `apply_rig(cfg: &mut BayConfig, rig: &Rig)` and `use_tool(sim: &mut Sim, tool: Tool) -> ToolResult`. Follow original charge timing and activation failure rules. Remove prototype free tools from campaign play.

| System | Proof in play |
| --- | --- |
| Reactor Output | Per rung +$60 opening funds and +$15 per row. Rate Cut acts on the upgraded value. |
| Launcher Coils | Per rung +6% speed and 20% wind cancellation. The guide follows the same path. |
| Loader Magazine | −15/30/45% base cooldown before applying live jam scaling. |
| Bay Extension | 14/16/18 open cells and +4/8/12 load allowance at both thresholds. |
| Press Hydraulics | +8/16/24% speed and ×1.6/2.2/2.8 settle assist. Width changes do not stretch the cycle. |
| Bond Emitter | 1/2/3 charges per run. Verify S/Z joint weakening and resistant materials. A refit grants only the difference. |
| Demolition Rack | 2/4/6 per bay. Charge for the shot, keep the queue, pay actual recoveries. III resupplies every 4 lines with a larger and more valuable blast. |
| Thaw Lance | 3 charges per rung per ordinary bay. Preserve remaining charges across Skydeck bays. |
| Impact Cushion | Test just inside and outside the 4/6/8-cell protected range and either side of the adjusted volatile threshold. |
| Incinerator | 25/50/75% relief on eligible flue losses. Other loss routes still charge the correct amount. |

- [ ] Run `cargo test --locked --release system_matrix`. Test losing a shot under the relocated console, caught projectiles and the last affordable bomb. Compare charges and funds before and after a refit. Verify a drill has no effect on live resources.

### D2 · Hazards, materials and Finals

**Files.** Create `belt_rules.rs`. Extend `materials.rs`, `pieces.rs`, `sim.rs`, `draft.rs`, `finals.rs`, `grades.rs` and `furnace.rs`. Read `hazards.ts`, `belt.ts`, `theme.ts`, `finals.ts`, `preview.ts` and `app/sim/systems.ts`.

- [ ] Write `draft_matrix` and `material_matrix`. Generate hands across all marks, decisions, repeated picks and seed boundaries. Capture the cleared bay index before advancing. Check displayed material restrictions against the actual hand. Reproduce any original index discrepancy in the harness before deciding how to resolve it.
- [ ] Port `togglePick` and `applyRatchets`. Use two cards, one pick normally and two at Tier 10. Allow legal doubled choices. Respect the active price ladders, tier offsets, 45-second clock floor, wind and width limits. Special hands after bays 2/5/8 offer Cryo with a numeric alternative at Tier 4 and two materials from Tier 5. Ordinary hands offer at most one material. Check a player can avoid slag.
- [ ] Implement `Belt::next(&mut self) -> Shipment` using the original density credit and weighted draw. Normal ratcheted belts require two ordinary shipments after each special, with total share capped at one third. Apply explicitly declared full-belt exceptions only where prescribed. Keep the preview and actual queue identical.
- [ ] Implement and play one tier group at a time. Give each material a stable silhouette, joint behavior, distinct response to impact or heat, sound and matching draft preview. Validate each pair of Finals with `finalsForTier` and apply on the intended bay only.

| Tier | New challenge | Inspection choices |
| --- | --- | --- |
| 1 | Fuel Levy and Shift Cut | Rush Order / Rate Cut |
| 2 | Crosswind, gusts and Survey | Head Gale / Tail Gale |
| 3 | Sweeper Detail changes speed and space | Double Shift / Tight Gauge |
| 4 | Cryo needs thawing, cold cargo can shatter | Cold Chain / Ice Wall |
| 5 | Rebar resists separation and loads the press | Rebar Run / Cold Weld |
| 6 | Slag occupies a slot without selling. Test bounty and demolition resupply. | Slag Run / Slag Wall |
| 7 | Volatile triggers on hard contact. Bill collateral once and test Cushion. | Powder Keg / Hair Trigger |
| 8 | Tar welds on contact and resists Bond Breaker | Tar Run / Fouled Bay |
| 9 | Magnetic cargo aligns with neighbors | Bled Hydraulics / Haulage Bond |
| 10 | Two picks and the unbreakable capstone | Odd Lots / Full Rebar |

- [ ] Run `cargo test --locked --release matrix` and a long seeded belt trace. Compare offer IDs, material spacing, preview versus actual settings, pressure, clear timing, explosion losses and the end-of-bay receipt. Try every counter with FX disabled.

### D3 · Complete the Contract board and prove solvability

**Files.** Extend `contracts.rs`, `patterns.rs`, `ui/contracts.rs` and `pieces.rs`. Use `contracts.ts`, `tiling.ts`, `buildable.ts`, `app/sim/patterns.ts` and `app/sim/winnability.ts`.

- [ ] Pin `contract_matrix`. Each page has three jobs and one pattern. Test plain, single stock, narrow, full rebar, part load, blackout, guided and wide variants. Cover timed-streak setpieces, standing walls, standard, tiny and bulk queues. Compare tier eligibility including the Skydeck board.
- [ ] Port the bounded tiling generator, independent solution check, buildable ordering and original fallbacks. Match the finite launch budget, zero-waste inventory and blind-preview rule. Keep a cleared page visible until all three stamps are present. Apply free/full access and daily rollover rules through the platform policy.
- [ ] Run `cargo test --locked --release contract_matrix` and `npm run sim:patterns` from `app/` for the reference. Save minimal counterexamples for impossible deals. Play several solution orders with real physics, including the final shot in flight. A mathematical tiling alone is insufficient evidence.

## E · Mastery

### E1 · Skydeck and Tier S

**Files.** Create `skydeck.rs`, `sandbox.rs` and `ui/sandbox.rs`. Extend `session.rs`, `profile.rs` and `ui/hub.rs`. Use `skydeck.ts`, `sandbox.ts`, `run.ts`, `meta.ts` and `app/sim/skydeck.ts`.

- [ ] Pin `mode_isolation`. Nine seals, or ten seals with an unfinished ladder, keep the roof locked. A win after a retry pays its eligible milestone without a seal. Completing a missing seal on a previous floor opens the roof once all conditions hold.
- [ ] Derive the daily run from the UTC date captured at launch. Preserve its day across midnight, mounted rig, reduced scrap, stock-aware refit route, one-pick rule and cumulative clauses starting at bays 4/7/10. Apply the original standing-clause exclusions. Skydeck disallows retry and replaces the chosen final. Check score board and day against `app/src/lib/api.ts`.
- [ ] Move unrestricted selection of bay, tier, upgrades, ratchets, material overrides and compatible finals into Tier S. Preserve its distinct score and discovery rules. Keep test shortcuts behind practice. Neither mode awards ladder progress.
- [ ] Run `cargo test --locked --release mode_isolation`. Reproduce a day on two machines and play across midnight with a controlled clock. Verify the same clauses, no duplicate payouts and separate bests.

## F · Release candidate

### F1 · Asset library, sound, readable motion and controls

**Files.** Extend `art.rs`, `art.wgsl`, `audio.rs`, `furnace.rs`, `junk.rs`, `controls.rs` and `bench.rs`. Create `sprites.rs`, `music.rs`, `ui/guide.rs` and `ui/settings.rs`. Match `run.ts`, `guide.ts`, `bindings.ts`, `app/src/lib/audio.ts`, `app/src/ui/padnav.ts` and `app/src/ui/screens.ts`.

- [ ] Write `presentation_independent`. Replay a seeded input trace with audio available, absent and muted, FX on/off and at different redraw rates. Require identical gameplay results. Verify pointer and controller focus rectangles on every screen, including pause over a staged order.
- [ ] Use the **BFL Studio** art pass from the existing salvage reference. The local `yard-kit` has four frames each for ten system icons, six material blocks and four active numeric hazards. Review in the actual UI before promoting derived assets. Keep raw provider media, prompts and receipts private. Use `sprites.json` to address the 48 px UI sheet and 24 px world sheet, nearest sampling, no filtering bleed. Frame selection must follow presentation time and real events. Never infer damage from a frame.
- [ ] Use frame zero or the first playback frame for still icons. Play one cycle on focus, purchase or use. Drive Cryo from freeze/shatter, Rebar from resisted compression, Slag from heat, Volatile from actual ignition, Tar from contact and Magnetic from attraction. A burning fuse, a crack or a glow must have gameplay meaning. Keep actual separations in Rapier. Check both dark and pale mattes and prevent simultaneous looping across a full pile.
- [ ] Map `app/public/audio/music/` to menu, bays 1–10 and Contract slots 1–3. Feed the audio clock to beat and section cues. Build and audition one cue map per recording, including bay 5 in 5/4. Use the first bay's sky as a reference. Keep the playfield calm, give each bay a distinct landmark and stage a major visual change on each musical transition. Bound decoded music memory and test transitions between tracks, pause, loops and missing output.
- [ ] Carry over existing effects, stingers, music and FX controls, reduced motion, bindings, haptics where supported, pause on focus loss, controller reconnection, contextual Guide and settings. Verify keyboard, pointer and controller-only trips from launch through shop, play, results and back.
- [ ] Run `cargo test --locked --release presentation_independent`. Check the performance matrix below with an active pile and in a complete run. Review cumulative motion, audio fatigue, frame pacing, icon readability and state legibility in a long session.

### F2 · Profiles, services and release boundaries

**Files.** Create `platform.rs`, `achievements.rs` and `ui/scores.rs`. Extend `save.rs`, `profile.rs` and `session.rs`. Read `app/src/lib/{api,auth,platform,purchases,steam,telemetry}.ts`, `achievements.ts`, `store/steam/achievements/catalog.json`, `app/desktop/README.md`, [Steam](../../STEAM.md), [Auto-Cloud](../../STEAM-AUTO-CLOUD.md), [native](../../NATIVE.md) and current release workflows.

- [ ] Pin `offline_profile_isolation` using throwaway fixtures. Handle empty, corrupt, older and newer saves, conflicting copies, offline launch and account switching. Separate local settings and progress. Test import on copies with backup and rollback before any real migration.
- [ ] Implement local bests, mode-specific/day-specific boards and achievements first. Use the current eligibility tests and allowlist. Preserve offline play, privacy choices and opt-out behavior. Read the original app's service contracts before connecting sign-in, account deletion, scores, entitlements or telemetry. Use isolated test accounts and staging endpoints only when authorized.
- [ ] Keep native scores isolated until differences in physics and available builds have been evaluated for competitive fairness. Validate Steam achievements, overlay, per-user save envelope and cloud reconciliation on the target hardware. Verify desktop access separately from mobile free tiers and purchase restoration.
- [ ] Run `cargo test --locked --release offline_profile_isolation`. Smoke-test a clean offline install on Linux and Windows, keyboard/gamepad and handheld. Evaluate macOS and mobile ports separately, including touch, suspended audio, saves and existing platform access. Plan any actual release through the repository's existing reviewed release process.

## Verification

**Baseline.** At `4376490` the empty Tier 5 quick bay won 0/16 fixed, 6/16 random and 15/16 low-gap trials. The 1080p Linux play sample was about 144 FPS. The FX-on 1280×720 serialized benchmark had a 0.524–0.529 ms median and 1.512–1.573 ms p95 in three trials. This single bay lacks the campaign rig and cannot establish ten-bay difficulty.

| Check | Method and decision |
| --- | --- |
| Exact rules | Compare native receipts, progression, prices, queue, charge lifetimes, hand IDs, previews and clamps against the pinned TypeScript functions. Require exact results for fixed inputs. A mismatch needs a documented design decision. |
| Physical feel | Reuse `sweep.rs` and the policies in `app/sim/bots.ts`. Record tier, bay, build, hazard choices, seed, waits, shots, lost cubes, grades, jam time, spend, outcome, retry and loss cause. Compare outcomes across engines. Their rigid-body solvers have different contact behavior. |
| Difficulty | Keep seeds 1–15 and 140 for fast comparisons. Before tuning, add at least 100 paired seeds for representative tiers 1, 5 and 10, stock and legal upgraded rigs. Include a player who waits, aims and uses tools. Show actual full-run clears, reach and losses per bay, time to first purchase and build choices. Check every tier with human runs. Rerun identical cases after each tuning change. |
| Performance | Run three FX-off/on pairs and compare simulation checksums. Log 720-frame windows at 1080p during quiet play, dense jams, volatile cascades, track transitions and an 18-column run. Report average FPS, median, p95, p99, stalls and peak memory. At 144 Hz the nominal interval is 6.94 ms. Check presentation and simulation separately. |
| Player review | At A, C and D hand over a Linux build and one short route to play. Observe when people miss a hazard, fail to understand a shop, win by spamming or lose without knowing why. Correct the responsible rule or visual before widening the scope. |

From `prototypes/native-bay/` on the implementation branch with the prototype present, run the following checks.

```sh
cargo fmt --check && cargo check --locked --release && cargo test --locked --release
cargo clippy --locked --release --all-targets -- -D warnings && cargo build --locked --release
cargo test --release --locked balance_sweep -- --ignored --nocapture
./target/release/tetrilaunch-bay --bench
./target/release/tetrilaunch-bay --fullscreen --fps
```

From `app/`, compare the original at the same mark. Before each push run the repository gate and report new, stale and grown UI baselines. Keep native layout evidence separate from web UI fit.

```sh
npm run sim:balance -- --bays 1,2,3 --seeds 5 --bots middle,lob,flat,lob-rot --mark 1
npm run typecheck && npm test && npm run test:uifit && npm run build
```

Keep each milestone independently playable and reviewable against staging. Preserve the previous passing build and profile fixtures for rollback. A successful local build ends a milestone only after the player-facing route has been exercised.
