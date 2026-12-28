# Tetrilaunch · Dusk Terminal

The native game runs entirely in Rust. Choose **Play** to open the tier elevator. On a new pilot, **Start Flight School** launches the first lesson and **Skip and Play** opens Tier 1. Return to school from **How to Play** or the **LS** floor. Switch pilots under **Settings**.

On the elevator screen, press left from **Start New Run** to focus the selected floor. Move up or down and confirm to ride the lift. Select **Puzzles** for that floor’s three optional challenges or open **Workshop** to spend salvage.

Use `--fullscreen` or press **F11** for borderless fullscreen. Windows starts fullscreen by default. Use `--windowed` to start at 1280 × 720. The GPU draws directly at the physical window resolution, including 1920 × 1080 and 3840 × 2160. The 16∶9 playfield stays centered on other aspect ratios. Controls and physics share the same 1280 × 720 coordinate system at every size.

## Playing a career

* In **Deep Run**, earn the quota in ten successive bays. Choose hazards between sales, visit the **Yard & Dry Dock** after bays 3, 6 and 9 when an upgrade is available, and face Final Inspection in bay 10. Stage refits or undo them for free. Undocking spends the quoted scrap and installs the order for the rest of the run. Up to $150 above quota carries forward. A win without a retry earns a seal.
* The first hazard choice after Bay 1 offers **Rebar Cargo** in Tier 1 and **Cryo Cargo** in Tier 3. Pick the card to put that material on the belt starting in Bay 2. Both tiers still offer a non-material alternative.
* Each unlocked tier opens **three permanent puzzles**. Fire a fixed sequence of whole pieces into the outlined shape. The press is parked and there is no wind or timer. All the cells must settle inside the outline together. Undo restores the entire pile before the last shot. On phones, drag on the grid for precise aim and lift to fire, or pull back from the cannon as usual. Solves count toward a collection of 30 and never gate the lift.
* The current tier pays 15 permanent salvage at bays 3, 6, 9 and 10. Flight School advances the first installment after lesson four for the Reactor. Earlier contract stamps count toward the same installments. Replaying a paid milestone gives no duplicate payout.
* Claim the next tier after clearing the current run. When you claim, the lift climbs to the new floor with a fanfare. Confirm to skip the climb. In the **Workshop**, move between the rack, shed, shelf and options to compare costs. Confirm once to focus the purchase, then again to spend salvage. Back returns to browsing. A stowed system still uses build budget. The **Field guide** links to drills as they open.
* **Skydeck** opens after completing the ladder and sealing all ten tiers. Its daily run has cumulative inspections and a single attempt. **Tier S** allows custom setups and keeps separate scores.
* Three native pilot slots share controls and audio settings. Career progress, achievements and local records live in `$XDG_DATA_HOME/tetrilaunch-native/career.json` or `~/.local/share/tetrilaunch-native/career.json`. On Windows the default is `%LOCALAPPDATA%\tetrilaunch-native\career.json`. A ladder checkpoint preserves the draft or refit after each cleared bay. Resuming an interrupted live bay from Bay 2 onward counts as a retry, so it costs the seal. Skydeck stays single attempt.
* On phones the free trial includes Tiers 1–3 and their nine puzzles. The full game purchase or restore removes the trial cap. Continue clearing tiers to open the remaining sets. Desktop includes all tiers through normal progression.

## Controls

