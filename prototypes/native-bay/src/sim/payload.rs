use super::*;

impl Sim {
    pub(super) fn launch_payload(&mut self, p: Vector<f32>, v: Vector<f32>) {
        if let Some(t) = self.tier(self.load()) {
            if self.remaining != u32::MAX
                && self.live.as_ref().is_none_or(|l| l.level.song_ticks == 0)
            {
                self.remaining = self.remaining.saturating_sub(t.clock_sec * 120).max(1);
            }
        }
        let turn = self.turn(self.next, self.rotation);
        let points = self.points(self.next, turn);
        self.serial += 1;
        let mut group = vec![];
        for (i, &[dx, dy]) in points.iter().enumerate() {
            let h = self.spawn_item(p + vector![dx, dy], v, self.next, i as u8);
            self.cargo[slot(h)] = Cargo {
                shipment: self.serial,
                turn,
                finish: self.finish,
                ..Default::default()
            };
            // pieces.ts connects every pair, including diagonals. Preserve the
            // original rest lengths, independent of which atlas seams are visible.
            for (j, &other) in group.iter().enumerate() {
                let [x, y] = points[j];
                let rest = (x - dx).hypot(y - dy);
                let stiffness = (self.live.as_ref().unwrap().level.joint_stiffness
                    + match self.size() {
                        2 => -0.05,
                        5 => 0.02,
                        _ => 0.,
                    })
                .clamp(0.5, 0.995);
                // Use acceleration-based springs so a heavier Bulk shipment
                // keeps its specified stiffness. Rates scale with inverse
                // dt squared for displacement and inverse dt for velocity.
                self.impulse.insert(
                    h,
                    other,
                    SpringJointBuilder::new(rest, stiffness / (DT * DT), 0.3 / DT)
                        .spring_model(MotorModel::AccelerationBased),
                    true,
                );
            }
            group.push(h);
        }
        match group.try_into() {
            Ok(four) => self.in_flight.push(four),
            Err(special) => self.live.as_mut().unwrap().special_flights.push(special),
        }
        let mut bag = self.bag;
        let mut seed = self.seed;
        self.next = self.next_shape(self.serial, &mut bag, &mut seed);
        self.bag = bag;
        self.seed = seed;
        self.finish = self.live.as_mut().unwrap().belt.draw();
        self.rotation = 0;
    }

    pub(super) fn welded(&self, id: ImpulseJointHandle) -> bool {
        self.live.as_ref().is_some_and(|l| l.welds.contains(&id))
    }
    pub(super) fn bonded(&self, h: RigidBodyHandle) -> bool {
        self.impulse
            .iter()
            .any(|(_, j)| j.body1 == h || j.body2 == h)
    }
    pub(super) fn rigid_drag(&self) -> f32 {
        if self.live.is_none() || self.impulse.is_empty() {
            return 1.;
        }
        let face = self.bodies[self.press].translation().x + self.press_width() / 2.;
        let n = self
            .bodies
            .iter()
            .filter(|(h, b)| {
                self.has_cargo(*h)
                    && self.cargo[slot(*h)].finish == REBAR
                    && self.cargo[slot(*h)].blink.is_none()
                    && b.translation().x >= face
                    && b.translation().y >= self.press_top()
                    && self.bonded(*h)
            })
            .count();
        1. / (1. + 0.12 * n.min(24) as f32)
    }

    // Both the lance and direct hits can thaw a cell. Several contacts may
    // arrive in the same physics tick, but the ice only gives way once.
    fn thaw_cell(&mut self, h: RigidBodyHandle) -> Option<Event> {
        let cargo = &mut self.cargo[slot(h)];
        if cargo.struck {
            return None;
        }
        cargo.struck = true;
        let p = self.bodies[h].translation();
        Some(Event::Thaw(p.x, p.y))
    }

    pub fn thaw(&mut self) -> Option<Event> {
        if self.over || self.quota_since.is_some() || self.live.as_ref()?.stats.charges[2] == 0 {
            return None;
        }
        let (h, _) = self
            .bodies
            .iter()
            .filter(|(h, b)| {
                self.has_cargo(*h)
                    && self.cargo[slot(*h)].finish == CRYO
                    && !self.cargo[slot(*h)].struck
                    && self.cargo[slot(*h)].blink.is_none()
                    && b.translation().y >= self.press_top()
                    && b.translation().x >= self.open() - CELL * 0.5
                    && b.linvel().norm_squared() < SETTLE_SPEED_SQ
            })
            .min_by(|(_, a), (_, b)| a.translation().x.total_cmp(&b.translation().x))?;
        let event = self.thaw_cell(h)?;
        self.live.as_mut()?.stats.charges[2] -= 1;
        Some(event)
    }

