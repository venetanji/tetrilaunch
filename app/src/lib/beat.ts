/** Fire inside, measured against the shipped bay-1.mp3 (see docs/bay-pulse.md).
 * A loop starts at media zero, not the next whole multiple of the period. */
const FIRE_INSIDE = { bpm: 140, firstBeatSeconds: 0.147 };
const PERIOD = 60 / FIRE_INSIDE.bpm;
const SHOT_WINDOW = 0.080;
const DECAY = 0.200;

/** One instance per bay. No queued crossings: a slow draw, resume or seek
 * samples only the envelope at the new playhead. */
export class Beat {
  private accented: number | null = null;

  reset(): void {
    this.accented = null;
  }

  private phase(seconds: number | null): number | null {
    if (seconds === null || !Number.isFinite(seconds) || seconds < 0) return null;
    const phase = (seconds - FIRE_INSIDE.firstBeatSeconds) / PERIOD;
    // Leave a consumed window closed through a brief mute, but re-arm it
    // after moving away (including a native loop back to media zero).
    if (Math.round(phase) !== this.accented) this.reset();
    return phase;
  }

  draw(seconds: number | null): number {
    const phase = this.phase(seconds);
    if (phase === null || phase < 0) return 0;
    // Rounding tolerance at the exact grid point, well below a sample.
    const age = Math.max(0, phase - Math.floor(phase + 1e-9)) * PERIOD;
    return Math.max(0, 1 - age / DECAY) ** 2;
  }

  shot(seconds: number | null): boolean {
    const phase = this.phase(seconds);
    if (phase === null) return false;
    const nearest = Math.round(phase);
    if (nearest === this.accented || Math.abs(phase - nearest) * PERIOD > SHOT_WINDOW) return false;
    this.accented = nearest;
    return true;
  }
}
