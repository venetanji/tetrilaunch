# Tetrilaunch · The full native scrapyard

**Product proposal · 20 December 2026**  |  [Implementation plan](../plans/2026-12-20-native-scrapyard.md)

Keep the feel of the [playable Linux build at 4376490](https://github.com/venetanji/tetrilaunch/tree/43764905d75bd63d15717cf0f0d5790fc84a2d93/prototypes/native-bay). Build the original game around it. The player should learn to land a shipment, find a reason to risk another shot, spend the proceeds on their machine and see that machine change how the next bay plays.

## The first evening

1. **Enter the yard.** The selected tier lights up on a factory lift. A short route to Flight School sits alongside the option to play directly. The current Tier 5 test bay remains a quick way to experiment.
2. **Earn an upgrade.** A first Contract pays 15 salvage. The Workshop shows the stock Reactor at I and lets the player uprate it to II. On a fresh Tier 1 rig, that changes Launch Bay from $220 to $280 and the base row from $115 to $130. A lamp on the machine shows the installed rung.
3. **Take a Deep Run.** After the first sale, the press retracts. The console prints the receipt and offers two hazard cards. Choose between more expensive shots and less time. The next bay preview shows the actual consequence. Each choice lasts for the run.
4. **Refit at the yard.** After bay 3, the machine stops for a scrap purchase if there is still a rung to buy. Refitting happens before confirming the next hazard. The player can compare, undo or leave with their scrap. The new part animates into the rig and affects bay 4.
5. **Finish the shift.** A Final Inspection choice sets up bay 10. A clear advances the tier objective. Winning without a retry stamps a seal. The lift shows exactly what remains to open the next floor.

This is the target experience. The first development build starts directly in a short Deep Run to test steps 3 and 4. It needs no completed profile or debug wallet.

## What players keep

| Resource | Earned and spent | Lifetime |
| --- | --- | --- |
| Funds | Row sales and demolition recoveries, launches, lost cargo, quota | Bay. Up to $150 surplus carries forward. |
| Scrap | Normally 2 per line plus 10 per completed bay. Buys refits after 3, 6 and 9 when the shelf has stock. | Current run |
| Salvage | Three qualifying first-clear Contracts plus the first qualifying Deep Run win pay 15 each. Buys permanent upgrades, slots and unlocks. | Profile |
| Hardware | Start with Reactor I. Own, mount or stow systems. Four slots grow to ten. Workshop purchases reach II. Refits reach III. | Ownership persists. Refit rungs expire. |
| Tiers and seals | Complete both objectives, then claim the tier. Winning a tracked run without retries earns its seal independently. | All ten tier completions and all ten seals open Skydeck. |

A new campaign starts at Tier 1. The prototype's hardest decisions belong in the ladder. Keep unrestricted tuning in practice and Tier S. Protect the distinction between player skill and purchased power through the original build budget, offer rules and mode-specific scoring.

## Art direction and interaction

| Place | What moves | What stays legible |
| --- | --- | --- |
| Lift and hub | The car rises one stop when a tier is claimed. Unsealed floors retain an empty stamp socket. | Selected floor, three Contract lights, one run light, seal, next action |
| Active bay | Bent seams shear, piston lamp hits the beat, heat climbs under supported scrap. A jam slows the reload ring. | Junk silhouette, aim dots, gun state, money, time and load. Keep instruction text off the playfield. |
| Draft and Final | Two paper work orders slide from the press. Selecting one updates a single before/after strip. | The actual cost or effect on the next bay. Show a second pick socket on Tier 10. |
| Refit | A short service stop with the mounted machine in view. Rungs light tentatively before purchase. | Scrap available, staged total, remainder, next bay changes and one confirmation |
| Workshop | A cutaway of the player's rig with a mounted rack and a shed. Installing a part changes its sprite. | Salvage, available slots, budget, why an item is locked and what it does |
| Contracts and School | Three job tickets or one interactive demonstration. A cleared ticket stays stamped until its page turns. | Shape supply, objective, progress and retry. Show one new mechanic at a time. |

Use the current pixel grid, dark outlines, warm steel and cool ready lights everywhere. Derive pointer targets and focus from the same rectangles. Put explanations on focus, hover or Guide. Use shape, texture and movement as well as color. Keep the existing quiet border, foreground contrast and FX-off readability. New art starts with the accepted atlas and transparent source cutouts. Inspect at actual size on both light and dark backgrounds before admitting replacements.

Each bay gets its own industrial landmark, palette, junk details and authored track transitions. Keep one shared press and gameplay vocabulary. Use slow music-driven waves for sustained intensity and change the scene at major musical transitions. A blackout, muted audio or a missing device must leave the playfield readable and the clock correct.

## Scope and sequencing

**Proposed first target** is an offline Linux build using the current native Rust project. Retain the working TypeScript game, its tests, production distribution and saves as the reference throughout. Keep testing the desktop build on Windows and handheld layouts. Treat macOS, mobile, purchases, online services and store delivery as explicit follow-on compatibility work with separate validation. The existing releases stay available until a replacement earns parity on each target.

**What counts as the full game** includes the ten-by-ten ladder, both shops, all ten systems, all six special materials, hazard drafts, Final Inspections, Contracts, Flight School, system drills, Tier S, Skydeck, profiles, Guide, settings, controls, scoreboards, achievements and the music and art pass. The [delivery sequence](../plans/2026-12-20-native-scrapyard.md) separates local completion from service and store readiness.

**Evidence wins over old design text.** Use the runnable [original at staging 18b5bcf](https://github.com/venetanji/tetrilaunch/tree/18b5bcf/app/src/game), [systems tests](../../../app/sim/systems.ts) and observed screen transitions. [Design](../../DESIGN.md) and [economy](../../ECONOMY.md) explain intent. Check discrepancies with a reproducible example before choosing a behavior.

**First review decision** — after playing the refit build, decide whether the hazard trade-off, reload pressure and first upgrade are compelling. Fix the feel there before building nine more environments. No switch of release channels or save formats is part of this proposal.
