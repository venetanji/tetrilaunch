// app/src/game/grades.ts and lineClear.ts. The native clock has 120
// ticks/sec. The tick that reaches a stop still belongs to that stroke.
use super::*;

fn half(tick: u32, stroke: u32, dwell: u32) -> u32 {
    let t = tick.saturating_sub(1);
    let cycle = dwell + 2 * stroke;
    2 * (t / cycle) + u32::from(t % cycle >= dwell + stroke)
}
fn band(age: u32, landed: u32, now: u32, premium: bool) -> (&'static str, i32) {
    if premium && age <= 12 {
        ("EXCELLENT", 150)
    } else if premium && now == landed {
        ("GOOD", 120)
    } else if now.div_ceil(2) - landed.div_ceil(2) >= 3 {
        ("LUCKY", 70)
    } else {
        ("SWEPT", 100)
    }
}
impl Sim {
    pub(super) fn grade(&self, row: &[Option<RigidBodyHandle>]) -> (&'static str, i32) {
        let metadata = |h: RigidBodyHandle| self.cargo[h.into_raw_parts().0 as usize];
        let half_at = |tick, item: Cargo| {
            if self.live.is_some() {
                item.landed_half
            } else {
                half(tick, self.stroke(), self.dwell())
            }
        };
        let mut landing_half = 0;
        // newestLanding compares half-cycles only. Keep the first slot
        // (from the wall) on a tie, even inside the 100 ms window.
        let mut landing = None;
        let mut claimed = false;
        for &h in row.iter().flatten() {
            let item = metadata(h);
            if let Some(at) = item.landed {
                if landing.is_none() || half_at(at, item) > landing_half {
                    landing_half = half_at(at, item);
                    landing = Some(at);
                }
            }
            claimed |= self.serial != 0 && item.shipment == self.serial;
        }
        let Some(mut landing) = landing else {
            return ("LUCKY", (self.line_base() * 70 + 50) / 100);
        };
        // The latest shot may also close a sale by landing directly
        // above a participating cube. No paid premium for a fly-by.
        if !claimed && self.serial != 0 {
            for (h, b) in self.bodies.iter() {
                if !self.has_cargo(h) {
                    continue;
                }
                let item = metadata(h);
                if item.shipment != self.serial {
                    continue;
                }
                let Some(at) = item.landed else {
                    continue;
                };
                if row.iter().flatten().any(|&under| {
                    let d = self.bodies[under].translation() - b.translation();
                    (20.0..=60.).contains(&d.y) && d.x.abs() <= 24.
                }) {
                    // A direct assist wins a tie against a row landing.
                    if half_at(at, item) > landing_half
                        || (!claimed && half_at(at, item) == landing_half)
                    {
                        landing_half = half_at(at, item);
                        landing = at;
                    }
                    claimed = true;
                }
            }
        }
        let (grade, percent) = band(
            self.elapsed - landing,
            landing_half,
            self.live.as_ref().map_or_else(
                || half(self.elapsed, self.stroke(), self.dwell()),
                |l| l.half_cycle,
            ),
            claimed && self.step_load == Load::Normal,
        );
        (grade, (self.line_base() * percent + 50) / 100)
    }
}

#[test]
fn grading_uses_the_closing_tick_and_caps_unclaimed_sales() {
    assert_eq!(half(WARN + STROKE, STROKE, WARN), 0);
    assert_eq!(half(WARN + STROKE + 1, STROKE, WARN), 1);
    assert_eq!(band(12, 1, 2, true), ("EXCELLENT", 150));
    assert_eq!(band(13, 2, 2, true), ("GOOD", 120));
    assert_eq!(band(13, 1, 2, true), ("SWEPT", 100));
    assert_eq!(band(10, 2, 2, false), ("SWEPT", 100));
    assert_eq!(band(1900, 0, 6, true), ("LUCKY", 70));
}

#[test]
fn a_direct_assist_takes_the_tie_but_an_ordinary_slot_does_not() {
    let mut s = Sim::empty(1);
    let cube = s.spawn(vector![1260., 700.], Vector::zeros(), 0);
    let help = s.spawn(vector![1260., 660.], Vector::zeros(), 0);
    s.serial = 2;
    s.elapsed = 110;
    s.cargo[cube.into_raw_parts().0 as usize] = Cargo {
        shipment: 1,
        landed: Some(70),
        ..Default::default()
    };
    s.cargo[help.into_raw_parts().0 as usize] = Cargo {
        shipment: 2,
        landed: Some(105),
        ..Default::default()
    };
    assert_eq!(s.grade(&[Some(cube), Some(help)]), ("GOOD", 120));
    assert_eq!(s.grade(&[Some(cube)]), ("EXCELLENT", 150));
    s.step_load = Load::Heavy;
    assert_eq!(s.grade(&[Some(cube)]), ("SWEPT", 100));
}
