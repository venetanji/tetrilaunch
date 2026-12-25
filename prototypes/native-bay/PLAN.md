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

## Full-song timing study

The native soundtrack now puts Neon Pixel Pulse in Bay 9 and Neon Static in Bay 10. The game still uses the original quota clock. The table compares one successful Tier 1 `physical_deep_run` replay (seed 140) with a hypothetical end-of-track deadline. The middle column measures the first time funds reached the target, before settlement. This one route cannot estimate a human win rate.

| Bay | First quota (s) | Song (s) | Song time left at quota (s) |
| --- | ---: | ---: | ---: |
| 1 | 103.76 | 193.60 | 89.84 |
| 2 | 115.09 | 154.72 | 39.63 |
| 3 | 133.68 | 162.36 | 28.68 |
| 4 | 85.32 | 164.45 | 79.13 |
| 5 | 157.64 | 165.89 | 8.25 |
| 6 | 128.42 | 162.05 | 33.63 |
| 7 | 131.58 | 165.01 | 33.43 |
| 8 | 168.03 | 164.33 | −3.70 |
| 9 | 76.38 | 104.73 | 28.35 |
| 10 | 115.05 | 179.73 | 64.68 |

The ten tracks total 26m57s. The replay took 20m27s including settlement and excluding menus. Bay 8 had $2,219 of $2,340 at the last beat. Bay 9 would require 72% more quota per second than its uncut 180s Tier 1 clock and 37% more than its 144s Tier 10 clock. Shift Cut further reduces those clocks. Removing it would change the hazard draft and the relative cost of other picks.

The local `--song-run` playtest scales the net target by the track duration and uses Shift Cut to raise the required earning rate. A deterministic 120 Hz clock counts down even with audio muted or unavailable. The balance after the last tick's press determines the outcome and carry. Spending below quota puts the win back at risk. The first crossing marks where to start counting extra rows for the receipt. Each row pays once, including 100 points and 2 scrap for refits, or 1 scrap on the Skydeck. Verify with `cargo test --release --locked song` and `cargo test --release --locked physical_song_run -- --ignored --nocapture`. Measure completion rate, time after quota and scrap across tiers before changing the default ladder.

## Remaining acceptance work

The Rapier solver reproduces the measured free-flight samples and uses the reference mass, inertia and bond limits. It still resolves contacts differently from Matter. Pin more collision traces and replay a representative sample of the eight Pattern variants with live shots. A generated tiling can be geometrically valid and difficult to land. Verify every higher tier and the roof on actual hardware before claiming identical difficulty. Run the hardware and service checks in steps 5–6 separately. The standalone game keeps local profiles. The optional Steam path has an account-specific native career and local records. Live Steam Cloud, achievements and overlay checks still require the partner test environment.
