# Tetrilaunch · Dusk Terminal

A standalone, offline Rust experiment for a single bay. Play starts immediately. Press **R**, leave the mouse still and immediately press **Space** to send the opening square toward the gap. A late or flat shot may hit the advancing press. Aim to cover all eight marked slots in one row with settled cubes.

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

The console shows power, funds, time, affordable launches, cost, next payout, chain and bay load. Hover an icon to see its shortcut. The end screen shows scrap earned. The reload ring surrounds the muzzle. The NEXT feed holds two shipments. The lower one enters the cannon first. Each shipment joins four pieces of junk along shared edges. Light impacts leave them connected. A hard hit can shear individual joints, and the advancing press breaks joints at its face. Open the build rack to select Bay Extension, Launcher Coils, Press Hydraulics, Loader Magazine or Reactor Output and the five numeric notches (target, levy, time, wind and sweeper). These apply for the bay and persist through R until changed. The single-bay prototype uses one rung per choice. It omits material contracts, workshop progression and later bays.

Two Bond Breaker and three Demolition charges are stocked for testing. B breaks joints in the settled pile, then shakes and straightens the items. X arms a paid blast shot that preserves the queue. Press X again to disarm.

The upper piston lamp pulses with the beat when FX are on. The two outer lamps turn white before a stroke. The load gauge counts live junk, including airborne pieces. A band of furnace light follows the height of stacked scrap in front of the press. It cools after clears and brightens to red on overload. F disables the animation and leaves the gauge visible. Above 32 items the bay overloads. The press vents sparks and smoke, the rails turn red and regular shots take 50% longer to reload. Demolition keeps its normal reload time. Clear rows or blast the pile down to 24 items to restore normal feed.

With stock settings, reach $1,080 within three minutes from $160. Each launch costs $20. Each row pays $100 plus $10 for each prior unbroken chain rung (up to 12) and earns one scrap. Each lost cube costs $1 and breaks the chain. These simplified prototype payouts and scrap apply only to this run. An unaffordable next shot gives the last cargo seven seconds to earn a rescue. Hitting the target, running out of time, remaining broke or reaching capacity ends play. There are no saves, Steam integration, controller bindings or progression.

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

- The renderer interpolates cargo, bomb and press poses between fixed ticks. This keeps motion smooth on a 144 Hz screen without changing collision timing or aiming. The simulation uses Rapier 2D for rounded contacts, angular impulses, friction and sleeping under a hard 160-cube budget. It runs at 120 Hz, with up to 100 ms of elapsed time admitted per redraw. The launcher, 40 px cells, 1280 × 720 world and velocity range follow the shipping cannon and engine. This small bay uses its own compaction and row rules.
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
- Start offline outside the checkout. Verify the opening clear, rotation, low and high shots, stacking, repeated clears, focus pause, restart and exit. Fire between beats and toggle F without changing the shot. Compare normal play with three benchmark pairs on AC and a fixed power profile.
- Listen on speakers or wired headphones. Check anticipation and impact against drums at the beginning, after a pause, after mute, near 193.6 seconds and across two loops. Check for jumps in the waves, drift, crackle and loud clear effects. Record any consistent offset with high-frame-rate video and identify the audio route.
- Start with no sound device. Verify silent gameplay, steady lighting and restart. Reopen with audio available.
