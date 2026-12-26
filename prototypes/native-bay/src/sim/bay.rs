// The campaign supplies resolved level values. Keep per-bay counters here;
// the host gets one Report at verdict and owns all persistent progression.
use super::*;

pub(super) struct Live {
    pub level: Level,
    pub belt: MaterialBelt,
    pub stats: Report,
    pub first_quota_lines: Option<u32>,
    pub auto: bool,
    pub auto_rng: Random,
    pub next_auto: u32,
    pub bombs: Vec<(RigidBodyHandle, u32)>,
    pub special_flights: Vec<Vec<RigidBodyHandle>>,
    pub welds: Vec<ImpulseJointHandle>,
    pub effects: Vec<Event>,
    pub crushes: u32,
    pub best_clear: u32,
    pub best_combo: u32,
    pub timed: u32,
    pub best_timed: u32,
    pub exhausted: Option<u32>,
    pub half_cycle: u32,
    pub press_credit: f32,
    pub sample: Vec<Pose>,
    pub quiet: bool,
}

impl Live {
    // Both the next preview and actual launch use the same shipment number.
    fn material_at(level: &Level, belt: &mut MaterialBelt, serial: u32) -> u8 {
        level
            .piece_materials
            .get(serial as usize)
            .copied()
            .unwrap_or_else(|| belt.draw())
    }
    pub(super) fn draw_material(&mut self, serial: u32) -> u8 {
        Self::material_at(&self.level, &mut self.belt, serial)
    }
}

impl Sim {
    pub fn opening_target(bay: &Bay) -> Option<[f32; 2]> {
        bay.level
            .name
            .eq_ignore_ascii_case("Close the Row")
            .then_some([1120., 700.])
    }

    pub fn for_bay(bay: &Bay) -> Self {
        let l = &bay.level;
        let cfg = BayConfig {
            bay: l.id,
            funds: l.starting_funds,
            target: l.target_score,
            cost: l.launch_cost,
            seconds: l.time_limit_sec,
            row: l.score_per_line,
            fine: l.penalty_per_lost_piece,
            open: 1280. - CELL * f32::from(l.compactor_open_cells),
            closed: 1280. - CELL * f32::from(l.compactor_min_line_cells),
            press_speed: l.compactor_speed,
            wind_max: l.wind_max,
            joint_stretch: l.joint_break_stretch,
        };
        let mut weather = Weather::new(bay.seed, &cfg);
        weather.gust = f64::from(l.wind_gust);
        if let Some(lock) = l.wind_lock {
            weather.average = f64::from(lock.clamp(-1., 1.)) * weather.max;
            weather.current = weather.average;
        }
        let mut bag = Bag::new(bay.seed, l.id);
        let next = l
            .piece_queue
            .as_ref()
            .or(l.piece_sequence.as_ref())
            .and_then(|v| v.first().copied())
            .unwrap_or_else(|| bag.draw());
        let mut belt = MaterialBelt::new(bay.seed, l);
        let mut s = Self {
            config: Some(cfg),
            funds: cfg.funds,
            next,
            finish: Live::material_at(l, &mut belt, 0),
            bag: Some(bag),
            weather,
            remaining: if l.song_ticks != 0 {
                l.song_ticks
            } else if cfg.seconds == 0 {
                u32::MAX
            } else {
                cfg.seconds * 120
            },
            since_shot: u32::MAX,
            charges: [l.bond_breaker_charges, l.bomb_charges],
            economy: Economy {
                cost: cfg.cost,
                target: cfg.target,
                fine: cfg.fine,
                seconds: cfg.seconds,
            },
            live: Some(Live {
                level: l.clone(),
                first_quota_lines: None,
                belt,
                stats: Report {
                    charges: [0, 0, l.thaw_charges],
                    ..Default::default()
                },
                auto: false,
                auto_rng: Random(bay.seed ^ 0x5f356495 ^ u32::from(l.id).wrapping_mul(0x85ebca6b)),
                next_auto: 0,
                bombs: vec![],
                special_flights: vec![],
                welds: vec![],
                effects: vec![],
                crushes: 0,
                best_clear: 0,
                best_combo: 0,
                timed: 0,
                best_timed: 0,
                exhausted: None,
                half_cycle: 0,
                press_credit: 0.,
                sample: vec![],
                quiet: false,
            }),
            ..Default::default()
        };
        s.init_world();
        s.angle = -std::f32::consts::PI / 9.;
        s.power = 0.;
        let wall = l
            .standing_wall
            .iter()
            .enumerate()
            .flat_map(|(col, &height)| {
                (0..height).map(move |row| [col as u8, row, l.standing_wall_material])
            });
        for [col, row, material] in wall.chain(l.obstacles.iter().copied()) {
            let h = s.spawn_item(
                vector![1260. - f32::from(col) * CELL, 700. - f32::from(row) * CELL],
                Vector::zeros(),
                1,
                0,
            );
            s.cargo[slot(h)].finish = material;
            if material == GOLD {
                s.bodies[h].set_body_type(RigidBodyType::Fixed, false);
            }
        }
        if let Some([x, y]) = Self::opening_target(bay) {
            s.aim_cursor(x, y, 1.);
        }
        s
    }

