//! The Journey: a map that climbs through the ten venues, from a corner café in Naples in the
//! morning light to the royal palace of Caserta under the night sky. Every venue is an
//! illustrated region of the map; its four opponents wait along the path, and the player's
//! portrait stands at the next one. Venues not yet open lie under the fog, and fireworks
//! burst above the summit.

use escova_art::journey::{self as map, GROUND, OVERLAP, REGION_H, REGION_W, STOP_T};
use escova_art::Icon;
use escova_core::protocol::Look;
use macroquad::prelude::*;

use super::{page_bar, Page, TOP};
use crate::app::Ctx;
use crate::assets::Art;
use crate::data::{self, JOURNEY, STAGES_PER_VENUE, STAR_MILESTONES, VENUE_COUNT};
use crate::gfx::*;
use crate::i18n::{tr, trf, up};
use crate::overlays::{claim_feedback, Overlay, StageInfo};
use crate::ui::anim::*;
use crate::ui::widgets::{self, Btn};
use crate::ui::{hid, Scroll};

/// Venues, from the foot of the map.
const N: usize = VENUE_COUNT as usize;
/// Open night sky above the summit, in map units.
const SKY: f32 = 1100.0;
/// Height each region adds to the map (neighbours overlap).
const BAND: f32 = REGION_H - OVERLAP;
/// Route dots per region.
const DOTS: usize = 60;

/// Top of region `n` on the map (map units, from the top of the sky).
fn region_top(n: usize) -> f32 {
    SKY + (N - 1 - n) as f32 * BAND
}

/// The map ends with the first region, whose bottom edge is solid.
fn map_h() -> f32 {
    SKY + (N - 1) as f32 * BAND + REGION_H
}

fn ground(n: usize) -> Color {
    hex(u32::from_str_radix(GROUND[n.min(N - 1)].trim_start_matches('#'), 16).unwrap_or(0x120d0a))
}

const SKY_TOP: u32 = 0x05040b;
const SKY_LOW: u32 = 0x0f0c14;

/// Position along the whole route: the region's index plus how far along its path.
fn route(stage: usize) -> f32 {
    (stage / STAGES_PER_VENUE) as f32 + STOP_T[stage % STAGES_PER_VENUE]
}

/// Map point at route position `u`; past the last region the route rises into the sky to
/// the summit's crest.
fn route_point(u: f32) -> (f32, f32) {
    if u >= N as f32 {
        let k = (u - N as f32).clamp(0.0, 1.0);
        return (REGION_W * 0.5, lerp(SKY, crest_y(), k));
    }
    let n = (u.max(0.0).floor() as usize).min(N - 1);
    let (x, y) = map::point(n as u8, u - n as f32);
    (x, region_top(n) + y)
}

/// Height of the summit's crest in the sky (map units).
fn crest_y() -> f32 {
    SKY * 0.42
}

struct Glide {
    from: f32,
    to: f32,
    t0: f32,
    dur: f32,
}

pub struct JourneyPage {
    t: f32,
    scroll: Scroll,
    placed: bool,
    glide: Option<Glide>,
    /// The dots of the route along every region's path: (x, y, route position).
    dots: Vec<(f32, f32, f32)>,
    /// When each region's art first showed (its fade-in).
    shown: [f32; N],
    /// The portrait walking from the last stage seen to the next: (from, to, start time).
    walk: Option<(f32, f32, f32)>,
    /// The camera follows the walking portrait until the player scrolls.
    follow: bool,
}

impl JourneyPage {
    pub fn new() -> JourneyPage {
        let mut dots = Vec::with_capacity(N * DOTS);
        for n in 0..N {
            for j in 0..DOTS {
                let t = (j as f32 + 0.5) / DOTS as f32;
                let (x, y) = map::point(n as u8, t);
                // neighbours share the overlap: each keeps its own half of it
                let mine = (n + 1 == N || y > OVERLAP * 0.5) && (n == 0 || y < REGION_H - OVERLAP * 0.5);
                if mine {
                    dots.push((x, region_top(n) + y, n as f32 + t));
                }
            }
        }
        JourneyPage { t: 0.0, scroll: Scroll::new(), placed: false, glide: None, dots, shown: [0.0; N], walk: None, follow: false }
    }

