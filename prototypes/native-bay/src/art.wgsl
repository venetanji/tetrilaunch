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
      @location(3) glyph: vec2u,
      @location(4) aspect: f32) -> Varyings {
    let uv = vec2f(f32(id & 1u), f32(id >> 1u)) * 2.0 - 1.0;
    let local = rect.zw * 0.5 * uv;
    let rotated = mat2x2f(style.y, style.z, -style.z, style.y) * local;
    let p = rect.xy + select(rotated, local, style.x == 1.0);
    // Crop the backdrop to cover the whole drawable. World shapes use aspect 1.
    let cover = max(vec2f(1.),vec2f(1./aspect,aspect));
    return Varyings(vec4f((p / vec2f(640,-360) + vec2f(-1,1))*cover, 0, 1),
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
fn dusk(p: vec2f, phase: f32, level: f32, weights: vec3f, cue: vec4f) -> vec3f {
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
        let height = 24.0 + 47.0 * energy + 34.*cue.w;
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
        420.0 - energy*23.0 - cue.w*60. + cue.z*18. - moon*254.0 - eclipse*194.0 - twins*128.0);
    let sun = p - center;
    let r = length(sun);
    let radius = 129.0 - moon*68.0 - eclipse*32.0 + twins*20.0 + 34.*cue.w - 18.*cue.z;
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
        * (0.55 + energy * 0.45 + cue.x * 0.10);

    // The corona draws inward before the cut, then sheds two rings.
    // At the climax the gaps between the spokes fill with moving rays.
    if level >= 0. && r > radius-2. {
        let dir = sun / max(1.,r);
        let axis = dot(dir,vec2f(cos(phase),sin(phase)));
        let fan = 2.*axis*axis-1.;
        let teeth = 2.*fan*fan-1.;
        let rays = pow(abs(2.*teeth*teeth-1.),6.);
        let glow_color = mix(vec3f(1.,0.47,0.13),ice,night);
        let travel = (1.-cue.y)*530.;
        let rings = ribbon(rim-travel,82.) + 0.56*ribbon(rim-travel*0.72,42.);
        let halo = 1.-smoothstep(0.,230.+80.*sway,rim);
        c += glow_color*(rings*cue.y*0.92 + halo*(0.12+0.65*rays)*(cue.w+0.18*cue.x));
        c += violet*cue.z*ribbon(rim-(1.-cue.z)*325.,130.)*0.72;
    }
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
@group(0) @binding(3) var stage: texture_2d<f32>;
@group(0) @binding(4) var launch_bay: texture_2d<f32>;

// The light sources are painted into each puzzle backdrop. Bass traces the
// warm fixtures, treble picks out blue glass, and the middle band follows
// the skyline. Keep the profile of the buildings fixed while aiming.
fn puzzle_light(uv:vec2f, bands:vec3f, cue:vec4f, time:f32, district:u32) -> vec3f {
    var pt = clamp(uv,vec2f(0.),vec2f(0.99999));
    if (district==1u || district==2u || district==6u) && pt.y>0.76 {
        pt.x += 0.002 * bands.z * sin(380.*pt.y+time*2.);
    }
    let col = textureLoad(stage,vec2u(clamp(pt*vec2f(1280.,720.),vec2f(0.),vec2f(1279.,719.))),0).rgb;
    let light = max(max(col.r,col.g),col.b);
    let beat = vec3f(bands.x,bands.y,bands.z);
    let ripple = 0.5+0.5*cos(13.*pt.x - time*1.5 + f32(district));
    let accents = (beat*0.44 + cue.x*0.11 + cue.w*0.22 + cue.z*0.13*ripple)*smoothstep(0.22,0.8,light);
    let shade = 0.87 - 0.39*smoothstep(0.59,0.83,pt.x) - 0.14*smoothstep(0.43,0.87,pt.y);
    return col * (vec3f(1.) + accents) * shade + vec3f(0.016,0.018,0.043);
}

// Bay 3. Move the painted express in depth along the two converging rails.
// Coordinates here are in the original 640x360 painting. The inverse of
// railway.rs's projection keeps each wheel on its rail as the cars pass.
fn express(tile: vec2u, pixel: vec2u, position: f32, bands: vec3f, reveal: f32) -> vec3f {
    let p = vec2f(pixel)+0.5;
    let vanishing = vec2f(15.,249.);
    // The lower railway runs behind the HUD and the cargo stack. Lift
    // the train and its rail bed 300 world pixels onto a steel viaduct.
    let d = p-vec2f(15.,99.);
    if p.y>232. {
        // Reveal the original ballast behind the departing train.
        let dy = p.y-249.;
        if p.x>77. && p.x<562. && (p.x<262. || p.x>=269.) &&
            dy > -0.021*d.x-1. && dy < d.x*0.106+2. {
            let sx = 594.+fract(log(d.x)*13.5)*45.;
            let sy = 249.+dy*(sx-15.)/d.x;
            return textureLoad(atlas,tile+vec2u(vec2f(sx,sy)),0).rgb;
        }
        return textureLoad(atlas,tile+pixel,0).rgb;
    }
    var base = textureLoad(atlas,tile+pixel,0).rgb;
    if reveal>0. {
        // The express rounds the bend into the neon city. Carry the
        // incoming skyline behind the viaduct, keeping the rail bed fixed.
        let skyline = vec2u(u32(p.x*0.85+48.+42.*sin(position*0.035)),u32(57.+p.y*0.70));
        let city=textureLoad(atlas,vec2u(0u,864u)+skyline,0).rgb;
        let night=vec3f(city.r*0.58,city.g*0.94,city.b*1.24)+vec3f(0.01,0.03,0.07);
        let blend=smoothstep(0.,0.62,reveal-0.33*p.x/640.)*(1.-smoothstep(154.,230.,p.y));
        base=mix(base,night,blend);
    }
    // The bridge continues past the vanishing point to the left edge.
    // Only the moving cars need positive depth for inverse projection.
    if p.y<81. {return base;}
    let scale = 0.55+d.x*0.0025;
    let height = (d.y-0.094*d.x)/scale;
    let span = log(1.+d.x*0.005)*7.3;
    let girder = abs(fract(span)-0.5);
    let iron = vec3f(0.14,0.115,0.19);
    if height>=0. {
        if height<2. {return vec3f(0.68,0.35,0.19);}
        if height<6. || (height>14. && height<16.) {return iron;}
        if height<14. {
            let truss = abs(girder*2.-(height-6.)*0.125);
            if truss<0.16 || girder<0.04 {return iron+vec3f(0.08,0.049,0.04);}
            return base*0.78;
        }
        if girder<0.055 && height<106. {
            return mix(iron,base,smoothstep(36.,106.,height));
        }
        return base;
    }
    if d.x<1. || d.y < -0.028*d.x {return base;}
    let trips = min(position,128.)/32. + clamp(position-128.,0.,48.)/24.
              + max(position-176.,0.)/16.;
    let u = fract(0.42+trips);
    let q = u-0.56;
    let travel = q*(0.004+0.032*q*q);
    let z = 1.+travel*d.x;
    if z > 0. {
        var src = vanishing+d/z;
        // The rear cab is tiny and hidden by the telegraph pole in the
        // painting. Reuse the detailed nose facing back along the same rail.
        if src.x>=202. && src.x<270. {
            let back = 544./(1.+(src.x-202.)*0.0081);
            src = vanishing+vec2f(back,back*d.y/d.x);
        }
        let x = src.x;
        let roof = 251.-0.019*x;
        let nose = max(241.+0.43*(x-522.),250.+1.22*(x-538.));
        let wheels = min(249.+0.096*(x-15.),292.-max(0.,x-550.)*0.8);
        if x>=270. && x<560. && src.y>=max(roof,nose) && src.y<wheels {
            var car = textureLoad(atlas,tile+vec2u(src),0).rgb;
            let window = src.y>=252. && src.y<257.+0.019*(x-202.) && x<466. && car.b>car.r;
            if window {
                let row = 0.5+0.5*cos(floor(x/9.)*0.59-position*1.57);
                car += vec3f(0.95,0.64,0.26)*row*(0.26+bands.y*0.75);
            }
            car *= 1.22;
            if u>0.08 { return car; }
            return mix(base,car,smoothstep(0.,0.08,u));
        }
    }
    return base;
}

// Dislodge one course at a time. Each column falls from the last
// silhouette and disappears into the rubble at a different depth.
// Measurements use the 1280 x 720 backdrop shared with harbor.rs.
fn collapse(tile: vec2u, p: vec2f, position: f32, facade: vec3f) -> vec3f {
    let dx = p.x-638.;
    let column = floor((dx+72.)/12.);
    let block = fract(column*column*0.397 + column*0.61);
    let chip = fract(floor(p.x/4.)*0.618 + column*0.39);
    let rubble = floor(7.*block + 4.*chip)*2.;
    let spire = 108.+rubble+12.*(1.-abs(dx)/72.);
    let crown = 200.+rubble+27.*ribbon(dx-22.,48.);
    // A deep bite out of the left half, with a few piers still standing
    // on the right. No clipping plane crosses the rubble at the last hit.
    let ruin = 282.+rubble+43.*ribbon(dx+20.,57.)-24.*ribbon(dx-42.,20.);
    let last = position>=192.;
    let middle = position>=160.;
    let start = select(98.,select(160.,192.,last),middle);
    let old = select(0.,select(spire,crown,last),middle);
    let next = select(spire,select(crown,ruin,last),middle);
    let delay = abs(dx-select(27.,-22.,last))*0.009 + 0.52*block;
    let age = clamp((position-start-delay)/1.9,0.,1.);
    let drop = floor(age*age*(next-old)*0.5)*2.;
    let depth = p.y-old-drop;
    if depth<0. {
        // Borrow the open sky immediately outside each pillar. Compress
        // its lower edge above the wing roofs, leaving the stars still.
        let u = select(284.-(p.x-566.)*0.42,353.+(710.-p.x)*0.42,dx>0.);
        let v = min(p.y,194.+(p.y-194.)*0.61);
        return textureLoad(atlas,tile+vec2u(u32(u),u32(v*0.5)),0).rgb;
    }
    if p.y>next+42. {return facade;}
    var stone = facade;
    if drop>0. && p.y<next {
        // The crown breaks into moving shafts of windows before settling.
        let shift = sin(age*3.141593)*(block-0.5)*13.;
        stone = textureLoad(atlas,tile+vec2u((p+vec2f(shift,-drop))*0.5),0).rgb;
    }
    // The spire tapers inside the tower footprint. Restrict broken
    // lintels to masonry so they cannot hang in the sky beside it.
    if (!middle && age<0.6) || (p.y<180. && stone.b>stone.r) {return stone;}
    // Broken lintels catch gold on one face and expose dark interiors
    // below. Short, stepped fissures stop before the next intact storey.
    let brick = floor(p.x/6.)+floor(p.y/6.)*13.;
    let grit = fract(brick*0.618+floor(p.y/4.)*0.29);
    let cut = fract((dx+floor(p.y/6.)*2.+4.*chip)/28.);
    if depth < 4.+6.*chip {
        return mix(vec3f(0.27,0.15,0.19),vec3f(1.,0.76,0.41),grit);
    }
    if depth < 16.+block*12. || (cut<0.12 && depth<40.) {
        return stone*(0.18+0.62*grit)+vec3f(0.055,0.035,0.064);
    }
    return stone;
}

// The background strip holds the nine locations after Launch Bay. Keep
// sampling on the native pixel grid, including in water and illuminated fog.
fn location(bay: u32, p: vec2f, time: f32, phase: f32, level: f32, sections: vec3f, bar: f32, cue: vec4f, position: f32, bands: vec3f) -> vec3f {
    let uv = p / vec2f(1280.,720.);
    let x = uv.x;
    let y = uv.y;
    let energy = max(0.,level);
    let motion = select(0.,1.,level >= 0.);
    let t = select(time,position*(60./186.335),bay==5u) * motion;
    let beat = phase * motion;
    let sea = (bay == 2u && y > 0.79) || (bay == 6u && y > 0.74);
    var pixel = vec2u(p*0.5);
    if sea {
        // Reflections shear more near the quay. Buildings stay stationary.
        let shift = sin(y*437. + t*2. + sin(beat)*2.) + sin(y*90. + t*3.);
        pixel.x = u32(clamp(f32(pixel.x)+round(shift*(1.+energy)*motion),0.,639.));
    }
    let tile = vec2u(0u,144u+360u*(bay-2u));
    var paint: vec3f;
    if bay == 3u && level >= 0. {
        paint = express(tile,pixel,position,bands,cue.w);
    } else {
        paint = textureLoad(atlas,tile+pixel,0).rgb;
        if bay==2u && level>=0. && position>=98. && abs(p.x-638.)<72. && p.y<400. {
            paint = collapse(tile,p,position,paint);
        }
    }
    if cue.w>0. && bay==6u {
        // Polar dawn. Keep the palace silhouette in front of the solar
        // disc. Broken horizontal streaks carry its reflection on the lake.
        let sky = (1.-smoothstep(0.22,0.46,y))*smoothstep(0.01,0.10,abs(x-0.5)-0.23*y);
        let ray = vec2f(p.x-828.,p.y-136.+14.*sin(position*0.12));
        let r = length(ray);
        let horizon = mix(vec3f(0.24,0.10,0.42),vec3f(1.,0.52,0.24),smoothstep(0.,0.35,y));
        let stripe = smoothstep(0.23,0.27,fract(ray.y/13.))*smoothstep(0.,80.,ray.y);
        let sunset = horizon + vec3f(0.98,0.75,0.34)*((1.-smoothstep(95.,97.,r))*(1.-stripe)+0.24*ribbon(r,225.));
        let ice = paint*vec3f(1.37,0.74,0.83)+vec3f(0.2,0.04,0.06)*paint.b;
        let lake = smoothstep(0.67,0.75,y)*(1.-smoothstep(0.9,0.99,y));
        let ripple = 0.5+0.5*sin(y*363.+6.*sin(5.5*x+beat)+position);
        let reflection = vec3f(1.,0.63,0.23)*lake*ripple*ribbon(ray.x+45.*sin(y*135.+beat),115.);
        paint=mix(paint,mix(ice,sunset,sky*0.87)+reflection,cue.w);
    }
    if cue.w>0. && bay==8u && y<0.47 {
        // An ochre ring system crosses the launch window. The tilted
        // ring passes behind the gas giant on its upper half.
        let q = p-vec2f(356.+32.*sin(position*0.09),83.);
        let radius = length(q);
        let ring = vec2f(q.x,(q.y+0.24*q.x)*4.6);
        let distance = length(ring);
        let globe = 1.-smoothstep(147.,149.,radius);
        let depth = sqrt(max(0.,1.-radius*radius/(149.*149.)));
        let bands_y = q.y+11.*depth+4.*sin(q.x*0.035+position*0.19);
        let belt=0.51+0.24*sin(bands_y*0.22)+0.15*sin(bands_y*0.61)+0.10*sin(bands_y*1.77);
        let bands_c=mix(vec3f(0.69,0.18,0.26),vec3f(1.,0.86,0.52),belt);
        let planet=bands_c*(0.29+0.69*max(0.,depth*0.71+q.x*0.004));
        let arc=smoothstep(183.,188.,distance)*(1.-smoothstep(273.,278.,distance));
        let dust=arc*(0.63+0.22*sin(distance*0.37)+0.14*sin(distance*1.3))*(1.-ribbon(distance-241.,9.));
        let orbit=mix(paint*vec3f(0.81,0.74,1.),planet,globe)+vec3f(1.,0.73,0.49)*dust*select(1.-globe,1.,ring.y>0.);
        let border=1.-smoothstep(0.27,0.41,y);
        let tower=smoothstep(0.012,0.055,abs(x-0.50)-0.09*y);
        paint=mix(paint,orbit+vec3f(0.32,0.19,0.48)*ribbon(radius-149.,32.),cue.w*border*tower);
    }
    let light = max(paint.r,max(paint.g,paint.b));
    let a = sin(x*5.5 + beat) + 0.45*sin(x*9.5 - beat*2.);
    let b = sin(x*3.6 - beat) + 0.28*cos(x*10. + beat*3.);
    // Keep the rhythm of the recording even at tempo changes. The bar
    // comes from the playback cursor, including five beats in the Foundry.
    let down = pow(max(0.,1.-bar),4.);
    let kick = cue.x;
    let change = cue.y;
    let build = cue.z;
    let peak = cue.w;
    let spread = 1.-change;
    let glow = 0.70 + 0.30*energy + 0.22*peak + 0.08*kick;
    var fx = vec3f(0.);
    switch bay {
        case 2u: {
            // Search the sky from the dock's two actual towers. On the
            // chorus the beams cross and the hotel windows light in floors.
            let height = max(0.,0.46-y);
            let sweep = 0.65*sin(beat+sections.x*1.4)+sections.y*0.74-sections.z*0.51;
            let ray = abs(abs(x-0.5)-0.178+height*sweep);
            let beam = 1.-smoothstep(0.,0.004+height*0.115,ray);
            let fan = abs(abs(x-0.5)-0.178+height*(sweep+0.76-0.5*build));
            let twin = abs(abs(x-0.5)-0.178+height*(sweep-0.76+0.5*build));
            let cone = 1.-smoothstep(0.,0.008+height*0.16,min(fan,twin));
            fx += mix(vec3f(1.,0.42,0.20),vec3f(0.68,0.34,1.),x)*cone*min(1.,height*18.)*(0.76*peak+0.48*build+0.34*kick);
            fx += vec3f(1.,0.75,0.34)*change*ribbon((abs(x-0.5)-spread*0.65)*720.,105.)*light;
            let lamps = smoothstep(0.07,0.4,paint.r-paint.b);
            let floor_wave = 0.5+0.5*cos(floor(y*39.)*0.57+beat*4.);
            let chase = fract(abs(x-0.50)*5.+floor(y*40.)*0.13-position*0.25);
            fx += vec3f(0.14,0.59,1.)*lamps*bands.y*(1.-smoothstep(0.,0.31,chase));
            let dust = max(0.,1.-abs(position-99.)/3.)+max(0.,1.-abs(position-161.)/3.)+max(0.,1.-abs(position-193.)/3.);
            let haze = length((uv-vec2f(0.5,0.3+0.12*sin(x*39.+beat*2.)))*vec2f(6.,3.));
            fx += vec3f(0.48,0.24,0.16)*dust*(1.-smoothstep(0.,1.,haze));
            fx += vec3f(0.35,0.76,1.)*beam*min(1.,height*21.)*0.43;
            fx += vec3f(1.,0.69,0.19)*lamps*(0.1+floor_wave*floor_wave*0.52);
            let moon = length(p-vec2f(994.,77.));
            fx += vec3f(0.29,0.63,1.)*(0.18+0.23*down)/(1.+moon*moon*0.00056);
            if sea {
                let streak = max(0.,1.-abs(x-0.5+0.05*sin(y*142.+t*3.))*4.);
                fx += vec3f(1.,0.68,0.27)*streak*(0.1+0.12*down)*(1.+sin(y*680.+t*3.));
            }
        }
        case 3u: {
            // Long desert sunset. A setting disc and cloud gaps pass
            // behind the silhouette instead of painting over the train.
            let sky = (1.-peak)*(1.-smoothstep(0.26,0.56,y))*smoothstep(0.24,0.57,paint.b);
            let center = vec2f(265.+138.*sin(t*0.061)+112.*sections.x,142.+65.*sections.y-29.*sections.z);
            let r = length(p-center);
            let band = sin(p.y*0.32+0.6*sin(t*0.41)+a);
            let size = 62.+peak*35.-build*14.;
            let mirage = length(p-vec2f(994.-130.*sections.z,148.+40.*sin(beat)));
            fx += sky*vec3f(1.,0.28,0.31)*peak*(1.-smoothstep(48.,51.,mirage))*smoothstep(-0.8,0.05,band);
            fx += sky*vec3f(1.,0.66,0.21)*ribbon(r-size-590.*spread,129.)*change;
            let disc = (1.-smoothstep(size-3.,size,r))*smoothstep(-0.94,-0.13,band+0.8-y*3.);
            let dust = abs(y-0.51+0.12*sections.y-0.032*sin(x*12.-t*0.64)-b*0.038);
            let drift = 0.5+0.5*sin(x*14.-t*1.2+5.*sin(y*19.-t));
            fx += vec3f(1.,0.65,0.24)*sky*(disc*(0.41+0.04*kick)+(0.25+0.12*down)/(1.+r*r*0.000044));
            fx += vec3f(1.,0.56,0.15)*(1.-smoothstep(0.,0.23,dust))*(0.08+drift*0.24);
            // Bass travels along the rails in short sections. High notes
            // pick out individual ties, with denser runs from the bridge on.
            if p.y > 190. {
                let depth = p.x-30.;
                let height = (p.y-198.-depth*0.094)/(1.10+depth*0.0025);
                let rails = min(abs(height-1.),abs(height-15.))*1.9;
                // Continue the chase past the horizon at its tangent speed.
                let stretch = log(max(depth,96.)/136.) + min(depth-96.,0.)/96.;
                let tie = floor(stretch*38.);
                let drive = smoothstep(112.,192.,position);
                let chase = 0.5+0.5*cos(stretch*10.-position*3.141593);
                let running = pow(chase,3.)*(0.26+1.2*bands.x+0.3*drive);
                let hot = mix(vec3f(1.,0.45,0.09),vec3f(0.29,0.85,1.),drive);
                fx += hot*running*(1.-smoothstep(0.,4.,rails));
                fx += hot*(0.09+0.34*bands.x)/(1.+rails*rails*0.024);
                if height>3. && height<14. && fract(stretch*38.)<0.25 {
                    fx += vec3f(1.,0.8,0.38)*bands.z*(0.4+0.4*cos(tie*1.71-position*4.));
                }
            }
        }
        case 4u: {
            // Four-on-the-floor. Trapezoid lights chase down the ceiling
            // and a pair of welding fans open out from the assembly arms.
            let d = abs(x-0.5);
            let lane = (0.49-y)/(0.055+d);
            let roof = 1.-smoothstep(0.15,0.45,y);
            let runs = fract((y+0.83*d)*(5.+3.*sections.z)+bar);
            let chasing = (1.-smoothstep(0.,0.085,abs(runs-0.5)))*roof;
            let gate = abs(y+0.83*d-0.72*spread);
            fx += vec3f(1.,0.26,0.58)*roof*change*ribbon(gate*720.,120.);
            let bank = fract((y+0.83*d)*15.-bar*2.);
            fx += vec3f(0.22,0.68,1.)*roof*(1.-smoothstep(0.,0.24,abs(bank-0.5)))*(peak*0.58+build*0.27);
            let weld = abs(lane-0.95-0.72*cos(beat*2.+sections.z));
            let beams = (1.-smoothstep(0.,0.065+0.10*sections.x,weld))*min(1.,d*8.);
            fx += vec3f(0.06,0.79,1.)*(beams*0.43+chasing*0.45);
            fx += vec3f(1.,0.12,0.49)*light*light*(0.08+0.3*kick+0.2*sections.y);
        }
        case 5u: {
            // A cold channel in the painting turns molten from the mouth
            // down. Use the same side-vent envelope as the airborne slag.
            let stack = select(0.139,0.889,x>0.5);
            let slope = smoothstep(0.28,0.57,y);
            let cone = (1.-smoothstep(0.053,0.138,abs(x-stack)-0.035*slope))*
                       (1.-smoothstep(0.49,0.60,y));
            let sides = smoothstep(0.44*slope,0.56+0.44*slope,time);
            let heat = smoothstep(0.28,0.82,paint.r-paint.b*0.65);
            let cooled = vec3f(0.09,0.07,0.14)+vec3f(0.25,0.19,0.23)*paint.b;
            paint=mix(paint,cooled,heat*cone*(1.-sides)*motion);
            let lava = smoothstep(0.52,0.88,paint.r)*smoothstep(0.08,0.68,paint.g);
            let flow = 0.5+0.5*sin(103.*y-8.*t+sin(x*107.));
            let eruption = fract(bar-select(0.21,0.79,x>0.5));
            let surge = 1.-smoothstep(0.,0.14,abs(eruption-0.34*slope));
            fx += vec3f(1.,0.38,0.06)*cone*lava*surge*sides*(0.42+0.26*bands.x);
            let h = 0.29-y;
            // Five-beat call and response. A lava curtain builds behind
            // each stack, then the central pour catches both surges.
            let rise = 0.21+0.075*sections.x+0.15*sections.z+0.19*peak;
            let spray = abs(abs(x-stack)-max(0.,h)*(0.48+0.25*a));
            let soot = smoothstep(0.,0.09,h)*(1.-smoothstep(0.,0.08,spray));
            fx += vec3f(1.,0.42,0.08)*sides*soot*(peak+0.57*change)*(0.36+0.42*flow+0.22*kick);
            fx += vec3f(1.,0.45,0.08)*lava*ribbon((y-1.+spread)*720.,200.)*change;
            let pour = abs(x-0.556+0.005*sin(y*92.-t*8.));
            let molten = (1.-smoothstep(0.004,0.031+0.015*sections.y,pour))
                *smoothstep(0.48,0.54,y)*(1.-smoothstep(0.73,0.86,y));
            fx += vec3f(1.,0.53,0.09)*molten*(0.16+0.27*sections.y+0.14*flow);
            let plume = abs(x-stack-h*(0.29+0.12*b))*(1.6+eruption);
            let hot = 1.-smoothstep(0.,0.07+max(0.,h)*(0.44+0.42*sections.y),plume);
            fx += vec3f(1.,0.36,0.05)*sides*hot*max(0.,1.-abs(h-eruption*rise)*6.)*(1.-eruption)*0.65;
            fx += vec3f(1.,0.54,0.16)*lava*(0.15+0.42*flow+0.26*down);
        }
        case 6u: {
            // Raggae Circuit runs at twice the laid-back groove. Swing a
            // pair of curtains on alternate offbeats, over the icy spires.
            // Mirror the same folds in short, broken strokes on the lake.
            let swing = sin(bar*6.283185);
            let side = smoothstep(0.25,0.75,x);
            let answer = 0.5 + (0.5-side)*swing;
            let lift = answer*answer;
            let ice = vec3f(0.13,0.84,1.);
            let gold = vec3f(1.,0.70,0.08);
            let coral = vec3f(1.,0.10,0.18);
            let mint = vec3f(0.04,1.,0.36);
            let pool = mix(mint,coral,side);
            if y<0.48 || sea {
                let ripple = sin(y*411.+2.*beat+sin(y*185.));
                let h = select(y,(0.944-y)*1.67+0.014*ripple,sea);
                let drift = x+0.026*swing+0.066*sections.y*sin(beat);
                let fold = 0.179+0.060*sin(drift*7.+beat)+0.035*sin(15.*drift-2.*beat);
                // From a low rippling arc to a vaulted canopy, then two
                // crossing ribbons. Open all three on the final chorus.
                let arch = abs(x-0.5);
                let rim = fold+sections.x*(0.39*arch-0.12)-0.033*lift+0.032*peak*sin(26.*drift+beat)-0.004*kick*answer;
                let split = 0.068+0.073*sections.z+sections.y*0.147*sin(8.*drift+beat)+0.066*peak-0.054*build;
                let strand = 0.67+0.23*sin(175.*drift+8.*a)+0.10*sin(311.*drift+beat*3.);
                let curtain = ribbon((h-rim)*720.,112.+sections.x*92.);
                let lead = ribbon((h-rim-split)*720.,68.);
                let high = ribbon((h-rim+split*0.75)*720.,46.);
                let hue = mix(pool,ice,0.15+0.66*sections.x);
                let mirror = select(1.,0.28+0.18*ripple,sea);
                // Leave a gap for the palace silhouette, widest at its foot.
                let sky = smoothstep(-0.01,0.045,arch-max(0.,h-0.055)*0.51);
                let mask = select(sky,1.-smoothstep(0.902,0.947,y),sea);
                let shine = (hue*curtain*(0.92+0.58*lift)
                    + gold*lead*(0.52+0.36*sections.y+0.57*lift)
                    + mix(ice,coral,1.-side)*high*(0.29+0.68*sections.z));
                let crest = ribbon((arch-spread*0.63)*720.,112.);
                let banner = mix(mint,gold,smoothstep(-0.06,0.,h-rim));
                let fringe = mix(banner,coral,smoothstep(0.01,0.06,h-rim));
                let canopy = fringe*(1.-smoothstep(0.05,0.18,abs(h-rim)))*(0.31+lift*0.49);
                fx += (shine+canopy*peak+gold*crest*change)*strand*mask*mirror;
            }
            // Alternating glints travel down the blue facets of the towers.
            let facets = smoothstep(0.07,0.35,paint.b-paint.r);
            let ridge = pow(max(0.,cos(45.*y-4.*beat)),10.);
            let palace = 1.-smoothstep(0.15,0.35,abs(x-0.5));
            fx += mix(ice,gold,lift)*facets*palace*(0.10+0.23*lift+0.32*ridge);
        }
        case 7u: {
            // Two stacks vent alternately over waves of fluorescent runoff.
            let h = max(0.,0.24-y);
            let shaft = abs(abs(x-0.5+0.32*h*sin(20.*y+t))-0.138);
            let gas = (1.-smoothstep(0.,0.025+0.56*h,shaft))*smoothstep(0.,0.08,h);
            let breath = 0.5+0.5*sin(y*32.+beat*4.+select(0.,3.14159,x>0.5));
            let mist = abs(y-0.62+0.22*sections.y-0.06*b-0.035*sin(t*0.8+16.*x));
            // A filament bridges the two inner stacks. The ends stay on
            // the electrodes as the bow changes with the bass.
            let span = clamp((x-0.43)/0.14,0.,1.);
            let arch = 4.*span*(1.-span);
            let current = 0.24+arch*(0.12-0.19*sections.x+0.064*b+0.03*sin(70.*x+beat*8.)+0.011*sin(237.*x-t*4.));
            let arc = ribbon((y-current)*720.,63.)*min(1.,arch*8.);
            let return_arc = ribbon((y-0.48+current)*720.,54.)*min(1.,arch*8.);
            fx += vec3f(0.12,0.65,1.)*return_arc*sections.z*0.82;
            fx += vec3f(0.38,1.,0.81)*arc*(0.32+0.43*down+0.22*energy);
            let bridge = sin(clamp((x-0.362)/0.276,0.,1.)*3.14159);
            let fork = y-0.24+bridge*(0.12+0.036*sin(88.*x+beat*5.)+0.005*kick);
            fx += vec3f(0.45,1.,0.39)*ribbon(fork*720.,86.)*bridge*(peak+change);
            fx += vec3f(0.25,0.90,1.)*gas*(build+0.42*kick);
            let green = max(0.,paint.g-paint.r);
            fx += vec3f(0.49,1.,0.08)*(gas*(0.12+breath*0.39)+green*(0.18+0.5*breath));
            fx += vec3f(0.06,0.72,0.57)*(1.-smoothstep(0.,0.12,mist))*0.36;
        }
        case 8u: {
            // Sunrise follows the curved limb of the planet. The rising
            // light moves from the hangar towards the launch tower.
            let limb = y-0.32-(x-0.5)*(x-0.5)*0.40;
            let sun = vec2f((x-0.31-0.34*sections.x-0.16*sin(beat+sections.y))*1.78,limb);
            let halo = 1./(1.+dot(sun,sun)*160.);
            let flare = ribbon(limb*720.,72.+68.*sections.y)*(0.22+0.52*halo);
            let rise = limb+peak*0.13-build*0.07;
            let dawn = length(vec2f(sun.x,rise));
            fx += vec3f(1.,0.61,0.36)*peak*(1.-smoothstep(0.036,0.074,dawn));
            fx += vec3f(0.69,0.45,1.)*ribbon((limb+spread*0.49)*720.,148.)*change;
            fx += vec3f(1.,0.63,0.27)*ribbon(rise*720.,110.)*halo*(peak+kick*0.38);
            let satellite = length((uv-vec2f(0.84,0.122))*vec2f(1.78,1.));
            fx += vec3f(0.39,0.64,1.)*ribbon((satellite-0.12)*720.,48.)*sections.z*0.64;
            fx += vec3f(1.,0.47,0.32)*(flare+halo*(0.52+0.24*down));
            let glint = pow(max(0.,cos(13.*x-3.*y-beat*2.)),24.);
            fx += vec3f(0.46,0.83,1.)*glint*light*light*0.58;
        }
        case 9u: {
            // Neon Pixel Pulse: a dark event horizon, a hot accretion
            // disk, and a polar outflow perpendicular to the tilted plane.
            let q = (uv-vec2f(0.50,0.478))*vec2f(1.78,1.);
            let plane = vec2f(q.x, (q.y+0.16*q.x)*4.45);
            let r = length(plane);
            let dir = plane/max(r,0.001);
            let spin = dot(dir,vec2f(cos(beat*2.),sin(beat*2.)));
            let ring = length(q);
            let gate = smoothstep(0.117,0.147,ring);
            let violet = vec3f(0.50,0.23,1.);
            let blue = vec3f(0.17,0.78,1.);
            let amber = vec3f(1.,0.49,0.08);
            let hue = mix(violet,blue,sections.x);
            let bass = 0.5+0.5*cos(bar*25.132741);
            let drive = 0.45 + 0.35*energy + 0.20*sections.z + 0.42*peak;
            let front = ring-0.13-spread*0.79;
            fx += gate*amber*change*ribbon(front*720.,134.);
            fx += gate*blue*build*ribbon((ring-0.14-0.53*(1.-build))*720.,112.);
            let disk = ribbon((r-0.43-0.09*spin-0.19*sections.y)*720.,117.);
            fx += amber*disk*(0.12+0.49*spin*spin)*gate;
            let orbit = q/max(0.001,ring);
            let twist = beat*2.+ring*(12.+7.*sections.z);
            let arm = dot(orbit,vec2f(sin(twist),cos(twist)));
            let spiral = pow(arm*arm,5.)*(1.-smoothstep(0.18,0.56,ring))*gate;
            fx += hue*spiral*(0.29+0.46*drive);
            // Send one broad wave per bar and let its echo answer two beats
            // later. Both start behind the black center and fade before wrap.
            let echo = fract(bar+0.5);
            let wave = ribbon((ring-0.09-0.57*bar)*720.,92.)*(1.-bar);
            let response = ribbon((ring-0.09-0.51*echo)*720.,66.)*(1.-echo);
            fx += gate*drive*(hue*wave+amber*response*(0.25+0.8*sections.y));
            let axis = abs(q.x-0.16*q.y);
            let width = 0.011 + ring*(0.067 + 0.093*sections.z + 0.18*peak);
            let jet = gate*(1.-smoothstep(0.,width,axis));
            fx += blue*jet*drive*(0.37+0.51*sections.x+0.17*bass+0.11*kick);
            fx += amber*gate*ribbon((ring-0.16)*720.,32.)*drive;
        }
        default: {
            // Compactor Core. Teeth heat from the inside out, with
            // counter-rotating sectors around the molten hub.
            let q = (uv-vec2f(0.50,0.59))*vec2f(1.78,1.);
            let radius = length(q);
            let dir = q/max(0.001,radius);
            let theta = dot(dir,vec2f(cos(beat),sin(beat)));
            let jaws = 2.*theta*theta-1.;
            let teeth = smoothstep(0.10,0.45,paint.g)*smoothstep(0.38,0.73,paint.r);
            let shock = ribbon((radius-0.08-0.52*bar)*720.,122.)*(1.-bar);
            let spoke = max(0.,2.*jaws*jaws-1.);
            // Neon Static opens the iris as the song changes section.
            // The charge contracts to the core and feeds the next pulse.
            let aperture = 0.19+0.112*sections.x+0.057*sections.z + 0.105*peak - 0.042*build;
            let blast = ribbon((radius-0.11-spread*0.75)*720.,108.);
            fx += vec3f(1.,0.64,0.29)*(blast*change+teeth*peak*0.54);
            let charge = 0.5+0.5*cos(bar*12.56637);
            let iris = ribbon((radius-aperture)*720.,58.);
            let heat = mix(vec3f(1.,0.49,0.12),vec3f(0.25,0.68,1.),sections.x);
            let flare = ribbon((radius-0.54+0.47*bar)*720.,64.)*bar*(1.-bar)*4.;
            fx += heat*(iris*(0.17+0.33*jaws*jaws+0.07*charge+0.06*kick)+flare*(0.15+0.42*sections.z));
            let corona = pow(spoke,4.)*smoothstep(0.1,0.18,radius)*(1.-smoothstep(0.32,0.59,radius));
            fx += vec3f(1.,0.24,0.03)*corona*(0.15+0.42*light+0.14*energy+0.28*sections.z);
            let chase = 0.5+0.5*cos(26.4*radius+bar*6.283185);
            fx += vec3f(1.,0.42,0.09)*light*pow(chase,3.)*0.63;
            fx += vec3f(1.,0.16,0.04)*(0.32+0.36*down+0.18*sections.y)/(1.+radius*radius*21.);
            fx += vec3f(1.,0.49,0.06)*(teeth*(0.13+0.48*jaws*jaws)+shock*(0.37+0.40*sections.y));
        }
    }
    // New sections shift the atmosphere without lifting the dark floor.
    let wash = vec3f(0.72,0.95,1.24)*sections.x + vec3f(1.28,0.64,0.89)*sections.y + vec3f(1.08,1.20,0.77)*sections.z;
    let grade = wash + vec3f(max(0.,1.-dot(sections,vec3f(1.))));
    let shade = 0.57 + 0.08*energy - 0.13*smoothstep(0.35,0.91,y);
    let ground = vec3f(0.021,0.025,0.076) + paint*grade*shade;
    // Give the sky room to move but keep silhouettes behind the pile dim.
    fx *= 1.-0.56*smoothstep(0.42,0.92,y)*smoothstep(0.48,0.78,x);
    return min(vec3f(0.79),ground*(1.-0.26*build)+fx*glow*motion);
}

// Sample wear in the plate's own coordinates so chips stay on the press
// throughout its stroke. The grain is independent of simulation randomness.
fn grain(q: vec2f) -> f32 {
    let a = fract(vec3f(q.xyx) * vec3f(0.1031,0.1030,0.0973));
    let b = a + dot(a, a.yzx + 33.33);
    return fract((b.x+b.y)*b.z);
}

fn rail(p: vec2f, size: vec2f, side: f32, signal: vec3f, drive: vec2f) -> vec3f {
    let press = side < 0.5;
    let pos = floor(p) + 0.5;
    let u = pos.x/size.x;
    let x = select(u, 1.-u, side==2.);
    let y = pos.y;
    let seed = pos + vec2f(157.*side,81.*side);
    let grit = grain(seed);
    let scuff = grain(floor(seed/vec2f(2.,4.)));
    let nick = grain(floor((seed + vec2f(0., 0.27*pos.x))/vec2f(6.,2.)));
    let depth = min(pos.x, size.x-pos.x);
    let black = vec3f(0.045,0.045,0.102);
    let iron = vec3f(0.26,0.235,0.30);
    let steel = vec3f(0.58,0.53,0.54);
    let t = y/size.y;
    let z = select(t,1.-t,side==2.);
    let wear = scuff*0.46 + grit*0.26 + nick*0.28;
    var c = iron * (0.43+0.58*wear);
    let rail_width = select(1.5,3.5,press);
    // Inset enamel panels of unequal lengths, separated by couplers.
    let middle = z > 0.35 && z < 0.68;
    let slant = select(0.84,0.66,press) * select(1.,-1.,side==2.);
    let spacing = select(17.,25.,press);
    let d = fract((y + slant*pos.x + select(0.,10.,z>0.63) + side*5.) / spacing);
    let stripe = d < select(0.48,0.38,z>0.7);
    let panel = z<0.245 || (z>0.315 && z<0.404) || (z>0.66 && z<0.92);
    if panel && stripe {
        let paint = mix(vec3f(0.73,0.34,0.098),vec3f(1.,0.745,0.265),(1.-smoothstep(0.,0.36,d)));
        c = mix(iron,paint,smoothstep(0.24,0.36,wear));
        if d < 0.05 && wear>0.47 { c = vec3f(1.,0.855,0.43); }
    }
    if !panel {
        let ribs = fract((y + side*4.) / select(5.,7.,press));
        c = select(black,iron*0.84,ribs < 0.36);
        if middle && abs(x-0.5)<0.31 {
            // Recessed bargraph. Adjacent cells light successively, never
            // shifting the collision edge or covering the readouts.
            let slot = floor((z-0.41)*38.);
            let notch = fract((z-0.41)*38.);
            let peak = 1. - abs(2.*fract(drive.x+side*0.11)-1.);
            let lit = smoothstep(slot-1.,slot+1.,drive.y*(3.+9.*peak));
            c = black;
            if notch > 0.21 && notch < 0.83 && abs(x-0.5)<0.22 {
                c += signal*(0.21+lit*0.72);
            }
        }
    }
    if depth < rail_width { c = select(iron*0.71,steel*0.78,x<0.5); }
    if depth < 1. { c = black; }
    let seam = min(min(abs(z-0.27),abs(z-0.415)),min(abs(z-0.63),abs(z-0.951))) * size.y;
    if seam < select(4.,7.,press) {
        let r = max(abs(pos.x-size.x*0.5),seam);
        c = select(iron, black, seam > select(3.,5.,press));
        if r < select(2.8,4.6,press) { c = black; }
        if r < select(1.7,2.8,press) { c = select(steel,iron,r<1.); }
    }
    if wear>0.83 { c = steel; }
    if nick<0.09 && grit<0.45 { c *= 0.38; }
    let glint = max(0.,1.-abs(fract(z+drive.x+side*0.17)-0.5)*10.);
    c += drive.y*glint*glint*select(vec3f(0.13,0.12,0.13),signal*0.44,depth<rail_width);
    return c * (0.86+0.17*grit);
}

// Address both faces by the shared boundary in unrotated cargo space.
// The final two strips hold matching contours for opposing faces.
const tear_depth = 36u;
fn torn_edge(face: vec4f, seam: u32, along: u32, depth: u32, second: bool, lod: u32, metal: vec3f) -> vec4f {
    let x = seam%21u*120u + along;
    let y = textureDimensions(yard).y - select(2u,1u,second)*tear_depth + depth;
    let rim = textureLoad(yard,vec2u(x,y) >> vec2u(lod),i32(lod));
    let glint = mix(metal,vec3f(1.),rim.g);
    let rgb = mix(mix(face.rgb,glint,rim.r),vec3f(0.065,0.045,0.13),rim.b);
    return vec4f(rgb,face.a*rim.a);
}

fn tear(face: vec4f, origin: vec2u, p: vec2u, mask: u32, theme: u32, lod: u32) -> vec4f {
    let sides = select(0u,1u,p.x<tear_depth) | select(0u,2u,p.x>=120u-tear_depth)
              | select(0u,4u,p.y<tear_depth) | select(0u,8u,p.y>=120u-tear_depth);
    let cut = mask & sides;
    if cut==0u { return face; }
    // Tiny and bulk loads repeat the same material stamp in the
    // second half of the sheet. Match its opposite edges to each other.
    let repeated=origin.y>=1920u;
    let finish=origin.y/240u%8u;
    var metal=vec3f(0.85,0.58,0.32);
    if finish==1u {metal=vec3f(0.56,0.68,0.77);}
    if finish==2u {metal=vec3f(1.,0.32,0.11);}
    if finish==3u {metal=vec3f(0.30,0.94,1.);}
    if finish==4u {metal=vec3f(0.68,0.55,0.46);}
    if finish==5u {metal=vec3f(0.65,0.39,0.87);}
    if finish==6u {metal=vec3f(0.51,0.61,1.);}
    if finish==7u {metal=vec3f(1.,0.81,0.16);}
    let key=origin.x/120u + (origin.y/120u%2u)*7u + theme/240u;
    var tile=face;
    if (cut&3u)!=0u {
        let right=(cut&2u)!=0u;
        tile=torn_edge(tile,key+select(0u,1u,right && !repeated),p.y,select(p.x,119u-p.x,right),right,lod,metal);
    }
    if (cut&12u)!=0u {
        let bottom=(cut&8u)!=0u;
        tile=torn_edge(tile,key+select(5u,12u,bottom && !repeated),p.x,select(p.y,119u-p.y,bottom),bottom,lod,metal);
    }
    return tile;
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
            let audio = unpack4x8unorm(v.glyph.y);
            let weights = vec3f(audio.x, v.ink.gb);
            let bands = select(vec3f(0.),audio.yzw,v.ink.a>0.);
            let signal = unpack4x8unorm(v.glyph.x);
            let level = select(-1.,signal.x,v.ink.a>0.);
            // Audio onset, outgoing wave, incoming buildup, sustained climax.
            let cue = select(vec4f(0.),vec4f(signal.yz,max(0.,(v.ink.a*255.-1.)/254.),signal.w),v.ink.a>0.);
            a = 1.;
            if bay>20u {
                // Cover the wide preview window without flattening the painting.
                let rel = half.x / half.y * (9. / 16.);
                let uv = 0.5 + p / (2. * half) * min(vec2f(1.), vec2f(rel,1./rel));
                c = puzzle_light(uv,bands,cue,v.style.z,bay-20u);
            } else if bay<=1u {
                c = dusk(sky, v.style.w, level, weights,cue);
            } else {
                let bar = fract(v.style.y / select(4.,5.,bay==5u));
                c = location(bay, sky, v.style.z,v.style.w,level,weights,bar,cue,v.style.y,bands);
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
        case 15: {
            // Distances to exposed edges only. Adjacent faces share an
            // uninterrupted hatch, with a short chamfer at outside corners.
            let mask = v.glyph.x;
            let x = select(60.,half.x-abs(p.x),(mask & select(8u,2u,p.x>0.))!=0u);
            let y = select(60.,half.y-abs(p.y),(mask & select(1u,4u,p.y>0.))!=0u);
            let d = min(min(x,y),(x+y-5.)*0.7071);
            let aa = max(0.45,world_per_pixel*0.65);
            let bevel = 1.-smoothstep(0.85-aa,0.85+aa,abs(d-2.2));
            let halo = 1.-smoothstep(2.,11.,d);
            if v.glyph.y==0u {
                let stripe = 1.-smoothstep(0.05,0.22,abs(fract((p.x+p.y)/10.)-0.5));
                let seam = smoothstep(18.8,19.9,max(abs(p.x),abs(p.y)));
                a = smoothstep(-aa,aa,d)*(0.13+0.055*stripe+0.11*halo+0.07*seam);
            } else {
                let tip = 1.-smoothstep(9.,17.,x+y);
                let backing = 1.-smoothstep(1.65-aa,1.65+aa,abs(d-2.2));
                c = mix(vec3f(0.03,0.06,0.12),mix(c,vec3f(1.),tip*0.6),bevel);
                a = 0.88*backing;
            }
        }
        case 14: {
            let density = world_per_pixel * f32(textureDimensions(launch_bay,0).x)/(2.*half.x);
            let lod = floor(log2(max(1.,density))+0.4);
            let tile = textureSampleLevel(launch_bay,lettering,0.5+0.5*p/half,lod);
            c=tile.rgb;
            a*=tile.a;
        }
        case 5, 9, 11, 13, 16: {
            let origin = vec2u(v.glyph.x & 65535u, v.glyph.x >> 16u);
            let size = vec2u(v.glyph.y & 65535u, v.glyph.y >> 16u);
            let pixel = vec2u((p/half + 1.0)*0.5 * vec2f(size));
            let texel = min(pixel,size - 1u);
            let source = origin + texel;
            if style == 9 {
                let u = select(texel.x, size.x-1u-texel.x, v.style.w < 0.);
                let tile = textureLoad(atlas, origin + vec2u(u, texel.y), 0);
                c = tile.rgb;
                if v.style.w > 0. {
                    let sweep = dot(p/half,vec2f(0.38,0.16)) + 0.5;
                    c += 0.25 * (1.-smoothstep(0.,0.095,abs(sweep-v.style.w)));
                }
                a *= tile.a;
                break;
            }
            // The local derivative tracks the actual viewport, rotation,
            // miniatures and the menu demo without a second scale setting.
            let density = world_per_pixel * f32(size.y) / (2.0 * half.y);
            let lod = select(0u,1u,density >= 1.7) + select(0u,1u,density >= 3.4);
            if style == 16 {
                // Keep the grain across the piston crisp. Blend along the
                // stroke before rotation so both rails glide between rows.
                // Clamp to mip texel centers to avoid sampling the housing.
                let stride = f32(1u << lod);
                let row = (p.y / half.y + 1.) * 0.5 * f32(size.y);
                let col = (floor(f32(texel.x) / stride) + 0.5) * stride;
                let uv = vec2f(origin) + vec2f(col, clamp(row, 0.5*stride, f32(size.y)-0.5*stride));
                let cap = textureSampleLevel(yard,lettering,uv / vec2f(textureDimensions(yard)),f32(lod));
                c = cap.rgb;
                a *= cap.a;
                break;
            }
            if style == 13 {
                // Reflect the mint lead and shift the other bird to coral.
                let u=select(texel.x,size.x-1u-texel.x,v.style.w<0.);
                let pos=origin+vec2u(u,texel.y);
                let bird=textureLoad(yard,pos >> vec2u(lod),i32(lod));
                c=bird.rgb;
                if v.style.w>0. && c.g-c.r>0.22 && c.g>c.b {
                    c=vec3f(c.g,0.33+c.r*0.56,c.b*0.66);
                }
                a*=bird.a;
                break;
            }
            let mask = u32(v.style.w) & 15u;
            let theme = u32(v.style.w) >> 4u;
            // Only standard cargo has a per-bay atlas offset.
            let art = source + vec2u(0u, theme);
            var tile = textureLoad(yard, art >> vec2u(lod), i32(lod));
            if mask!=0u {
                tile=tear(tile,origin,texel,mask,theme,lod);
            }
            if style == 11 {
                // Mask the ready/load tint with the worn rim and transparent
                // corners of the cargo. Tint accounts for 29/84 of the ghost.
                return vec4f(mix(linear(tile.rgb), linear(c), 29.0/84.0), a * tile.a);
            }
            c = tile.rgb;
            a *= tile.a;
        }
        case 12: {
            c = rail(p+half,half*2.,v.style.w,c,bitcast<vec2f>(v.glyph));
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
            let fade = smoothstep(vec2f(0.), bitcast<vec2f>(v.glyph), p + half);
            a *= 0.94 * fade.x * fade.y;
        }
        case 32: {
            // Two swept, pixel-stepped filaments with a bright downwind tip.
            let u = (p.x / half.x * v.style.w + 1.) * 0.5;
            let y = floor(p.y) + 0.5 - round(6.*(1.-u)*(1.-u));
            let main = (1.-smoothstep(0.45,1.5,abs(y))) * u*u;
            let wisp = (1.-smoothstep(0.45,1.25,abs(y+5.))) *
                       smoothstep(0.16,0.67,u) * (1.-smoothstep(0.69,0.72,u));
            a *= max(main,0.54*wisp);
        }
        case 31: {
            // Nine-slice the 256px key. Keep its screws round even on
            // wide menu rows, and fit a thinner edge to the small HUD keys.
            let border = select(min(10.,half.y*0.32),24.,v.style.w > 0.);
            let inset = half - abs(p);
            let coord = select(44.+84.*(inset-border)/max(half-border,vec2f(1.)),
                               inset*(44./border),inset<vec2f(border));
            let uv = select(coord,256.-coord,p>vec2f(0.));
            let face = textureLoad(atlas,vec2u(0u,v.glyph.y)+vec2u(clamp(uv,vec2f(0.),vec2f(255.))),0);
            let rim = unpack4x8unorm(v.glyph.x).rgb;
            // Recolor the mint enamel inlay for focus, power and armed states.
            let edge = min(min(coord.x,coord.y), (coord.x+coord.y-34.)*0.7071);
            let stripe = 1.-smoothstep(1.5,4.,abs(edge-20.));
            let steel = face.rgb * (0.62 + 0.52*rim);
            let panel = c + (face.rgb - vec3f(0.06,0.06,0.115))*0.52;
            c = mix(steel,panel,smoothstep(17.,26.,edge));
            c = mix(c,rim, max(stripe,step(0.24,face.g-face.r)));
            a *= face.a;
        }
        case 30: {
            // A continuous falloff lets neighboring pockets of warmth merge
            // without a visible crest, center dot or edge at the column seam.
            let uv = p / half;
            let fade = max(0., 1. - dot(uv, uv));
            a *= fade * fade * fade;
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
            // Curl the tips in world space. The hottest tongues reach at
            // most 69 px above supported scrap, with 36 px of soft glow.
            let flow = sin(x*0.092-t*4.0)+0.52*sin(x*0.217+t*6.0);
            let flame = 0.5+0.5*sin(x*0.17+t*3.0+flow+y*0.034);
            let crest = height+2.0+16.0*heat + (3.0+4.0*heat)*flow
                      + (9.0+31.0*heat)*flame*flame;
            let d = y-crest;
            let rolling = sin(y*0.12-t*5.0+flow*1.5);
            let fire = vec3f(1.0,0.31+heat*0.39,0.045);
            let core = vec3f(1.0,0.60+heat*0.39,0.13+heat*heat*0.64);
            let coal = vec3f(0.48+heat*0.40,0.075+heat*0.12,0.075);
            let band = floor((0.5+0.5*rolling)*4.0)/4.0;
            let crown = smoothstep(-42.0f,-8.0f-heat*12.0f,d);
            let inner = 1.0-smoothstep(-6.0f,2.0f,d);
            c = mix(mix(coal,fire,0.25+band*0.55),mix(fire,core,inner),crown);
            let glow = 1.0-smoothstep(0.0f,16.0f+heat*20.0f,d);
            a *= smoothstep(16.0f,122.0f-50.0*heat,height) * glow *
                mix(0.34+heat*0.38,0.78+heat*0.20,crown);
        }
        default: {}
    }
    return vec4f(linear(c),a);
}
