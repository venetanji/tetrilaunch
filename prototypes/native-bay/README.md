# Tetrilaunch · Dusk Terminal

An offline Rust prototype for a single bay. Play starts with an empty floor on **Tier 5**. Aim above the advancing press at a low spot in the pile. Fill every marked slot in a row before the press retreats. Open **Build** with Tab and use Left or Right to try tiers 1–10. Enter starts a fresh run at that tier.

| Action | Input |
| --- | --- |
| Aim through a point | Move the mouse |
| Trim elevation / power | Up and Down / Left and Right |
| Rotate either way | Q / E |
| Bond Breaker / arm Demolition | B / X |
| Fullscreen | F11 or the four corners icon |
| Change this run | Tab or click the wrench, toggle with 1–9 and 0 or click, Enter restarts with choices, Esc cancels |
| Fire when ready | Left click or Space |
| Pause or resume | P (focus loss pauses) |
| Reset the pile and sequence, keeping music position | R |
| Toggle the music-driven sky and impact effects | F |
| Mute while playback advances | M |
| Quit | Esc |

The dotted line predicts the center in free flight. Short steel plates with brass rivets show which items are still connected. Short shots fall into the factory intake or settle behind the press. Loft pieces over the striped hydraulic press. Its face advances from x=800 to x=960, compressing 12 open columns into 8, then retracts. The direction indicator warns before each stroke. The press moves independently of music, even with FX disabled.

The console shows power, funds, time, affordable launches, cost, base row payout, chain and bay load. Hover an icon to see its shortcut. The end screen shows scrap earned. The ring around the loaded shipment turns red during a congested reload. The NEXT feed holds two shipments. The lower one enters the cannon first. Each shipment joins four pieces of junk along shared edges. Light impacts leave them connected. A hard hit can shear individual joints, and the advancing press breaks joints at its face. Open the build rack to select Bay Extension, Launcher Coils, Press Hydraulics, Loader Magazine or Reactor Output and the five numeric notches (target, levy, time, wind and sweeper). These apply for the bay and persist through R until changed. The single-bay prototype uses one rung per choice. It omits material contracts, workshop progression and later bays.

Two Bond Breaker and three Demolition charges are stocked for testing. B breaks joints in the settled pile, then shakes and straightens the items. X arms a paid blast shot that preserves the queue. Press X again to disarm.

The upper piston lamp pulses with the beat when FX are on. The two outer lamps turn white before a stroke. The load gauge counts live junk, including airborne pieces. A band of furnace light follows the height of stacked scrap in front of the press. It cools after clears and brightens to red on overload. F disables the animation and leaves the gauge visible.

## Pressure and timing

On Tier 5, start with $192 and reach $1,224 in 2:44. Losing a cube costs $12 and breaks the chain. You have seven seconds to recover if the next shot is unaffordable. The run ends at the target, at timeout, after that rescue window expires or when the next shipment would exceed capacity.

| Live junk | Reload | Shot cost on Tier 5 | Row payout |
| --- | ---: | ---: | --- |
| 0–32 | 1.35 s | $24 | Graded value plus 25% per prior crush in the chain |
| 33–48 | 2.025 s | $30 | 75% of graded value |
| 49+ | 2.70 s | $48 | 50% of graded value |

Crossing either threshold upward resets the chain. Bay Extension raises both thresholds by four. The current load affects a reload already in progress, including Demolition. A blast can restore the faster rate immediately. A press sale uses the load before removal. Each crush adds one chain step even if it sells several rows.

A row starts at $100. A landing within 100 ms of a clear earns **Excellent** ($150), and a landing in the same half-cycle earns **Good** ($120). Both require a clean bay and the latest shipment in the row or resting directly on it. **Swept** pays $100. A row waiting three or more full advances since its closing landing earns **Lucky** ($70). Effects show each row's final payment after the chain or congestion adjustment.

## How Bay 1 maps to the native prototype

Reference files under `app/src/game` at staging `18b5bcf`. The native simulation runs at 120 Hz.

