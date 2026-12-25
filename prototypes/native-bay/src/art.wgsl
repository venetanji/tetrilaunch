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
@group(0) @binding(1) var yard: texture_2d<f32>;
@group(0) @binding(2) var lettering: sampler;

// The background strip holds the nine locations after Launch Bay. Keep
// sampling on the native pixel grid, including in water and illuminated fog.
fn location(bay: u32, p: vec2f, time: f32, phase: f32, level: f32, sections: vec3f) -> vec3f {
    let uv = p / vec2f(1280.,720.);
    let x = uv.x;
    let y = uv.y;
    let energy = max(0.,level);
    let motion = select(0.,1.,level >= 0.);
    let t = time * motion;
    let beat = phase * motion;
    let sea = (bay == 2u && y > 0.79) || (bay == 6u && y > 0.74);
    var pixel = vec2u(p*0.5);
    if sea {
        // Reflections shear more near the quay. Buildings stay stationary.
        let shift = sin(y*437. + t*2. + sin(beat)*2.) + sin(y*90. + t*3.);
        pixel.x = u32(clamp(f32(pixel.x)+round(shift*(1.+energy)*motion),0.,639.));
    }
    let tile = vec2u(0u,144u+360u*(bay-2u));
    let paint = textureLoad(atlas, tile+pixel, 0).rgb;
    let light = max(paint.r,max(paint.g,paint.b));
    let a = sin(x*5.5 + beat) + 0.45*sin(x*9.5 - beat*2.);
    let b = sin(x*3.6 - beat) + 0.28*cos(x*10. + beat*3.);
    let wave = 0.30 + a*(0.038 + energy*0.044);
    let ridge = ribbon((y-wave)*720.,56.) + 0.7*ribbon((y-0.27-b*0.055)*720.,39.);
    let glow = 0.45 + 0.55*energy;
    var accent = vec3f(0.31,0.86,0.96);
    var fx = vec3f(0.);
    switch bay {
        case 2u: {
            // Hotel searchlights open over the dock on the chorus.
            let spread = 0.14+0.15*sin(beat)+sections.y*0.25;
            let shaft = abs(abs(x-0.5)-(0.16+(0.65-y)*spread));
            let beam = 1.-smoothstep(0.,0.008+0.035*max(0.,0.66-y),shaft);
            fx += vec3f(0.72,0.88,1.)*beam*max(0.,0.65-y)*0.54;
            if sea { fx += vec3f(0.9,0.7,0.27)*light*0.27*(0.5+0.5*sin(y*680.+t*3.)); }
        }
        case 3u: {
            // Backlit sand sweeps along the railway in two banks.
            accent = vec3f(1.,0.65,0.34);
            let dust = abs(y-0.48-0.06*sin(x*8.-t*0.64)-b*0.08);
            let drift = 0.5+0.5*sin(x*14.-t*1.2+5.*sin(y*19.-t));
            fx += accent*(1.-smoothstep(0.,0.31,dust))*(0.10+drift*0.27);
        }
        case 4u: {
            // Twin laser planes cross the assembly hall on long beats.
            accent = vec3f(0.98,0.21,0.65);
            let arm = abs(x-0.5);
            let plane = y - 0.085 - arm*(0.9+0.54*cos(beat));
            fx += vec3f(0.14,0.84,1.)*ribbon(plane*720.,74.)*0.57;
            fx += accent*pow(max(0.,cos(y*40.-beat*6.)),20.)*light*0.39;
        }
        case 5u, 10u: {
            accent = vec3f(1.,0.41,0.12);
            if bay==5u {
                // Flow follows only the molten yellow metal.
                let lava = smoothstep(0.53,0.97,paint.r)*smoothstep(0.15,0.78,paint.g);
                fx += accent*lava*(0.29+0.22*sin(87.*y-8.*t+sin(x*107.)));
            } else {
                let radius = length((uv-vec2f(0.50,0.59))*vec2f(1.78,1.));
                let breath = 1.-smoothstep(0.,0.53+0.13*sin(beat*2.),radius);
                fx += vec3f(1.,0.11,0.04)*breath*breath*(0.48+0.42*sin(beat*2.));
                fx += accent * ribbon((radius-0.1-0.43*fract(beat/6.283185))*-540.,42.) * breath*0.32;
            }
        }
        case 6u: {
            // Aurora over the glacier. Falling snow is drawn below.
            accent = vec3f(0.25,1.,0.84);
            let curtain = ribbon((y-wave+0.13)*720.,145.);
            fx += mix(accent,vec3f(0.56,0.34,1.),0.5+0.5*b*0.7)*curtain*(0.38+0.18*sin(x*175.+a*8.));
        }
        case 7u: {
            accent = vec3f(0.68,1.,0.21);
            let mist = abs(y-0.71-0.10*b-0.07*sin(t*0.8+16.*x));
            fx += accent*(1.-smoothstep(0.,0.23,mist))*0.25;
            fx += accent*max(0.,paint.g-paint.r)*(0.5+0.5*cos(26.*y+t*2.))*0.66;
        }
        case 8u: {
            // Raking glints travel across the chrome spires.
            accent = vec3f(0.94,0.48,0.86);
            let glint = pow(max(0.,cos(13.*x-3.*y-beat*2.)),24.);
            fx += vec3f(0.67,0.83,1.)*glint*light*light*0.61;
        }
        default: {
            // Two arcs of light orbit the gravity well at different rates.
            accent = vec3f(0.73,0.29,1.);
            let q = uv-vec2f(0.50,0.48);
            let z = vec2f(q.x*1.78,q.y+0.29*q.x);
            let dir = z / max(length(z),0.001);
            let core = length(z*vec2f(1.,3.4));
            let arc = dot(dir,vec2f(sin(beat*2.),cos(beat*2.)));
            fx += vec3f(1.,0.58,0.18)*ribbon((core-0.4)*170.,27.)*arc*arc*0.65;
            fx += accent*ribbon((length(z)-0.31-0.04*a)*630.,40.)*max(0.,-arc)*0.63;
        }
    }
    // New sections shift the atmosphere without lifting the dark floor.
    let wash = vec3f(0.72,0.95,1.24)*sections.x + vec3f(1.28,0.64,0.89)*sections.y + vec3f(1.08,1.20,0.77)*sections.z;
    let grade = wash + vec3f(max(0.,1.-dot(sections,vec3f(1.))));
    let shade = 0.57 + 0.08*energy - 0.13*smoothstep(0.35,0.91,y);
    let ground = vec3f(0.021,0.025,0.076) + paint*grade*shade;
    fx += accent * ridge*0.32;
    return min(vec3f(0.79),ground+fx*glow*motion);
}

