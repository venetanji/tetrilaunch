# Tetrilaunch on Steam

Open [the local preview](preview.html) in a browser to check the search thumbnails, hero with its separate title and gameplay gallery. Upload the artwork for app 5270760 through Steamworks after review. The [asset guide](https://partner.steamgames.com/doc/store/assets) describes the placement of each file. Keep sale text, pricing, quotes and release dates off the base art.

| Placement | File | Pixels |
| --- | --- | --- |
| Store header | header.png | 920 × 430 |
| Search | small.png | 462 × 174 |
| Featured | main.png | 1232 × 706 |
| Vertical | vertical.png | 748 × 896 |
| Store backdrop | page-background.png | 1438 × 810 |
| Library box | library-capsule.png | 600 × 900 |
| Library header | library-header.png | 920 × 430 |
| Library background | library-hero.png | 3840 × 1240 |
| Library overlay | library-logo.png | 1280 × 720 transparent |
| Shortcut | shortcut.png | 256 × 256 |
| Community | community.jpg | 184 × 184 |
| Event cover | event-cover.png | 800 × 450 |
| Event header | event-header.png | 1920 × 622 |
| PC gameplay | screenshots/bay-01.jpg through bay-10.jpg | 1920 × 1080 each |
| PC gameplay | screenshots/sunset.jpg, volatile.jpg and launch-pad.jpg | 1920 × 1080 each |
| Trailer poster | trailer-poster.jpg | 1920 × 1080 |

Position the library logo at the left, leaving the television and cannon visible. Lead the screenshot gallery with **sunset**, **bay-05**, **launch-pad** and **bay-03**. The order introduces aiming, a musical set piece, a puzzle and the moving train. For the 21 achievements, review the [contact sheet](../achievements/contact-sheet.png) and use [icons.zip](../achievements/icons.zip) for the two states of each ID.

### Trailer and captures

The 13 full HD screenshots come from the Rust renderer at `94b1fc1`. The captures use the game’s own simulation, campaign drafts and song analysis on a disposable pilot. The ten numbered screenshots show tiers 1 through 10 in Song Run. The puzzle is the first Launch Pad solution. No HUD labels are painted over.

| Scene | Tier | Seed | Tick at 120 Hz |
| --- | --- | --- | --- |
| Sunset | 1 | 109 | 631 |
| Launch Bay | 1 | 109 | 3196 |
| Cargo Dock | 2 | 105 | 2359 |
| Freight Yard | 3 | 106 | 1196 |
| Assembly Line | 4 | 107 | 2398 |
| Foundry | 5 | 112 | 5566 |
| Cryo Bay | 6 | 109 | 2035 |
| Reactor Deck | 7 | 110 | 1951 |
| Orbital Ramp | 8 | 108 | 1918 |
| Gravity Well | 9 | 112 | 1159 |
| Compactor Core | 10 | 103 | 3924 |
| Volatile explosion | 8 | 108 | 2088 |
| Launch Pad | Puzzle 1 | 140 | 635 |

The [gameplay trailer](trailer.mp4) runs exactly one minute. It opens on the first note of Fire Inside at 140 BPM. At 0:55, the last clear gives way to five seconds of animated key art. The [poster](trailer-poster.jpg) comes from 0:58.75. The master is H.264 at 1920 × 1080, 60 fps and 13.3 Mbps with 48 kHz stereo AAC.

The closing shot uses the unlettered `source/launch.png` as the starting frame for a BFL Studio animation. The 24 fps animation plays at its original speed in the 60 fps edit. The game lettering is composited separately to keep the title sharp. The cannon sound sits under the final chord.

The edit follows the TV launch into a triple clear, a passing train and the last two shots of Steel Crown. Six close-ups pair the relevant game sprite with the live landing. All ten campaign tiers appear before the title. The finale clears two rows and then four more.

| Time | Material | Action |
| --- | --- | --- |
| 0:14 | Rebar | Bond Breaker splits a reinforced shipment. |
| 0:18 | Tar | Welded cells hold while nearby bonds snap. |
| 0:22 | Cryo | The next TV thaws three cells. |
| 0:31 | Magnetic | A vertical piano rotates into a horizontal bridge. |
| 0:34 | Slag | A Demolition charge frees a blocked row. |
| 0:40 | Volatile | The hard landing triggers two blasts. |

The captures use Rust revision 94b1fc1 with the updated crane and chimney light positions in the two Tier 1 shots. The game ran on Vulkan with scripted controls at two physics ticks per frame. The cut skips part of the wait between puzzle launches. The mix uses the game’s effects, with extra cues for the medal and title. The illustrated material panels are part of the trailer edit.

### Rebuilding the artwork

The Steam set uses three compositions of the same launch. `source/launch.png` supplies the featured, search, header and background images. `source/launch-portrait.png` leaves sky above the TV for the vertical and library capsules. `source/launch-wide.png` keeps the screen centered in the panoramic library and event banners. The library hero is exported at 3840 × 1240 from a 2188 × 718 source. Keep `source/dusk.png` for the existing phone campaign. The title uses a geometric mint and amber alphabet. Both small Steam icons use the mobile launcher artwork from `store/appstore/icon-1024.png`. Keep the source illustration, video and store uploads outside the public marketing build. The site imports the transparent logo and shortcut separately.

From the repository root, follow the [pinned image setup](../achievements/README.md), then run

```sh
node app/scripts/steam-capsules.mjs
node tests/steam-art.mjs
node app/scripts/steam-achievements.mjs --check
```

Rebuilding capsules leaves the gameplay captures and trailer intact. Review the screenshots against the approved build before making the store page live.

<details>
<summary>Illustration prompts</summary>

The built-in image generation tool provided the source illustrations. The capsule script adds the existing title separately. The first composition guided both store formats. The featured capsule illustration guided the panorama.

### Launch composition reference

Create an original ultrawide 2.35:1 panoramic, full bleed, textless video game key art illustration. Tetrilaunch is a wild scrapyard physics puzzle arcade game about shooting breakable junk out of a cannon. Illustrate one iconic moment, the instant a stubby oversized metal cannon has fired a retro chunky CRT television straight at us at the camera. Glorious force and playful, analog rock album energy. Draw in exquisite deliberate high-density 16-bit pixel art with hard stepped pixel clusters, dramatic limited-color ramps and selective pixel dithering. Hand-crafted vintage Japanese arcade cover quality with strong silhouettes and rim lighting, no blur or vector outlines, no smooth 3D.
LAYOUT: the entire action is framed COMPLETELY WITHIN THE RIGHT 55% of the picture. The LEFT 45% from top to bottom is calm dark indigo negative space: beautiful low-contrast navy night sky, small distant steel gantry cranes on the bottom horizon, a couple stars, no foreground action there. It will have typography added later. Do not draw any text at all. On the RIGHT half: dramatically foreshortened large, very legible, seafoam/turquoise battered square CRT television flying toward us, canted 15 degrees clockwise, framed entirely inside the image, center at 62% across and 40% down. Its big curved glass screen lights up in a rich cyan glow with scanlines and a single bold warm cream T-shaped four-block tetromino symbol (three squares across, one centered below), fine crack in the corner, two channel dials, detached antenna, bolts and wires flying off. Just behind it near lower RIGHT edge a powerful yellow industrial launcher with black hazard stripes, dark steel round muzzle pointing diagonally up-left directly at the flying TV. Strong connected arcing orange and lemon jet of flame, formed of bold graphic pixelated shapes, from the barrel to the back of TV, loose sparks and small pieces of sharp scrap metal exploding outward, not cluttered. In distance across the right is a vivid sunset with warm apricot disk, coral and magenta bands, violet clouds, cranes and industrial skyline silhouettes backlit, scrap piles along bottom. Teal highlights and tangerine backlight popping off the night, evocative and big and bold even at thumbnail size. No characters, no words, no logo, no extraneous symbols, no graphic borders, no lettering, no UI. Wide cinema landscape.

### Store capsules

Create the companion landscape illustration for this exact game artwork, in widescreen 16:9 horizontal composition. Match the reference design faithfully. REFRAME by zooming out and adding sky and scenery to left and above. The right half of the canvas has the battered seafoam chunky CRT with a T of four glowing cream blocks on the cracked cyan glass, connected by a brilliant arcing tangerine plume of flame to the stubby hazard-striped cannon lower right. Action on the RIGHT, more breathing room around it. TV center positioned at x=66%, y=40% of canvas; full TV about 34% of the canvas width. Sunset disk in coral sky, gantry cranes, indigo scrap heaps, bolts and battered scrap, wires in flight. Vivid and dramatic, expressive bold illustration, saturated apricot rim light. The entire left 45% MUST be dim deep blue-purple night sky with the silhouette of a distant crane on the far left bottom only. Tiny pixel stars, wispy teal aurora in the top left corner. This empty dark space on left is for adding branding later. Emphasize beautiful precise crunchy hand-pixeled textures. NO WORDS. No letters, no logo, no type, no frame, no characters, zero extra televisions, single cannon. Preserve the exact product design, tetromino screen icon and palette from the first image. Edge to edge premium 16-bit arcade box artwork.

### Portrait capsules

Make the portrait companion artwork to this exact panoramic game illustration. Output a SINGLE full bleed portrait 2:3 poster with NO words or typography. Recompose and extend vertically, keep the same battered teal CRT and chunky yellow and black steel junk launcher, the same cracked lit cyan screen with the same four-square ivory T tetromino, gorgeous dense detailed hard-edged pixel art, orange sparks, same magenta sunset and crane silhouettes and expressive indigo sky. Keep the visual style exactly identical. Layout essential: the TOP THIRD, from top edge down to 34% of height, is ONLY quiet empty very dark indigo night sky with a few tiny stars with one or two dim wisps at the edges, reserved for a title we will add ourselves. All the action in bottom two thirds of frame. Foreshortened CRT visible in full, rotated 15 degrees clockwise as in the source, the top of the TV begins at 38% down the image, its center is 42% across and 54% down. Very satisfying vivid fiery blast from the barrel of the cannon on the bottom right up to the back of the TV. Loose bolts. Bold cover image, tighten the composition, don't add objects or extra televisions or floating blocks. ONE television, ONE cannon. Poster, full bleed edge to edge. No text at all.

### Panoramic library and event art

Create a single ultra-wide panoramic 3.1:1 textless Steam library hero, landscape, a companion illustration for the same pixel-art physics game. Use the source art and reframe the scene. Preserve the exact detailed retro teal television, golden industrial launcher, sunset and hand-pixelled arcade game atmosphere, the details, color and light, only change framing and placement for a panorama. Center the flying CRT screen precisely in the middle of this panorama with the cannon coming into the shot from lower right at the 75 percent mark. Leave more room above and below the flying television, a clear strip of sky above the TV, do not crop it. TV is the dynamic hero but only about one-quarter the width of the landscape. The four luminous ivory squares in a T on the curved CRT screen should be dead center, clear and bright as reference. One small spray of dramatic flying teal debris and screws. Orange fiery blast from the near black-and-yellow cannon muzzle up left behind the television. Distant luminous giant sun, orange cranes, excavator claw, towers and a junk yard silhouette, orange sunset reflected on the dark harbor water. Extend the scene to BOTH sides. Right edge: distant silhouetted gantry cranes against layered coral clouds, hills of scrap. Left: open moody deep midnight purple sky topped with faint green aurora way up high, distant silhouettes of cranes and steel junk on the low horizon with a few pinpricks of warm lights. Keep lower left quadrant calm low contrast and dark. No lettering, no game title, no logos or text, no UI, no dark bars. Exact same crunchy high density pixel art, edge-to-edge illustration. Wide cinema panorama.

</details>

## Short description

Fire a TV from a cannon. Bank a keyboard off the wall. Clear rows of breakable junk and make quota before the last beat. Ten scrapyards move to their own songs, and 30 physics puzzles challenge you to land every piece.

## About this game

### Aim for the gap

Rotate a sofa in the barrel. Trace the arc over the compactor and let it fly. A clean landing can finish a row. A bad bounce can leave half a sofa stuck against the wall. Rebar holds together under pressure. A hard impact can set off a volatile load.

### Make the last beat count

Each shot costs cash. Clearing rows pays you back. You can hit quota halfway through a song and spend your way out of a win by the final beat. Meanwhile a train races through Freight Yard, the sun disappears over Launch Bay and three volcanoes erupt in five-four time at the Foundry.

### Build your rig

Clear ten bays to climb a tier. Spend salvage in the Workshop on permanent systems. Between bays, use scrap to refit for the next stretch. Choose which hazards to take on and decide when a demolition charge is worth more than a careful shot.

### Solve 30 shape puzzles

Each tier opens three optional puzzles. You get a fixed sequence of pieces and an outline. With the press parked and the clock off, work out which way to turn each object and where to land it. Every piece has to settle inside the shape at the same time.

Aim with a mouse or the left stick. Watch the landing guide lock into place as the cannon reloads.

[Support](https://tetrilaunch.com/support) · [Privacy](https://tetrilaunch.com/privacy)