| Original | Native | Rules carried over |
| --- | --- | --- |
| `level.ts` · `makeBaseLevel(0, tier)` | `sim.rs` · `Economy::for_tier` | Starting funds, shot price, loss fine, goal and time for all ten tiers. The test checks the five values for every tier. |
| `level.ts` · `PILE_TIERS`, `game.ts` · `pileTier`, `cannon.ts` · `effectiveCooldown`, `upgrades.ts` | `Sim::load`, `Load::price`, `Load::cooldown`, `Sim::ready` | Live thresholds, price rounding, elapsed time against current reload, first Magazine and Extension upgrades. |
| `lineClear.ts` · `zoneGrid`, `settleZoneCubes`, `updateLineClear` | `slots`, `Sim::settle` | Advance only, changing row width, one slow aligned item per slot, limited to rows within reach. |
| `lineClear.ts` · `stampLandings`, `newestLanding`, `rowClaim`, `grades.ts`, `level.ts` · `payoutMult` | `grades.rs`, `Load::pay`, `Sim::step` | First slow tick, press half-cycle, impact assists, per-row grading, chain and pre-clear load. |

The native bay retains Rapier contacts, a 0.4 s press warning, seeded independent piece draws, test charges and the seven-second rescue window. Demolition has no salvage refund. Later bays, material rules, campaign progression, saves, Steam and controller bindings remain outside this experiment.

Run `cargo test --release --locked balance_sweep -- --ignored --nocapture` for 240 full simulations. Each policy fires whenever ready with stock equipment on seeds 1–15 and 140 (the playable seed). Fixed aim repeats the opening shot. Random aim samples the bay with rotations. Pile-aware aim targets the least occupied adjacent column pair after the opener. These are bot wins out of 16, not estimates of human success.

| Tier | Fixed | Random | Pile-aware |
| --- | ---: | ---: | ---: |
| 3 | 0 | 12 | 15 |
| 4 | 0 | 9 | 15 |
| **5** | **0** | **6** | **15** |
| 6 | 0 | 5 | 15 |
| 7 | 0 | 5 | 14 |

On the previous build (`5de38b5`), fixed aim won 14 and random aim won all 16. Tier 5 keeps the playable seed winnable by aiming into gaps. The random policy hit congestion on 12 seeds.

## Run a package

Extract the entire archive. The binary contains the shaders, font, sprite sheet, music and sound effects. Only the executable is needed at runtime besides system libraries and graphics and sound drivers. No checkout or connection is needed. These are unsigned test builds.

- Linux x64 (X11 or XWayland, glibc 2.35+, Vulkan driver, ALSA). Run `chmod +x tetrilaunch-bay && ./tetrilaunch-bay` from the extracted directory.
- Windows x64 (DX12 or Vulkan, WASAPI). In PowerShell run `.\tetrilaunch-bay.exe`. Use a mouse and keyboard or map handheld buttons to these keys externally.

## Build from this checkout

Install Rust 1.90.0 with rustup. Build inside `prototypes/native-bay`. The 16 source MP3s under `app/public/audio` are read only at compile time. Linux needs a C linker, pkg-config and ALSA development files (Debian packages `build-essential pkg-config libasound2-dev`). Windows needs Visual Studio C++ Build Tools and Windows SDK with the x64 MSVC Rust host.

```sh
cargo fmt --check
cargo check --locked --release
cargo test --locked --release
cargo clippy --locked --release --all-targets -- -D warnings
cargo build --locked --release
```