| Action | Default input |
| --- | --- |
| Select, page, confirm, back | Up and Down, Left and Right, Enter, Escape or click |
| Aim and fire | Point at a gap and release the left button, or Space |
| Adjust loft | Wheel, or drag vertically with the right button held when Wheel rotates is on |
| Aim and power dials | W and S, D and A, or arrows |
| Rotate left and right | Q and E, middle and right mouse buttons |
| Bond Breaker, Demolition, Thaw Lance | B, X, C when equipped |
| Hold Autoloader | F when available |
| Pause, retry, leave or change settings | P or Escape |
| Fullscreen | F11 |
| Controller | A to confirm or fire, B to go back, shoulders to rotate, D-pad to navigate or fine-tune, Start to pause |
| Phone aim | Pull back in the open area above the instruments and release to fire. Full power is one cell short of the left edge when starting at the cannon. Lifting beyond the board still fires. Retract below 30% to cancel. While holding the pull, tap the right-side arrows with your other thumb to rotate. The guide stops at first contact with the current stack. |
| Controller aim | Move the landing outline with the left stick. Release to hold the target. The D-pad trims angle and power. Stick pull switches the left stick to slingshot aim |
| Controller systems | Square / X for Bond Breaker, Triangle / Y to arm Demolition, L2 / LT for Thaw Lance. Each needs an available charge. Cross / A fires the armed shot |

Button prompts follow the last keyboard, mouse or controller input. Xbox face buttons use coloured letters and PlayStation buttons use shapes. If a driver presents a virtual Xbox controller, the standalone build uses Xbox prompts. The Steam build also checks Steam Input when one controller is connected. Gameplay prompts reflect your bindings. The system rack shows equipment icons, level lights and remaining charges. Hover for a name or pause with Resume selected to see installed systems and risks.

**Haptics** in Settings and controls defaults to on for phones and connected controllers. The lightest tick means the cannon is ready. A shot taps, a loss or blast thumps, and a successful clear gives two beats. Sound and haptics are independent. Use a controller button or stick to direct vibration to that controller. The Steam build uses short pulses on Steam Deck, Steam Controller and Switch Pro when Steam Input identifies one pad. Other controllers use motor rumble where supported.

The HUD shows fitted systems and tools with loaned charges. Up to five fit on a single row. An empty rig gives that space to the bay objective. The Controls menu supports rebinding. Focus loss pauses the bay. The dotted guide follows the center of the rotated outline in free flight. Point at the middle of the gap. The outline stops at the floor or right wall and updates as you rotate. A collision with the press or a pile can deflect the shot. Aim over the striped piston. Fill all the marked slots as it advances. A last shot can still pay out after the clock expires. Press once to skip the final line sweep. Turn effects off for an immediate result and a static Flight School badge.

The landing preview follows the worn contour of the cargo. At full lock the tinted piece reaches 33% opacity and the reticle reaches 75%. Both gain half their opacity in the final 15% of reload. The top banner shows your tier and bay. Completed bays are mint and the current bay is amber. On windy bays, the arrow below the banner grows from the center in the direction of the gust. **CALM** means less than 5% of the bay maximum. **STAB** marks active stabilization. Weather Survey adds a white marker for the steady average.

Standard objects change with the bay. Special materials keep the same art on the belt, in flight and in broken pieces. A thin line marks the pile until congestion lights the furnace. Only **volatile** cargo bears the red flame diamond. It can detonate on a sufficiently hard collision. Demolition is a separate armed charge. Ordinary cargo keeps its bonds until they stretch past the level limit, enter the press band or meet a Bond Breaker. Rebar resists press and stretch. Severed joints shed sparks and fragments. The launcher, preview, intact loads and torn edges use the same material markings.

## Locations and music

The ten bays use their own tracks and locations. The loading thread measures the bass pulse, melodic midrange and bright percussion in 20 ms windows of the stereo mix. These are separately normalized frequency bands, so instruments in the same range can trigger the same movement. It compares the groove over two bars on either side of each beat and picks a sustained lift for the climax. The sky pulls in before a transition, expands on the change and holds the strongest variation for four bars. Playback position drives these cues alongside the authored palettes. The effects follow pauses and restarts. The press and console have worn enamel panels with recessed lamps. The lamps and the small marks along the bay boundary follow the playback clock. Effects can be turned off without losing pressure warnings or the boundary.

