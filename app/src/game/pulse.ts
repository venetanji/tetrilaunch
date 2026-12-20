import { playPulseAccent, pulsePosition } from "../lib/audio";
import { Beat } from "../lib/beat";
import { createPulseGL } from "./pulseGL";
import type { Viewport } from "./render";

// Browser experiments are local to the URL. Electron can opt in at build
// time without changing its app:// origin, launch arguments or save schema.
export const pulseMode = import.meta.env.DEV
  ? new URLSearchParams(location.search).get("pulse")
  : import.meta.env.VITE_BAY_PULSE;

export class Pulse {
  private readonly layer = document.createElement("canvas");
  private readonly gl = createPulseGL(this.layer);
  private readonly motion = window.matchMedia?.("(prefers-reduced-motion: reduce)");
  private readonly beat = new Beat();
  private shotAt: number | null = null;
  private clearAt = -Infinity;

  constructor(canvas: HTMLCanvasElement, private readonly reduced: boolean) {
    if (!this.gl) return;
    this.layer.id = "pulse";
    this.layer.setAttribute("aria-hidden", "true");
    this.layer.style.cssText = "position:absolute;inset:0;pointer-events:none";
    canvas.after(this.layer);
  }

  get active(): boolean {
    return !!this.gl && !this.layer.style.visibility;
  }

  shot(): void {
    if (!this.active) return;
    const position = pulsePosition();
    if (this.beat.shot(position)) {
      this.shotAt = position;
      playPulseAccent();
    }
  }

  // A clear belongs to gameplay even with the music off. Only this
  // independent animation has a duration outside the media timeline.
  clear(now = performance.now()): void {
    this.clearAt = now;
  }

  pause(): void {
    this.layer.hidden = true;
    this.shotAt = null;
    this.clearAt = -Infinity;
  }

  draw(view: Viewport, now = performance.now()): void {
    if (!this.active) return;
    const canvas = this.layer;
    if (canvas.hidden) canvas.hidden = false;
    if (canvas.width !== innerWidth) canvas.width = innerWidth;
    if (canvas.height !== innerHeight) canvas.height = innerHeight;
    const position = pulsePosition();
    const age = position === null || this.shotAt === null ? Infinity : position - this.shotAt;
    if (age < 0 || age >= 0.2) this.shotAt = null;
    this.gl?.draw(view, this.beat.draw(position), this.shotAt === null ? 0 : 1 - age / 0.2,
      Math.max(0, 1 - (now - this.clearAt) / 480), this.reduced || !!this.motion?.matches);
  }

  dispose(): void {
    this.layer.remove();
    this.gl?.dispose();
  }
}
