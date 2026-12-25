# Native scrapyard parity

Compare the runnable application at staging `18b5bcf` with the Rust yard at `cc266cb`. Follow the [native roadmap](https://github.com/venetanji/tetrilaunch/pull/261) through local gameplay before considering platform distribution. Start at the front door with an empty profile. A route only counts when it is accessible by real controls and its result reaches the next screen.

## Implementation sequence

1. **Establish one authoritative game.** The four-bay prototype uses 120 Hz Rapier fixed joints and a calibrated impulse threshold. The shipping game uses Matter, every pair of bodies, variable stretch, a material belt and mode-specific triggers. They give different contacts. Port the rules directly into Rust. Use the TypeScript game only during development to measure expected deals, solver output, level values, decisions and receipts. No script engine, web view or server runs in the product. Compare actual contact outcomes separately from numerical configuration. Keep the original benchmark as a control.
2. **Read the real cargo.** Drive previews, shots and partial fragments from the live belt, shapes, poses and surviving constraints. Only volatile has a flame. Test soft and hard hits, press contact, welds, thawing, magnetism, slag, gold, tiny and bulk loads, line removal and paid demolition. Reuse the accepted seven sprites, backgrounds and music.
3. **Finish the route.** Derive the same ten bays at each of ten tiers, seeded hazards, material drafts, double picks, carry, refits after 3, 6 and 9, Final Inspection, score, retries, seals and tier claims. Compare the shown offer with the next live level. Never reward a result twice.
4. **Finish the profile.** Offer School and direct entry, drills, the daily Contract board including pattern and setpiece objectives, all ten systems, slots, stow and uprate, Guide, achievements, local records, Skydeck and Tier S. Keep practice and real progression separate. Exercise switching profiles and restoring after a restart. On a write error, stop play until the save can be retried.
5. **Verify the native product.** Drive the actual binary through keyboard, pointer and controller actions. Compare original rule outputs on seeded games. Test at 1280×720 with and without effects and run the full app gate. Record remaining differences explicitly.
6. **Separate compatibility work.** Verify physical controllers, Steam, cloud migration, online scores, accounts, purchases, other operating systems and release packaging on their real targets. No live save import, production writes, distribution changes or claims about those services based on offline tests.

## Evidence for this port

| Check | Result | Scope |
| --- | --- | --- |
| Original game compared with Rust | 2,000 level and hazard cases including 500 Finals and 500 Skydeck setups | Original parity baseline. The native Deep Run now introduces Rebar in Tier 1 and Cryo in Tier 3 |
| Daily generator comparison | 1,320 tickets over ten UTC dates, tiers 1–11 and twelve slots | Ticket fields, wall, queue, materials, wind and objectives. Retry seed 140 |
| `physical_flight_school` | All ten flights, school Contract, purchase, Final Exam and entry to Deep Run | Real shots, real receipts and an initially empty native pilot |
| `physical_deep_run` | Ten sales, 668 launches, 265 rows, $3,625 against $3,575, first seal | Seed 140. Rebar Contract, three Fuel Levies, four Shift Cuts and Rush Order. A fixed input policy per bay, no retries or grants |
| `play_the_ladder_by_menu_through_all_ten_tier_claims` | 100 bays and ten claims | Supplied receipts isolate routing and accounting. This does not prove physical wins on all tiers |
| Pointer aim | Seven shapes × four rotations × three sizes × three lofts, floor and wall, both 120 Hz phases in gusts | Center the rotated outline on a reachable cursor. The reference solver stays in tests for the original shot replays |
| Original Pattern audit | 17,200 generated tickets, 429 of 1,685 distinct inventories measured | The original reports two nonpacking tiny Salvage inventories and zero unproven deals. This measures the reference game only |
| Live window | Yard, School, aim and launch, daily board, contract, pause, back and practice belt | 1280×720 Linux X11, keyboard and mouse. Stick curves and bindings have unit tests |

## Remaining acceptance work

The Rapier solver reproduces the measured free-flight samples and uses the reference mass, inertia and bond limits. It still resolves contacts differently from Matter. Pin more collision traces and replay a representative sample of the eight Pattern variants with live shots. A generated tiling can be geometrically valid and difficult to land. Verify every higher tier and the roof on actual hardware before claiming identical difficulty. Run the hardware and service checks in steps 5–6 separately. The standalone game keeps local profiles. The optional Steam path has an account-specific native career and local records. Live Steam Cloud, achievements and overlay checks still require the partner test environment.
