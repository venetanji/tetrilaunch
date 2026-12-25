// contracts.ts, tiling.ts and buildable.ts. The daily inventory is canonical.
// An attempt draws a buildable order without changing that inventory or wall.
use crate::rules::Random;
use std::collections::HashSet;
use std::sync::LazyLock;

// Native piece IDs, ordered like PIECE_TYPES in theme.ts.
const ORDER: [u8; 7] = [0, 1, 2, 6, 5, 3, 4];
pub const VARIANTS: [(&str, u8); 8] = [
    ("Standard", 1),
    ("Single Stock", 3),
    ("Narrow Gauge", 4),
    ("Full Rebar", 5),
    ("Part Load", 6),
    ("Blackout", 7),
    ("Guided", 9),
    ("Wide Gauge", 11),
];
pub fn choose(rng: &mut Random, n: usize) -> usize {
    (rng.next() * n as f64) as usize
}
pub fn shuffle<T>(items: &mut [T], rng: &mut Random) {
    for i in (1..items.len()).rev() {
        items.swap(i, choose(rng, i + 1));
    }
}

type Cells = Vec<(i32, i32)>;
type Shapes = [Vec<Cells>; 7];

// Orientation order matters to seeded search. The web J/L/T start at a
// different quarter-turn to the native sprites.
static SHAPES: LazyLock<[Shapes; 3]> = LazyLock::new(|| {
    let std: [&[(i32, i32)]; 7] = [
        &[(0, 0), (1, 0), (2, 0), (3, 0)],
        &[(0, 0), (1, 0), (0, 1), (1, 1)],
        &[(1, 0), (0, 1), (1, 1), (2, 1)],
        &[(1, 0), (2, 0), (0, 1), (1, 1)],
        &[(0, 0), (1, 0), (1, 1), (2, 1)],
        &[(1, 0), (1, 1), (1, 2), (0, 2)],
        &[(0, 0), (0, 1), (0, 2), (1, 2)],
    ];
    let bulk: [&[(i32, i32)]; 7] = [
        &[(0, 0), (1, 0), (2, 0), (3, 0), (3, 1)],
        &[(0, 0), (1, 0), (0, 1), (1, 1), (0, 2)],
        &[(0, 0), (1, 0), (2, 0), (1, 1), (1, 2)],
        &[(0, 0), (0, 1), (1, 1), (1, 2), (2, 2)],
        &[(0, 0), (1, 0), (1, 1), (1, 2), (2, 2)],
        &[(1, 0), (1, 1), (1, 2), (1, 3), (0, 3)],
        &[(0, 0), (0, 1), (0, 2), (0, 3), (1, 3)],
    ];
    std::array::from_fn(|size| {
        std::array::from_fn(|piece| {
            let mut cells = match size {
                0 => vec![(0, 0), (1, 0)],
                1 => std[piece].to_vec(),
                _ => bulk[piece].to_vec(),
            };
            let mut turns = Vec::new();
            for _ in 0..4 {
                cells.sort_by_key(|&(x, y)| (y, x));
                if turns.contains(&cells) {
                    break;
                }
                let top = cells.last().unwrap().1;
                turns.push(cells.clone());
                for cell in &mut cells {
                    *cell = (top - cell.1, cell.0);
                }
            }
            turns
        })
    })
});

#[derive(Default, Clone, Debug)]
pub struct Pattern {
    pub variant: usize,
    pub size: u8,
    pub cols: u8,
    pub goal: u32,
    pub wall: Vec<u8>,
    pub queue: Vec<u8>,
}

