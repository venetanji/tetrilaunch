// One quad per shape, glyph or light. Local coordinates rotate with rigid bodies.
// Authored colors are sRGB, converted before blending into the surface.
struct Varyings {
    @builtin(position) clip: vec4f,
    @location(0) local: vec2f,
    @location(1) half_size: vec2f,
    @location(2) ink: vec4f,
    @location(3) @interpolate(flat) style: vec4f,
    @location(4) @interpolate(flat) glyph: vec2u,
}

@vertex
fn vs(@builtin(vertex_index) id: u32,
      @location(0) rect: vec4f,
      @location(1) ink: vec4f,
      @location(2) style: vec4f,
      @location(3) glyph: vec2u) -> Varyings {
    let uv = vec2f(f32(id & 1u), f32(id >> 1u)) * 2.0 - 1.0;
    let local = rect.zw * 0.5 * uv;
    let p = rect.xy + mat2x2f(style.y, style.z, -style.z, style.y) * local;
    return Varyings(vec4f(p / vec2f(640,-360) + vec2f(-1,1), 0, 1),
                    local, rect.zw * 0.5, ink, style, glyph);
}

fn linear(c: vec3f) -> vec3f {
    return c * (c * (c * 0.305306 + 0.682171) + 0.012523);
}

fn dusk(p: vec2f, beat: f32) -> vec3f {
    let glow = length((p - vec2f(688,437)) / vec2f(718,455));
    let g = max(0.0, 1.0 - glow);
    let base = mix(vec3f(0.032,0.055,0.119), vec3f(0.18,0.14,0.35), g);
    var c = mix(base, vec3f(0.83,0.26,0.42), g*g*g);
    let sun = p - vec2f(688,420);
    let r = length(sun);
    let stripe = fract(sun.y / 13.0);
    let t = smoothstep(-132.0f,35.0f,sun.y);
    let disk = (1.0 - smoothstep(128.0f,129.0f,r)) * smoothstep(t*t*0.86-0.09,t*t*0.86,stripe);
    c = mix(c, mix(vec3f(1,0.66,0.39),vec3f(0.9,0.23,0.43), t), disk * 0.82);
    c += vec3f(0.20,0.075,0.025) * max(0.0, 1.0 - abs(r - 129) / 80) * (0.55 + beat);
    let edge = min(min(p.x,1280-p.x),min(p.y,720-p.y));
    let wash = max(0.0,1.0 - edge / 168);
    c += vec3f(0.015,0.145,0.20) * wash * wash * beat;
    return c;
}

@fragment
fn fs(v: Varyings) -> @location(0) vec4f {
    let p = v.local;
    let half = v.half_size;
    let style = i32(v.style.x);
    var c = v.ink.rgb;
    var a = v.ink.a;
    switch style {
        case 1: { c = dusk(p + half, v.style.w); }
        case 2: {
            let d = length(p) - half.x;
            let width = v.style.w;
            let dist = select(d, abs(d + width * 0.5) - width * 0.5, width > 0.0);
            a *= 1.0 - smoothstep(-1.0f,0.0f,dist);
        }
        case 3: {
            let falloff = max(0.0, 1.0 - length(p / half));
            a *= falloff * falloff;
        }
        case 4: {
            let uv = vec2u(clamp((p/half+1.0)*4.0,vec2f(0),vec2f(7.99)));
            let bits = select(v.glyph.x,v.glyph.y,uv.y>=4u);
            a *= f32((bits >> ((uv.y % 4u) * 8u + uv.x)) & 1u);
        }
        case 5: {
            // Machined face with dark gasket, a lit top edge and recessed diamond.
            let q = p / half;
            let d = max(abs(q.x),abs(q.y));
            let manhattan = abs(q.x) + abs(q.y);
            let edge = max(d, (manhattan+0.16)*0.5);
            let face = c * (0.96 - 0.12*q.y);
            let bevel = select(c * 0.54, mix(c,vec3f(1),0.51), q.y < -abs(q.x));
            c = mix(face,bevel,smoothstep(0.71f,0.78f,d));
            c *= 1.0 - 0.25 * (1.0 - smoothstep(0.02f,0.10f,abs(manhattan - 0.36)));
            c = mix(c,vec3f(0.03,0.055,0.12),smoothstep(0.89f,0.96f,edge));
            a *= 1.0 - smoothstep(0.95f,1.0f,edge);
        }
        default: {}
    }
    return vec4f(linear(c),a);
}