    /// Glides to the next opponent next time the page is drawn.
    pub fn opened(&mut self) {
        self.placed = false;
        self.t = 0.0;
        self.shown = [0.0; N];
        self.follow = false;
    }

    /// Where the player stands on the route (their next opponent, or the summit).
    fn here(c: &Ctx) -> f32 {
        if c.save.journey.finished() { N as f32 + 1.0 } else { route(c.save.journey.next_stage()) }
    }

    /// Scroll offset that shows route position `u` a little below the middle of the screen.
    fn focus(&self, c: &Ctx, u: f32) -> f32 {
        let k = c.g.w / REGION_W;
        let max = (map_h() * k - c.g.h).max(0.0);
        (route_point(u).1 * k - c.g.h * 0.56).clamp(0.0, max)
    }

    fn glide_to(&mut self, c: &Ctx, u: f32, from: Option<f32>) {
        let to = self.focus(c, u);
        let from = from.unwrap_or(self.scroll.off);
        let dur = (0.5 + (to - from).abs() / 2400.0).min(1.6);
        self.glide = Some(Glide { from, to, t0: self.t, dur });
    }

    pub fn update(&mut self, c: &mut Ctx, a: f32) -> Option<Page> {
        self.t += c.g.dt;
        let (w, h) = (c.g.w, c.g.h);
        let k = w / REGION_W;
        let here = Self::here(c);
        if !self.placed {
            self.placed = true;
            // a stage won since the last visit: the portrait walks up to the next one
            let next = c.save.journey.next_stage();
            let seen = c.save.journey.seen_stage as usize;
            let target = if c.save.journey.finished() { JOURNEY.len() } else { next };
            if seen < target {
                let from = route(seen.max(target.saturating_sub(3)));
                self.walk = Some((from, here, 1.0));
                self.follow = true;
                self.scroll.off = self.focus(c, from);
                c.save.journey.seen_stage = target as u16;
                c.mark();
            } else {
                let to = self.focus(c, here);
                let max = (map_h() * k - h).max(0.0);
                self.scroll.off = to;
                self.glide_to(c, here, Some((to + 520.0).min(max)));
            }
        }
        // the portrait's walk, which the camera follows until the player takes over
        let mut arrived = None;
        let marker = match self.walk {
            Some((from, to, t0)) => {
                let dur = 0.9 + (to - from).min(2.0) * 0.6;
                let p = ((self.t - t0) / dur).clamp(0.0, 1.0);
                if p >= 1.0 {
                    self.walk = None;
                    self.follow = false;
                    arrived = Some(to);
                }
                lerp(from, to, in_out_cubic(p))
            }
            None => here,
        };
        if self.follow {
            if c.ui.inp.pressed || c.ui.inp.wheel != 0.0 {
                self.follow = false;
            } else {
                self.scroll.off = self.focus(c, marker);
                self.scroll.vel = 0.0;
            }
        }
        // the page glides on its own until the player takes over
        if let Some(g) = &self.glide {
            if c.ui.inp.pressed || c.ui.inp.wheel != 0.0 {
                self.glide = None;
            } else {
                let p = in_out_cubic(((self.t - g.t0) / g.dur).clamp(0.0, 1.0));
                self.scroll.off = lerp(g.from, g.to, p);
                self.scroll.vel = 0.0;
                if p >= 1.0 {
                    self.glide = None;
                }
            }
        }
        // the map runs under the bar, which is translucent
        let view = Rect::new(0.0, 0.0, w, h);
        self.scroll.update(&mut c.ui, view, map_h() * k, true);
        let off = self.scroll.off;
        if let Some(to) = arrived {
            // arrived: a burst of gold at the next opponent
            let (x, y) = route_point(to);
            c.fx.sparks(x * k, y * k - off, 18, BRASS_HI, 0.8);
            c.sfx(escova_sound::Sfx::Claim);
        }

        c.g.push_alpha(a);
        self.ground(c, k, off);
        self.regions(c, k, off);
        self.sky(c, k, off);
        self.fog(c, k, off, marker);
        self.trail(c, k, off, marker);
        let open = self.stops(c, k, off, marker);
        self.crest(c, k, off);
        self.portrait(c, k, off, marker);
        c.g.pop();

        // fixed: the venue in view, the way back to the portrait, the bar and the stars
        self.venue_card(c, k, off);
        self.jump_button(c, k, off, here, marker);
        let back = page_bar(c, tr("journey"));
        let total = c.save.journey.total_stars();
        let s = format!("{} / {}", total, JOURNEY.len() * 3);
        let tw = c.g.measure(&s, 22.0, Style::Black);
        widgets::star(c, w - 60.0 - tw - 22.0, TOP * 0.5, 26.0, true);
        c.g.text(&s, w - 60.0, TOP * 0.5, TextOpts::label(22.0).right());
        if let Some(i) = open {
            c.push(Overlay::Stage(Box::new(StageInfo::new(i))));
        }
        if back {
            return Some(Page::Table);
        }
        None
    }

