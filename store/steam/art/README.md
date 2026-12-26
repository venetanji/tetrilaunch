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

Place the library logo on the left to keep the flying television and cannon visible. The site shares the logo and shortcut at build time. The [achievement sheet](../achievements/contact-sheet.png) shows the two states for each of the 21 IDs. Use [icons.zip](../achievements/icons.zip) for those icons.

The screenshots and [gameplay trailer](trailer.mp4) use the Rust build at b7b87db, shot in a Tier 1 run and Practice. The trailer is 27 seconds of gameplay and closing art, cut to Fire Inside at 140 BPM. The capture uses software rendering, so review motion on a real display before publishing. Video is H.264 at 1080p30 with stereo AAC at 48 kHz. The public site excludes the video and Steam upload files.

From the repository root run `node tests/steam-art.mjs` and `node app/scripts/steam-achievements.mjs --check` after following the [pinned image setup](../achievements/README.md). Recheck screenshots against the approved build before making the page live.

## Short description

Fire a television from a cannon. Stack it next to a keyboard. Clear rows to pay for the next shot and make quota before the music stops. Ten scrapyards put a new spin on a familiar shape.

## About this game

### Mind the compactor

Aim a cannon full of junk. Rotate the next piece, follow the dotted arc and squeeze it into a gap. The wrong bounce can leave half a television rattling around the yard. Rebar holds together. A hard landing can set off a volatile load.

### Listen for the last beat

Each bay has its own cargo, scenery and song. A train races across Freight Yard. The sky shifts over Launch Bay. Clearing a row puts cash back in your pocket. Every shot spends some of it. You can pass quota, take one more shot and end up short when the song finishes.

### Take the elevator

Keep the yard moving through a full run, tackle a short contract or try a tricky shot in Practice. Bring salvage back to the Workshop and upgrade your rig before taking on the next tier.

Use a mouse or aim with the left stick. The landing guide shows where the next piece is headed as the cannon reloads.

[Support](https://tetrilaunch.com/support) · [Privacy](https://tetrilaunch.com/privacy)