    pub(super) fn split_payload(&mut self) -> Option<Event> {
        if self.quota_since.is_some() {
            return None;
        }
        let mut torn = vec![];
        let mut sum = Vector::zeros();
        for (id, j) in self.impulse.iter() {
            if self.welded(id) {
                continue;
            }
            let mid =
                (self.bodies[j.body1].translation() + self.bodies[j.body2].translation()) * 0.5;
            sum += mid;
            torn.push(id);
            self.live.as_mut()?.effects.push(Event::Snap(mid.x, mid.y));
        }
        if torn.is_empty() {
            return None;
        }
        let center = sum / torn.len() as f32;
        for id in torn {
            self.impulse.remove(id, true);
        }
        self.charges[0] -= 1;
        Some(Event::BondBreak(center.x, center.y))
    }

    pub(super) fn fracture_payload(&mut self, face: f32, events: &mut Vec<Event>) {
        let level = &self.live.as_ref().unwrap().level;
        let mut torn = vec![];
        let half = self.press_width() / 2.;
        let near = |p: &Vector<f32>| {
            // A parked piston cannot shear a piece. Stretch still breaks joints.
            level.fit_room.is_none()
                && (p.x - (face - half)).abs() < half + CELL
                && p.y > self.press_top() - CELL * 0.3
        };
        for (id, j) in self.impulse.iter() {
            if self.welded(id) || self.cargo[slot(j.body1)].finish == REBAR {
                continue;
            }
            let a = &self.bodies[j.body1];
            let b = &self.bodies[j.body2];
            let mut stretch = level.joint_break_stretch
                * match self.size() {
                    2 => 0.6,
                    5 => 1.6,
                    _ => 1.,
                };
            if level.weak_bond_types.contains(&(a.user_data as u8)) {
                stretch = if stretch.is_finite() { stretch } else { 2.2 } * level.weak_bond_mult;
            }
            if !stretch.is_finite() {
                continue;
            }
            // Compare actual separation to rest length, never impact velocity.
            // The press tears bonds on both strokes, exactly as breakJointsInBand.
            let rest = j.data.motors[0].target_pos;
            if near(a.translation())
                || near(b.translation())
                || (a.translation() - b.translation()).norm() > rest * stretch.max(1.05)
            {
                let mid = (a.translation() + b.translation()) * 0.5;
                torn.push(id);
                events.push(Event::Snap(mid.x, mid.y));
            }
        }
        for id in torn {
            self.impulse.remove(id, true);
        }
    }

    pub(super) fn reactions(
        &mut self,
        primed: &[RigidBodyHandle],
        existing: &[(RigidBodyHandle, ColliderHandle)],
        speeds: &[Vector<f32>],
        events: &mut Vec<Event>,
    ) {
        let level = &self.live.as_ref().unwrap().level;
        let mut centers = vec![];
        let mut welds = vec![];
        let mut strikes = vec![];
        let speed = |h| speeds[slot(h)];
        let volatile = |h| self.has_cargo(h) && self.cargo[slot(h)].finish == VOLATILE;
        for (h, other) in self.volatile_contacts(primed) {
            if existing.contains(&(h, other)) {
                continue;
            }
            let parent = self.shapes[other].parent();
            let v = parent.map_or_else(Vector::zeros, speed);
            let rel = (speed(h) - v).norm();
            let slow = speed(h).norm_squared() < SETTLE_SPEED_SQ;
            match self.cargo[slot(h)].finish {
                CRYO if slow && rel >= 6. * 60. => strikes.push(h),
                TAR if slow || v.norm_squared() < SETTLE_SPEED_SQ => {
                    if let Some(b) = parent.filter(|&b| self.has_cargo(b)) {
                        welds.push((h, b));
                    }
                }
                VOLATILE => {
                    let order = |id| {
                        (
                            self.cargo[slot(id)].shipment,
                            self.bodies[id].user_data >> 8,
                        )
                    };
                    if parent.is_some_and(|id| volatile(id) && order(id) < order(h)) {
                        continue;
                    }
                    let arriving = if speed(h).norm_squared() >= v.norm_squared() {
                        Some(h)
                    } else {
                        parent
                    };
                    let lined = level.cushion_cells > 0
                        && arriving.is_some_and(|a| {
                            volatile(a)
                                && speed(a).norm_squared() > SETTLE_SPEED_SQ
                                && self.bodies[a].translation().x
                                    >= 1280. - f32::from(level.cushion_cells) * CELL
                        });
                    let scale = level.volatile_trigger_mult;
                    let trigger = if lined && scale < 1. {
                        (scale * level.cushion_mult).min(1.)
                    } else if lined {
                        scale * level.cushion_mult
                    } else {
                        scale
                    };
                    if rel >= 22. * 60. * trigger {
                        centers.push(*self.bodies[h].translation());
                    }
                }
                _ => (),
            }
        }
        for h in strikes {
            events.extend(self.thaw_cell(h));
        }
        if !centers.is_empty() {
            self.blast_volatile(&centers, events);
        }
        for (a, b) in welds {
            if !self.bodies.contains(a)
                || !self.bodies.contains(b)
                || self
                    .impulse
                    .iter()
                    .any(|(_, j)| (j.body1 == a && j.body2 == b) || (j.body1 == b && j.body2 == a))
            {
                continue;
            }
            let local = self.bodies[a].position().inverse() * self.bodies[b].position();
            let id = self.impulse.insert(
                a,
                b,
                FixedJointBuilder::new()
                    .local_frame1(local)
                    .contacts_enabled(false),
                true,
            );
            self.live.as_mut().unwrap().welds.push(id);
        }
    }

