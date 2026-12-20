# Bay Pulse prototype

## Design and implementation plan

Opt Deep Run bay 1 into a darker industrial stage with cyan perimeter lights, a small near-beat shot response and a brighter clear burst. Keep game and HUD authoritative. Use ?pulse=on or ?pulse=reduced and omit the flag to turn it off.

1. Map Fire inside offline and sample its live media clock on draw and accepted shots. Reset across interruptions. Keep all rhythm state outside saves and simulation.
2. Layer a bounded transparent WebGL canvas over the existing viewport. Keep the centre clear, respect reduced motion and fall back to ordinary play.
3. Connect existing game callbacks and frame loop. Compare off/on using the same renderperf fixture and track, smoke the real entry point, review independently and run the full project gate.

## Try it locally

From `app/`, run `npm ci` once and `npm run dev`. Append `?pulse=on` to the printed local URL. Click **Play**, **Skip — Just Play** if offered, then **Start New Run** on Tier 1. Aim with the mouse and click as the wall strips brighten. Fill a row for the pink rail flash and amber sparks. Compare with `?pulse=reduced` or remove the query and reload to turn it off. This also works for bay 1 in Tier S practice. Skydeck, school, Contracts and later bays stay unchanged.

For Electron, also run `npm --prefix desktop ci`. On Linux run `VITE_BAY_PULSE=on npm run desktop:build`. In PowerShell set `$env:VITE_BAY_PULSE='on'` then run `npm run desktop:build`. Substitute `reduced` for stationary accents. To turn it off, unset the variable (PowerShell `Remove-Item Env:VITE_BAY_PULSE`) and rerun `npm run desktop:build`. Plain `npm run desktop` reuses the last bundle. No setting is saved. Normal game progress still applies.

## Timing and composition

The existing bay-1.mp3 recording of **Fire inside** has a 140 BPM grid starting 147 ms into the file. The 452 predicted beats were compared with the nearest spectral-flux peaks offline. Median absolute separation was 2.0 ms and p95 was 6.6 ms, with 449 within 50 ms. Method: decode mono at 10 kHz, Hann windows of 40 ms every 5 ms, sum positive changes in log1p magnitude, timestamp the earlier window centre, and find peaks at least 30 hops apart. This measures the grid against transients. It excludes device output latency and frame pacing.

The live music element supplies time. Each draw samples a 200 ms decay. Each accepted manual shot within ±80 ms can add a quiet pitched confirmation and a short rear arc once per beat. Pause hides the layer while the existing music continues. A resume, seek or loop reads the current phase without replaying missed ticks. An inaudible, unmapped or unavailable bed suppresses rhythm cues, as does disabling sound effects. The 480 ms clear animation runs independently of music.

The 2D renderer dims the field before drawing seams, trajectory, cannon and game effects. WebGL2 draws three edge strips, at most one arc and 24 clear shards in one instanced pass, using only uniforms and generated vertices. Its transparent surface uses one pixel per CSS pixel. It still costs a clear and compositing. There is no Canvas texture upload or pixel readback in play. OS reduced motion or the explicit reduced option lowers intensity and removes moving accents and shards. Missing WebGL2 or context loss leaves the original game playable.

## Physical acceptance still needed

- **G14 Linux** — record active GPU, driver, AC/battery mode and refresh rate. Run the comparison below with hardware acceleration confirmed, then play in Electron. Compare wired audio with the wall attack early and late in the song. Pause for several beats, resume and check for a single quiet accent on an in-time launch. Check fullscreen resize and aim alignment.
- **ROG Ally** — repeat at 1280×720 and 60 Hz with the power profile recorded. Aim and fire using the normal gamepad bindings. Check the pile and reload arc through a clear, mute music, try reduced motion and return to the ordinary build. Check speaker timing separately from Bluetooth. Use a high-frame-rate recording with audio to quantify visible versus audible onset.

Optional art direction for a later pass: a dark, low-contrast machine-room plate with the middle left open, a separate unlit steel edge mask for emissive strips and a matte cargo-face material that keeps the current glyph outlines. No new assets are required.

## Cloud validation

Desktop Chromium through **Play → Skip → Start New Run** passed ordinary, enabled, reduced and no-WebGL2 cases. Pause stopped overlay draws, resume kept the bed, a seek to 250 ms before the end looped into the opening, and switching sound off suppressed beat and shot uniforms. The native-mode bundle served locally in Chromium produced three near-shot arcs and one clear burst from mouse input. In a separate capture, sampling the bed at the first positive beat uniform after each zero interval gave 36 distinct consecutive beats (indices 0–35). Grid-to-draw delay was 7.4 ms median, 30.4 ms p95 and 31.7 ms max. This includes frame sampling but excludes presentation and audio output. The Electron shell, physical GPU and speakers remain untested.

From `app/`, reproduce the busy comparison with:

```sh
npx tsx sim/renderperf/run.ts --pulse-ab --counts 300 --dpr 1 --frames 180 --shots
```

Set `PLAYWRIGHT_EXECUTABLE_PATH` to a local Chromium executable if needed. The harness asserts identical settled poses, uses live bay-1 playback in both arms, then samples requestAnimationFrame intervals after 60 paced warmups. It injects shots every 30 frames and clears every 60 in the enabled arm. Screenshots land in `sim/results/shots/` after timing. This is a fixed busy draw fixture with browser pacing, separate from a running simulation or GPU timer query.

Three sequential off/on pairs in headless Chromium 156.0.8078.79 on the same cloud host, 1280×720 DPR 1, Canvas 2D with optional WebGL2 on ANGLE Vulkan 1.3.0 SwiftShader Device (Subzero). Mixed seed 1300 requested 300 cubes and drew 150 after settling in every arm.

| Effects | Median ms | p95 ms, runs 1 / 2 / 3 | Frames over 25 ms per 180 |
| --- | ---: | --- | --- |
| Off | 16.7 | 16.8 / 16.7 / 16.7 | 0 / 2 / 1 |
| On | 16.7 | 33.3 / 33.3 / 33.4 | 19 / 29 / 31 |

The software path missed more frames with effects on. This comparison cannot isolate a hardware GPU bottleneck or establish performance on either target device. The [historical rendering profile](performance/2026-10-03-rendering.md) motivated keeping the busy-pile renderer intact and measuring the added layer separately.