    pub fn wind_average(&self) -> f32 {
        self.weather.average as f32
    }

    pub fn bonus_play(&self) -> bool {
        self.live
            .as_ref()
            .is_some_and(|l| l.first_quota_lines.is_some())
    }
    pub fn report(&self) -> Report {
        let mut result = self.live.as_ref().map_or_else(Report::default, |l| l.stats);
        result.won = self.over && self.quota_since.is_some();
        result.funds = self.funds;
        result.lines = self.lines;
        result.charges[..2].copy_from_slice(&self.charges);
        result.shots = self.launches;
        result.lost = self.lost;
        if let Some(first) = self.live.as_ref().and_then(|l| l.first_quota_lines) {
            result.bonus_lines = result.lines - first;
        }
        result
    }

    pub(super) fn size(&self) -> u8 {
        self.live.as_ref().map_or(4, |l| l.level.piece_size)
    }
    pub(super) fn press_width(&self) -> f32 {
        self.live
            .as_ref()
            .map_or(PRESS_WIDTH, |l| l.level.compactor_width)
    }
    pub(super) fn press_top(&self) -> f32 {
        self.live.as_ref().map_or(PRESS_TOP, |l| {
            720. - (720. * l.level.compactor_height_frac).round()
        })
    }
    pub(super) fn slots_at(&self, face: f32) -> usize {
        self.live.as_ref().map_or_else(
            || slots(face),
            |l| {
                (((1280. - face) / CELL).round() as usize)
                    .max(l.level.compactor_min_line_cells as usize)
            },
        )
    }
    pub(super) fn is_bomb(&self, h: RigidBodyHandle) -> bool {
        Some(h) == self.bomb
            || self
                .live
                .as_ref()
                .is_some_and(|l| l.bombs.iter().any(|&(b, _)| b == h))
    }
    pub(super) fn has_cargo(&self, h: RigidBodyHandle) -> bool {
        h != self.press && !self.is_bomb(h)
    }
    pub(super) fn pieces_left(&self) -> i32 {
        self.live
            .as_ref()
            .and_then(|l| l.level.piece_queue.as_ref())
            .filter(|q| !q.is_empty())
            .map_or(-1, |q| q.len().saturating_sub(self.serial as usize) as i32)
    }
    pub(super) fn launches_left(&self) -> i32 {
        self.live
            .as_ref()
            .filter(|l| l.level.launch_budget > 0)
            .map_or(-1, |l| {
                l.level.launch_budget.saturating_sub(self.launches) as i32
            })
    }
    pub(super) fn tier(&self, load: Load) -> Option<&PileTier> {
        self.live.as_ref()?.level.pile_tiers.get(match load {
            Load::Normal => return None,
            Load::Heavy => 0,
            Load::Critical => 1,
        })
    }
    pub(super) fn pay_for(&self, load: Load, base: i32) -> i32 {
        if self.live.is_none() {
            return load.pay(base, self.chain);
        }
        (base as f32 * self.multiplier(load)).round() as i32
    }

    fn multiplier(&self, load: Load) -> f32 {
        let mult = 1. + self.chain as f32 * 0.25;
        self.tier(load).map_or(mult, |t| mult.min(t.pay_mult))
    }
    pub(super) fn next_shape(&self, serial: u32, bag: &mut Option<Bag>, seed: &mut u64) -> u8 {
        if let Some(seq) = self
            .live
            .as_ref()
            .and_then(|l| {
                l.level
                    .piece_queue
                    .as_ref()
                    .or(l.level.piece_sequence.as_ref())
            })
            .filter(|v| !v.is_empty())
        {
            seq[serial as usize % seq.len()]
        } else {
            bag.as_mut().map_or_else(|| Self::take(seed), Bag::draw)
        }
    }
    pub(super) fn turn(&self, shape: u8, turn: u8) -> u8 {
        if self.live.is_some() && self.size() == 4 {
            (turn + [0, 0, 2, 0, 0, 3, 1][shape as usize]) % 4
        } else {
            turn
        }
    }
    pub(super) fn points(&self, shape: u8, turn: u8) -> Vec<[f32; 2]> {
        if self.size() == 4 {
            return offsets(shape, turn).to_vec();
        }
        let mut cells = special_cells(shape, self.size());
        let n = cells.len() as f32;
        let cx = cells.iter().map(|p| p[0]).sum::<f32>() / n;
        let cy = cells.iter().map(|p| p[1]).sum::<f32>() / n;
        for p in &mut cells {
            *p = [(p[0] - cx) * CELL, (p[1] - cy) * CELL];
            for _ in 0..turn {
                *p = [-p[1], p[0]]
            }
        }
        cells
    }

