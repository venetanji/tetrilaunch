use super::*;

impl Sim {
    pub(super) fn fit_room(&self) -> bool {
        self.live
            .as_ref()
            .is_some_and(|l| l.level.fit_room.is_some())
    }

    pub(crate) fn fit_cells(&self) -> Vec<[i32; 2]> {
        self.bodies
            .iter()
            .filter_map(|(h, b)| {
                if !self.has_cargo(h) || b.linvel().norm_squared() >= 45. * 45. {
                    return None;
                }
                let p = b.translation();
                let col = ((1260. - p.x) / CELL).round();
                let row = ((700. - p.y) / CELL).round();
                ((1260. - col * CELL - p.x).abs() <= 17.
                    && (700. - row * CELL - p.y).abs() <= 17.
                    && (0.0..8.0).contains(&col)
                    && (0.0..9.0).contains(&row))
                .then_some([col as i32, row as i32])
            })
            .collect()
    }

    pub(super) fn finish_fit(&mut self, events: &mut Vec<Event>) -> bool {
        if self.pieces_left() > 0 || self.live.as_ref().unwrap().level.landing_target.is_none() {
            return false;
        }
        let met = self.objective_met();
        if met {
            let start = self.quota_since.get_or_insert(self.elapsed);
            if self.elapsed - *start >= 42 {
                events.push(Event::Sound(Cue::Settle));
                return true;
            }
        } else {
            self.quota_since = None;
        }
        // No dead-end timer. Undo is available even after the final miss.
        false
    }

    pub(super) fn task(&self) -> (u32, u32) {
        let l = self.live.as_ref().unwrap();
        if self.fit_room() {
            let cells = self.fit_cells();
            let Some(target) = &l.level.landing_target else {
                return (0, u32::MAX);
            };
            let filled = target
                .iter()
                .filter(|c| cells.contains(&[c.col, c.row]))
                .count();
            return (filled as u32, target.len() as u32);
        }
        match &l.level.lesson_goal {
            Some(LessonGoal::AtOnce { lines }) => (l.best_clear, *lines),
            Some(LessonGoal::Combo { to }) => (l.best_combo, *to),
            Some(LessonGoal::TimedStreak { to }) => (l.best_timed, *to),
            Some(LessonGoal::Grade { grade, count }) => {
                let idx = ["excellent", "good", "swept", "lucky"]
                    .iter()
                    .position(|g| grade.eq_ignore_ascii_case(g))
                    .unwrap_or(0);
                (l.stats.grades[..=idx].iter().sum(), *count)
            }
            None if l.level.objective_lines > 0 => (self.lines, l.level.objective_lines),
            None => (self.funds.max(0) as u32, 0),
        }
    }
    pub(super) fn objective_met(&self) -> bool {
        if self.live.is_none() {
            return self.funds >= self.target();
        }
        let (done, goal) = self.task();
        done >= goal && (self.target() == i32::MAX || self.funds >= self.target())
    }

    pub(super) fn sample_field(&mut self) {
        let current: Vec<_> = self
            .bodies
            .iter()
            .filter(|(h, _)| self.has_cargo(*h))
            .map(|(h, b)| Pose::read(h, b))
            .collect();
        let l = self.live.as_mut().unwrap();
        l.quiet = l.sample.len() == current.len()
            && l.sample.iter().zip(&current).all(|(a, b)| {
                a.handle == b.handle
                    && (a.x - b.x).hypot(a.y - b.y) <= 1.
                    && (a.angle - b.angle).abs() <= 0.002
            });
        l.sample = current;
    }

    pub(super) fn exhaustion(&mut self) -> Option<bool> {
        let l = self.live.as_ref()?;
        let pieces = self.pieces_left();
        let impossible = if pieces >= 0 && l.level.objective_lines > self.lines {
            let available = self
                .bodies
                .iter()
                .filter(|(h, _)| self.has_cargo(*h) && self.cargo[slot(*h)].blink.is_none())
                .count()
                + pieces as usize * self.size() as usize;
            available
                < (l.level.objective_lines - self.lines) as usize
                    * l.level.compactor_min_line_cells as usize
        } else {
            false
        };
        if !impossible && pieces != 0 && self.launches_left() != 0 {
            return None;
        }
        let settled = l.quiet && l.sample.len() == self.scrap_count() && self.cargo_at_rest();
        let start = *self.live.as_mut()?.exhausted.get_or_insert(self.elapsed);
        let since = self.elapsed - start;
        Some(if impossible {
            since > 120
        } else {
            since > (12 * self.stroke()).min(30 * 120)
                || (self.last_full_advance > start && settled)
        })
    }