impl Pattern {
    fn shapes(&self) -> &'static Shapes {
        &SHAPES[match self.size {
            2 => 0,
            4 => 1,
            _ => 2,
        }]
    }
    fn opening(&self, downward: bool) -> u128 {
        let mut field = 0;
        for (x, &h) in self.wall.iter().enumerate() {
            for row in 0..u32::from(h) {
                let y = if downward { self.goal - 1 - row } else { row };
                field |= 1u128 << (y * self.cols as u32 + x as u32);
            }
        }
        field
    }

    pub fn generate(tier: u8, forced: Option<usize>, rng: &mut Random) -> Self {
        let variant = forced.unwrap_or_else(|| {
            if tier == 11 {
                7
            } else {
                choose(rng, VARIANTS.iter().filter(|v| v.1 <= tier).count())
            }
        });
        let cols = match variant {
            2 => 6,
            7 => 10,
            _ => 8,
        };
        let size = match variant {
            7 => 5,
            1 | 5 => 4,
            _ if rng.next() < 0.34 && tier >= 2 => 2,
            _ => 4,
        };
        let bonus = match variant {
            1 | 6 => 1,
            3 => -1,
            _ => 0,
        };
        let mut goal = (2 + ((tier as i32 - 1) / 3).min(2) + bonus).max(2) as u32;
        while !(goal * cols as u32).is_multiple_of(size as u32) {
            goal += 1;
        }
        let mut p = Pattern {
            variant,
            cols,
            size,
            goal,
            ..Default::default()
        };
        let pool: &[u8] = match tier {
            1 | 2 => &[0, 1],
            3..=5 => &[0, 1, 6, 5],
            _ => &ORDER,
        };
        let cap = if variant == 1 {
            1
        } else {
            (1 + (tier as usize - 1) / 2).min(4).min(pool.len())
        };
        // Each partial wall gets a small independent probe before the
        // ordinary rectangular fallback. Trim the leftmost tallest first.
        for _ in 0..if variant == 4 { 10 } else { 1 } {
            if variant == 4 {
                let gap = choose(rng, cols as usize);
                p.wall = (0..cols as usize)
                    .map(|x| {
                        if x == gap {
                            0
                        } else {
                            choose(rng, goal as usize) as u8
                        }
                    })
                    .collect();
                while !p.wall.iter().sum::<u8>().is_multiple_of(size) {
                    let h = p.wall.iter_mut().rev().max().unwrap();
                    *h -= 1;
                }
            }
            p.queue = p.tile(pool, cap, rng, if variant == 4 { 2000 } else { 200_000 });
            if !p.queue.is_empty() {
                break;
            }
        }
        if p.queue.is_empty() {
            p.wall.clear();
            p.queue = p.tile(pool, cap, rng, 200_000);
        }
        if variant == 4 && p.wall.iter().all(|v| *v == 0) {
            p.variant = 0;
            p.wall.clear();
        }
        p.queue
            .sort_by_key(|piece| ORDER.iter().position(|v| v == piece));
        p
    }

    fn tile(&self, pool: &[u8], cap: usize, rng: &mut Random, limit: usize) -> Vec<u8> {
        let mut best = Vec::new();
        let mut distinct = 0;
        let mut solver = Tiling {
            pattern: self,
            pool,
            cap,
            rng,
            budget: 0,
            used: Vec::new(),
            path: Vec::new(),
        };
        for _ in 0..6 {
            solver.budget = limit + 1;
            if solver.walk(self.opening(true)) {
                let n = solver.used.len();
                if n > distinct {
                    best = solver.path.clone();
                    distinct = n;
                }
                if n == cap {
                    break;
                }
            }
            solver.used.clear();
            solver.path.clear();
        }
        best
    }

    pub fn deal(&self, rng: &mut Random) -> Vec<u8> {
        let keys: Vec<_> = ORDER
            .into_iter()
            .filter(|id| self.queue.contains(id))
            .collect();
        let mut solver = Builder {
            pattern: self,
            rng,
            keys,
            counts: [0; 7],
            budget: 0,
            tuck: false,
            dead: HashSet::new(),
            path: Vec::new(),
        };
        for &id in &self.queue {
            solver.counts[id as usize] += 1;
        }
        let field = self.opening(false);
        // The tuck model admits a sideways slide under an overhang.
        for (tuck, attempts, budget) in [(false, 6, 8000), (true, 3, 600)] {
            solver.tuck = tuck;
            for _ in 0..attempts {
                solver.dead.clear();
                solver.budget = budget;
                if solver.walk(field) {
                    return solver.path;
                }
            }
        }
        let mut fallback = self.queue.clone();
        shuffle(&mut fallback, rng);
        fallback
    }
}

struct Tiling<'a> {
    pattern: &'a Pattern,
    pool: &'a [u8],
    cap: usize,
    rng: &'a mut Random,
    budget: usize,
    used: Vec<u8>,
    path: Vec<u8>,
}
impl Tiling<'_> {
    fn walk(&mut self, field: u128) -> bool {
        let p = self.pattern;
        let cols = p.cols as i32;
        let target = field.trailing_ones() as i32;
        if target == p.goal as i32 * cols {
            return true;
        }
        if self.budget == 0 {
            return false;
        }
        self.budget -= 1;
        let mut available = if self.used.len() >= self.cap {
            self.used.clone()
        } else {
            self.pool.to_vec()
        };
        shuffle(&mut available, self.rng);
        for piece in available {
            let mut turns: Vec<_> = p.shapes()[piece as usize].iter().collect();
            shuffle(&mut turns, self.rng);
            'angle: for cells in turns {
                let mut next = field;
                for &(x, y) in cells {
                    let gx = target % cols + x - cells[0].0;
                    let gy = target / cols + y;
                    if !(0..cols).contains(&gx) || gy >= p.goal as i32 {
                        continue 'angle;
                    }
                    let bit = 1u128 << (gy * cols + gx);
                    if next & bit != 0 {
                        continue 'angle;
                    }
                    next |= bit;
                }
                let new = !self.used.contains(&piece);
                if new {
                    self.used.push(piece);
                }
                self.path.push(piece);
                if self.walk(next) {
                    return true;
                }
                if new {
                    self.used.pop();
                }
                self.path.pop();
            }
        }
        false
    }
}