@fragment
fn fs(v: Varyings) -> @location(0) vec4f {
    let p = v.local;
    let half = v.half_size;
    let style = i32(v.style.x);
    let world_per_pixel = length(dpdx(v.local));
    var c = v.ink.rgb;
    var a = v.ink.a;
    switch style {
        case 1: {
            // The front-door demo shares the full-sized sky in a smaller frame.
            let sky = floor((p + half) * (320.0 / half.x)) * 2.0 + 1.0;
            let bay = u32(round(v.ink.r*255.));
            let weights = vec3f(v.style.yz, v.ink.g);
            let level = bitcast<f32>(v.glyph.x);
            if bay<=1u {
                c = dusk(sky, v.style.w, level, weights);
            } else {
                c = location(bay, sky, bitcast<f32>(v.glyph.y),v.style.w,level,weights);
            }
        }
        case 2: {
            let d = length(p) - half.x;
            let width = v.style.w;
            let dist = select(d, abs(d + width * 0.5) - width * 0.5, width > 0.0);
            a *= clamp(0.5 - dist / world_per_pixel, 0., 1.);
        }
        case 3: {
            let falloff = max(0.0, 1.0 - length((floor(p/2.0)*2.0+1.0) / half));
            a *= floor(falloff * falloff * 6.0 + 0.5) / 6.0;
        }
        case 4: {
            let uv = vec2u(clamp((p/half+1.0)*4.0,vec2f(0),vec2f(7.99)));
            a *= select(0.0,1.0,stamp(v.glyph,uv));
        }
        case 5, 9, 11: {
            let origin = vec2u(v.glyph.x & 65535u, v.glyph.x >> 16u);
            let size = vec2u(v.glyph.y & 65535u, v.glyph.y >> 16u);
            let pixel = vec2u((p/half + 1.0)*0.5 * vec2f(size));
            let texel = min(pixel,size - 1u);
            var source = origin + texel;
            if style == 9 {
                let tile = textureLoad(atlas, source, 0);
                c = tile.rgb;
                a *= tile.a;
                break;
            }
            // A fracture is confined to the outer sixth of a cell. Check
            // the joint in full-resolution coordinates before choosing a mip.
            let mask = u32(v.style.w);
            if mask != 0u {
                let band = size.x / 6u;
                let sides = select(0u,1u,texel.x<band) | select(0u,2u,texel.x>=size.x-band)
                          | select(0u,4u,texel.y<band) | select(0u,8u,texel.y>=size.y-band);
                if (sides & mask) != 0u { source.y += 16u * size.y; }
            }
            // The local derivative tracks the actual viewport, rotation,
            // miniatures and the menu demo without a second scale setting.
            let density = world_per_pixel * f32(size.y) / (2.0 * half.y);
            let lod = select(0u,1u,density >= 1.7) + select(0u,1u,density >= 3.4);
            let tile = textureLoad(yard, source >> vec2u(lod), i32(lod));
            if style == 11 {
                // Mask the ready/load tint with the worn rim and transparent
                // corners of the cargo. Tint accounts for 29/84 of the ghost.
                return vec4f(mix(linear(tile.rgb), linear(c), 29.0/84.0), a * tile.a);
            }
            c = tile.rgb;
            a *= tile.a;
        }
        case 6: {
            let edge = abs(p) - half + 2.0;
            a *= clamp(0.5 - max(edge.x,edge.y)/world_per_pixel, 0., 1.);
        }
        case 10: {
            // The last 640 rows contain 64px signed-distance glyphs.
            // One screen pixel of coverage keeps curves sharp at any DPI.
            let dim = vec2f(textureDimensions(atlas));
            let tile = vec2f(f32(v.glyph.x % 10u), f32(v.glyph.x / 10u));
            let extent = vec2f(24.,28.);
            let local = 32. + p/half * extent;
            let uv = (vec2f(0.,dim.y-640.) + tile*64. + local)/dim;
            let field = textureSampleLevel(atlas,lettering,uv,0.)[v.glyph.y];
            let distance = (field * 255. - 128.) / 16.;
            let pixel = world_per_pixel * max(extent.x / half.x, extent.y / half.y);
            a *= smoothstep(-0.7 * pixel,0.7 * pixel,distance);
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