    fn sweep_board(&mut self) {
        let l = self.live.as_ref().unwrap();
        if !l.level.board_resets {
            return;
        }
        let stroke = l.half_cycle.div_ceil(2);
        let newest = self
            .bodies
            .iter()
            .filter(|(h, _)| self.has_cargo(*h))
            .map(|(h, _)| self.cargo[slot(h)])
            .filter(|c| c.shipment > 0 && c.landed.is_some() && c.finish != GOLD)
            .map(|c| (c.shipment, c.landed_half.div_ceil(2)))
            .max();
        let Some((newest, landed)) = newest else {
            return;
        };
        if landed >= stroke {
            return;
        }
        for c in &mut self.cargo {
            if c.shipment == 0 || c.finish == GOLD || c.blink.is_some() || c.landed.is_none() {
                continue;
            }
            let age = stroke.saturating_sub(c.landed_half.div_ceil(2));
            if age >= 1
                && (age >= l.level.board_reset_strokes.max(1)
                    || newest.saturating_sub(c.shipment) >= l.level.board_reset_attempts.max(1))
            {
                c.swept = true;
                c.blink = Some(self.elapsed);
            }
        }
    }

    fn losses(&mut self, events: &mut Vec<Event>, chute: bool) {
        let cutoff = self.open() - CELL / 2.;
        let mut removed = vec![];
        let (mut n, mut owed) = (0, 0);
        for (h, b) in self.bodies.iter() {
            if !self.has_cargo(h) {
                continue;
            }
            let p = b.translation();
            if chute {
                if !self.chute(p) {
                    continue;
                }
                // The shredder takes one cell. Its sparks must not imply
                // a volatile detonation or a Demolition blast radius.
                events.push(Event::Snap(p.x, p.y));
            } else {
                let c = &mut self.cargo[slot(h)];
                if !c.swept {
                    if p.x >= cutoff {
                        c.blink = None;
                    } else if b.linvel().x.abs() < 192. && b.linvel().y.abs() < 192. {
                        c.blink.get_or_insert(self.elapsed);
                    }
                }
                if c.blink.is_none_or(|t| self.elapsed - t <= 168) {
                    continue;
                }
                if c.swept {
                    removed.push(h);
                    events.push(Event::Impact(p.x, p.y));
                    continue;
                }
            }
            removed.push(h);
            n += 1;
            owed += self.charge(p, self.economy.fine);
        }
        if n > 0 {
            let live = self.live.as_mut().unwrap();
            live.stats.incinerated +=
                (n * self.economy.fine).min(self.funds) - owed.min(self.funds);
            live.timed = 0;
            self.chain = 0;
            self.funds = (self.funds - owed).max(0);
            self.lost += n as u32;
        }
        self.remove_and_wake(removed);
    }

    fn shatter(&mut self, face: f32, events: &mut Vec<Event>) {
        let gone: Vec<_> = self
            .bodies
            .iter()
            .filter(|(h, b)| {
                if !self.has_cargo(*h) {
                    return false;
                }
                let c = self.cargo[slot(*h)];
                c.finish == CRYO
                    && !c.struck
                    && c.blink.is_none()
                    && b.translation().y >= self.press_top()
                    && (b.translation().x - CELL / 2. - face).abs() <= CELL / 2.
            })
            .map(|(h, b)| (h, *b.translation()))
            .collect();
        if gone.is_empty() {
            return;
        }
        let kicks: Vec<_> = self
            .bodies
            .iter()
            .filter(|(h, _)| self.has_cargo(*h) && self.cargo[slot(*h)].blink.is_none())
            .map(|(h, b)| (h, *b.translation()))
            .collect();
        for &(_, p) in &gone {
            events.push(Event::Snap(p.x, p.y));
            for &(h, q) in &kicks {
                if q.x > p.x && (q.y - p.y).abs() <= 12. {
                    let b = &mut self.bodies[h];
                    b.set_linvel(*b.linvel() + vector![108., -270.], true);
                }
            }
        }
        self.remove_and_wake(gone.into_iter().map(|(h, _)| h).collect());
    }