    pub(super) fn fill_scene(&self, scene: &mut Scene) {
        scene.size = self.size();
        scene.press_width = self.press_width();
        scene.press_top = self.press_top();
        scene.wind = self.wind() / 3600.;
        scene.launches_left = self.launches_left();
        scene.pieces_left = self.pieces_left();
        scene.timed = self.economy.seconds > 0;
        scene.rotation = self.turn(self.next, self.rotation);
        let Some(l) = &self.live else { return };
        let level = &l.level;
        scene.multiplier = self.multiplier(self.load());
        scene.full_chain = l.stats.full_chain;
        // Match level.ts chainRungsFor: the first n chain awards pay
        // n + n*(n-1)/8 lines. Streak lessons state their own maximum.
        scene.chain_rungs = match level.lesson_goal {
            Some(LessonGoal::Combo { to } | LessonGoal::TimedStreak { to }) => {
                to.clamp(1, 14) as u8
            }
            _ if level.score_per_line <= 0 || self.target() == i32::MAX => 14,
            _ => {
                let gap = (self.target() - level.starting_funds).max(0) as f32
                    / level.score_per_line as f32;
                (((0.875_f32.powi(2) + 0.5 * gap).sqrt() - 0.875) * 4.)
                    .ceil()
                    .clamp(4., 14.) as u8
            }
        };
        let preview = |shape, turn| {
            self.points(shape, turn)
                .into_iter()
                .map(|[x, y]| [x / CELL, y / CELL])
                .collect()
        };
        if scene.pieces_left != 0 {
            scene.loaded_cells = preview(scene.next, scene.rotation);
        }
        let (mut bag, mut seed) = (self.bag, self.seed);
        let queue = if self.armed && scene.pieces_left != 0 {
            self.next
        } else if matches!(scene.pieces_left, 0 | 1) {
            255
        } else if level.hide_next_preview {
            254
        } else {
            self.next_shape(self.serial + 1, &mut bag, &mut seed)
        };
        scene.queue = [queue, 255, 255];
        if queue < 7 {
            scene.queue_finish[0] = if self.armed {
                self.finish
            } else {
                Live::material_at(level, &mut l.belt.clone(), self.serial + 1)
            };
            scene.queue_rotation[0] = self.turn(queue, if self.armed { self.rotation } else { 0 });
            scene.preview_cells = preview(queue, scene.queue_rotation[0]);
        }
        scene.thaw = l.stats.charges[2];
        if !scene.timed {
            scene.seconds = 0;
        }
        scene.song_run = level.song_ticks > 0;
        scene.scrap = l.stats.scrap;
        (scene.objective_current, scene.objective_goal) = self.task();
        scene.objective_met = self.objective_met();
        if matches!(level.lesson_goal, Some(LessonGoal::TimedStreak { .. })) {
            scene.chain = l.timed
        }
        if let Some(cells) = &level.landing_target {
            scene.target_cells = cells
                .iter()
                .map(|c| [1260. - c.col as f32 * CELL, 700. - c.row as f32 * CELL])
                .collect();
        }
        if scene.settling {
            scene.hint = "SETTLING".into();
        } else if self.armed {
            scene.hint = "DEMOLITION ARMED".into();
        } else if let Some(first) = l.first_quota_lines {
            let extra = self.lines - first;
            scene.hint = if !scene.objective_met {
                "BELOW QUOTA".into()
            } else if extra == 0 {
                format!("EXTRA ROW   +100 PTS   +{} SCRAP", level.scrap_per_line)
            } else {
                format!(
                    "BONUS   +{} PTS   +{} SCRAP",
                    extra * 100,
                    extra * level.scrap_per_line
                )
            };
        } else if l.auto {
            scene.hint = "AUTOLOADER".into();
        } else if scene
            .guide
            .last()
            .is_some_and(|p| p[0] < self.open() - CELL / 2.)
        {
            scene.hint = "SHOT FALLS SHORT".into();
        }
    }

    pub fn set_auto_held(&mut self, held: bool) {
        if let Some(l) = &mut self.live {
            if held && !l.auto {
                l.next_auto = self.elapsed;
            }
            l.auto = held && l.level.auto_launch_ms > 0;
        }
    }
    pub(super) fn step_auto(&mut self, events: &mut Vec<Event>) {
        if !self
            .live
            .as_ref()
            .is_some_and(|l| l.auto && l.next_auto <= self.elapsed)
            || !self.ready()
        {
            return;
        }
        let l = self.live.as_mut().unwrap();
        l.next_auto = self.elapsed + (l.level.auto_launch_ms * 120).div_ceil(1000);
        let (angle, power) = (self.angle, self.power);
        let da = (l.auto_rng.next() as f32 * 2. - 1.) * 0.1;
        let dp = (l.auto_rng.next() as f32 * 2. - 1.) * 0.08;
        self.trim(-da, dp);
        self.power = self.power.max(0.25);
        self.rotation =
            (self.rotation + (self.live.as_mut().unwrap().auto_rng.next() * 4.) as u8) % 4;
        if let Some(shot) = self.fire() {
            events.push(shot);
        }
        self.angle = angle;
        self.power = power;
    }
}
