use super::Shape;
use crate::campaign::{Layout, Menu};

// Each phone menu fits its own artwork inside the safe rectangle. This is
// also the virtual 1280x720 field inverted for touches, including gutters.
pub fn menu_field(content: [u32; 4], menu: Option<&Menu>) -> [f32; 4] {
    match menu {
        Some(m) if crate::MOBILE => field(content, m),
        _ => crate::game_field(content, false, false),
    }
}

fn field(content: [u32; 4], menu: &Menu) -> [f32; 4] {
    let [left, top, w, h] = content.map(|n| n as f32);
    // Center, occupied width/height and maximum extra column spacing.
    let (cx, cy, width, height, spread) = match menu.layout {
        Layout::Front => (648., 360., 1152., 524., 1.),
        Layout::FullGame { .. } => (640., 360., 1200., 584., 1.08),
        Layout::Offer => (640., 360., 712., 556., 1.),
        Layout::Tower(_) => (632., 342., 800., 610., 1.6),
        Layout::Puzzles(_) => (640., 355., 1104., 690., 1.28),
        Layout::Workshop(_) | Layout::Refit { .. } => (640., 350., 1232., 666., 1.18),
        Layout::List
            if menu.is_draft()
                || menu.pad.is_some()
                || menu.medal.is_some()
                || menu.flight.is_some() =>
        {
            (640., 360., 1120., 720., 1.12)
        }
        Layout::List => (640., 350., 1116., 660., 1.25),
    };
    let sy = (w / width).min(h / height);
    let sx = (w / width).min(sy * spread);
    [
        left + w * 0.5 - cx * sx,
        top + h * 0.5 - cy * sy,
        1280. * sx,
        720. * sy,
    ]
}

// The virtual field can extend outside the drawable. Rebase the batch to
// the safe viewport instead of asking the GPU for a negative viewport.
// Reuse the backdrop's aspect correction so the demo still rotates square
// pieces around their centers. Widen panels, keeping art at its own ratio.
pub(super) fn place(shapes: &mut [Shape], content: [u32; 4], menu: &Menu) -> [f32; 4] {
    let [x, y, w, h] = field(content, menu);
    let [left, top, width, height] = content.map(|n| n as f32);
    let sx = w / 1280.;
    let sy = h / 720.;
    let px = (width / 1280.).max(height / 720.);
    let aspect = (width / 1280.) / (height / 720.);
    let spread = sx / sy;
    for q in shapes {
        let [mut u, v, a, b] = q.rect;
        let (wide, tall) = match q.style[0] {
            // Scale the 48 x 56 font tile uniformly. Advance from each
            // label's own anchor, including spaces, not the panel edge.
            10. => {
                let tall = (1. + (spread - 1.) * 0.45).min(a * spread * 56. / (b * 48.));
                let wide = b * tall * 48. / (a * 56.);
                u += q.style[3] * (wide / spread - 1.);
                (wide, tall)
            }
            0. | 1. | 31. => (spread, 1.),
            _ => (1., 1.),
        };
        q.rect = [
            640. + (x + u * sx - left - width * 0.5) / px,
            360. + (y + v * sy - top - height * 0.5) / px,
            a * sy * wide / px,
            b * sy * tall / px,
        ];
        q.aspect = aspect;
        if q.style[0] == 2. {
            q.style[3] *= sy / px;
        }
    }
    [left, top, width, height]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::{yard::Hit, yard_hit, Batch};
    use crate::campaign::Career;

    fn check(menu: &Menu) {
        for content in [
            [120, 0, 2256, 1032],
            [0, 0, 2256, 1032],
            [177, 0, 2202, 1116],
            [0, 0, 1280, 720],
            [0, 0, 1024, 745],
        ] {
            let [l, t, w, h] = content.map(|v| v as f32);
            let mut b = Batch::default();
            for ch in &menu.items {
                b.switch_plate(ch.bounds.unwrap(), 0, 0);
            }
            place(&mut b.0, content, menu);
            for (i, plate) in b.0.iter().enumerate() {
                // Mirror art.wgsl's cover projection, then invert the same
                // physical point as a finger near each corner of the plate.
                let [x, y, a, b] = plate.rect;
                for dx in [-0.49, 0.49] {
                    for dy in [-0.49, 0.49] {
                        let px = l + w
                            * (0.5 + ((x + a * dx) / 1280. - 0.5) * (1. / plate.aspect).max(1.));
                        let py = t + h * (0.5 + ((y + b * dy) / 720. - 0.5) * plate.aspect.max(1.));
                        assert!((l..=l + w).contains(&px) && (t..=t + h).contains(&py));
                        let [u, v] = crate::field_point(field(content, menu), px, py);
                        assert!(
                            matches!(yard_hit(menu,0,u,v),Some(Hit::Row(j)) if j==i),
                            "{} at {u},{v}",
                            menu.items[i].label
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn lettering_keeps_its_tile_ratio_spacing_and_anchor() {
        let mut c = Career::default();
        c.profile.licence = 10;
        c.hub(1);
        let menu = c.menu.as_ref().unwrap();
        for content in [[120, 0, 2256, 1032], [0, 0, 1024, 745]] {
            let [x, _, w, _] = field(content, menu);
            let px = (content[2] as f32 / 1280.).max(content[3] as f32 / 720.);
            let anchor = 640. + (x + w * 0.5 - content[0] as f32 - content[2] as f32 * 0.5) / px;
            for (h, label, advance) in [(22., "A B", 28.), (26., "1 2", 33.), (54., "T L", 40.)] {
                for centered in [true, false] {
                    let mut batch = Batch::default();
                    batch.lettering([640., 200.], [h * 0.85, h], centered, 0, label);
                    place(&mut batch.0, content, menu);
                    let [first, _, a, b] = batch.0[0].rect;
                    let last = batch.0[1].rect[0];
                    let step = a * advance / 48.;
                    assert!((a / b - 48. / 56.).abs() < 0.001);
                    assert!((last - first - 2. * step).abs() < 0.001);
                    let actual = if centered {
                        (first + last) * 0.5
                    } else {
                        first - step * 0.5
                    };
                    assert!((actual - anchor).abs() < 0.001);
                }
            }
        }
    }

    #[test]
    fn mobile_panels_stay_inside_safe_area_and_taps_follow_the_art() {
        let mut c = Career::default();
        c.profile.licence = 10;
        c.tier_s = true;
        for full in [false, true] {
            c.store.full = full;
            c.offer_game("front");
            check(c.menu.as_ref().unwrap());
            c.front_layout(true);
            let m = c.menu.as_ref().unwrap();
            check(m);
            let mut rows = m
                .items
                .iter()
                .map(|ch| ch.bounds.unwrap())
                .collect::<Vec<_>>();
            rows.sort_by(|a, b| a[1].total_cmp(&b[1]));
            for pair in rows.windows(2) {
                let [_, top, _, h] = pair[0];
                let [x, bottom, _, k] = pair[1];
                let gap = bottom - top - (h + k) * 0.5;
                assert!(gap >= 20.);
                assert!(yard_hit(m, 0, x, top + (h + gap) * 0.5).is_none());
            }
        }
        c.hub(1);
        check(c.menu.as_ref().unwrap());
        c.action("run:workshop");
        check(c.menu.as_ref().unwrap());
    }
}