struct Builder<'a> {
    pattern: &'a Pattern,
    rng: &'a mut Random,
    keys: Vec<u8>,
    counts: [u8; 7],
    budget: usize,
    tuck: bool,
    dead: HashSet<(u128, [u8; 7])>,
    path: Vec<u8>,
}
impl Builder<'_> {
    fn walk(&mut self, field: u128) -> bool {
        if self.path.len() == self.pattern.queue.len() {
            return field == 0;
        }
        if self.budget == 0 {
            return false;
        }
        self.budget -= 1;
        if self.dead.contains(&(field, self.counts)) {
            return false;
        }
        let mut keys = self.keys.clone();
        shuffle(&mut keys, self.rng);
        for id in keys {
            if self.counts[id as usize] == 0 {
                continue;
            }
            self.counts[id as usize] -= 1;
            self.path.push(id);
            let mut moves = self.moves(field, id);
            shuffle(&mut moves, self.rng);
            moves.sort_by_key(|m| m.1);
            for (next, _) in moves {
                if self.walk(next) {
                    return true;
                }
            }
            self.path.pop();
            self.counts[id as usize] += 1;
        }
        self.dead.insert((field, self.counts));
        false
    }

    fn moves(&self, field: u128, id: u8) -> Vec<(u128, u32)> {
        let p = self.pattern;
        let cols = p.cols as i32;
        let height = p.goal as i32 + p.size as i32;
        let full = (1u128 << cols) - 1;
        let left = (p.queue.len() - self.path.len()) as u32 * p.size as u32;
        let mut moves = Vec::new();
        for shape in &p.shapes()[id as usize] {
            let top = shape.last().unwrap().1;
            let width = shape.iter().map(|c| c.0).max().unwrap() + 1;
            for x in 0..=cols - width {
                let mask = shape.iter().fold(0u128, |m, (cx, cy)| {
                    m | 1u128 << ((top - cy) * cols + x + cx)
                });
                for y in 0..height - top {
                    // Rest on the floor or on existing cargo. The drop
                    // model also requires a clear path from above.
                    let pos = mask << (y * cols);
                    if pos & field != 0 || y > 0 && (pos >> cols) & field == 0 {
                        continue;
                    }
                    if !self.tuck
                        && (y + 1..height - top).any(|v| (mask << (v * cols)) & field != 0)
                    {
                        continue;
                    }
                    let mut next = 0;
                    let mut high = 0;
                    let mut columns = [0u32; 10];
                    let mut occupied = field | pos;
                    while occupied != 0 {
                        let row = occupied & full;
                        occupied >>= cols;
                        if row == full {
                            continue;
                        }
                        next |= row << (high * cols);
                        high += 1;
                        for (cx, cell) in columns[..cols as usize].iter_mut().enumerate() {
                            if row & (1 << cx) != 0 {
                                *cell = high as u32;
                            }
                        }
                    }
                    if (high * cols) as u32 > next.count_ones() + left {
                        continue;
                    }
                    if !self.tuck && columns.iter().sum::<u32>() > next.count_ones() {
                        continue;
                    }
                    let bumps = columns[..cols as usize]
                        .windows(2)
                        .map(|w| w[0].abs_diff(w[1]))
                        .sum::<u32>();
                    moves.push((next, (high * cols) as u32 + bumps));
                }
            }
        }
        moves
    }
}

#[test]
fn exact_inventories_and_playable_orders() {
    // app/src/game/contracts.ts generateContract(20261225, tier, 2, id)
    // and dealPatternQueue(ticket, ticket.lineCells, mulberry32(140)).
    for (variant, (tier, inventory, deal)) in [
        (1, "IIII", "IIII"),
        (3, "IIIIII", "IIIIII"),
        (4, "LLJJJJ", "JLJJLJ"),
        (5, "LLJJ", "JJLL"),
        (6, "TLJJJ", "JJTLJ"),
        (7, "IIILLJJZ", "LZILJJII"),
        (9, "IIIIOOOTTJ", "OITOTOJIII"),
        (11, "IOOOOTLL", "OOLTOOLI"),
    ]
    .into_iter()
    .enumerate()
    {
        let p = Pattern::generate(tier, Some(variant), &mut Random(20261225 + 2 * 7919));
        let ids = |items: &[u8]| {
            items
                .iter()
                .map(|id| b"IOTSZJL"[*id as usize] as char)
                .collect::<String>()
        };
        assert_eq!(ids(&p.queue), inventory);
        assert_eq!(ids(&p.deal(&mut Random(140))), deal);
        if variant == 4 {
            assert_eq!(p.wall, [0, 1, 1, 0, 1, 0, 1, 0]);
        }
    }
}