Run `./target/release/tetrilaunch-bay` or `.\target\release\tetrilaunch-bay.exe`. For cross-builds on Linux with MinGW-w64 x64 GCC and binutils available, run

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --locked --release --target x86_64-pc-windows-gnu
```

The cross-built binary lands under `target/x86_64-pc-windows-gnu/release/`. No packaging script or CI is required.

## Why these choices

- The renderer interpolates cargo, bomb and press poses between fixed ticks. This keeps motion smooth on a 144 Hz screen without changing collision timing or aiming. The simulation uses Rapier 2D for rounded contacts, angular impulses, friction and sleeping under a hard 160-cube budget. It runs at 120 Hz, with up to 100 ms of elapsed time admitted per redraw. The launcher, 40 px cells, 1280 × 720 world and velocity range follow the shipping cannon and engine.
- winit feeds pointer positions through the same letterbox as the wgpu renderer. An instanced quad pipeline draws the sky, tiles, glyphs, rails and bursts. The shader uses local coordinates for rotating faces. Game events reach the renderer and mixer only after simulation decisions.
- The sky uses a 640×360 pixel grid with fixed dithering. The 640×456 RGBA sheet in `assets/scrapyard.png` holds the yard above sixteen 24×24 scrap sprites and the machinery. It is decoded once. Previews, airborne loads and loose items use the same integer texels. All seven shapes cycle through four salvage families, advancing only when a regular shipment fires. Motion and aiming stay at full precision.
- CPAL drives a native output stream. Symphonia decodes Fire inside and 15 one-shots at startup. Cues cover firing, reload, contact, joint snaps, overload, compactor travel and impact, loss, clear, Bond Breaker, arming and disarming (lower pitch), explosion, low time, timeout and insolvency. Different cues can overlap. The audio callback only mixes active effects with the music.
- The rails stay still. Three sine waves behind the guide follow the music over eight and sixteen beats. A 1.6-second triangular window measures the recording’s RMS level at startup. Its 5th and 95th percentiles set the quiet blue and intense coral ends of the palette, wave height and sunset position. Playback frames adjusted for device queue latency drive the sky, with 85 ms of smoothing between audio callbacks. Pause freezes it, mute keeps it moving, and disabling FX or losing audio leaves the static sunset.
- Fire inside is 193.600 seconds at 44.1 kHz. A 12 kHz mono check with 40 ms Hann windows and 2 ms hops found high-band spectral flux peaks spaced 428 ms apart. Folded at 140 BPM, the strongest high-band onset was around +150 ms in all three segments (0–60, 60–120, 120–end). The +147 ms cue leads that peak by about 3 ms. Device latency still needs listening tests.

## Sky transitions

The nine cues belong to **Fire inside**. They follow playback even when you restart the bay. Each transformation starts two beats before its entrance and finishes one beat after it. The slower sine waves keep following the recording’s energy between cues. The border stays still.

| Music time | Change |
| --- | --- |
| 0:14 | The sunset lifts into a crescent and the aurora appears as the bass enters. |
| 0:28 | A dark disc with tilted, glowing rings takes over the sky. |
| 0:55 | Twin suns turn the horizon red and gold. |
| 1:22 | The eclipse returns. |
| 1:50 | The break brings back the moon. |
| 2:04 | The rings return with the beat. |
| 2:24 | The eight-beat break briefly restores the aurora. |
| 2:28 | The twin suns return. |
| 2:52 | The sky settles back into the opening sunset for the loop. |

## Measure play

Launch `./target/release/tetrilaunch-bay --fullscreen --fps` on a high-refresh display. The terminal reports average FPS and median, p95 and p99 intervals every 720 active frames. These are wall-clock intervals between calls returning from presentation, including the event loop, audio-driven scene and display pacing. They do not measure physical scanout. Pausing or resizing discards the current sample window. At 144 Hz the nominal interval is 6.94 ms.

## Compare effects

Launch the release binary with `--bench` from a terminal. Keep the window visible. It runs FX off then on with seed 140, fresh simulation and effect state, one 120 Hz tick per redraw, no economy end condition and a synthetic 140 BPM phase spanning the first eclipse transition in place of audio. Each pass warms up 60 frames and measures 540, covering one full press cycle including warm-up. The printed checksum covers cube transforms, shape IDs, press position and lines across both warm-up and measurement. The run fails on mismatched states or a resize.

Timing spans acquisition, simulation, drawing, submit, present and a blocking device poll. These serialized wall times exclude event loop delays, startup, audio and scanout. They include any presentation backpressure. No explicit sleep or FPS limit. The benchmark prefers Immediate, then Mailbox, then FIFO. Play uses FIFO. The initial filled rows may clear in warm-up. These numbers sample ongoing pile activity. Fixed order can introduce thermal and scheduler bias. Repeat several times at the same size, power profile and refresh rate.

## Physical acceptance · G14 and Ally

- Record OS, GPU and driver, power mode, monitor refresh, actual surface size and printed backend. Confirm the discrete or integrated GPU selected as intended. Check text, contrast, trajectory visibility, clipping and resize at handheld scaling.
- Start offline outside the checkout. Verify the empty start, tier selection, rotation, low and high shots, stacking, repeated clears, focus pause, restart and exit. Fire between beats and toggle F without changing the shot. Compare normal play with three benchmark pairs on AC and a fixed power profile.
- Listen on speakers or wired headphones. Check anticipation and impact against drums at the beginning, after a pause, after mute, near 193.6 seconds and across two loops. Check for jumps in the waves, drift, crackle and loud clear effects. Record any consistent offset with high-frame-rate video and identify the audio route.
- Start with no sound device. Verify silent gameplay, steady lighting and restart. Reopen with audio available.
