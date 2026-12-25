// Emit to temporary storage with "tsx sim/native-reference.ts > reference.json".
import { AIM_CONE, Cannon } from "../src/game/cannon";
import { compactorSpeedFor } from "../src/game/compactor";
import { CELL, WALL_INNER } from "../src/game/engine";
import { makeBaseLevel, type LevelConfig } from "../src/game/level";
import { levelForRun, newRun } from "../src/game/run";
import { newTiers, stockTiers } from "../src/game/upgrades";

const seed = 140;

function normalize(cfg: LevelConfig) {
  const cannon = new Cannon(cfg, seed);
  const queue = Array.from({ length: 28 }, (_, i) => {
    const loaded = cannon.currentType;
    cannon.markShot(i * cfg.cooldownMs);
    return loaded;
  }).join("");
  return {
    queue, gravity: cfg.gravity, speedMin: cannon.speedMin, speedMax: cannon.speedMax,
    aimCone: AIM_CONE, windMax: cfg.windMax, windGust: cfg.windGust,
    breakStretch: cfg.jointBreakStretch, stiffness: cfg.jointStiffness,
    open: WALL_INNER - cfg.compactorOpenCells * CELL,
    closed: WALL_INNER - cfg.compactorMinLineCells * CELL,
    pressSpeed: compactorSpeedFor(cfg), cooldownMs: cfg.cooldownMs,
    funds: cfg.startingFunds, target: cfg.targetScore, cost: cfg.launchCost,
    seconds: cfg.timeLimitSec, row: cfg.scorePerLine, fine: cfg.penaltyPerLostPiece,
    scrapPerLine: cfg.scrapPerLine, scrapPerBay: cfg.scrapPerBay,
    bonds: cfg.bondBreakerCharges, bombs: cfg.bombCharges, thaw: cfg.thawCharges,
    thresholds: cfg.pileTiers.map(t => ({ ...t, cubes: t.cubes + cfg.pileAllowance })),
  };
}

const cases = [];
for (let tier = 1; tier <= 10; tier++) {
  for (let bay = 1; bay <= 10; bay++) {
    const base = normalize(makeBaseLevel(bay - 1, tier));
    for (const rig of ["bare", "stock"] as const) {
      const run = newRun(seed, [], 0, rig === "stock" ? stockTiers() : newTiers(), tier);
      run.levelIndex = bay - 1;
      cases.push({ tier, bay, rig, base, config: normalize(levelForRun(run)) });
    }
  }
}
console.log(JSON.stringify({ seed, cases }, (_, value: unknown) =>
  value === Infinity ? "Infinity" : value));
