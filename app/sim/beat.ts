import assert from "node:assert/strict";
import { Beat } from "../src/lib/beat";

const beat = new Beat();
const first = 0.147;
const period = 60 / 140;
for (const missing of [null, NaN, Infinity, -1]) {
  assert.equal(beat.draw(missing), 0);
  assert.equal(beat.shot(missing), false);
}
assert.equal(beat.draw(first - 0.01), 0);
assert.equal(beat.draw(first), 1);
const tail = beat.draw(first + 0.05);
assert(tail > 0 && tail < 1);
assert.equal(beat.draw(first + 0.05), tail, "a stationary clock cannot advance the pulse");
assert.equal(beat.shot(first - 0.081), false);
assert.equal(beat.shot(first - 0.079), true);
assert.equal(beat.shot(first + 0.01), false, "same beat either side of the peak");
assert.equal(beat.draw(null), 0);
assert.equal(beat.shot(first + 0.03), false, "mute did not re-arm this beat");
assert.equal(beat.shot(first + period + 0.079), true);
assert.equal(beat.draw(first + 300.5 * period), 0, "seek cannot catch up missed beats");
assert(beat.draw(first + 300 * period) > 0.999);
assert.equal(beat.shot(first), true, "seek back into a previous phrase");
beat.draw(193.6);
assert.equal(beat.draw(0), 0);
assert.equal(beat.shot(first), true, "first beat available again after loop");
beat.reset();
assert.equal(beat.shot(first), true, "new run");