    /// The base colours behind the art: each region's own, blending across the overlaps.
    fn ground(&self, c: &mut Ctx, k: f32, off: f32) {
        let w = c.g.w;
        let h = c.g.h;
        for n in 0..N {
            let top = region_top(n) * k - off;
            if top > h || top + REGION_H * k < 0.0 {
                continue;
            }
            let solid_top = if n == N - 1 { top + OVERLAP * k } else { top };
            c.g.rrect(-2.0, solid_top, w + 4.0, top + BAND * k - solid_top, 0.0, ground(n));
            let below = if n == 0 { ground(0) } else { ground(n - 1) };
            c.g.rrect(-2.0, top + BAND * k, w + 4.0, OVERLAP * k + if n == 0 { h } else { 0.0 }, 0.0, Fill::v(ground(n), below));
        }
        // the sky above the summit
        let top9 = region_top(N - 1) * k - off;
        if top9 > 0.0 {
            c.g.rrect(-2.0, -off - 2.0, w + 4.0, top9 + off + 2.0, 0.0, Fill::v(hex(SKY_TOP), hex(SKY_LOW)));
            c.g.rrect(-2.0, top9, w + 4.0, OVERLAP * k, 0.0, Fill::v(hex(SKY_LOW), ground(N - 1)));
        }
    }

    /// The illustrated regions in view, with their neighbours readied.
    fn regions(&mut self, c: &mut Ctx, k: f32, off: f32) {
        let (w, h) = (c.g.w, c.g.h);
        let px = c.g.len(w) * c.g.dpi;
        for n in 0..N {
            let top = region_top(n) * k - off;
            let rh = REGION_H * k;
            let visible = top < h && top + rh > 0.0;
            let near = top < h * 2.2 && top + rh > -h * 1.2;
            if !near {
                continue;
            }
            // a quick soft version first, then the sharp one
            c.art.want(Art::Region(n as u8), 480.0);
            let Some(tex) = c.art.get(Art::Region(n as u8), px).cloned() else { continue };
            if !visible {
                continue;
            }
            if self.shown[n] == 0.0 {
                self.shown[n] = self.t.max(0.001);
            }
            let fade = smooth((self.t - self.shown[n]) / 0.45);
            c.g.image_rot(&tex, w * 0.5, top + rh * 0.5, w, rh, 0.0, alpha(WHITE, fade));
        }
    }

