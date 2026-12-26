# Tetrilaunch on Steam

Upload the artwork for app 5270760 through Steamworks after review. The [asset guide](https://partner.steamgames.com/doc/store/assets) describes the placement of each file. Keep sale text, pricing, quotes and release dates off the base art.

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

All 13 images in `screenshots/` show unmodified play in the Rust build at `17bba11`, recorded on a 1920 × 1080 virtual display. The ten numbered shots use Practice with seeds 100 through 109 respectively. The additional shots feature an equipped rig, volatile cargo and Launch Pad. Practice makes it possible to choose each location and rig without changing a career save.

The [gameplay trailer](trailer.mp4) runs 37.7 seconds. It opens on a television launch and includes two row clears, all ten bays and the first puzzle. Gameplay runs at normal speed. The edit uses Fire Inside at 140 BPM with effects from the game. The closing card uses the main capsule. The [poster](trailer-poster.jpg) is a frame at 35.2 seconds. The [Steam trailer guide](https://partner.steamgames.com/doc/store/trailer) covers upload and preview. The video is H.264 at 1080p30 and 9.1 Mbps with stereo AAC at 48 kHz. Software rendering can repeat frames, so check the motion on a real display before publishing.

### Rebuilding the artwork

The master illustration in `source/dusk.png` is shared with the phone campaign. The title uses a geometric mint and amber alphabet. Both small Steam icons use the mobile launcher artwork from `store/appstore/icon-1024.png`. Keep the source illustration, video and store uploads outside the public marketing build. The site imports the transparent logo and shortcut separately.

From the repository root, follow the [pinned image setup](../achievements/README.md), then run

```sh
node app/scripts/steam-capsules.mjs
node tests/steam-art.mjs
node app/scripts/steam-achievements.mjs --check
```

Rebuilding capsules leaves the gameplay captures and trailer intact. Review the screenshots against the approved build before making the store page live.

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