| Bay | Track | Look for |
| --- | --- | --- |
| 1 · Launch Bay | Fire inside | The sunset turning into an eclipse |
| 2 · Cargo Dock | Ecstasy of the Senses | A giant crab scales the hotel, dodges meteors and brings down the crown in three stages |
| 3 · Freight Yard | Oasis in Paradise | The express accelerates from eight bars per pass to four. Bass lights the rails, mids illuminate the windows and treble scatters sparks |
| 4 · Assembly Line | Level Four on the Floor | Two welding arms assemble cars, doubling their strokes in the fast passages |
| 5 · Foundry | Level 5 | The center vent opens alone. All three erupt on the high melody at 25.9 s. The sides answer in 3 + 2, drop away in the breakdown and return for the climax. |
| 6 · Cryo Bay | Raggae Circuit | Two crested birds trade the reggae offbeat while the bass lights up the ice pipes |
| 7 · Reactor Deck | Chipdisco | The plasma ball splits between the two electrodes and sheds electrical arcs |
| 8 · Orbital Ramp | Neon Circuit | Launches from alternate pads through showers of rock and ice |
| 9 · Gravity Well | Neon Pixel Pulse | The gravity well tears panels off a satellite before swallowing it |
| 10 · Compactor Core | Neon Static | Cooling tubes pulse as a molten core rises, cools and bursts apart |

Each puzzle set pairs one of the ten campaign songs with a separate reactive scene in `assets/puzzles`. Sandbox tickets retain Chill Beginning, 2 Chill and Threes. The menu uses Pixel Dreams.

Each bay has a set of seven breakable objects. Launch Bay keeps its CRT television, keyboard, hammer, chaise, crawler, duct and engine. Watch the square change from a bathysphere at the dock to a locomotive in the freight yard. Later bays give it a robot face, firebox, frozen specimen, turbine, space helmet, gravity lens and shredder jaws. The belt, cannon, landing guide and broken pieces share the same artwork.

Three scenes change at the climax of their track. The express enters the neon city, polar dawn breaks over the ice palace and a ringed planet crosses the launch window. Each transition starts one bar before the climax and fades out during the fourth bar. The game renders these scenes from the playback clock.

## Distribution

Use the [native release checklist](../../docs/NATIVE.md) before tagging. The Rust project builds all five platforms. PR artifacts are for testing only.

## Local full-song playtest

Run `./target/release/tetrilaunch-bay --song-run --seed 140` to start at the Tier 1 elevator with a disposable pilot. Add `--practice` to select any bay or tier. This mode does not touch saved pilots or Steam. Normal launches save the pilot and run full songs. Use `--clock-run --no-save` to compare the original clock.

Each bay uses the full track. Your quota depends on the track length and the net funds you need to earn per second. For example, Launch Bay requires $1,683 at Tier 1 and $1,972 at Tier 10. Shift Cut raises the rate. Upgrades and carry still give you a head start.

**Finish the song at or above quota.** The funds bar shifts from blue through mint to lime, then turns gold at quota. MAX marks a full bar. The star marks bonus play. If a launch or spill takes you below quota, the highlight disappears until you recover. Keep shooting for more points and refit scrap, or protect your lead. The last beat includes any press payout on that tick. There is no overtime. A top-out or bankruptcy can still end the attempt early. Up to $150 of your final surplus carries forward.

The combo ladder shows the next row's payout multiplier. Congestion caps that multiplier and raises the flames behind the pile. The scrap display shows your run balance and the amount added in this bay. Gold offcuts pay for refits. The cyan nut represents permanent Workshop salvage.

Every extra row after first reaching quota contributes 100 points and the usual 2 scrap for the next refit, or 1 scrap on the Skydeck. The receipt shows how much those rows contributed to the totals. Crossing the target again gives no extra reward. Flight School, drills and puzzles keep their own rules.

## Practice and verification

Use `--practice` for a disposable setup starting at Tier 5. Use **Belt** to select a material or try the dealt mix. `--no-save` runs the normal career entirely in memory. `--seed 140` fixes the opening seed. The original four-bay prototype is available only through the explicit `--reference-refit` comparison switch.