    /// Stars and fireworks over the summit.
    fn sky(&self, c: &mut Ctx, k: f32, off: f32) {
        let w = c.g.w;
        let sky_bottom = (region_top(N - 1) + OVERLAP * 1.6) * k - off;
        if sky_bottom < 0.0 {
            return;
        }
        for i in 0..140u64 {
            let x = hash01(i * 7 + 1) * w;
            let y = hash01(i * 13 + 5).powf(1.3) * sky_bottom.max(0.0) - off.min(0.0);
            let y = y.min(sky_bottom - 10.0);
            let tw = 0.55 + 0.45 * (self.t * (0.8 + hash01(i * 3) * 1.6) + i as f32).sin();
            let r = 0.8 + hash01(i * 11) * 1.6;
            c.g.circle(x, y, r, hexa(0xfff4dc, 0.35 + 0.5 * tw));
            if i % 9 == 0 {
                c.g.glow(x, y, r * 9.0, hexa(0xfff0d0, 0.10 * tw));
            }
        }
        // fireworks: a burst every second or so, each with its own colour
        let colors = [0xf3dfa2u32, 0xfff6dc, 0xe8a0a8, 0xa8d8ff, 0xf6c36a];
        let period = 1.1;
        let life = 1.9;
        let now = (self.t / period).floor() as i64;
        for b in (now - 2)..=now {
            if b < 0 {
                continue;
            }
            let age = self.t - b as f32 * period;
            if !(0.0..life).contains(&age) {
                continue;
            }
            let seed = b as u64 * 31 + 7;
            let bx = (0.14 + 0.72 * hash01(seed)) * w;
            let by = (crest_y() * (0.35 + 0.75 * hash01(seed + 1))) * k - off;
            let col = hex(colors[(hash01(seed + 2) * colors.len() as f32) as usize % colors.len()]);
            let p = out_cubic(age / life);
            let fade = 1.0 - smooth((age - life * 0.45) / (life * 0.55));
            if age < 0.12 {
                c.g.glow(bx, by, 120.0 * k, alpha(col, 0.5 * (1.0 - age / 0.12)));
            }
            let sparks = 26;
            for s in 0..sparks {
                let ang = s as f32 / sparks as f32 * std::f32::consts::TAU + hash01(seed + 3) * 2.0;
                let speed = (170.0 + 60.0 * hash01(seed + 10 + s as u64)) * k;
                let x = bx + ang.cos() * speed * p;
                let y = by + ang.sin() * speed * p + age * age * 60.0 * k;
                c.g.circle(x, y, 2.2, alpha(col, 0.9 * fade));
                c.g.glow(x, y, 16.0, alpha(col, 0.35 * fade));
            }
        }
    }

    /// Fog over the venues that are not open yet: a bank of cloud at the edge of what the
    /// player has reached, and a veil above it.
    fn fog(&self, c: &mut Ctx, k: f32, off: f32, marker: f32) {
        // while the portrait walks into a venue that just opened, the fog lifts ahead of it
        let cur = (c.save.journey.venue() as usize).min(marker.max(0.0) as usize);
        let edge_map = c.ui.smooth(hid("journey-fog"), region_top(cur) + OVERLAP * 0.5, 2.5);
        if cur + 1 >= N && edge_map <= region_top(N - 1) + OVERLAP {
            return;
        }
        let (w, h) = (c.g.w, c.g.h);
        // the edge: the overlap between the current venue and the next
        let edge = edge_map * k - off;
        if edge > h + 120.0 {
            // everything in view is still closed
            c.g.rrect(-2.0, -2.0, w + 4.0, h + 4.0, 0.0, hexa(0x0a0806, 0.42));
        } else if edge > -200.0 {
            c.g.rrect(-2.0, -2.0, w + 4.0, (edge - 120.0).max(0.0) + 2.0, 0.0, hexa(0x0a0806, 0.42));
            c.g.rrect(-2.0, edge - 120.0, w + 4.0, 240.0, 0.0, Fill::v(hexa(0x0a0806, 0.42), hexa(0x0a0806, 0.0)));
            // the cloud bank, drifting
            for i in 0..14u64 {
                let drift = (self.t * (6.0 + 5.0 * hash01(i + 40)) + hash01(i) * w * 1.3) % (w * 1.3) - w * 0.15;
                let y = edge + (hash01(i + 90) - 0.5) * 120.0;
                let s = 220.0 + 200.0 * hash01(i + 60);
                c.g.soft_rect(drift - s * 0.5, y - s * 0.22, s, s * 0.44, s * 0.22, s * 0.2, hexa(0xe6ddd0, 0.10 + 0.06 * hash01(i + 7)));
            }
        }
        // mist drifting over the locked venues in view
        for n in cur + 1..N {
            let top = region_top(n) * k - off;
            if top > h || top + REGION_H * k < 0.0 {
                continue;
            }
            for i in 0..5u64 {
                let seed = n as u64 * 17 + i;
                let x = (self.t * (4.0 + 4.0 * hash01(seed + 3)) + hash01(seed) * w * 1.4) % (w * 1.4) - w * 0.2;
                let y = top + (0.15 + 0.7 * hash01(seed + 1)) * REGION_H * k;
                let s = 380.0 + 260.0 * hash01(seed + 2);
                c.g.soft_rect(x - s * 0.5, y - s * 0.2, s, s * 0.4, s * 0.2, s * 0.25, hexa(0xd8d0c4, 0.07));
            }
        }
    }

