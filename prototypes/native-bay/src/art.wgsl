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
    let rotated = mat2x2f(style.y, style.z, -style.z, style.y) * local;
    let p = rect.xy + select(rotated, local, style.x == 1.0);
    return Varyings(vec4f(p / vec2f(640,-360) + vec2f(-1,1), 0, 1),
                    local, rect.zw * 0.5, ink, style, glyph);
}

fn linear(c: vec3f) -> vec3f {
    return c * (c * (c * 0.305306 + 0.682171) + 0.012523);
}

// Long overlapping sine waves. The surface spanned by each crest fades
// upwards, leaving the bright dots of the prediction line unobstructed.
fn ribbon(d: f32, width: f32) -> f32 {
    let body = max(0.0, 1.0 - abs(d / select(width, 14.0, d > 0.0)));
    let rim = 1.0 - smoothstep(0.0f, 2.0f, abs(d));
    return body * body * 0.64 + rim * 0.36;
}

// Each section reshapes the same sky. The sun rises from the city, moves
// behind a crescent shadow, gains rings or splits into a pair of stars.
fn dusk(p: vec2f, phase: f32, level: f32, weights: vec3f) -> vec3f {
    let energy = max(0.0, level);
    let moon = weights.x;
    let eclipse = weights.y;
    let twins = weights.z;
    let night = moon + eclipse;
    let warm = vec3f(1.0, 0.34, 0.105);
    let ice = vec3f(0.21, 0.94, 0.95);
    let violet = vec3f(0.67, 0.32, 1.0);
    let x = p.x * 0.007;
    let sway = sin(x * 0.55 - phase);
    let glow = length((p - vec2f(688,437)) / vec2f(718,455));
    let g = max(0.0, 1.0 - glow);
    let horizon = mix(vec3f(0.83,0.26,0.42),vec3f(0.03,0.52,0.65),night);
    let base = mix(vec3f(0.032,0.055,0.119), vec3f(0.18,0.14,0.35), g);
    var c = mix(base, horizon, g*g*g);
    c += twins * vec3f(0.34,0.055,0.005) * g;
    // One fixed star per cell, underneath the moving bodies. Drawing them
    // over the sun would leave dark specks as it moves across the sky.
    if p.y < 300.0 {
        let cell = floor(p / 60.0);
        let id = cell.x + 23.0 * cell.y;
        let star = 5.0 + 50.0 * fract(vec2f(id * 0.618034, id * id * 0.11369));
        let delta = abs(p - cell*60.0 - (floor(star/2.0)*2.0 + 1.0));
        let glint = p.y > 12.0 && fract(id * 0.31) > 0.85 && min(delta.x,delta.y) < 1.0 && max(delta.x,delta.y) < 5.0;
        if glint || max(delta.x,delta.y) < 1.0 {
            c += select(vec3f(0.25,0.25,0.37),vec3f(0.40,0.43,0.58),glint);
        }
    }
    if level >= 0.0 && p.y < 430.0 {
        let height = 24.0 + 47.0 * energy;
        let far = 204.0 + height * sin(x + phase) + 34.0 * sway;
        let near = 233.0 + height * sin(x * 1.34 - phase) - 24.0 * sway;
        let middle = 246.0 + height * sin(x * 0.86 + 2.0 * phase) + 18.0 * sway;
        let cool = mix(vec3f(0.02,0.28,0.39), vec3f(0.37,0.14,0.55), energy);
        let rose = mix(vec3f(0.19,0.09,0.4), vec3f(0.62,0.12,0.29), energy);
        let lower = mix(mix(rose, ice * 0.45, night), warm * 0.6, twins);
        let upper = mix(mix(cool, violet * 0.52, night), vec3f(0.64,0.09,0.22), twins);
        c += (upper * ribbon(p.y - far, 102.0) + lower * ribbon(p.y - near, 118.0)
                + mix(upper, lower, 0.42) * ribbon(p.y - middle, 64.0) * 0.68)
                * (0.50 + energy * 0.28) * (1.0 - eclipse * 0.55);
        if moon > 0.001 {
            // A soft curtain hangs from the traveling crests during breaks.
            let folds = 0.56 + 0.22 * sin(x*7.0 + 3.0*sway) + 0.12 * sin(x*21.0 + phase);
            let veil = ribbon(p.y - near - 38.0, 230.0) * folds;
            c += moon * veil * mix(ice, violet, 0.5 + 0.5*sway);
        }
    }

    let center = vec2f(688.0 + moon*222.0 - twins*217.0,
        420.0 - energy*23.0 - moon*254.0 - eclipse*194.0 - twins*128.0);
    let sun = p - center;
    let r = length(sun);
    let radius = 129.0 - moon*68.0 - eclipse*32.0 + twins*20.0;
    let rim = abs(r-radius);
    let t = smoothstep(-1.0f,0.28f,sun.y/radius);
    let stripes = smoothstep(t*t*0.86-0.09,t*t*0.86,fract(sun.y / 13.0));
    let disk = 1.0 - smoothstep(radius-1.5,radius,r);
    let shade = 1.0 - smoothstep(radius-2.0,radius,length(sun - vec2f(-21.0,-13.0)));
    let face = mix(vec3f(1,0.66,0.39),vec3f(0.9,0.23,0.43), t);
    let shadow = vec3f(0.035,0.036,0.11);
    let crescent = mix(vec3f(0.64,0.98,1.0),shadow,shade);
    let surface = mix(mix(face, crescent, moon), shadow, eclipse);
    c = mix(c, surface, disk * mix(stripes*0.82,1.0,night));
    c += mix(vec3f(0.2,0.075,0.025),ice*0.15,night) * max(0.0, 1.0 - rim / 80.0)
        * (0.55 + energy * 0.55);

    if eclipse > 0.001 {
        // A tilted disk wraps behind the planet and crosses its front.
        let tilt = -0.23 + 0.075 * sin(phase);
        let q = vec2f(sun.x + tilt*sun.y, sun.y - tilt*sun.x);
        let d = length(vec2f(q.x, q.y*5.2));
        let visible = select(1.0,1.0-disk,q.y < 0.0);
        // The 5.2x vertical compression needs wider edges than the sky
        // ribbons to keep the orbit continuous as the disk tilts.
        let bands = 0.63 * (1.0 - smoothstep(0.0f,9.0f,abs(d-224.0)))
                  + 0.39 * (1.0 - smoothstep(0.0f,28.0f,abs(d-214.0)))
                  + 0.30 * (1.0 - smoothstep(0.0f,8.0f,abs(d-289.0)))
                  + 0.18 * (1.0 - smoothstep(0.0f,8.0f,abs(d-324.0)));
        let hue = mix(violet,ice, smoothstep(-230.0f,230.0f,q.x));
        let halo = 0.65 / (1.0 + rim*rim*0.14) + 0.3 * max(0.0,1.0-rim/36.0);
        c += eclipse * hue * (visible * bands * (0.6 + energy*0.25) + halo);
    }
    if twins > 0.001 {
        let other = p - vec2f(921.0,157.0 + 13.0*sin(phase));
        let distance = length(other);
        let corona = max(0.0,1.0 - abs(distance-68.0)/106.0);
        c += twins * warm * corona*corona * 0.44;
        let small = 1.0-smoothstep(65.0f,67.0f,distance);
        c = mix(c,mix(vec3f(1.0,0.8,0.35),warm,smoothstep(-60.0f,60.0f,other.y)),twins*small);
        c += twins * warm * 0.45 * (1.0-smoothstep(0.0f,1.8f,abs(distance-85.0)));
    }
    // A fixed checker, anchored in the world, softens the palette steps
    // without making the sky glitter or following the camera resolution.
    let checker = (u32(p.x * 0.5) + u32(p.y * 0.5)) & 1u;
    let bias = select(0.32, 0.68, checker == 1u);
    return floor(clamp(c,vec3f(0),vec3f(1)) * 28.0 + bias) / 28.0;
}

