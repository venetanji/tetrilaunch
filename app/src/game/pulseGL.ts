import { CANNON } from "./cannon";
import { CELL, WORLD } from "./engine";
import type { Viewport } from "./render";

// One quad per wall, one floor, one rear cannon arc, then a fixed row of
// sparks. Generate corners on the GPU so even the burst only needs uniforms.
const SPARKS = 24;
const vertex = `#version 300 es
uniform vec4 fit; // CSS world origin and scale converted to clip space
uniform vec4 cue; // beat, shot, clear, motion allowed
out vec2 uv;
flat out int kind;
const vec2 bay = vec2(${WORLD.width}, ${WORLD.height});
const float cell = ${CELL}.0;
void main() {
  int id = gl_InstanceID;
  vec2 q = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  vec2 p;
  if (id < 3) {
    // uv measures distance along and into the rail. Leave the sky open.
    kind = 0;
    uv = q * vec2(id == 2 ? bay.x : bay.y, 1.5 * cell);
    if (id == 2) p = vec2(uv.x, bay.y - uv.y);
    else p = vec2(id == 0 ? uv.y : bay.x - uv.y, bay.y - uv.x);
  } else if (id == 3) {
    kind = 1;
    uv = (q * 2.0 - 1.0) * 90.0;
    p = vec2(${CANNON.x}, ${CANNON.y}) + uv;
  } else {
    kind = 2;
    float i = float(id - 4);
    float t = 1.0 - cue.z;
    float speed = fract(i * 0.618);
    float lean = fract(i * 0.414) - 0.5;
    uv = q * 2.0 - 1.0;
    vec2 shard = uv * vec2(2.5, 6.0 + speed * 7.0) * (1.0 - t * 0.6);
    float rise = t * (140.0 + speed * 140.0) - 130.0 * t * t;
    p = vec2(bay.x * (0.50 + 0.48 * i / ${SPARKS}.0) + lean * (t * 64.0 - shard.y),
             bay.y - rise) + shard;
  }
  gl_Position = vec4(fit.xy + p * fit.zw, 0.0, 1.0);
}`;

const fragment = `#version 300 es
precision highp float;
uniform vec4 cue;
in vec2 uv;
flat in int kind;
out vec4 color;
void main() {
  float motion = cue.w;
  float beat = cue.x * mix(0.23, 1.0, motion);
  float burst = cue.z * mix(0.32, 1.0, motion);
  vec3 tint = mix(vec3(0.0, 0.86, 1.0), vec3(1.0, 0.26, 0.65), min(1.0, burst * 2.0));
  float a;
  if (kind == 0) {
    float along = uv.x + uv.y * 0.55;
    float slot = step(0.19, fract(along / ${CELL}.0));
    float glow = 1.0 - smoothstep(0.0, ${CELL * 1.5}.0, uv.y);
    float strip = slot * (1.0 - smoothstep(1.5, 2.5, abs(uv.y - 6.0)));
    float chase = 1.0 - smoothstep(0.0, 0.18, abs(fract(along / 320.0 + cue.x * motion) - 0.5));
    a = glow * (0.025 + 0.15 * beat + 0.26 * burst)
      + strip * (0.25 + beat * (0.35 + 0.4 * chase) + burst);
    tint += vec3(chase * beat * strip * 0.8);
  } else if (kind == 1) {
    float r = 62.0 + motion * (1.0 - cue.y) * 22.0;
    float d = abs(length(uv) - r);
    a = (1.0 - smoothstep(1.5, 4.0, d)) * smoothstep(4.0, 28.0, -uv.x)
      * cue.y * mix(0.34, 0.9, motion);
    tint = vec3(0.9, 1.0, 0.46);
  } else {
    a = (1.0 - smoothstep(0.75, 1.0, abs(uv.x) + abs(uv.y))) * burst;
    tint = vec3(1.0, 0.75, 0.50);
  }
  a = min(0.95, a);
  color = vec4(min(vec3(1.0), tint) * a, a);
}`;

export function createPulseGL(canvas: HTMLCanvasElement) {
  const gl = canvas.getContext("webgl2", { alpha: true, antialias: false, depth: false });
  if (!gl) return null;
  const program = gl.createProgram();
  if (!program) return null;
  for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
    const shader = gl.createShader(type);
    if (!shader) {
      gl.deleteProgram(program);
      return null;
    }
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    gl.deleteProgram(program);
    return null;
  }

  gl.useProgram(program);
  const fit = gl.getUniformLocation(program, "fit");
  const cue = gl.getUniformLocation(program, "cue");
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  // Context loss is terminal for this optional layer. Never pause the bay
  // or ask the main 2D canvas to restore any of these resources.
  const hide = () => { canvas.style.visibility = "hidden"; };
  canvas.addEventListener("webglcontextlost", hide);
  return {
    draw(view: Viewport, beat: number, shot: number, clear: number, reduced: boolean) {
      const { width, height } = canvas;
      if (!width || !height || gl.isContextLost()) return;
      gl.viewport(0, 0, width, height);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.uniform4f(fit, 2 * view.ox / width - 1, 1 - 2 * view.oy / height,
        2 * view.scale / width, -2 * view.scale / height);
      gl.uniform4f(cue, beat, shot, clear, reduced ? 0 : 1);
      const count = clear && !reduced ? 4 + SPARKS : shot ? 4 : 3;
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, count);
    },
    dispose() {
      canvas.removeEventListener("webglcontextlost", hide);
      gl.deleteProgram(program);
    },
  };
}