    pub(super) fn chute(&self, p: &Vector<f32>) -> bool {
        (0.0..=624_f32.min(self.open() - CELL / 2.)).contains(&p.x)
            && (389.0..=720.).contains(&(p.y + CELL / 2.))
    }
    pub(super) fn charge(&self, p: &Vector<f32>, cost: i32) -> i32 {
        if p.y <= 389. || self.chute(p) {
            let relief = self
                .live
                .as_ref()
                .unwrap()
                .level
                .incinerator_relief
                .clamp(0., 1.);
            (cost as f32 * (1. - relief)).round() as i32
        } else {
            cost
        }
    }
    pub(super) fn blast_volatile(&mut self, centers: &[Vector<f32>], events: &mut Vec<Event>) {
        let level = &self.live.as_ref().unwrap().level;
        let mut removed = vec![];
        let mut sum = Vector::zeros();
        let (mut bounty, mut gross, mut owed) = (0, 0, 0);
        for (h, b) in self.bodies.iter() {
            if !self.has_cargo(h)
                || !centers
                    .iter()
                    .any(|p| (b.translation() - p).norm() <= 1.6 * CELL)
            {
                continue;
            }
            if self.cargo[slot(h)].finish == SLAG {
                bounty += level.slag_bounty;
            } else {
                gross += level.volatile_loss;
                owed += self.charge(b.translation(), level.volatile_loss);
            }
            removed.push(h);
            sum += b.translation();
        }
        if removed.is_empty() {
            return;
        }
        let l = self.live.as_mut().unwrap();
        self.funds += bounty;
        let charged = owed.min(self.funds);
        l.stats.incinerated += gross.min(self.funds) - charged;
        l.stats.volatile_loss += charged;
        self.funds -= charged;
        let center = sum / removed.len() as f32;
        self.remove_and_wake(removed);
        events.push(Event::Volatile(center.x, center.y));
    }
    pub(super) fn detonate_bombs(&mut self, events: &mut Vec<Event>) {
        let live = self.live.as_mut().unwrap();
        let mut pending = vec![];
        live.bombs.retain(|&(h, born)| {
            let age = self.elapsed - born;
            let trigger = age >= 600
                || (age >= 10
                    && self
                        .narrow
                        .contact_pairs_with(self.bodies[h].colliders()[0])
                        .any(|p| p.has_any_active_contact));
            if trigger {
                pending.push(h);
            }
            !trigger
        });
        self.bomb = live.bombs.last().map(|p| p.0);
        let radius = 2.4 * CELL * live.level.bomb_blast_mult;
        let salvage = live.level.salvage_per_cube;
        let scrap_per_line = live.level.scrap_per_line;
        for &h in &pending {
            let center = *self.bodies[h].translation();
            let mut removed = vec![h];
            let bombs = &self.live.as_ref().unwrap().bombs;
            for (id, b) in self.bodies.iter_mut() {
                if id == self.press || pending.contains(&id) || bombs.iter().any(|&(b, _)| b == id)
                {
                    continue;
                }
                let d = b.translation() - center;
                let r = d.norm();
                if r <= radius {
                    removed.push(id);
                } else if r < 2. * radius {
                    b.set_linvel(b.linvel() + d / r * (600. * (1. - r / (2. * radius))), true);
                }
            }
            let n = removed.len() as i32 - 1;
            self.funds += n * salvage;
            let stats = &mut self.live.as_mut().unwrap().stats;
            stats.salvaged += n * salvage;
            stats.scrap += n as u32 * scrap_per_line / 4;
            self.remove_and_wake(removed);
            events.push(Event::Blast(center.x, center.y));
        }
    }
}
