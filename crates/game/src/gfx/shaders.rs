//! GLSL sources. All shaders follow macroquad's conventions (GLSL 100, `color0` in 0..255).
//!
//! Vertex `normal` carries per-shape parameters so thousands of shapes batch into a few
//! draw calls.

pub const VERTEX: &str = r#"#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying lowp vec4 v_color;
varying highp vec2 v_uv;
varying highp vec4 v_prm;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    v_color = color0 / 255.0;
    v_uv = texcoord;
    v_prm = normal;
}
"#;

/// Rounded rectangles: fills, outlines and glows, and text, in one material so that they
/// batch. uv = local position (points, relative to the center), prm = (half width, half
/// height, corner radius, edge softness). An outline gives its thickness as a softness below
/// -1 (`-1 - thickness`, the band lying inside the edge, smoothed by `Aa`); a glow gives its
/// radius below -1 (`-1 - radius`) and adds its light to what is under it. Text gives a half
/// width of -1: uv are then texture coordinates in the glyph atlas, which the shapes have
/// bound too (they don't read it). The colour is premultiplied (blended with One,
/// OneMinusSrcAlpha): a glow's alpha of 0 covers nothing.
pub const SHAPE: &str = r#"#version 100
precision highp float;
varying lowp vec4 v_color;
varying highp vec2 v_uv;
varying highp vec4 v_prm;
uniform float Aa;
uniform sampler2D Texture;
float sd(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + vec2(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}
void main() {
    if (v_prm.x < -0.5) {
        vec4 t = v_color * texture2D(Texture, v_uv);
        gl_FragColor = vec4(t.rgb * t.a, t.a);
        return;
    }
    bool glow = v_prm.z < -0.5;
    float d = sd(v_uv, v_prm.xy, glow ? -v_prm.z - 1.0 : v_prm.z);
    float a;
    if (v_prm.w < -0.5) {
        a = (1.0 - smoothstep(-Aa, Aa, d)) * smoothstep(-Aa, Aa, d - v_prm.w - 1.0);
    } else {
        float f = max(v_prm.w, 0.0001);
        a = 1.0 - smoothstep(-f, f, d);
    }
    a *= v_color.a;
    gl_FragColor = vec4(v_color.rgb * a, glow ? 0.0 : a);
}
"#;

/// Textured card with rounded corners, a fine border and soft edge shading.
/// uv = texture coordinates, prm = (local x, local y, half width, half height) in points.
/// The card's soft shadow is drawn by this material too, with the card's texture bound, so
/// that a card and its shadow batch: uv = local position, prm = (half width, half height,
/// corner radius, -softness), as [`SHAPE`] draws it.
pub const CARD: &str = r#"#version 100
precision highp float;
varying lowp vec4 v_color;
varying highp vec2 v_uv;
varying highp vec4 v_prm;
uniform sampler2D Texture;
uniform float Aa;
uniform float Edge;
uniform float Gloss;
uniform vec2 Screen;
float sd(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + vec2(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}
void main() {
    if (v_prm.w < 0.0) {
        float f = -v_prm.w;
        float s = 1.0 - smoothstep(-f, f, sd(v_uv, v_prm.xy, v_prm.z));
        gl_FragColor = vec4(v_color.rgb, v_color.a * s);
        return;
    }
    float w = v_prm.z;
    float d = sd(v_prm.xy, v_prm.zw, w * 0.14);
    float a = 1.0 - smoothstep(-Aa, Aa, d);
    vec4 tex = texture2D(Texture, v_uv);
    vec3 c = tex.rgb * v_color.rgb;
    // soft shading toward the edges, like the thickness of real card stock
    float shade = smoothstep(-w * 0.10, 0.0, d);
    c *= 1.0 - shade * 0.10;
    // fine printed border
    float bw = max(w * 0.010, Aa);
    float line = 1.0 - smoothstep(0.0, Aa * 1.5, abs(d + w * 0.022) - bw);
    c = mix(c, vec3(0.70, 0.62, 0.48), line * Edge);
    // light from the top
    c += vec3(0.05) * (1.0 - smoothstep(-v_prm.w, v_prm.w, v_prm.y)) * 0.6;
    if (Gloss > 0.5) {
        // ultra: the lacquer catches the lamp over the table, a soft diagonal sheen whose
        // place on the card follows the card's place on the screen (it glides as it moves),
        // brighter under the lamp
        vec2 s = gl_FragCoord.xy / Screen;
        vec2 ld = (s - vec2(0.5, 0.9)) * vec2(1.0, 1.3);
        float lamp = exp(-dot(ld, ld) * 2.2);
        float t = v_prm.x / max(v_prm.z, 1.0) * 0.5 - v_prm.y / max(v_prm.w, 1.0) * 0.35;
        float at = (s.x * 1.3 + s.y * 0.7) * 1.6 - 1.6;
        float sheen = exp(-(t - at) * (t - at) * 9.0);
        c += vec3(1.0, 0.95, 0.85) * sheen * (0.035 + 0.05 * lamp);
    }
    gl_FragColor = vec4(c, tex.a * v_color.a * a);
}
"#;

/// Animated menu background: vertical gradient, soft diagonal pattern and vignette.
/// uv = 0..1 across the screen.
pub const BACKDROP: &str = r#"#version 100
precision highp float;
varying lowp vec4 v_color;
varying highp vec2 v_uv;
varying highp vec4 v_prm;
uniform vec4 Top;
uniform vec4 Bottom;
uniform vec4 Accent;
uniform float Detail;
uniform vec2 Size;
// arithmetic hash (no sin: GPUs compute sin of large arguments coarsely, which shows as
// blocky squares in the noise)
float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
float noise(vec2 p) {
    vec2 i = floor(p); vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
void main() {
    vec2 uv = v_uv;
    vec2 px = uv * Size;
    vec3 c = mix(Top.rgb, Bottom.rgb, smoothstep(0.0, 1.0, uv.y));
    // fine wood grain: noise stretched along the boards (Detail: 2 both layers, 1 the broad
    // one, 0 none)
    if (Detail > 0.5) {
        float g1 = noise(vec2(px.x * 0.003, px.y * 0.08));
        float grain = (g1 - 0.5) * 0.55;
        if (Detail > 1.5) {
            grain += (noise(vec2(px.x * 0.018, px.y * 0.32)) - 0.5) * 0.22;
        }
        if (Detail > 2.5) {
            // ultra: the pores of the wood, and the varnish catching the lamp along the grain
            float pores = noise(vec2(px.x * 0.06, px.y * 0.9));
            grain -= smoothstep(0.72, 0.95, pores) * 0.12;
            grain += smoothstep(0.55, 0.8, g1) * 0.06;
        }
        c *= 1.0 + grain * Accent.a;
        c = mix(c, Accent.rgb, smoothstep(0.62, 0.9, g1) * 0.08 * Accent.a);
    }
    // warm lamp light from above
    vec2 l = (uv - vec2(0.5, -0.05)) * vec2(1.1, 1.5);
    float lamp = exp(-dot(l, l) * 1.6);
    c += vec3(1.0, 0.82, 0.55) * lamp * 0.09;
    if (Detail > 2.5) {
        // ultra: a soft bloom right under the lamp
        c += vec3(1.0, 0.78, 0.5) * exp(-dot(l, l) * 7.0) * 0.05;
    }
    // vignette
    float v = smoothstep(1.3, 0.3, length((uv - 0.5) * vec2(1.2, 1.1)));
    c *= mix(0.5, 1.0, v);
    // a whisper of noise breaks the banding of the dark gradients
    if (Detail > 1.5) {
        c += (hash(px + 0.5) - 0.5) / 255.0;
    }
    gl_FragColor = vec4(c, 1.0);
}
"#;

/// Card table felt: woven cloth noise, light pool and vignette.
/// uv = 0..1 across the felt rectangle.
pub const FELT: &str = r#"#version 100
precision highp float;
varying lowp vec4 v_color;
varying highp vec2 v_uv;
varying highp vec4 v_prm;
uniform vec4 Base;
uniform vec4 Light;
uniform vec4 Pattern;
uniform vec2 Size;
uniform float Kind;
uniform float Radius;
uniform float Aa;
uniform float Detail;
// arithmetic hash (no sin: GPUs compute sin of large arguments coarsely, which shows as
// blocky squares in the noise)
float hash(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
float noise(vec2 p) {
    vec2 i = floor(p); vec2 f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
void main() {
    vec2 uv = v_uv;
    vec2 px = uv * Size;
    vec3 c = Base.rgb;
    // light pool in the middle of the table
    vec2 l = (uv - vec2(0.5, 0.46)) * vec2(1.05, 1.35);
    float pool = exp(-dot(l, l) * 1.6);
    c = mix(c, Light.rgb, pool * 0.85);
    // cloth: fine weave + low frequency mottling (Detail: 2 all, 1 without the fine noise,
    // 0 plain)
    if (Detail > 0.5) {
        float weave = (sin(px.x * 1.7) * sin(px.y * 1.7)) * 0.012;
        if (Detail > 1.5) {
            weave += (noise(px * 0.9) - 0.5) * 0.05;
        }
        float mottle = (noise(px * 0.012) - 0.5) * 0.08;
        if (Detail > 2.5) {
            // ultra: the nap of the cloth, brushed one way, catching the lamp where it is
            // brightest, and the fuzz of its fibres
            float nap = noise(vec2(px.x * 0.035 + px.y * 0.012, px.y * 0.006));
            weave += (nap - 0.5) * 0.06 * (0.4 + pool);
            weave += (hash(floor(px * 0.75)) - 0.5) * 0.025;
        }
        c *= 1.0 + weave + mottle;
    }
    // decorative pattern
    vec2 p = px / 90.0;
    if (Kind > 0.5 && Kind < 1.5) {
        // diamonds
        vec2 q = vec2(p.x + p.y, p.x - p.y) * 0.7071;
        vec2 g = abs(fract(q) - 0.5);
        c = mix(c, Pattern.rgb, smoothstep(0.46, 0.5, max(g.x, g.y)) * Pattern.a);
    } else if (Kind > 1.5 && Kind < 2.5) {
        // fine crosshatch (tweed)
        float h1 = smoothstep(0.9, 0.98, abs(sin((p.x + p.y) * 9.42)));
        float h2 = smoothstep(0.9, 0.98, abs(sin((p.x - p.y) * 9.42)));
        c = mix(c, Pattern.rgb, max(h1, h2) * Pattern.a);
    } else if (Kind > 2.5 && Kind < 3.5) {
        // pinstripes
        c = mix(c, Pattern.rgb, smoothstep(0.96, 0.995, abs(sin(p.x * 3.14159))) * Pattern.a);
    } else if (Kind > 3.5) {
        // stars
        vec2 g = fract(p * 0.8) - 0.5;
        vec2 cell = floor(p * 0.8);
        float r = hash(cell);
        float s = 1.0 - smoothstep(0.0, 0.05 + r * 0.03, length(g + vec2(r - 0.5, hash(cell + 3.1) - 0.5) * 0.5));
        c = mix(c, Pattern.rgb, s * Pattern.a);
    }
    float v = smoothstep(1.0, 0.25, length((uv - vec2(0.5, 0.5)) * vec2(1.1, 1.25)));
    c *= mix(0.45, 1.0, v);
    if (Detail > 2.5) {
        // ultra: the warm heart of the light pool
        c += Light.rgb * exp(-dot(l, l) * 6.0) * 0.06;
    }
    // a whisper of noise breaks the banding of the dark gradients
    if (Detail > 1.5) {
        c += (hash(px + 0.5) - 0.5) / 255.0;
    }
    // rounded corners
    vec2 hs = Size * 0.5;
    vec2 q = abs(px - hs) - (hs - vec2(Radius));
    float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - Radius;
    float a = 1.0 - smoothstep(-Aa, Aa, d);
    gl_FragColor = vec4(c, a * v_color.a);
}
"#;

/// Texture masked by a rounded rectangle (avatars, flags, thumbnails).
/// uv = texture coordinates, prm = (local x, local y, half width, half height) in points.
pub const MASKED: &str = r#"#version 100
precision highp float;
varying lowp vec4 v_color;
varying highp vec2 v_uv;
varying highp vec4 v_prm;
uniform sampler2D Texture;
uniform float Aa;
uniform float Round;
float sd(vec2 p, vec2 b, float r) {
    vec2 q = abs(p) - b + vec2(r);
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}
void main() {
    float r = min(v_prm.z, v_prm.w) * Round;
    float d = sd(v_prm.xy, v_prm.zw, r);
    float a = 1.0 - smoothstep(-Aa, Aa, d);
    vec4 tex = texture2D(Texture, v_uv);
    gl_FragColor = vec4(tex.rgb * v_color.rgb, tex.a * v_color.a * a);
}
"#;

/// Texture tinted by the vertex color and drained of its colour by prm.x (0 = as is, 1 = grey):
/// the Journey's venues that are not open yet.
pub const TINTED: &str = r#"#version 100
precision mediump float;
varying lowp vec4 v_color;
varying highp vec2 v_uv;
varying highp vec4 v_prm;
uniform sampler2D Texture;
void main() {
    vec4 tex = texture2D(Texture, v_uv);
    float l = dot(tex.rgb, vec3(0.299, 0.587, 0.114));
    gl_FragColor = vec4(mix(tex.rgb, vec3(l), v_prm.x) * v_color.rgb, tex.a * v_color.a);
}
"#;

/// A piece of a Journey region drawn over itself, displaced so it moves: trees sway, flags
/// wave, cloth stirs, water ripples, boats rock. uv = texture coordinates, prm = (local u,
/// local v across the box, amplitude in region units, kind + phase as a fraction).
/// Displacements vanish at the box's edges, so the piece joins the still art seamlessly.
/// Kinds: 0 foliage, 1 flag, 2 hanging cloth, 3 water, 4 a boat afloat, 5 falling water.
pub const WARP: &str = r#"#version 100
precision highp float;
varying lowp vec4 v_color;
varying highp vec2 v_uv;
varying highp vec4 v_prm;
uniform sampler2D Texture;
uniform float Time;
const vec2 UNIT = vec2(1.0 / 1920.0, 1.0 / 1600.0);
float edge(float a) { return smoothstep(0.0, 0.22, a) * smoothstep(1.0, 0.78, a); }
void main() {
    float lu = v_prm.x;
    float lv = v_prm.y;
    float amp = v_prm.z;
    float kind = floor(v_prm.w);
    float ph = fract(v_prm.w) * 6.2832;
    vec2 w = v_uv / UNIT;
    vec2 d = vec2(0.0);
    if (kind < 0.5) {
        // foliage: the foot stays, the crown sways with the gusts that cross the map
        float gust = 0.55 + 0.45 * sin(Time * 0.45 - w.x * 0.0025 + ph * 0.3);
        float e = edge(lu) * pow(1.0 - lv, 1.4) * smoothstep(0.0, 0.18, lv);
        float s = sin(Time * 1.25 + ph) * 0.65 + sin(Time * 2.7 + ph * 1.7 + w.y * 0.04) * 0.35;
        d.x = abs(amp) * e * s * gust;
        d.y = abs(amp) * 0.18 * e * sin(Time * 2.1 + ph + w.x * 0.05);
        // only the leaves move (green, or anything for a blossoming tree, amp < 0), so the
        // walls and windows behind and in front keep still; the crown's edge moves both ways
        if (amp > 0.0) {
            vec4 a = texture2D(Texture, v_uv);
            vec4 b = texture2D(Texture, v_uv - d * UNIT);
            float la = smoothstep(0.012, 0.05, a.g - max(a.r, a.b)) * a.a;
            float lb = smoothstep(0.012, 0.05, b.g - max(b.r, b.b)) * b.a;
            d *= max(la, lb);
        }
    } else if (kind < 1.5) {
        // a flag: waves run from the pole to the free end
        float u = amp > 0.0 ? lu : 1.0 - lu;
        float e = u * smoothstep(1.0, 0.72, u) * edge(lv);
        float wave = u * 9.0 - Time * 6.0 + ph;
        d.y = abs(amp) * e * sin(wave);
        d.x = -sign(amp) * abs(amp) * 0.3 * e * (0.5 + 0.5 * sin(wave + 1.3));
    } else if (kind < 2.5) {
        // cloth hanging from its top edge
        float e = edge(lu) * smoothstep(0.0, 0.9, lv) * smoothstep(1.0, 0.8, lv);
        d.x = amp * e * sin(Time * 1.9 + ph + w.x * 0.03);
        d.y = amp * 0.35 * e * sin(Time * 2.6 + ph + w.x * 0.08);
    } else if (kind < 3.5) {
        // open water: only what is blue moves, so what stands in it keeps still
        vec4 here = texture2D(Texture, v_uv);
        float wet = smoothstep(0.03, 0.12, here.b - here.r);
        d.x = amp * wet * sin(w.y * 0.32 + Time * 1.7 + w.x * 0.012);
        d.y = amp * 0.4 * wet * sin(w.x * 0.045 - Time * 1.2);
    } else if (kind < 4.5) {
        // a boat afloat: it rises and falls, and rolls a little
        float core = edge(lu) * edge(lv);
        d.y = amp * core * (sin(Time * 1.35 + ph) + (lu - 0.5) * 1.2 * sin(Time * 1.05 + ph + 1.7));
    } else {
        // falling water: streaks run down what is blue or white
        vec4 here = texture2D(Texture, v_uv);
        float wet = smoothstep(0.0, 0.08, here.b - here.r) * edge(lu);
        d.y = amp * wet * sin(w.y * 0.22 - Time * 7.0 + sin(w.x * 0.15) * 2.0);
        d.x = amp * 0.25 * wet * sin(w.y * 0.13 - Time * 4.0 + w.x * 0.2);
    }
    vec4 tex = texture2D(Texture, v_uv - d * UNIT);
    gl_FragColor = vec4(tex.rgb * v_color.rgb, tex.a * v_color.a);
}
"#;