fn stamp(bits: vec2u, uv: vec2u) -> bool {
    let word = select(bits.x,bits.y,uv.y>=4u);
    return ((word >> ((uv.y % 4u) * 8u + uv.x)) & 1u) != 0u;
}

@group(0) @binding(0) var atlas: texture_2d<f32>;

@fragment
fn fs(v: Varyings) -> @location(0) vec4f {
    let p = v.local;
    let half = v.half_size;
    let style = i32(v.style.x);
    var c = v.ink.rgb;
    var a = v.ink.a;
    switch style {
        case 1: {
            let sky = floor((p + half) * 0.5) * 2.0 + 1.0;
            c = dusk(sky, v.style.w, bitcast<f32>(v.glyph.x), vec3f(v.style.yz, bitcast<f32>(v.glyph.y)));
        }
        case 2: {
            let unit = select(1.0,2.0,half.x>=10.0);
            let d = length((floor(p/unit)+0.5)*unit) - half.x;
            let width = v.style.w;
            let dist = select(d, abs(d + width * 0.5) - width * 0.5, width > 0.0);
            a *= select(0.0,1.0,dist <= 0.0);
        }
        case 3: {
            let falloff = max(0.0, 1.0 - length((floor(p/2.0)*2.0+1.0) / half));
            a *= floor(falloff * falloff * 6.0 + 0.5) / 6.0;
        }
        case 4: {
            let uv = vec2u(clamp((p/half+1.0)*4.0,vec2f(0),vec2f(7.99)));
            a *= select(0.0,1.0,stamp(v.glyph,uv));
        }
        case 5: {
            // Integer fetches keep hard pixel edges, even while tumbling.
            let origin = vec2u(v.glyph.x & 65535u, v.glyph.x >> 16u);
            let size = vec2u(v.glyph.y & 65535u, v.glyph.y >> 16u);
            let pixel = vec2u((p/half + 1.0)*0.5 * vec2f(size));
            let tile = textureLoad(atlas, origin + min(pixel,size - 1u), 0);
            c = tile.rgb;
            a *= tile.a;
        }
        case 6: {
            // Sample rotated machinery in a two-unit grid around its pivot.
            let rotation = mat2x2f(v.style.y, v.style.z, -v.style.z, v.style.y);
            let sample = floor((rotation*p)*0.5)*2.0 + 1.0;
            let q = abs(transpose(rotation)*sample);
            a *= select(0.0,1.0,all(q <= half - 2.0));
        }
        case 7: {
            // Quiet the yard behind the pile without a hard edge at the top row.
            let uv = (p + half) / (2.0 * half);
            a *= 0.94 * smoothstep(0.0f, 0.40f, uv.x) * smoothstep(0.0f, 0.45f, uv.y);
        }
        case 8: {
            // A pixelated furnace behind the scrap. One narrow quad per
            // occupied column, with the same wave at both sides of a seam.
            let column = round(v.ink.g * 255.0);
            let x = floor((column*40.0 + p.x + half.x) / 3.0) * 3.0;
            let y = floor((half.y-p.y)/3.0)*3.0;
            let t = v.style.w;
            let heat = v.ink.r;
            let edge = bitcast<vec2f>(v.glyph);
            let height = mix(edge.x,edge.y,0.5+p.x/40.0);
            let flow = sin(x*0.092-t*4.0)+0.52*sin(x*0.217+t*6.0);
            let flame = max(0.0,sin(x*0.17+t*3.0+flow));
            let crest = height-10.0 + (7.0+heat*5.0)*flow + (5.0+16.0*heat)*flame*flame;
            let d = y-crest;
            let rolling = sin(y*0.12-t*5.0+flow*1.5);
            let fire = vec3f(1.0,0.50-heat*0.32,0.10);
            let coal = vec3f(0.46,0.085,0.105);
            let band = floor((0.5+0.5*rolling)*4.0)/4.0;
            c = mix(coal,fire,0.22+band*0.56);
            if d > -10.0 { c = fire; }
            if abs(d)<2.5 { c = vec3f(1.0,0.86-heat*0.16,0.39); }
            let glow = 1.0-smoothstep(1.0f,36.0f,d);
            a = smoothstep(20.0f,146.0f-44.0*heat,height) * glow *
                select(0.28+heat*0.18,0.84,d > -10.0);
        }
        default: {}
    }
    return vec4f(linear(c),a);
}