    pub(super) fn settle_bay(&mut self, events: &mut Vec<Event>) {
        self.losses(events, true);
        let face = self.bodies[self.press].translation().x + self.press_width() / 2.;
        let pressing = self.pressing();
        let top = self.press_top();
        let needed = self.slots_at(face);
        let half = self.live.as_ref().unwrap().half_cycle;
        let assist = self.live.as_ref().unwrap().level.settle_assist;
        let cubes: Vec<_> = self
            .bodies
            .iter()
            .filter(|(h, _)| self.has_cargo(*h))
            .map(|(h, _)| h)
            .collect();
        for &h in &cubes {
            if self.bodies[h].linvel().norm_squared() >= SETTLE_SPEED_SQ {
                continue;
            }
            let rigid = self.cargo[slot(h)].finish == REBAR && self.bonded(h);
            let c = &mut self.cargo[slot(h)];
            if c.landed.is_none() {
                c.landed = Some(self.elapsed);
                c.landed_half = half;
            }
            let b = &mut self.bodies[h];
            if !b.is_dynamic() {
                continue;
            }
            let mut p = *b.translation();
            let a = b.rotation().angle();
            let aligned = (a / FRAC_PI_2).round() * FRAC_PI_2;
            let row = ((700. - p.y) / CELL).round();
            let dy = 700. - row * CELL - p.y;
            if c.finish == MAGNETIC && b.angvel().abs() < 1.2 {
                if (a - aligned).abs() > 0.0001 {
                    b.set_rotation(Rotation::new(aligned), true);
                    b.set_angvel(0., true);
                }
                if dy.abs() > 0.5 {
                    p.y += dy;
                    b.set_translation(p, true);
                    b.set_linvel(Vector::zeros(), true);
                }
            }
            if !pressing
                || c.blink.is_some()
                || p.x <= face - CELL * 0.5
                || dy.abs() > 18.
                || 700. - row * CELL < top
            {
                continue;
            }
            let rate = assist * if rigid { 0.3 } else { 1. };
            let delta = aligned - b.rotation().angle();
            if delta.abs() <= 0.65 && delta.abs() > 0.0001 {
                b.set_rotation(
                    Rotation::new(a + delta.clamp(-0.01 * rate, 0.01 * rate)),
                    true,
                );
            }
            let col = ((1260. - p.x) / CELL).round();
            let dx = 1260. - col * CELL - p.x;
            if (0.0..needed as f32).contains(&col) && dx.abs() > 0.0001 {
                let amount = rate * 0.25;
                b.set_translation(p + vector![dx.clamp(-amount, amount), 0.], true);
            }
        }
        if pressing {
            self.shatter(face, events);
            self.sell_rows(top, needed, events);
        }
        self.sweep_board();
        self.losses(events, false);
    }

    fn sell_rows(&mut self, top: f32, needed: usize, events: &mut Vec<Event>) {
        if needed == 0 || self.scrap_count() < needed {
            return;
        }
        let mut rows = vec![vec![None; needed]; 18];
        let mut duplicate = [false; 18];
        for (h, b) in self.bodies.iter() {
            if !self.has_cargo(h) || b.linvel().norm_squared() >= SETTLE_SPEED_SQ {
                continue;
            }
            let c = self.cargo[slot(h)];
            if c.blink.is_some() || c.finish == SLAG || (c.finish == CRYO && !c.struck) {
                continue;
            }
            let p = b.translation();
            let col = ((1260. - p.x) / CELL).round();
            let row = ((700. - p.y) / CELL).round();
            let a = b.rotation().angle();
            if !(0.0..needed as f32).contains(&col)
                || !(0.0..18.).contains(&row)
                || 700. - row * CELL < top
                || (1260. - col * CELL - p.x).abs() > 12.
                || (700. - row * CELL - p.y).abs() > 12.
                || ((a / FRAC_PI_2).round() * FRAC_PI_2 - a).abs() >= 0.2
            {
                continue;
            }
            if rows[row as usize][col as usize].replace(h).is_some() {
                duplicate[row as usize] = true;
            }
        }
        let before = self.lines;
        let mut removed = vec![];
        let mut headline = None;
        for (row, filled) in rows.iter().enumerate() {
            if duplicate[row] || filled.iter().any(Option::is_none) {
                continue;
            }
            let (grade, base) = self.grade(filled);
            let pay = self.pay_for(self.step_load, base);
            self.funds += pay;
            self.lines += 1;
            let latest = filled
                .iter()
                .flatten()
                .map(|&h| self.cargo[slot(h)].landed_half)
                .max()
                .unwrap_or(0);
            if headline.is_none_or(|(at, _)| latest > at) {
                headline = Some((latest, grade));
            }
            let live = self.live.as_mut().unwrap();
            live.stats.grades[match grade {
                "EXCELLENT" => 0,
                "GOOD" => 1,
                "SWEPT" => 2,
                _ => 3,
            }] += 1;
            removed.extend(
                filled
                    .iter()
                    .flatten()
                    .copied()
                    .filter(|&h| self.cargo[slot(h)].finish != GOLD),
            );
            events.push(Event::Clear {
                y: 700. - row as f32 * CELL,
                slots: needed,
                pay,
                grade: if live.level.grade_callout { grade } else { "" },
            });
        }
        let n = self.lines - before;
        if n == 0 {
            return;
        }
        self.chain += 1;
        let l = self.live.as_mut().unwrap();
        l.crushes += 1;
        l.best_clear = l.best_clear.max(n);
        l.best_combo = l.best_combo.max(self.chain);
        l.stats.scrap += n * l.level.scrap_per_line;
        if matches!(headline, Some((_, "EXCELLENT" | "GOOD"))) {
            l.timed += 1;
        } else {
            l.timed = 0;
        }
        l.best_timed = l.best_timed.max(l.timed);
        if let Some(total) = self.lines.checked_div(l.level.bomb_resupply_lines) {
            let supplied = total - before / l.level.bomb_resupply_lines;
            self.charges[1] = self.charges[1].saturating_add(supplied as u8);
        }
        self.remove_and_wake(removed);
    }
}