The [parity plan](PLAN.md) lists the reference revisions, test coverage and limits. The Rust tests embed reference cases. They run without Node. From this directory use the following commands for the longer replays.

```sh
cargo test --locked --release physical_flight_school -- --ignored --nocapture
cargo test --locked --release physical_deep_run -- --ignored --nocapture
cargo test --locked --release physical_puzzle_board -- --ignored --nocapture
```

The first starts from an empty profile and earns the Workshop purchase and licence. The second starts with direct entry and solves the ten-bay shift using the visible pile, timed shots, refits and drafts. The third plays all 30 puzzles through the simulator. No replay grants money, substitutes a victory report or edits the physical pile. The older `first_shift_playthrough` and `balance_sweep` tests exercise the comparison build.

## Run a package

Extract the entire archive. The binary contains the shaders, lettering, sprite sheets, music and sound effects. Only the executable is needed at runtime besides system libraries and graphics and sound drivers. No checkout or connection is needed. These are unsigned test builds.

- Linux x64 (X11 or XWayland, Vulkan driver, ALSA and udev). The glibc requirement of an ordinary Cargo build depends on the build machine. Run `chmod +x tetrilaunch-bay && ./tetrilaunch-bay` from the extracted directory.
- Windows x64 (DX12 or Vulkan, WASAPI). In PowerShell run `.\tetrilaunch-bay.exe`. The Windows build and physical handheld controls require separate testing.

## ROG Ally · SteamOS

Extract `target/ally/Tetrilaunch-SteamOS.tar.gz` in Desktop Mode. Add the extracted `Tetrilaunch/tetrilaunch` executable to Steam as a non-Steam game. Leave forced compatibility off, set launch options to `--fullscreen` and select the Gamepad layout. Launch from Gaming Mode. The standalone build runs offline and saves pilots locally.

Check that the left stick moves the landing target in both axes, the shoulders rotate, A fires and Start pauses. Resume after sleep, then quit and reopen to verify the pilot.

Run `./package-linux.sh` on x86-64 Linux with the build dependencies below, GNU binutils, jq and tar. Use a build environment with glibc 2.31 or earlier. On newer hosts, set `STEAMOS_SYSROOT` to the absolute path of a Debian 11 amd64 sysroot with libc6-dev, libasound2-dev, libudev-dev and their runtime libraries. Make absolute library symlinks relative within the sysroot before linking. The script checks both binaries and the bundled Steam library for newer glibc symbols. It checks dependencies and preserves the executable bit in the archive.

## Windows PC playtest

Extract `target/ally/Tetrilaunch-Windows.zip` and run `Tetrilaunch.exe`.

Run `./package-windows.sh` from this directory on Linux with the Windows GNU Rust target, MinGW-w64, objdump, jq, zip and unzip. The script creates the standalone archive and a dedicated Steam depot folder. It checks Windows imports and never uploads. Keep those outputs separate. If using LLVM-MinGW put its bin directory on PATH and set `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc`.

## Steam playtest

Only `--features steam` builds use Steamworks. The Linux depot is `target/ally/steam/linux-unpacked/` with lowercase `tetrilaunch`, `libsteam_api.so` and font notices. The executable locates the library alongside itself. [native_linux_preview.vdf](../../store/steam/native_linux_preview.vdf) targets only Linux depot 5270763. The standalone archive excludes Steamworks.

The Windows depot is `target/ally/steam/win-unpacked/` with `Tetrilaunch.exe`, `steam_api64.dll` and font notices. The preview definition is [native_windows_preview.vdf](../../store/steam/native_windows_preview.vdf). It uses the existing Windows depot and leaves production packaging alone. Never include `steam_appid.txt`. A preview requires a SteamPipe account. No Steamworks settings, release branch or other depots are changed by building locally.