    /// The route walked so far: gilded dots along the path up to the portrait.
    fn trail(&self, c: &mut Ctx, k: f32, off: f32, marker: f32) {
        let h = c.g.h;
        let r = (4.2 * k).clamp(2.6, 5.0);
        for (i, &(x, y, u)) in self.dots.iter().enumerate() {
            if u > marker {
                break;
            }
            let (sx, sy) = (x * k, y * k - off);
            if sy < -10.0 || sy > h + 10.0 {
                continue;
            }
            let shimmer = 0.75 + 0.25 * (self.t * 3.0 - i as f32 * 0.35).sin();
            c.g.circle(sx, sy + 1.0, r + 1.6, hexa(0x1a120a, 0.55));
            c.g.circle(sx, sy, r, Fill::v(alpha(hex(0xfff0c0), shimmer), alpha(BRASS, shimmer)));
        }
    }

    /// The forty opponents along the path. Returns a stage that was clicked.
    fn stops(&self, c: &mut Ctx, k: f32, off: f32, marker: f32) -> Option<usize> {
        let h = c.g.h;
        let next = c.save.journey.next_stage();
        let done = c.save.journey.finished();
        let mut open = None;
        for (i, st) in JOURNEY.iter().enumerate() {
            let (x, y) = route_point(route(i));
            let (sx, sy) = (x * k, y * k - off);
            if sy < -120.0 || sy > h + 120.0 {
                continue;
            }
            let boss = i % STAGES_PER_VENUE == STAGES_PER_VENUE - 1;
            let cleared = c.save.journey.cleared[i];
            let unlocked = i <= next || done;
            let current = i == next && !done && marker >= route(i) - 0.001;
            // sized for a 16:9 window, growing with the map on wider ones
            let base = if boss { 36.0 } else { 30.0 } * (k * REGION_W / 1600.0).clamp(0.85, 1.35);
            let id = hid(&("journey-stop", i));
            let hover = c.ui.smooth(id ^ 1, 0.0, 10.0);
            let r = base + if current { 6.0 + 2.0 * (self.t * 2.6).sin() } else { 0.0 } + hover * 3.0;
            // the name plate sits under the medallion (and its stars), the Play chip under that
            let plate = sy + r + 16.0 + if cleared { 14.0 } else { 0.0 };
            let bottom = if current { plate + 58.0 } else { plate + 12.0 };
            let resp = c.ui.interact(id, Rect::new(sx - r.max(56.0), sy - r, r.max(56.0) * 2.0, bottom - (sy - r)), true);
            c.ui.smooth(id ^ 1, resp.hover_t, 10.0);
            // light and shadow on the landing
            c.g.soft_rect(sx - r * 1.1, sy + r * 0.55, r * 2.2, r * 0.7, r * 0.35, 10.0, hexa(0x000000, 0.45));
            if current {
                c.g.glow(sx, sy, r * 5.0, hexa(0xffe7a0, 0.22 + 0.08 * (self.t * 2.6).sin()));
            }
            // the medallion
            let ring = if cleared || current { BRASS_HI } else if unlocked { BRASS } else { hex(0x6a5e50) };
            c.g.circle(sx, sy, r + 4.0, Fill::v(lighten(ring, 0.1), darken(ring, 0.35)));
            c.g.circle(sx, sy, r, Fill::v(hex(0x2a221b), hex(0x14100c)));
            if unlocked {
                let look = Look { avatar: st.avatar, frame: st.frame, card_back: 0, level: 0 };
                widgets::avatar(c, sx, sy, r * 2.0 - 4.0, &look, false);
            } else {
                c.g.text(&(i % STAGES_PER_VENUE + 1).to_string(), sx, sy - 2.0, TextOpts::label(r * 0.7).color(alpha(TEXT_DIM, 0.6)));
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), sx, sy + r * 0.5, r * 0.45, alpha(TEXT_DIM, 0.7));
            }
            if boss {
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Crown), sx, sy - r - 10.0, 26.0, if unlocked { BRASS_HI } else { hex(0x6a5e50) });
            }
            // stars won, then the name on a small plate
            let ly = plate;
            if cleared {
                let stars = c.save.journey.stars[i];
                for s in 0..3 {
                    let dx = (s as f32 - 1.0) * 20.0;
                    widgets::star(c, sx + dx, sy + r + 4.0 - if s == 1 { 3.0 } else { 0.0 }, 20.0, (s as u8) < stars);
                }
            }
            if unlocked {
                let fs = 15.0;
                let tw = c.g.measure(st.name, fs, Style::Bold) + 20.0;
                c.g.rrect(sx - tw * 0.5, ly - 12.0, tw, 24.0, 12.0, hexa(0x0c0907, 0.72));
                c.g.stroke(sx - tw * 0.5, ly - 12.0, tw, 24.0, 12.0, 1.0, alpha(BRASS, 0.35 + resp.hover_t * 0.4));
                c.g.text(st.name, sx, ly, TextOpts::body(fs, if current { BRASS_HI } else { TEXT }).style(Style::Bold).center());
            }
            if current {
                let br = Rect::new(sx - 56.0, ly + 18.0, 112.0, 40.0);
                widgets::draw_button_body(&mut c.g, br, widgets::BtnStyle::Felt, resp.press_t, resp.hover_t);
                c.g.text(tr("play"), sx, br.y + br.h * 0.5, TextOpts::caps(15.0, TEXT));
            }
            if resp.clicked {
                if unlocked {
                    c.ui.sound(crate::ui::UiSound::Tap);
                    open = Some(i);
                } else {
                    c.ui.sound(crate::ui::UiSound::Back);
                    let v = (i / STAGES_PER_VENUE) as u8;
                    let msg = if v > c.save.journey.venue() { trf("venue_locked", &[&data::venue_name(v.saturating_sub(1))]) } else { trf("next_opponent", &[&JOURNEY[next].name]) };
                    c.toast(&msg, crate::ui::ToastKind::Info);
                }
            }
        }
        open
    }

    /// The crest at the summit: the settebello in a burst of light, the end of the road.
    fn crest(&self, c: &mut Ctx, k: f32, off: f32) {
        let (cx, cy) = (REGION_W * 0.5 * k, crest_y() * k - off);
        if cy < -300.0 || cy > c.g.h + 300.0 {
            return;
        }
        let done = c.save.journey.finished();
        let size = 190.0;
        c.g.glow(cx, cy, size * 3.2, hexa(0xffe2a0, if done { 0.2 } else { 0.1 }));
        for i in 0..16 {
            let a = i as f32 / 16.0 * std::f32::consts::TAU + self.t * 0.05;
            let half = 0.07;
            let len = size * 1.8;
            let col = hexa(0xffe7b0, if done { 0.12 } else { 0.06 });
            let clear = alpha(col, 0.0);
            c.g.quad([(cx, cy), (cx, cy), (cx + (a + half).cos() * len, cy + (a + half).sin() * len), (cx + (a - half).cos() * len, cy + (a - half).sin() * len)], [col, col, clear, clear]);
        }
        let float = (self.t * 1.1).sin() * 5.0;
        c.art.draw(&mut c.g, Art::League(6), cx, cy + float, size, WHITE);
        let label = if done { tr("journey_legend") } else { tr("journey_summit") };
        let o = TextOpts::title(30.0).color(BRASS_HI);
        let tw = c.g.measure_o(label, &o) + 60.0;
        let ly = cy + size * 0.62 + 30.0;
        c.g.rrect(cx - tw * 0.5, ly - 24.0, tw, 48.0, 24.0, hexa(0x0c0907, 0.7));
        c.g.stroke(cx - tw * 0.5, ly - 24.0, tw, 48.0, 24.0, 1.0, alpha(BRASS, 0.6));
        c.g.text(label, cx, ly, o);
    }

    /// The player's portrait in a pin above their next opponent (or at the summit).
    fn portrait(&self, c: &mut Ctx, k: f32, off: f32, marker: f32) {
        let (x, y) = route_point(marker.min(N as f32 + 1.0));
        let (sx, sy) = (x * k, y * k - off);
        if sy < -200.0 || sy > c.g.h + 200.0 {
            return;
        }
        let walking = self.walk.is_some();
        let bob = if walking { -(self.t * 12.0).sin().abs() * 8.0 } else { (self.t * 1.8).sin() * 4.0 };
        let lift = if marker > N as f32 { 180.0 } else { 104.0 };
        let py = sy - lift + bob;
        let size = 64.0;
        c.g.soft_rect(sx - 26.0, sy - 8.0, 52.0, 16.0, 8.0, 8.0, hexa(0x000000, 0.35));
        let pin = hex(0x2a221b);
        c.g.quad([(sx - 13.0, py + size * 0.42), (sx + 13.0, py + size * 0.42), (sx, py + size * 0.5 + 22.0), (sx, py + size * 0.5 + 22.0)], [BRASS_HI, BRASS_HI, BRASS, BRASS]);
        c.g.circle(sx, py, size * 0.5 + 6.0, Fill::v(BRASS_HI, darken(BRASS, 0.3)));
        c.g.circle(sx, py, size * 0.5 + 2.0, pin);
        let look = c.save.look();
        widgets::avatar(c, sx, py, size, &look, false);
    }

    /// The venue in view, pinned under the bar: its name, stars, star rewards and story.
    fn venue_card(&self, c: &mut Ctx, k: f32, off: f32) {
        let mid = (off + c.g.h * 0.55) / k;
        let v = (0..N).rev().find(|&n| mid < region_top(n) + REGION_H - OVERLAP * 0.5).unwrap_or(N - 1).min(N - 1);
        // above the summit's region the card still shows it
        let v = if mid < region_top(N - 1) { N - 1 } else { v };
        let v = v as u8;
        let r = Rect::new(22.0, TOP + 18.0, 384.0, 176.0);
        widgets::panel(&mut c.g, r);
        let cur = c.save.journey.venue();
        let locked = v > cur;
        c.g.text(&up(&trf("venue_n", &[&(v + 1), &VENUE_COUNT])), r.x + 24.0, r.y + 28.0, TextOpts::caps(12.0, BRASS).track(0.16).left());
        let name = data::venue_name(v);
        let fs = c.g.fit(&name, 27.0, Style::Display, r.w - 110.0);
        c.g.text(&name, r.x + 24.0, r.y + 60.0, TextOpts::title(fs).left());
        c.g.text(data::venue_place(v), r.x + 24.0, r.y + 90.0, TextOpts::body(16.0, TEXT_DIM).style(Style::Italic).left());
        // the story of this stop of the game's history
        if widgets::button(c, ("journey-story", v), Rect::new(r.x + r.w - 76.0, r.y + 20.0, 56.0, 56.0), Btn::new("").icon(Icon::Book).size(20.0)) {
            c.push(Overlay::info(&name, &format!("# {}\n\n{}", data::venue_place(v), data::venue_lore(v))));
        }
        let my = r.y + r.h - 40.0;
        widgets::separator(&mut c.g, r.x + 20.0, my - 30.0, r.w - 40.0);
        if locked {
            let msg = trf("venue_locked", &[&data::venue_name(v - 1)]);
            let fs = c.g.fit(&msg, 16.0, Style::Regular, r.w - 80.0);
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), r.x + 34.0, my, 18.0, TEXT_DIM);
            c.g.text(&msg, r.x + 54.0, my, TextOpts::body(fs, TEXT_DIM).style(Style::Regular).left());
            return;
        }
        // stars and the three star rewards
        let have = c.save.journey.venue_stars(v);
        widgets::star(c, r.x + 36.0, my, 24.0, true);
        c.g.text(&format!("{have}/{}", STAGES_PER_VENUE * 3), r.x + 54.0, my, TextOpts::label(19.0).left());
        let mut claim = None;
        for (m, need) in STAR_MILESTONES.iter().enumerate() {
            let mx = r.x + 168.0 + m as f32 * 76.0;
            let key = v as u16 * 3 + m as u16;
            let claimed = c.save.journey.milestones.contains(&key);
            let reward = data::venue_star_reward(v, m);
            if c.save.milestone_ready(v, m) {
                let br = Rect::new(mx - 36.0, my - 20.0, 72.0, 40.0);
                if widgets::button(c, ("ms", key), br, Btn::new(&widgets::fmt_num(reward)).brass().art(Art::Coin).size(14.0).pulse(true)) {
                    claim = Some((m, vec2(mx, my)));
                }
                continue;
            }
            c.g.circle(mx, my - 6.0, 17.0, hexa(0x000000, 0.3));
            c.g.ring(mx, my - 6.0, 17.0, 1.0, alpha(BRASS, if claimed { 0.8 } else { 0.35 }));
            if claimed {
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), mx, my - 6.0, 16.0, BRASS_HI);
            } else {
                c.g.text(&need.to_string(), mx, my - 6.0, TextOpts::label(15.0).color(TEXT_DIM));
            }
            c.g.text(&widgets::fmt_num(reward), mx, my + 20.0, TextOpts::body(12.0, if claimed { TEXT_FAINT } else { BRASS }).style(Style::Black).center());
        }
        if let Some((m, at)) = claim {
            let list = c.save.claim_milestone(v, m);
            claim_feedback(c, &data::venue_name(v), at, list);
        }
    }

    /// When the portrait is out of view, a button brings it back.
    /// Brings the portrait back into view when it is off-screen. `marker` is where the
    /// portrait stands now (it may still be walking to `here`).
    fn jump_button(&mut self, c: &mut Ctx, k: f32, off: f32, here: f32, marker: f32) {
        let (w, h) = (c.g.w, c.g.h);
        let y = route_point(marker).1 * k - off;
        let below = y > h - 40.0;
        if (TOP..h - 40.0).contains(&y) || self.glide.is_some() {
            return;
        }
        let (bx, by) = (w - 70.0, h - 70.0);
        let id = hid("journey-jump");
        let r = Rect::new(bx - 40.0, by - 40.0, 80.0, 80.0);
        let resp = widgets::pressable_begin(c, id, r, true);
        c.g.soft_rect(bx - 40.0, by - 34.0, 80.0, 80.0, 40.0, 14.0, hexa(0x000000, 0.5));
        c.g.circle(bx, by, 38.0, Fill::v(BRASS_HI, darken(BRASS, 0.3)));
        let look = c.save.look();
        widgets::avatar(c, bx, by, 66.0, &look, false);
        let ay = if below { by + 50.0 } else { by - 50.0 };
        c.g.circle(bx, ay, 14.0, hex(0x2a221b));
        c.g.ring(bx, ay, 14.0, 1.0, alpha(BRASS, 0.8));
        c.art.draw_fit(&mut c.g, Art::Icon(if below { Icon::ChevronDown } else { Icon::ChevronUp }), bx, ay, 16.0, BRASS_HI);
        widgets::pressable_end(c);
        if resp.clicked {
            self.glide_to(c, here, None);
        }
        // tooltip
        if resp.hover_t > 0.05 {
            c.g.push_alpha(resp.hover_t);
            let l = tr("journey_here");
            let tw = c.g.measure(l, 15.0, Style::Bold) + 24.0;
            c.g.rrect(bx - 50.0 - tw, by - 15.0, tw, 30.0, 15.0, hexa(0x0c0907, 0.85));
            c.g.text(l, bx - 50.0 - tw * 0.5, by, TextOpts::body(15.0, TEXT).style(Style::Bold).center());
            c.g.pop();
        }
    }
}