Launch the Steam edition through App 5270760. Its [Steamworks client](https://docs.rs/steamworks/0.13.1/steamworks/struct.Client.html) starts before graphics. It shows the current location in Rich Presence, pumps callbacks and pauses play during the overlay. Bind Steam Input as a standard gamepad. The 21 approved API names come from the existing [catalog](../../store/steam/achievements/catalog.json). Unlocks come from saved native proofs. Pending stores retry after failure. Account changes stop saves and achievement submission. The disposable practice, reference, benchmark and no-save modes bypass session initialization.

For native Auto-Cloud use the [existing root and OS overrides](../../docs/STEAM-AUTO-CLOUD.md) with a **separate exact filename rule** for `career.json` under `Tetrilaunch/saves/{64BitSteamID}`. Keep the Electron `progress.json` rule. The two formats are independent. Only the account-owned career goes into that new rule. Controls, effects and sound settings remain in `device.json`. Leave temporary files and locks out. A missing career after initialization or an invalid account stops loading. On first use, a matching Steam account can import the original progress.json into a new career once. The importer preserves the original file. Standalone and mobile web saves still need a separate migration path. This setup still needs the partner configuration, real achievement definitions, a two-device sync check and an overlay test in the Steam client.

## Build from this checkout

Use a current Rust toolchain. The Linux build was tested with Rust 1.100.1. Build inside `prototypes/native-bay`. The source MP3s under `app/public/audio` are read only at compile time. Linux needs a C linker, pkg-config and the ALSA and udev development files (Debian packages `build-essential pkg-config libasound2-dev libudev-dev`). Windows needs Visual Studio C++ Build Tools and Windows SDK with the x64 MSVC Rust host.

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
- The background covers the full surface. The HUD, controls and bay use a separate safe viewport with one cell of trim along the floor and right wall. Phone gestures can overlap the trim. Pointer and touch aiming invert the same viewport used to draw the bay. An instanced quad pipeline draws the sky, tiles, glyphs, rails and bursts. The shader uses local coordinates for rotating faces. Game events reach the renderer and mixer only after simulation decisions.
- A 40-unit cell uses 120 source pixels at 4K. The 2520×3840 cargo sheet comes from the seven original GAG renders. Its eight material rows have intact and torn versions with the same pivots. The dark contour and lighter rim follow the silhouette. The source art carries the material markings, including the flame on volatile pieces only.
- The second foreground sheet holds sixteen salvage items, the launcher and press parts. The cargo painter fills the spare area with 15 caps and 15 cylinders at three texels per unit. Each piston uses a distinct, stable pair. The piston caps travel 1.8 units per stroke in a wave along the frame, once per musical bar. Bass drives the floor lamps and mids drive the side lamps. Turning effects off stops both responses. Launch Bay uses a separate 3840×1648 transparent skyline, starting at its 1920-pixel mip on phones. Four redrawn luxury items fill the remaining salvage slots at upload. Rust builds 60- and 30-pixel versions using alpha-weighted color. The shader selects detail by the size of each sprite on screen, including in the aim guide and menu demo. Rust also draws the 63 additional designs into a 2520×2160 region of the foreground texture at startup. The 32 poses of the Cryo Bay birds share a single flight cycle of two beats. The shader mirrors the lead and recolors the reply. All ten cargo sets share the original material markings. A broken joint exposes paired jagged contours and a material-colored core on the actual faces of the object.
- The renderer samples the signed distance to each letter contour to smooth its edges at the current screen scale. The last 640 rows of the scenery texture hold `assets/lettering.png`. Each 64×64 tile holds one printable ASCII character in row-major order from space. The red channel contains JetBrains Mono (weight 750, 46 px), green contains Orbitron (850, 38 px) and blue contains Press Start 2P (400, 40 px). The source fonts come from [the original game](../../app/public/fonts/OFL.txt) under the SIL Open Font License 1.1. Credits go to the JetBrains Mono Project Authors, the Orbitron Project Authors and Cody “CodeMan38” Boisclair. The glyphs were rendered unhinted in FreeType, first to coverage to combine overlapping strokes and then to signed distance with an eight-pixel spread. Each cap is vertically centered on row 30 and each advance horizontally centered at 32.
- The procedural sky and nine distant backdrops keep their 640×360 pixel grid. The original 48-pixel refit poses and the backdrops share a separate texture from the foreground.
- CPAL drives a native output stream. Symphonia decodes 20 effect recordings, six stingers and three congestion loops at startup. A worker loads the selected music and calculates its energy curve. On each track change it also retires the old recording outside the audio callback. Music fades over 450 ms. Each congestion step raises the machinery noise and muffles the song while leaving gameplay cues clear.
- A sale triggers the clear, refit or shift-complete stinger. The refit cue continues through hazard selection. Loss, overtime and the last-chance rescue each have their own cue. If a rescue succeeds, the song returns in time.
- The rails stay still. The waves, lamp and changes in lighting use playback frames adjusted for device latency, with 85 ms of smoothing between audio callbacks. A 1.6-second triangular window measures each recording’s RMS level. Its 5th and 95th percentiles set the quiet and intense ends of the palette. Pause freezes playback. Mute leaves the clock running. The Visual effects setting controls the animated sky, traffic and weather.
- Fire inside is 193.600 seconds at 44.1 kHz. A 12 kHz mono check with 40 ms Hann windows and 2 ms hops found high-band spectral flux peaks spaced 428 ms apart. Folded at 140 BPM, the strongest high-band onset was around +150 ms in all three segments (0–60, 60–120, 120–end). The +147 ms cue leads that peak by about 3 ms. Device latency still needs listening tests.

## Sky transitions

Each recording has a tempo, downbeat offset and section changes in `src/timing.rs`. Tracks with drift use additional timing anchors. These nine cues belong to **Fire inside**. They follow playback even when you restart the bay. Each transformation starts two beats before its entrance and finishes one beat after it. The slower sine waves keep following the recording’s energy between cues. The castings stay still as the lamps chase the bar and brighten on individual beats.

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

Launch the release binary with `--bench` from a terminal. Keep the window visible. It runs FX off then on with seed 140, fresh simulation and effect state, one 120 Hz tick per redraw, no economy end condition and a synthetic 140 BPM phase spanning the first eclipse transition in place of audio. Each pass warms up for 60 frames in Launch Bay and measures 60 frames in each of the nine other locations (540 total), covering one full press cycle including warm-up. The printed checksum covers cube transforms, shape IDs, press position and lines across both warm-up and measurement. The run fails on mismatched states or a resize.

Timing spans acquisition, simulation, drawing, submit, present and a blocking device poll. These serialized wall times exclude event loop delays, startup, audio and scanout. They include any presentation backpressure. No explicit sleep or FPS limit. The benchmark prefers Immediate, then Mailbox, then FIFO. Play uses FIFO. The initial filled rows may clear in warm-up. These numbers sample ongoing pile activity. Fixed order can introduce thermal and scheduler bias. Repeat several times at the same size, power profile and refresh rate.

## Physical acceptance · G14 and Ally

- Record OS, GPU and driver, power mode, monitor refresh, actual surface size and printed backend. Confirm the discrete or integrated GPU selected as intended. Check text, contrast, trajectory visibility, clipping and resize at handheld scaling.
- Start offline outside the checkout. Verify the empty start, tier selection, rotation, low and high shots, stacking, repeated clears, focus pause, restart and exit. Fire between beats and toggle F without changing the shot. Compare normal play with three benchmark pairs on AC and a fixed power profile.
- Listen on speakers or wired headphones. Check anticipation and impact against drums at the beginning, after a pause, after mute, near 193.6 seconds and across two loops. Check for jumps in the waves, drift, crackle and loud clear effects. Record any consistent offset with high-frame-rate video and identify the audio route.
- Start with no sound device. Verify silent gameplay, steady lighting and restart. Reopen with audio available.
