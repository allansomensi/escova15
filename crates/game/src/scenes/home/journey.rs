//! The Journey: a map that climbs through the ten venues, from a corner café in Naples in the
//! morning light to the royal palace of Caserta under the night sky. Every venue is an
//! illustrated region of the map; its four opponents wait along the path, and the player's
//! portrait stands at the next one. Between two venues the road climbs through a mist of
//! cloud, from one era into the next; the venues not yet open sink into a cold night behind a
//! bank of cloud that parts when they open. Out-of-focus clouds drift in front of the map and
//! pass faster than it as it scrolls, and fireworks burst above the summit.

use escova_art::journey::{self as map, CLOUDS, CLOUD_H, CLOUD_W, GROUND, OVERLAP, REGION_H, REGION_W, STOP_T};
use escova_art::Icon;
use escova_core::protocol::Look;
use macroquad::prelude::*;

use super::air::{self, NEAR};
use super::alive::Alive;
use super::route;
use super::{page_bar, Page, TOP};
use crate::app::Ctx;
use crate::assets::Art;
use crate::data::{self, JOURNEY, STAGES_PER_VENUE, STAR_MILESTONES, VENUE_COUNT};
use crate::gfx::*;
use crate::i18n::{tr, trf, up};
use crate::data::Hidden;
use crate::overlays::{claim_feedback, Encounter, Guest, Overlay, StageInfo};
use crate::ui::anim::*;
use crate::ui::widgets::{self, Btn, BtnStyle};
use crate::ui::{hid, Scroll};

/// Venues, from the foot of the map.
const N: usize = VENUE_COUNT as usize;
/// Open night sky above the summit, in map units.
const SKY: f32 = 1100.0;
/// Height each region adds to the map (neighbours overlap).
const BAND: f32 = REGION_H - OVERLAP;
/// Route dots per region.
const DOTS: usize = 60;
/// The card of the venue in view, pinned under the bar (on a narrow window the venue's
/// title comes in below it).
const CARD_W: f32 = 384.0;
const CARD_H: f32 = 206.0;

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

/// The light of each venue's hour on the clouds over it (multiplies the white cloud art).
const LIGHT: [u32; N] = [0xfff6ea, 0xf4f8ff, 0xffeed2, 0xffd6cc, 0xcfc4ea, 0xa6bcde, 0xb0bad9, 0x8290bc, 0x8c85b2, 0x7c7090];

fn light(n: usize) -> Color {
    hex(LIGHT[n.min(N - 1)])
}

/// Map height of the seam between venue `n` and the one above it: the middle of their overlap.
fn seam_y(n: usize) -> f32 {
    region_top(n) + OVERLAP * 0.5
}

/// `c` in the light `t` (multiplied).
fn dim(c: Color, t: Color) -> Color {
    Color::new(c.r * t.r, c.g * t.g, c.b * t.b, c.a)
}

/// The clouds on each side of the road at a seam, back to front: height above the seam (map
/// units, up is negative), width, how far the near edge keeps from the road, shape.
const PUFFS: [(f32, f32, f32, u8); 3] = [(-70.0, 430.0, 330.0, 0), (5.0, 480.0, 140.0, 1), (90.0, 380.0, 290.0, 2)];

/// The bank of cloud closing the road at the edge of the open venues: offset from the road,
/// height above the seam, width, shape.
const BANK: [(f32, f32, f32, u8); 3] = [(-180.0, -35.0, 460.0, 1), (190.0, -50.0, 440.0, 3), (0.0, 35.0, 520.0, 0)];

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
        let from = map::point(N as u8 - 1, 1.0).0;
        return (lerp(from, REGION_W * 0.5, in_out_cubic(k)), lerp(SKY, crest_y(), k));
    }
    let n = (u.max(0.0).floor() as usize).min(N - 1);
    let (x, y) = map::point(n as u8, u - n as f32);
    (x, region_top(n) + y)
}

/// Height of the summit's crest in the sky (map units).
fn crest_y() -> f32 {
    SKY * 0.42
}

/// Where each secret master waits in their venue (map units): the Lady at the end of the café's
/// terrace, the Stranger on the quay by the steamer, the Ghost on the snow before the lodge.
fn hidden_spot(h: Hidden) -> (f32, f32) {
    let (x, y) = match h {
        Hidden::Ghost => (672.0, 808.0),
        Hidden::Stranger => (1576.0, 960.0),
        Hidden::Lady => (880.0, 752.0),
    };
    (x, region_top(h.venue() as usize) + y)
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
    /// Map height of the edge of the open venues (eased as it moves up); above it the map
    /// sinks into the dark.
    frontier: f32,
    /// Secrets just found, with when: a chest opens, a purse lifts away.
    found: Vec<(usize, f32)>,
    /// What moves in each venue.
    alive: Alive,
    /// The venue in view and since when, and the one whose sound the map plays (it follows
    /// the view after a moment, so scrolling past a venue does not start its sound).
    view: (usize, f32),
    heard: Option<usize>,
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
        JourneyPage { t: 0.0, scroll: Scroll::new(), placed: false, glide: None, dots, shown: [0.0; N], walk: None, follow: false, frontier: -1e4, found: vec![], alive: Alive::new(), view: (0, 0.0), heard: None }
    }

    /// Glides to the next opponent next time the page is drawn.
    pub fn opened(&mut self) {
        self.placed = false;
        self.t = 0.0;
        self.shown = [0.0; N];
        self.follow = false;
        self.view.1 = 0.0;
        self.heard = None;
    }

    /// Where the player stands on the route (their next opponent, or the summit).
    fn here(c: &Ctx) -> f32 {
        if c.save.journey.finished() { N as f32 + 1.0 } else { route(c.save.journey.next_stage()) }
    }

    /// Scroll offset that shows route position `u` a little below the middle of the screen.
    fn focus(&self, c: &Ctx, u: f32) -> f32 {
        self.focus_y(c, route_point(u).1)
    }

    /// Scroll offset that shows map height `y` a little below the middle of the screen.
    fn focus_y(&self, c: &Ctx, y: f32) -> f32 {
        let k = c.g.w / REGION_W;
        let max = (map_h() * k - c.g.h).max(0.0);
        (y * k - c.g.h * 0.56).clamp(0.0, max)
    }

    fn glide_to(&mut self, c: &Ctx, u: f32, from: Option<f32>) {
        self.glide_to_y(c, route_point(u).1, from);
    }

    fn glide_to_y(&mut self, c: &Ctx, y: f32, from: Option<f32>) {
        let to = self.focus_y(c, y);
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
            if let Some(u) = crate::debug::map_at() {
                self.scroll.off = self.focus(c, u);
            } else if seen < target {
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

        // the edge of the open venues: it lifts as the walking portrait enters a venue that
        // just opened
        let cur = (c.save.journey.venue() as usize).min(marker.max(0.0) as usize);
        let edge = if cur + 1 >= N { region_top(N - 1) - SKY } else { seam_y(cur) };
        self.frontier = c.ui.smooth(hid("journey-frontier"), edge, 1.6);

        // the venue in view, and its sound once the view has settled on it
        let v = Self::venue_in_view(c, k, off);
        if v != self.view.0 {
            self.view = (v, self.t);
        }
        if self.t - self.view.1 > 0.5 || self.heard.is_none() {
            self.heard = Some(v).filter(|&v| v as u8 <= c.save.journey.venue());
        }

        c.g.push_alpha(a);
        self.ground(c, k, off);
        self.regions(c, k, off);
        self.life(c, k, off);
        self.sky(c, k, off);
        self.mist(c, k, off);
        self.secrets(c, k, off);
        let flare = self.trail(c, k, off, marker);
        let open = self.stops(c, k, off, marker, flare);
        let guests = self.guests(c, k, here);
        let met = self.meet(c, k, off, &guests);
        self.crest(c, k, off);
        self.portrait(c, k, off, marker);
        self.near_air(c, k, off);
        self.near_clouds(c, k, off);
        vignette(c);
        c.g.pop();

        // fixed: the venue in view, the way back to the portrait, the bar and the stars
        self.venue_card(c);
        if self.view.0 as u8 <= c.save.journey.venue() {
            // the venue announces itself as it comes into view
            let v = self.view.0 as u8;
            let ty = if w >= 1400.0 { TOP + 104.0 } else { TOP + 18.0 + CARD_H + 78.0 };
            route::title(c, w * 0.5, ty, &up(&trf("venue_n", &[&(v + 1), &VENUE_COUNT])), &data::venue_name(v), data::venue_place(v), self.t - self.view.1 - 0.35, c.fx.still());
        }
        self.jump_button(c, k, off, here, marker);
        let called = self.pills(c, &guests);
        let back = page_bar(c, tr("journey"));
        let total = c.save.journey.total_stars();
        let s = format!("{} / {}", total, JOURNEY.len() * 3);
        let tw = c.g.measure(&s, 22.0, Style::Black);
        widgets::star(c, w - 60.0 - tw - 22.0, TOP * 0.5, 26.0, true);
        c.g.text(&s, w - 60.0, TOP * 0.5, TextOpts::label(22.0).right());
        // the album of the characters met on the way
        let ax = w - 60.0 - tw - 86.0;
        if widgets::icon_button(c, "journey-album", ax, TOP * 0.5, 50.0, Icon::Album, BtnStyle::Dark) {
            c.push(Overlay::Album(Box::new(crate::overlays::Album::new(c))));
        }
        let fresh = c.save.journey.album_new();
        if fresh > 0 {
            widgets::dot(&mut c.g, ax + 18.0, TOP * 0.5 - 20.0, fresh);
        }
        if let Some(i) = open {
            c.push(Overlay::Stage(Box::new(StageInfo::new(i))));
        }
        if let Some(g) = called {
            // a pill below: the map glides to who it names, whose card opens
            if let Some(&(_, _, y)) = guests.iter().find(|x| same(x.0, g)) {
                self.follow = false;
                self.glide_to_y(c, y, None);
            }
            c.push(Overlay::Encounter(Box::new(Encounter::new(g))));
        } else if let Some(g) = met {
            c.push(Overlay::Encounter(Box::new(Encounter::new(g))));
        }
        if back {
            return Some(Page::Table);
        }
        None
    }

    /// The base colours behind the art: each region's own, blending across the overlaps, in
    /// the light of [`JourneyPage::shade`].
    fn ground(&self, c: &mut Ctx, k: f32, off: f32) {
        let w = c.g.w;
        let h = c.g.h;
        let lit = |y: f32, col: Color| dim(col, self.shade(y).0);
        for n in 0..N {
            let top = region_top(n);
            let st = top * k - off;
            if st > h || st + REGION_H * k < 0.0 {
                continue;
            }
            let solid = if n == N - 1 { top + OVERLAP } else { top };
            let (y0, y1) = (solid * k - off, (top + BAND) * k - off);
            // the region's art is opaque between its faded bands, and the band above it lies
            // under the blend drawn for the region above: once the art has faded in, only a
            // thin strip along the edge of its opaque part is left to paint (a third of a
            // low-end phone's frame went to ground no one saw)
            let covered = self.shown[n] > 0.0 && self.t - self.shown[n] >= 0.45 && c.g.opacity() >= 0.999 && c.art.has(Art::Region(n as u8));
            if covered {
                let (a, b) = ((top + OVERLAP - 12.0).max(solid), top + OVERLAP + 12.0);
                c.g.rrect(-2.0, a * k - off, w + 4.0, (b - a) * k, 0.0, Fill::v(lit(a, ground(n)), lit(b, ground(n))));
            } else {
                c.g.rrect(-2.0, y0, w + 4.0, y1 - y0, 0.0, Fill::v(lit(solid, ground(n)), lit(top + BAND, ground(n))));
            }
            let below = if n == 0 { ground(0) } else { ground(n - 1) };
            let foot = if n == 0 { h } else { 0.0 };
            if n == 0 && covered {
                // the foot of the map: its art is opaque to its bottom edge
                let a = top + REGION_H - 12.0;
                c.g.rrect(-2.0, a * k - off, w + 4.0, 12.0 * k + foot, 0.0, lit(top + REGION_H, below));
            } else {
                c.g.rrect(-2.0, y1, w + 4.0, OVERLAP * k + foot, 0.0, Fill::v(lit(top + BAND, ground(n)), lit(top + REGION_H, below)));
            }
        }
        // the sky above the summit
        let top9 = region_top(N - 1) * k - off;
        if top9 > 0.0 {
            c.g.rrect(-2.0, -off - 2.0, w + 4.0, top9 + off + 2.0, 0.0, Fill::v(hex(SKY_TOP), hex(SKY_LOW)));
            c.g.rrect(-2.0, top9, w + 4.0, OVERLAP * k, 0.0, Fill::v(hex(SKY_LOW), lit(region_top(N - 1) + OVERLAP, ground(N - 1))));
        }
    }

    /// How deep map height `y` lies in the dark of the venues not yet open: 0 on this side of
    /// the frontier, 1 a little past it.
    fn dark(&self, y: f32) -> f32 {
        smooth((self.frontier + 40.0 - y) / 400.0)
    }

    /// The light at map height `y`, as a tint and how much colour it drains (0..1): the open
    /// venues as they are, the closed ones in a cold night that deepens toward the summit.
    fn shade(&self, y: f32) -> (Color, f32) {
        let d = self.dark(y);
        let deep = smooth((self.frontier - 440.0 - y) / 2600.0);
        let b = 1.0 - 0.72 * d - 0.1 * deep;
        (Color::new(b * (1.0 - 0.14 * d), b * (1.0 - 0.08 * d), b, 1.0), 0.82 * d)
    }

    /// Where the road crosses map height `y` (x in map units).
    fn road_x(&self, y: f32) -> f32 {
        self.dots.iter().min_by(|a, b| (a.1 - y).abs().total_cmp(&(b.1 - y).abs())).map(|d| d.0).unwrap_or(REGION_W * 0.5)
    }

    /// How closed the road is at seam `s`: 1 while it is the edge of the open venues, easing
    /// to 0 as that edge moves on.
    fn bank(&self, s: usize) -> f32 {
        smooth(1.0 - (seam_y(s) - self.frontier).abs() / 300.0)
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
            let me = &*self;
            c.g.image_shaded(&tex, 0.0, top, w, rh, 24, |v| {
                let (tint, drain) = me.shade(region_top(n) + v * REGION_H);
                (alpha(tint, fade), drain)
            });
            if !c.fx.still() {
                self.alive.warps(c, n, &tex, top, k, fade, &|y| me.shade(region_top(n) + y));
            }
        }
    }

    /// What keeps the map alive: cloud shadows sliding over the land and small clouds drifting
    /// by in the daylight venues, gulls and swallows crossing them, snow falling on the
    /// mountain lodge and fireflies in the forest by the night train.
    fn life(&self, c: &mut Ctx, k: f32, off: f32) {
        let h = c.g.h;
        let t = self.t;
        // wraps `x` (map units) into the width plus a margin on both sides
        let wrap = |x: f32, m: f32| (x.rem_euclid(REGION_W + 2.0 * m)) - m;
        for n in 0..N {
            let top = region_top(n) * k - off;
            let rh = REGION_H * k;
            if top > h || top + rh < 0.0 {
                continue;
            }
            // the faded bands belong to the neighbours: keep to the middle of the region
            let (y0, y1) = (OVERLAP + 60.0, REGION_H - OVERLAP - 40.0);
            let lit = |y: f32, col: Color| {
                let (tint, drain) = self.shade(region_top(n) + y);
                alpha(dim(col, tint), col.a * (1.0 - drain))
            };
            let seed = n as u64 * 97;
            let day = n <= 5;
            self.alive.draw(c, n, top, k, t, day, &lit);
            air::over(c, n, top, k, t, c.fx.still(), &lit);
            // clouds, birds, snow and fireflies only move
            if c.fx.still() {
                continue;
            }
            if day {
                // cloud shadows, slow and broad
                for i in 0..3u64 {
                    let y = y0 + (y1 - y0) * hash01(seed + i * 5 + 1);
                    let speed = 9.0 + 6.0 * hash01(seed + i * 5 + 2);
                    let x = wrap(hash01(seed + i * 5 + 3) * REGION_W + t * speed, 500.0);
                    let (cw, ch) = (420.0 + 200.0 * hash01(seed + i * 5 + 4), 170.0);
                    c.g.soft_rect((x - cw * 0.5) * k, top + (y - ch * 0.5) * k, cw * k, ch * k, ch * 0.5 * k, 90.0 * k, lit(y, hexa(0x1a1420, 0.11)));
                }
                // small clouds drifting high over the map
                for i in 0..2u64 {
                    let y = y0 + (y1 - y0) * hash01(seed + i * 7 + 40);
                    let speed = 14.0 + 8.0 * hash01(seed + i * 7 + 41);
                    let x = wrap(hash01(seed + i * 7 + 42) * REGION_W + t * speed, 300.0);
                    let cw = 260.0 + 120.0 * hash01(seed + i * 7 + 43);
                    let shape = ((n as u64 + i) % CLOUDS as u64) as u8;
                    c.art.draw(&mut c.g, Art::Cloud(shape, true), x * k, top + y * k, cw * CLOUD_H / CLOUD_W * k, lit(y, alpha(light(n), 0.42)));
                }
                // a few birds crossing in a loose line, wings beating
                let flock = 3 + (n % 3) as u64;
                let dir = if n % 2 == 0 { 1.0 } else { -1.0 };
                let period = 70.0 + 20.0 * hash01(seed + 60);
                let run = (t + hash01(seed + 61) * period).rem_euclid(period) / period;
                let by = y0 + (y1 - y0) * (0.2 + 0.5 * hash01(seed + 62));
                for i in 0..flock {
                    let fi = i as f32;
                    let bx = -200.0 + run * (REGION_W + 400.0) - fi * 46.0;
                    let bx = if dir > 0.0 { bx } else { REGION_W - bx };
                    let y = by + (fi * 1.7).sin() * 26.0 + (t * 0.6 + fi).sin() * 8.0;
                    let flap = (t * 7.0 + fi * 1.9).sin();
                    let span = (9.0 + 2.0 * hash01(seed + 70 + i)) * k;
                    let col = lit(y, hexa(0x2a2430, 0.75));
                    let (x, y) = (bx * k, top + y * k);
                    for side in [-1.0f32, 1.0] {
                        let rot = side * (0.35 + 0.3 * flap);
                        c.g.rrect_rot(x + side * span * 0.45, y - span * 0.12 * flap, span, 2.2 * k.max(0.6), 1.1, rot, col);
                    }
                }
            }
            if n == 6 {
                // snow on the mountain lodge
                for i in 0..140u64 {
                    let fall = 22.0 + 26.0 * hash01(seed + i * 3);
                    let y = y0 + (hash01(seed + i * 3 + 1) * (y1 - y0) + t * fall).rem_euclid(y1 - y0);
                    let x = hash01(seed + i * 3 + 2) * REGION_W + (t * 0.7 + i as f32).sin() * 14.0;
                    let r = (1.4 + 1.6 * hash01(seed + i * 3 + 7)) * k.max(0.7);
                    c.g.circle(x * k, top + y * k, r, lit(y, hexa(0xf4f6ff, 0.75)));
                }
            }
            if n == 7 {
                // fireflies in the forest along the line
                for i in 0..36u64 {
                    let bx = hash01(seed + i * 4) * REGION_W;
                    let by = y0 + (y1 - y0) * (0.35 + 0.65 * hash01(seed + i * 4 + 1));
                    let ph = hash01(seed + i * 4 + 2) * std::f32::consts::TAU;
                    let x = bx + (t * 0.31 + ph).sin() * 26.0;
                    let y = by + (t * 0.23 + ph * 1.3).cos() * 18.0;
                    let on = ((t * 0.9 + ph).sin() * 0.5 + 0.5).powf(3.0);
                    if on < 0.05 {
                        continue;
                    }
                    let col = lit(y, hexa(0xe9ff9a, on));
                    c.g.glow(x * k, top + y * k, 12.0 * k, alpha(col, 0.45 * on));
                    c.g.circle(x * k, top + y * k, 1.8 * k.max(0.7), col);
                }
            }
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
        if !c.fx.still() {
            route::shooting_stars(c, self.t, sky_bottom.min(c.g.h) * 0.8);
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

    /// The mist between two venues: a haze across the map and clouds on both sides of the
    /// road, which climbs through it from one era into the next. At the edge of the open
    /// venues a bank of cloud closes the road; it parts when the next venue opens.
    fn mist(&self, c: &mut Ctx, k: f32, off: f32) {
        let (w, h) = (c.g.w, c.g.h);
        for s in 0..N - 1 {
            let ys = seam_y(s);
            let sy = ys * k - off;
            if sy < -420.0 || sy > h + 420.0 {
                continue;
            }
            let sky = mix(light(s), light(s + 1), 0.5);
            let lit = |y: f32| dim(sky, self.shade(y).0);
            // the haze across the map, thickest over the road, where one era's paving gives way
            // to the next
            let hz = 220.0 * k;
            let (above, below) = (lit(ys - 110.0), lit(ys + 110.0));
            c.g.rrect(-2.0, sy - hz, w + 4.0, hz, 0.0, Fill::v(alpha(above, 0.0), alpha(above, 0.3)));
            c.g.rrect(-2.0, sy, w + 4.0, hz, 0.0, Fill::v(alpha(below, 0.3), alpha(below, 0.0)));
            let rx = self.road_x(ys) * k;
            c.g.soft_rect(rx - 260.0 * k, sy - 60.0 * k, 520.0 * k, 120.0 * k, 60.0 * k, 110.0 * k, alpha(lit(ys), 0.55));
            // the clouds, clear of the road
            let ch = |cw: f32| cw * CLOUD_H / CLOUD_W;
            for (i, &(dy, cw, clear, art)) in PUFFS.iter().enumerate() {
                for (j, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                    let seed = (s * 8 + i * 2 + j) as u64;
                    let dy = dy + (hash01(seed) - 0.5) * 40.0;
                    let cw = cw * (0.9 + 0.2 * hash01(seed + 7));
                    let clear = clear + hash01(seed + 3) * 50.0;
                    let sway = (self.t * 0.05 + hash01(seed + 5) * 6.0).sin() * 22.0;
                    let x = self.road_x(ys + dy) + side * (clear + cw * 0.5) + sway;
                    let shape = (art + s as u8 + j as u8) % CLOUDS;
                    let depth = 0.88 + 0.12 * i as f32 / (PUFFS.len() - 1) as f32;
                    c.art.draw(&mut c.g, Art::Cloud(shape, false), x * k, sy + dy * k, ch(cw) * k, alpha(dim(lit(ys + dy), Color::new(depth, depth, depth, 1.0)), 0.92));
                }
            }
            // the bank over the road, lit from below by the open venue against the dark of the
            // next; it parts to both sides as that venue opens
            let shut = self.bank(s);
            if shut > 0.0 {
                let glow = lighten(light(s), 0.25);
                c.g.glow(rx, sy + 40.0 * k, 820.0 * k, alpha(glow, 0.09 * shut));
                for (i, &(dx, dy, cw, art)) in BANK.iter().enumerate() {
                    let away = if dx == 0.0 { 0.0 } else { dx.signum() * (1.0 - shut) * 700.0 };
                    let fade = if dx == 0.0 { shut * shut } else { shut };
                    let sway = (self.t * 0.07 + i as f32 * 1.7).sin() * 16.0;
                    let x = self.road_x(ys + dy) + dx + away + sway;
                    c.art.draw(&mut c.g, Art::Cloud((art + s as u8) % CLOUDS, false), x * k, sy + dy * k, ch(cw) * k, alpha(lighten(light(s), 0.2), fade));
                }
            }
        }
    }

    /// The weather of the venues in view, passing out of focus in front of the map (see
    /// [`air::near`]).
    fn near_air(&self, c: &mut Ctx, k: f32, off: f32) {
        if c.fx.still() {
            return;
        }
        for n in 0..N {
            let top = region_top(n) * k - off;
            if !air::near_in_view(c, top, k) {
                continue;
            }
            let lit = |y: f32, col: Color| {
                let (tint, drain) = self.shade(region_top(n) + y);
                alpha(dim(col, tint), col.a * (1.0 - drain))
            };
            air::near(c, n, top, k, self.t, &lit);
        }
    }

    /// Out-of-focus clouds in front of the map at the sides of the view, by every seam: they
    /// are nearer than the map, so they pass faster as it scrolls.
    fn near_clouds(&self, c: &mut Ctx, k: f32, off: f32) {
        let (w, h) = (c.g.w, c.g.h);
        for s in 0..N - 1 {
            let sy = seam_y(s) * k - off;
            let py = h * 0.5 + (sy - h * 0.5) * NEAR;
            if py < -500.0 || py > h + 500.0 {
                continue;
            }
            let sky = dim(mix(light(s), light(s + 1), 0.5), self.shade(seam_y(s)).0);
            for (j, side) in [-1.0f32, 1.0].into_iter().enumerate() {
                let seed = (s * 2 + j) as u64 + 900;
                let cw = (900.0 + 200.0 * hash01(seed)) * k;
                let sway = (self.t * 0.04 + hash01(seed + 1) * 6.0).sin() * 30.0 * k;
                let x = if side < 0.0 { -cw * 0.16 } else { w + cw * 0.16 } + sway;
                let y = py + (hash01(seed + 2) - 0.5) * 220.0 * k;
                c.art.draw(&mut c.g, Art::Cloud(((s + j) % CLOUDS as usize) as u8, true), x, y, cw * CLOUD_H / CLOUD_W, alpha(sky, 0.5));
            }
        }
    }

    /// The chests and purses hidden in the scenery of the open venues: small, tucked beside
    /// something, given away only by a faint glint once in a long while; a click collects them.
    fn secrets(&mut self, c: &mut Ctx, k: f32, off: f32) {
        let h = c.g.h;
        let open_venue = c.save.journey.venue();
        let mut took = None;
        for i in 0..data::SECRET_COUNT {
            let (v, (x, y), kind) = data::secret(i);
            if v > open_venue {
                continue;
            }
            let my = region_top(v as usize) + y;
            let (sx, sy) = (x * k, my * k - off);
            if sy < -80.0 || sy > h + 80.0 {
                continue;
            }
            let (tint, drain) = self.shade(my);
            let lit = |col: Color| alpha(dim(col, tint), col.a * (1.0 - drain));
            let chest = kind == data::SecretKind::Chest;
            let s = if chest { 25.0 } else { 17.0 } * k.max(0.7);
            let found = c.save.journey.secrets.contains(&(i as u16));
            let anim = self.found.iter().find(|f| f.0 == i).map(|f| ((self.t - f.1) / 0.5).clamp(0.0, 1.0));
            if found && !chest && anim.is_none_or(|a| a >= 1.0) {
                continue;
            }
            let id = hid(&("journey-secret", i));
            // the target stays a fingertip wide however small the thing is drawn
            let (hw, hh) = ((s * 0.9).max(20.0), (s * 0.8).max(18.0));
            let hit = Rect::new(sx - hw, sy - s * 0.4 - hh, hw * 2.0, hh * 2.0);
            let resp = c.ui.interact(id, hit, !found);
            crate::a11y::name(tr("a11y_secret"));
            let hover = resp.hover_t;
            // a soft shadow on the ground
            c.g.soft_rect(sx - s * 0.6, sy - s * 0.12, s * 1.2, s * 0.28, s * 0.14, 6.0 * k, lit(hexa(0x000000, 0.35)));
            if chest {
                let open = if found { anim.unwrap_or(1.0) } else { 0.0 };
                draw_chest(c, sx, sy, s, open, hover, &lit);
            } else {
                let lift = anim.unwrap_or(0.0);
                c.g.push_alpha(1.0 - lift);
                draw_purse(c, sx, sy - lift * s * 1.2, s, hover, &lit);
                c.g.pop();
            }
            if !found {
                // a brief glint once in a long while, out of step with the others
                let period = 13.0 + 9.0 * hash01(i as u64 * 31 + 7);
                let ph = (self.t + hash01(i as u64 * 31 + 3) * period).rem_euclid(period);
                let tw = ((1.0 - (ph / 0.5 - 0.5).abs() * 2.0).max(0.0) * 0.7).max(hover * 0.8);
                if tw > 0.0 {
                    let (gx, gy) = (sx + s * 0.32, sy - s * if chest { 0.78 } else { 0.7 });
                    let col = hexa(0xfff2c4, tw * (1.0 - drain));
                    c.g.glow(gx, gy, s * 1.1, hexa(0xffe7a0, 0.3 * tw * (1.0 - drain)));
                    let len = s * (0.35 + 0.25 * tw);
                    c.g.rrect_rot(gx, gy, len, 2.0, 1.0, self.t * 0.8, col);
                    c.g.rrect_rot(gx, gy, len, 2.0, 1.0, self.t * 0.8 + std::f32::consts::FRAC_PI_2, col);
                }
            }
            if resp.clicked {
                took = Some((i, vec2(sx, sy - s * 0.5)));
            }
        }
        if let Some((i, at)) = took {
            let list = c.save.find_secret(i);
            if !list.is_empty() {
                self.found.push((i, self.t));
                let chest = data::secret(i).2 == data::SecretKind::Chest;
                c.fx.sparks(at.x, at.y, if chest { 28 } else { 14 }, BRASS_HI, 0.9);
                claim_feedback(c, if chest { tr("secret_chest") } else { tr("secret_purse") }, at, list);
            }
        }
    }

    /// The route walked so far, gilded dots along the path up to the portrait, then the road
    /// ahead in faint ones, up to the bank of cloud at the edge of the open venues. Light runs
    /// up the walked dots, and a spark rides it into the stop where the player stands: returns
    /// how brightly it has just landed there.
    fn trail(&self, c: &mut Ctx, k: f32, off: f32, marker: f32) -> f32 {
        let h = c.g.h;
        let t = self.t;
        let still = c.fx.still();
        let r = (4.2 * k).clamp(2.6, 5.0);
        for (i, &(x, y, u)) in self.dots.iter().enumerate() {
            let (sx, sy) = (x * k, y * k - off);
            if sy < -10.0 || sy > h + 10.0 {
                continue;
            }
            if u > marker {
                let fade = 1.0 - smooth((self.frontier + 260.0 - y) / 180.0);
                if fade > 0.01 {
                    let call = if still { 0.0 } else { route::beckon(u - marker, t) };
                    if call > 0.02 {
                        c.g.glow(sx, sy, r * 4.0, hexa(0xffe7a0, 0.3 * call * fade));
                    }
                    let rr = r * (0.7 + 0.25 * call);
                    c.g.circle(sx, sy + 1.0, rr + 1.2, hexa(0x1a120a, 0.3 * fade));
                    c.g.circle(sx, sy, rr, hexa(0xfff4dc, (0.55 + 0.4 * call) * fade));
                }
                continue;
            }
            let shimmer = 0.75 + 0.25 * (t * 3.0 - i as f32 * 0.35).sin();
            let lit = if still { 0.0 } else { route::wave(u, t) };
            let rr = r * (1.0 + 0.45 * lit);
            if lit > 0.03 {
                c.g.glow(sx, sy, r * 5.5, hexa(0xffe7a0, 0.5 * lit));
            }
            c.g.circle(sx, sy + 1.0, rr + 1.6, hexa(0x1a120a, 0.55));
            c.g.circle(sx, sy, rr, Fill::v(alpha(hex(0xfff0c0), shimmer.max(lit)), alpha(mix(BRASS, hex(0xfff0c0), lit), shimmer.max(lit))));
        }
        if still || self.walk.is_some() || marker > N as f32 {
            return 0.0;
        }
        // the spark: along the last dots before the stop, then into it
        let end = self.dots.partition_point(|d| d.2 <= marker);
        let run = &self.dots[end.saturating_sub(44)..end];
        let stop = route_point(marker);
        let sy = stop.1 * k - off;
        if run.len() < 2 || sy < -260.0 || sy > h + 400.0 {
            return 0.0;
        }
        let at = |q: f32| {
            let f = q.clamp(0.0, 1.0) * run.len() as f32;
            let i = (f as usize).min(run.len() - 1);
            let (a, b) = (run[i], run.get(i + 1).map_or(stop, |d| (d.0, d.1)));
            let m = f - i as f32;
            (lerp(a.0, b.0, m) * k, lerp(a.1, b.1, m) * k - off)
        };
        route::comet(c, t, &at)
    }

    /// The forty opponents along the path. Returns a stage that was clicked.
    fn stops(&self, c: &mut Ctx, k: f32, off: f32, marker: f32, flare: f32) -> Option<usize> {
        let h = c.g.h;
        let t = self.t;
        let still = c.fx.still();
        let next = c.save.journey.next_stage();
        let done = c.save.journey.finished();
        let mut open = None;
        for (i, st) in JOURNEY.iter().enumerate() {
            let (x, y) = route_point(route(i));
            let (sx, sy) = (x * k, y * k - off);
            if sy < -120.0 || sy > h + 120.0 {
                continue;
            }
            // the stops of closed venues are only glimpsed in the dark
            c.g.push_alpha(1.0 - 0.7 * self.dark(y));
            let boss = i % STAGES_PER_VENUE == STAGES_PER_VENUE - 1;
            let cleared = c.save.journey.cleared[i];
            let unlocked = i <= next || done;
            let current = i == next && !done && marker >= route(i) - 0.001;
            // sized for a 16:9 window, growing with the map on wider ones
            let base = if boss { 36.0 } else { 30.0 } * (k * REGION_W / 1600.0).clamp(0.85, 1.35);
            let id = hid(&("journey-stop", i));
            let hover = c.ui.smooth(id ^ 1, 0.0, 10.0);
            let r = base + if current { 6.0 + 2.0 * (self.t * 2.6).sin() + 3.0 * flare } else { 0.0 } + hover * 4.0;
            // the name plate sits under the medallion (and its stars), the Play chip under that
            let plate = sy + r + 16.0 + if cleared { 14.0 } else { 0.0 };
            let bottom = if current { plate + 58.0 } else { plate + 12.0 };
            let resp = c.ui.interact(id, Rect::new(sx - r.max(56.0), sy - r, r.max(56.0) * 2.0, bottom - (sy - r)), true);
            c.ui.smooth(id ^ 1, resp.hover_t, 10.0);
            if crate::a11y::on() {
                let state = if cleared { trf("a11y_stars", &[&c.save.journey.stars[i]]) } else if unlocked { tr("play").to_string() } else { tr("locked").to_string() };
                crate::a11y::name(&format!("{}. {}, {state}", i + 1, data::stage_name(i)));
            }
            let perfect = cleared && c.save.journey.stars[i] >= 3;
            // light and shadow on the landing; the medallion lifts a little under the pointer
            c.g.soft_rect(sx - r * 1.1, sy + r * 0.55, r * 2.2, r * 0.7, r * 0.35, 10.0, hexa(0x000000, 0.45));
            let sy = sy - hover * 4.0;
            if current {
                route::beacon(c, sx, sy, r, t, flare, still);
            } else if perfect && !still {
                route::halo(c, sx, sy, r, t, i as u64);
            }
            if unlocked && hover > 0.01 {
                c.g.glow(sx, sy, r * 3.4, hexa(0xffe7a0, 0.16 * hover));
            }
            // the medallion
            let ring = if cleared || current { BRASS_HI } else if unlocked { BRASS } else { hex(0x6a5e50) };
            c.g.circle(sx, sy, r + 4.0, Fill::v(lighten(ring, 0.1), darken(ring, 0.35)));
            c.g.circle(sx, sy, r, Fill::v(hex(0x2a221b), hex(0x14100c)));
            if unlocked {
                let look = Look { avatar: data::stage_portrait(i), frame: st.frame, card_back: 0, level: 0 };
                widgets::avatar(c, sx, sy, r * 2.0 - 4.0, &look, false);
            } else {
                c.g.text(&(i % STAGES_PER_VENUE + 1).to_string(), sx, sy - 2.0, TextOpts::label(r * 0.7).color(alpha(TEXT_DIM, 0.6)));
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), sx, sy + r * 0.5, r * 0.45, alpha(TEXT_DIM, 0.7));
            }
            if !still {
                if current {
                    route::orbit(c, sx, sy, r, t);
                } else if perfect {
                    route::sweep(c, sx, sy, r, t, i as u64);
                }
            }
            if boss {
                // the crown of the venue's champion floats over the medallion
                let float = if still || !unlocked { 0.0 } else { (t * 1.7 + i as f32).sin() * 2.6 };
                let cy = sy - r - 11.0 + float;
                if unlocked {
                    c.g.glow(sx, cy, 30.0, hexa(0xffe7a0, 0.2 + 0.08 * (t * 2.2 + i as f32).sin()));
                }
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Crown), sx, cy, 26.0, if unlocked { BRASS_HI } else { hex(0x6a5e50) });
                if unlocked && !still {
                    route::twinkle(c, sx + 9.0, cy - 7.0, 8.0, t, 900 + i as u64, (3.5, 7.0));
                }
            }
            // stars won, then the name on a small plate
            let ly = plate;
            if cleared {
                let stars = c.save.journey.stars[i];
                for s in 0..3 {
                    let dx = (s as f32 - 1.0) * 20.0;
                    let star_y = sy + r + 4.0 - if s == 1 { 3.0 } else { 0.0 };
                    widgets::star(c, sx + dx, star_y, 20.0, (s as u8) < stars);
                    if (s as u8) < stars && !still {
                        route::twinkle(c, sx + dx + 3.0, star_y - 4.0, 8.0, t, (i * 3 + s) as u64, (5.0, 12.0));
                    }
                }
            }
            if unlocked {
                let fs = 15.0;
                let name = data::stage_name(i);
                let tw = c.g.measure(name, fs, Style::Bold) + 20.0;
                c.g.rrect(sx - tw * 0.5, ly - 12.0, tw, 24.0, 12.0, hexa(0x0c0907, 0.72));
                c.g.stroke(sx - tw * 0.5, ly - 12.0, tw, 24.0, 12.0, 1.0, alpha(BRASS, 0.35 + resp.hover_t * 0.4));
                c.g.text(name, sx, ly, TextOpts::body(fs, if current { BRASS_HI } else { TEXT }).style(Style::Bold).center());
            }
            if current {
                // the Play chip breathes, and a gleam crosses it
                let grow = if still { 0.0 } else { 2.0 + 2.0 * (t * 2.6).sin() + 3.0 * flare };
                let br = Rect::new(sx - 56.0 - grow, ly + 18.0 - grow * 0.4, 112.0 + grow * 2.0, 40.0 + grow * 0.8);
                c.g.glow(sx, br.y + br.h * 0.5, 80.0, hexa(0x7fe0a8, 0.14 + 0.1 * flare));
                widgets::draw_button_body(&mut c.g, br, widgets::BtnStyle::Felt, resp.press_t, resp.hover_t);
                if !still {
                    route::chip(c, br, t);
                }
                c.g.text(tr("play"), sx, br.y + br.h * 0.5, TextOpts::caps(15.0, TEXT));
            }
            if resp.clicked {
                if unlocked {
                    c.ui.sound(crate::ui::UiSound::Tap);
                    open = Some(i);
                } else {
                    c.ui.sound(crate::ui::UiSound::Back);
                    let v = (i / STAGES_PER_VENUE) as u8;
                    let msg = if v > c.save.journey.venue() { trf("venue_locked", &[&data::venue_name(v.saturating_sub(1))]) } else { trf("next_opponent", &[&data::stage_name(next)]) };
                    c.toast(&msg, crate::ui::ToastKind::Info);
                }
            }
            c.g.pop();
        }
        open
    }

    /// Who waits on the map besides the forty, and where (map units): the day's visitor
    /// beside the player's stop (or below the summit's crest once the road is done), and the
    /// secret masters whose moment has come, each in their own venue.
    fn guests(&self, c: &Ctx, k: f32, here: f32) -> Vec<(Guest, f32, f32)> {
        let mut out = vec![];
        if let Some(v) = c.save.visitor(c.now) {
            let scale = (k * REGION_W / 1600.0).clamp(0.85, 1.35);
            let (x, y) = if here > N as f32 {
                (REGION_W * 0.5 - 330.0 * scale / k, crest_y() + 40.0 / k)
            } else {
                let (x, y) = route_point(here);
                // beside the stop, on the side with more room
                let side = if x > REGION_W * 0.5 { -1.0 } else { 1.0 };
                (x + side * 196.0 * scale / k, y - 30.0 / k)
            };
            out.push((Guest::Visitor(v), x, y));
        }
        let now = crate::clock::now();
        for h in Hidden::ALL {
            if h.present(&c.save.journey, &now) {
                let (x, y) = hidden_spot(h);
                out.push((Guest::Hidden(h), x, y));
            }
        }
        out
    }

    /// Draws the guests on the map; returns one that was clicked.
    fn meet(&self, c: &mut Ctx, k: f32, off: f32, guests: &[(Guest, f32, f32)]) -> Option<Guest> {
        let h = c.g.h;
        let t = self.t;
        let still = c.fx.still();
        let scale = (k * REGION_W / 1600.0).clamp(0.85, 1.35);
        let mut met = None;
        for &(g, x, y) in guests {
            let (sx, sy) = (x * k, y * k - off);
            if sy < -160.0 || sy > h + 160.0 {
                continue;
            }
            let tag = match g {
                Guest::Visitor(_) => 0,
                Guest::Hidden(m) => 1 + m.index(),
            };
            let id = hid(&("journey-guest", tag));
            let r = 27.0 * scale;
            let resp = c.ui.interact(id, Rect::new(sx - r.max(52.0), sy - r - 10.0, r.max(52.0) * 2.0, r * 2.0 + 56.0), true);
            let hover = resp.hover_t;
            let sy = sy - hover * 4.0;
            let breathe = if still { 0.0 } else { (t * 2.1 + tag as f32).sin() };
            c.g.soft_rect(sx - r * 1.1, sy + r * 0.6, r * 2.2, r * 0.6, r * 0.3, 10.0, hexa(0x000000, 0.42));
            match g {
                Guest::Visitor(v) => {
                    let open = c.save.visitor_open(c.now);
                    let jade = hex(0x6fcf9f);
                    c.g.glow(sx, sy, r * (3.0 + 0.3 * breathe), hexa(0x7fe0b0, if open { 0.2 } else { 0.08 }) );
                    c.g.circle(sx, sy, r + 4.0, Fill::v(lighten(jade, 0.15), darken(jade, 0.45)));
                    c.g.circle(sx, sy, r, hex(0x14100c));
                    let i = v.stage.min(JOURNEY.len() - 1);
                    let look = Look { avatar: data::stage_portrait(i), frame: JOURNEY[i].frame, card_back: 0, level: 0 };
                    widgets::avatar(c, sx, sy, r * 2.0 - 4.0, &look, false);
                    // a badge: the calendar while the challenge is open, a check once met
                    let bob = if open && !still { (t * 3.0).sin().abs() * -3.0 } else { 0.0 };
                    let (bx, by) = (sx + r * 0.78, sy - r * 0.78 + bob);
                    c.g.circle(bx, by + 1.0, 14.0, hexa(0x000000, 0.4));
                    c.g.circle(bx, by, 13.0, Fill::v(lighten(jade, 0.2), darken(jade, 0.3)));
                    c.art.draw_fit(&mut c.g, Art::Icon(if open { Icon::Calendar } else { Icon::Check }), bx, by, 15.0, hex(0x0e1a12));
                    let name = data::stage_name(i);
                    self.plate(c, sx, sy + r + 18.0, name, TEXT, hover);
                    let cap = up(tr("res_visit"));
                    let o = TextOpts::caps(11.0, jade).track(0.1);
                    let cw = c.g.measure_o(&cap, &o) + 18.0;
                    c.g.rrect(sx - cw * 0.5, sy + r + 36.0, cw, 18.0, 9.0, hexa(0x0c0907, 0.7));
                    c.g.text(&cap, sx, sy + r + 45.0, o);
                }
                Guest::Hidden(m) => {
                    let known = c.save.journey.hidden_met.contains(&(m.index() as u8));
                    // the ghost comes and goes like a candle's light; the others stand firm
                    let (aura, ring, fade) = match m {
                        Hidden::Ghost => {
                            let flick = if still { 0.0 } else { ((t * 7.3).sin() * (t * 3.1 + 1.0).sin()).max(0.0).powi(3) };
                            (0xc8dcff, hex(0xd8e4f2), 0.78 + 0.12 * breathe - 0.3 * flick)
                        }
                        Hidden::Stranger => (0xffb35a, hex(0x5a6170), 1.0),
                        Hidden::Lady => (0xff8a7a, hex(0xd8b04a), 1.0),
                    };
                    c.g.glow(sx, sy, r * (3.4 + 0.3 * breathe), hexa(aura, 0.22));
                    match m {
                        Hidden::Ghost if !still => {
                            // mist rising around him
                            for j in 0..5 {
                                let p = (t * 0.22 + j as f32 * 0.2).fract();
                                let dx = ((j as f32 * 2.4 + t * 0.6).sin()) * r * 1.1;
                                c.g.glow(sx + dx, sy + r * 0.8 - p * r * 2.6, r * (0.7 + p), hexa(0xdce8ff, 0.16 * (1.0 - p) * p * 4.0));
                            }
                        }
                        Hidden::Stranger => {
                            // a lantern on the quay beside him
                            let (lx, ly) = (sx - r * 1.45, sy + r * 0.1);
                            let fl = if still { 0.0 } else { (t * 9.0).sin() * 0.04 + (t * 13.0).sin() * 0.03 };
                            c.g.glow(lx, ly, r * 1.6, hexa(0xffc070, 0.32 + fl));
                            c.g.rrect(lx - 1.5, ly - r * 0.62, 3.0, r * 0.3, 1.0, hex(0x2a2a2a));
                            c.g.rrect(lx - 6.0, ly - r * 0.34, 12.0, 16.0, 3.0, Fill::v(hex(0xfff0c0), hex(0xffa040)));
                            c.g.stroke(lx - 6.0, ly - r * 0.34, 12.0, 16.0, 3.0, 1.5, hex(0x2a2a2a));
                        }
                        Hidden::Lady if !still => {
                            // rose petals turning slowly around her
                            for j in 0..6 {
                                let a = t * 0.5 + j as f32 * std::f32::consts::TAU / 6.0;
                                let (px, py) = (sx + a.cos() * r * 1.5, sy + a.sin() * r * 0.9 - r * 0.2);
                                c.g.rrect_rot(px, py, 7.0, 4.5, 2.2, a * 1.7, hexa(0xd8344a, 0.85));
                            }
                        }
                        _ => {}
                    }
                    c.g.push_alpha(fade.clamp(0.3, 1.0));
                    c.g.circle(sx, sy, r + 4.0, Fill::v(lighten(ring, 0.15), darken(ring, 0.4)));
                    c.g.circle(sx, sy, r, hex(0x14100c));
                    let look = Look { avatar: m.portrait(), frame: m.frame(), card_back: 0, level: 0 };
                    widgets::avatar(c, sx, sy, r * 2.0 - 4.0, &look, false);
                    c.g.pop();
                    let name = if known { m.name() } else { tr("hidden_unknown") };
                    self.plate(c, sx, sy + r + 18.0, name, if known { BRASS_HI } else { TEXT_DIM }, hover);
                    // what is in the air, in a bubble above them
                    let lift = if still { 0.0 } else { (t * 1.4 + tag as f32).sin() * 2.5 };
                    let line = m.teaser();
                    let o = TextOpts::body(15.0, TEXT).style(Style::Italic).center();
                    let o = o.size(c.g.fit_o(line, &o, 340.0));
                    let bw = c.g.measure_o(line, &o) + 28.0;
                    let (bx, by) = (sx, sy - r - 34.0 + lift);
                    c.g.soft_rect(bx - bw * 0.5, by - 15.0 + 3.0, bw, 30.0, 15.0, 8.0, hexa(0x000000, 0.35));
                    c.g.rrect(bx - bw * 0.5, by - 15.0, bw, 30.0, 15.0, hexa(0x0c0907, 0.82));
                    c.g.stroke(bx - bw * 0.5, by - 15.0, bw, 30.0, 15.0, 1.0, alpha(hex(aura), 0.5 + hover * 0.4));
                    c.g.quad([(bx - 7.0, by + 14.0), (bx + 7.0, by + 14.0), (bx, by + 23.0), (bx, by + 23.0)], [hexa(0x0c0907, 0.82); 4]);
                    c.g.text(line, bx, by, o);
                }
            }
            if resp.clicked {
                c.ui.sound(crate::ui::UiSound::Tap);
                met = Some(g);
            }
        }
        met
    }

    /// A name on a small plate, centred at (x, y).
    fn plate(&self, c: &mut Ctx, x: f32, y: f32, name: &str, ink: Color, hover: f32) {
        let fs = 15.0;
        let tw = c.g.measure(name, fs, Style::Bold) + 20.0;
        c.g.rrect(x - tw * 0.5, y - 12.0, tw, 24.0, 12.0, hexa(0x0c0907, 0.72));
        c.g.stroke(x - tw * 0.5, y - 12.0, tw, 24.0, 12.0, 1.0, alpha(BRASS, 0.35 + hover * 0.4));
        c.g.text(name, x, y, TextOpts::body(fs, ink).style(Style::Bold).center());
    }

    /// Pills at the foot of the view for whoever waits on the map with something to offer
    /// (the visitor while their challenge is open, the secret masters while they are here):
    /// a click glides to them and opens their card.
    fn pills(&self, c: &mut Ctx, guests: &[(Guest, f32, f32)]) -> Option<Guest> {
        let h = c.g.h;
        let open = c.save.visitor_open(c.now);
        let list: Vec<Guest> = guests.iter().map(|g| g.0).filter(|g| !matches!(g, Guest::Visitor(_)) || open).collect();
        let small = if c.g.compact() { 15.0 } else { 13.0 };
        // stacked up from the foot of the screen, closer together where four would run into
        // the venue's card (a phone's short screen)
        let ph = 58.0;
        let room = h - 26.0 - (TOP + 18.0 + CARD_H + 12.0);
        let step = if list.len() > 1 { ((room - ph) / (list.len() - 1) as f32).clamp(ph + 4.0, ph + 12.0) } else { ph + 12.0 };
        let mut called = None;
        for (n, &g) in list.iter().enumerate() {
            let (look, top, below, ink) = match g {
                Guest::Visitor(v) => {
                    let i = v.stage.min(JOURNEY.len() - 1);
                    let look = Look { avatar: data::stage_portrait(i), frame: JOURNEY[i].frame, card_back: 0, level: 0 };
                    (look, trf("visit_pill", &[&data::stage_name(i)]), v.task.text(), hex(0x8fe6bb))
                }
                Guest::Hidden(m) => {
                    let look = Look { avatar: m.portrait(), frame: m.frame(), card_back: 0, level: 0 };
                    (look, m.teaser().to_string(), data::venue_name(m.venue()), BRASS_HI)
                }
            };
            let to = TextOpts::body(16.0, ink).style(Style::Bold).left();
            let bo = TextOpts::body(small, TEXT_DIM).style(Style::Regular).left();
            let to = to.size(c.g.fit_o(&top, &to, 380.0));
            let bo = bo.size(c.g.fit_o(&below, &bo, 380.0));
            let pw = c.g.measure_o(&top, &to).max(c.g.measure_o(&below, &bo)) + 106.0;
            let r = Rect::new(22.0, h - 26.0 - ph - n as f32 * step, pw, ph);
            let id = hid(&("journey-pill", n));
            let resp = widgets::pressable_begin(c, id, r, true);
            c.g.soft_rect(r.x, r.y + 4.0, r.w, r.h, ph * 0.5, 12.0, hexa(0x000000, 0.45));
            c.g.rrect(r.x, r.y, r.w, r.h, ph * 0.5, hexa(0x0c0907, 0.86));
            c.g.stroke(r.x, r.y, r.w, r.h, ph * 0.5, 1.0, alpha(ink, 0.45 + 0.4 * resp.hover_t));
            widgets::avatar(c, r.x + ph * 0.5, r.y + ph * 0.5, ph - 12.0, &look, false);
            c.g.text(&top, r.x + ph + 10.0, r.y + 20.0, to);
            c.g.text(&below, r.x + ph + 10.0, r.y + 40.0, bo);
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::ArrowRight), r.x + r.w - 20.0, r.y + ph * 0.5, 14.0, alpha(TEXT_DIM, 0.8));
            widgets::pressable_end(c);
            if resp.clicked {
                called = Some(g);
            }
        }
        called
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
        if !c.fx.still() {
            if let Some((from, _, _)) = self.walk {
                // gold dust along the stretch just walked
                let back = (marker - from).clamp(0.0, 0.22);
                route::dust(c, self.t, &|f| {
                    let (x, y) = route_point(marker - back * f);
                    (x * k, y * k - off)
                });
            } else {
                route::footing(c, sx, sy, self.t);
            }
        }
        // the shadow tightens as the pin rises
        let near = 1.0 - (bob.abs() / 10.0).min(0.4);
        c.g.soft_rect(sx - 26.0 * near, sy - 8.0 * near, 52.0 * near, 16.0 * near, 8.0 * near, 8.0, hexa(0x000000, 0.25 + 0.15 * near));
        c.g.glow(sx, py, size * 1.5, hexa(0xffe7a0, 0.16 + 0.05 * (self.t * 1.8).sin()));
        let pin = hex(0x2a221b);
        c.g.quad([(sx - 13.0, py + size * 0.42), (sx + 13.0, py + size * 0.42), (sx, py + size * 0.5 + 22.0), (sx, py + size * 0.5 + 22.0)], [BRASS_HI, BRASS_HI, BRASS, BRASS]);
        c.g.circle(sx, py, size * 0.5 + 6.0, Fill::v(BRASS_HI, darken(BRASS, 0.3)));
        c.g.circle(sx, py, size * 0.5 + 2.0, pin);
        let look = c.save.look();
        widgets::avatar(c, sx, py, size, &look, false);
    }

    /// The venue a little below the middle of the view (the summit's above its region).
    fn venue_in_view(c: &Ctx, k: f32, off: f32) -> usize {
        let mid = (off + c.g.h * 0.55) / k;
        if mid < region_top(N - 1) {
            return N - 1;
        }
        (0..N).rev().find(|&n| mid < region_top(n) + REGION_H - OVERLAP * 0.5).unwrap_or(N - 1).min(N - 1)
    }

    /// The venue whose sound the map plays: the one in view once it has stayed there a
    /// moment; the venues not yet open are silent.
    pub fn ambience(&self) -> Option<escova_sound::Ambience> {
        escova_sound::Ambience::of_venue(self.heard? as u8)
    }

    /// The venue in view, pinned under the bar: its name, the secrets found in it, its stars
    /// and the three star rewards (the stars each one asks, over the coins it pays), and its
    /// story.
    fn venue_card(&self, c: &mut Ctx) {
        let v = self.view.0 as u8;
        let r = Rect::new(22.0, TOP + 18.0, CARD_W, CARD_H);
        widgets::panel(&mut c.g, r);
        let cur = c.save.journey.venue();
        let locked = v > cur;
        // (a phone's small screen: the caption a little larger, to stay readable)
        let cap = if c.g.compact() { 14.0 } else { 12.0 };
        c.g.text(&up(&trf("venue_n", &[&(v + 1), &VENUE_COUNT])), r.x + 24.0, r.y + 28.0, TextOpts::caps(cap, BRASS).track(0.16).left());
        let name = data::venue_name(v);
        let fs = c.g.fit(&name, 27.0, Style::Display, r.w - 110.0);
        c.g.text(&name, r.x + 24.0, r.y + 60.0, TextOpts::title(fs).left());
        // the secrets of this venue found so far, named (a hint that there are some), and
        // the venue's place and year in the room left beside them
        let mut place_w = r.w - 48.0;
        if !locked {
            let n = (0..data::SECRETS_PER_VENUE).filter(|&j| c.save.journey.secrets.contains(&((v as usize * data::SECRETS_PER_VENUE + j) as u16))).count();
            let all = n == data::SECRETS_PER_VENUE;
            let label = trf("journey_secrets", &[&n, &data::SECRETS_PER_VENUE]);
            let o = TextOpts::body(15.0, if all { BRASS_HI } else { TEXT_DIM }).style(Style::Bold).right();
            let o = o.size(c.g.fit_o(&label, &o, r.w * 0.42));
            let tw = c.g.measure_o(&label, &o);
            let tx = r.x + r.w - 24.0;
            let ident = |col: Color| col;
            draw_chest(c, tx - tw - 16.0, r.y + 98.0, 20.0, if all { 1.0 } else { 0.0 }, 0.0, &ident);
            c.g.text(&label, tx, r.y + 90.0, o);
            place_w -= tw + 40.0;
        }
        let place = c.g.ellipsize(data::venue_place(v), 16.0, Style::Italic, place_w);
        c.g.text(&place, r.x + 24.0, r.y + 90.0, TextOpts::body(16.0, TEXT_DIM).style(Style::Italic).left());
        // the story of this stop of the game's history, once the player has reached it
        let book = Btn::new("").icon(if locked { Icon::Lock } else { Icon::Book }).size(20.0).enabled(!locked);
        if widgets::button(c, ("journey-story", v), Rect::new(r.x + r.w - 76.0, r.y + 20.0, 56.0, 56.0), book) && !locked {
            c.push(Overlay::info(&name, &format!("# {}\n\n{}", data::venue_place(v), data::venue_lore(v))));
        }
        // the band at the foot: the stars each reward asks on top, the coins it pays below
        let sep = r.y + 112.0;
        let (goal_y, pay_y) = (sep + 28.0, sep + 62.0);
        widgets::separator(&mut c.g, r.x + 20.0, sep, r.w - 40.0);
        if locked {
            let my = (goal_y + pay_y) * 0.5;
            let msg = trf("venue_locked", &[&data::venue_name(v.saturating_sub(1))]);
            let (fs, lines) = c.g.fit_lines(&msg, 16.0, Style::Regular, r.w - 80.0, 2);
            c.art.draw_fit(&mut c.g, Art::Icon(Icon::Lock), r.x + 34.0, my, 18.0, TEXT_DIM);
            let step = crate::gfx::text::scaled(&c.g, fs) * 1.3;
            let y0 = my - step * (lines.len() as f32 - 1.0) * 0.5;
            for (i, l) in lines.iter().enumerate() {
                c.g.text(l, r.x + 54.0, y0 + i as f32 * step, TextOpts::body(fs, TEXT_DIM).style(Style::Regular).left());
            }
            return;
        }
        // stars won here
        let have = c.save.journey.venue_stars(v);
        let my = (goal_y + pay_y) * 0.5;
        widgets::star(c, r.x + 36.0, my, 26.0, true);
        let o = TextOpts::label(20.0).left();
        let o = o.size(c.g.fit_o(&format!("{have}/{}", STAGES_PER_VENUE * 3), &o, 72.0));
        c.g.text(&format!("{have}/{}", STAGES_PER_VENUE * 3), r.x + 54.0, my, o);
        // the three rewards: a chip with the stars asked, the coins under it (a button to
        // take them once the stars are there, a check once taken)
        let mut claim = None;
        for (m, &need) in STAR_MILESTONES.iter().enumerate() {
            let mx = r.x + 168.0 + m as f32 * 76.0;
            let key = v as u16 * 3 + m as u16;
            let claimed = c.save.journey.milestones.contains(&key);
            let ready = c.save.milestone_ready(v, m);
            let reached = claimed || ready;
            let reward = widgets::fmt_num(data::venue_star_reward(v, m));
            // the chip: a star and the count it asks
            let num = need.to_string();
            let no = TextOpts::label(15.0).color(if reached { TEXT } else { TEXT_DIM }).left();
            let no = no.size(c.g.fit_o(&num, &no, 32.0));
            let (iw, nw) = (15.0, c.g.measure_o(&num, &no));
            let cw = (iw + 4.0 + nw + 20.0).max(56.0);
            let ch = 30.0;
            c.g.rrect(mx - cw * 0.5, goal_y - ch * 0.5, cw, ch, ch * 0.5, hexa(0x000000, if reached { 0.4 } else { 0.3 }));
            c.g.stroke(mx - cw * 0.5, goal_y - ch * 0.5, cw, ch, ch * 0.5, 1.0, if ready { BRASS_HI } else { alpha(BRASS, if claimed { 0.8 } else { 0.35 }) });
            let x0 = mx - (iw + 4.0 + nw) * 0.5;
            widgets::star(c, x0 + iw * 0.5, goal_y, iw, reached);
            c.g.text(&num, x0 + iw + 4.0, goal_y, no);
            // the coins it pays
            if ready {
                let br = Rect::new(mx - 36.0, pay_y - 18.0, 72.0, 36.0);
                if widgets::button(c, ("ms", key), br, Btn::new(&reward).brass().art(Art::Coin).size(16.0).pulse(true)) {
                    claim = Some((m, vec2(mx, pay_y)));
                }
                continue;
            }
            let ro = TextOpts::body(15.0, if claimed { TEXT_FAINT } else { BRASS }).style(Style::Black).left();
            let ro = ro.size(c.g.fit_o(&reward, &ro, 50.0));
            let (sw, rw) = (16.0, c.g.measure_o(&reward, &ro));
            let x0 = mx - (sw + 4.0 + rw) * 0.5;
            if claimed {
                c.art.draw_fit(&mut c.g, Art::Icon(Icon::Check), x0 + sw * 0.5, pay_y, sw, BRASS);
            } else {
                c.art.draw_fit(&mut c.g, Art::Coin, x0 + sw * 0.5, pay_y, sw, WHITE);
            }
            c.g.text(&reward, x0 + sw + 4.0, pay_y, ro);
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
        crate::a11y::name(tr("a11y_jump"));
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

/// Whether two guests are the same one.
fn same(a: Guest, b: Guest) -> bool {
    match (a, b) {
        (Guest::Visitor(_), Guest::Visitor(_)) => true,
        (Guest::Hidden(x), Guest::Hidden(y)) => x == y,
        _ => false,
    }
}

/// A soft darkening at the sides and the foot of the view, which draws the eye to the road.
fn vignette(c: &mut Ctx) {
    let (w, h) = (c.g.w, c.g.h);
    let dark = hexa(0x06040a, 0.34);
    let clear = alpha(dark, 0.0);
    let side = 230.0;
    c.g.rrect(-2.0, -2.0, side, h + 4.0, 0.0, Fill::h(dark, clear));
    c.g.rrect(w - side + 2.0, -2.0, side, h + 4.0, 0.0, Fill::h(clear, dark));
    c.g.rrect(-2.0, h - 170.0, w + 4.0, 172.0, 0.0, Fill::v(clear, hexa(0x06040a, 0.3)));
}

/// A small iron-bound chest standing at (x, y) (its base), `open` 0..1 as the lid swings back.
fn draw_chest(c: &mut Ctx, x: f32, y: f32, s: f32, open: f32, hover: f32, lit: &dyn Fn(Color) -> Color) {
    let (w, bh) = (s, s * 0.52);
    let wood = Fill::v(lit(hex(0x9a5f2e)), lit(hex(0x5a3218)));
    let band = lit(mix(hex(0xc9a24a), hex(0xffe7a0), hover * 0.6));
    // body
    c.g.rrect(x - w * 0.5, y - bh, w, bh, s * 0.06, wood);
    if open > 0.0 {
        // the inside, then the lid standing back
        c.g.rrect(x - w * 0.46, y - bh - s * 0.02, w * 0.92, s * 0.1, s * 0.04, lit(hex(0x2a170a)));
        let lh = s * 0.3 * (1.0 - open * 0.55);
        c.g.rrect(x - w * 0.5, y - bh - lh - s * 0.04, w, lh, s * 0.08, Fill::v(lit(hex(0x6a3c1c)), lit(hex(0x4a2810))));
        c.g.rrect(x - w * 0.5, y - bh - lh - s * 0.04, w, s * 0.05, s * 0.02, band);
    } else {
        // the rounded lid with its brass edge and lock
        c.g.rrect(x - w * 0.5, y - bh - s * 0.3, w, s * 0.34, s * 0.14, Fill::v(lit(hex(0xb4733a)), lit(hex(0x7a4520))));
        c.g.rrect(x - w * 0.5, y - bh - s * 0.02, w, s * 0.06, s * 0.02, band);
        c.g.rrect(x - s * 0.08, y - bh - s * 0.06, s * 0.16, s * 0.18, s * 0.03, band);
        c.g.circle(x, y - bh + s * 0.05, s * 0.025, lit(hex(0x2a1a0a)));
    }
    // straps
    for dx in [-0.32, 0.32] {
        c.g.rrect(x + w * dx - s * 0.04, y - bh - if open > 0.0 { 0.0 } else { s * 0.28 }, s * 0.08, bh + if open > 0.0 { 0.0 } else { s * 0.28 }, s * 0.02, band);
    }
    c.g.rrect(x - w * 0.5, y - s * 0.06, w, s * 0.06, s * 0.02, alpha(band, band.a * 0.8));
}

/// A cloth purse of coins, tied at the neck, sitting at (x, y) (its base).
fn draw_purse(c: &mut Ctx, x: f32, y: f32, s: f32, hover: f32, lit: &dyn Fn(Color) -> Color) {
    let cloth = |k: f32| lit(mix(mix(hex(0xb98a52), hex(0x6e4a26), k), hex(0xe0b884), hover * 0.4));
    // two coins spilled beside it
    for (dx, dy) in [(0.5, -0.06), (0.7, -0.02)] {
        c.g.circle(x + s * dx, y + s * dy - s * 0.02, s * 0.11, lit(hex(0x8a6420)));
        c.g.circle(x + s * dx, y + s * dy - s * 0.04, s * 0.1, Fill::v(lit(hex(0xffe08a)), lit(hex(0xc9962e))));
    }
    // the sack: wide and slumped at the bottom, narrowing to the neck
    let (bw, bh) = (s * 0.86, s * 0.6);
    c.g.rrect(x - bw * 0.5, y - bh, bw, bh, bh * 0.48, Fill::v(cloth(0.0), cloth(1.0)));
    c.g.quad([(x - bw * 0.36, y - bh * 0.82), (x + bw * 0.36, y - bh * 0.82), (x + s * 0.1, y - bh - s * 0.12), (x - s * 0.1, y - bh - s * 0.12)], [cloth(0.1), cloth(0.1), cloth(0.25), cloth(0.25)]);
    // the frilled top above the tie
    for (dx, r) in [(-0.13, 0.09), (0.13, 0.09), (0.0, 0.1)] {
        c.g.circle(x + s * dx, y - bh - s * 0.2, s * r, Fill::v(cloth(0.0), cloth(0.45)));
    }
    let tie = lit(mix(hex(0xc9a24a), hex(0xffe7a0), hover * 0.6));
    c.g.rrect(x - s * 0.15, y - bh - s * 0.14, s * 0.3, s * 0.07, s * 0.03, tie);
    // a coin stitched on the front
    c.g.circle(x, y - bh * 0.45, s * 0.12, Fill::v(lit(hex(0xffe08a)), lit(hex(0xb88a2a))));
    c.g.ring(x, y - bh * 0.45, s * 0.12, 1.0, lit(hex(0x7a5a1a)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The secret masters stand in the scenery, clear of the road, its stops and the secrets.
    #[test]
    fn secret_masters_keep_off_the_road() {
        for h in Hidden::ALL {
            let v = h.venue();
            let (x, y) = hidden_spot(h);
            let y = y - region_top(v as usize);
            let road = (0..=400).map(|k| map::point(v, k as f32 / 400.0)).map(|p| (p.0 - x).hypot(p.1 - y)).fold(f32::MAX, f32::min);
            let stop = STOP_T.iter().map(|t| map::point(v, *t)).map(|p| (p.0 - x).hypot(p.1 - y)).fold(f32::MAX, f32::min);
            assert!(road > 120.0 && stop > 180.0, "{h:?}: {road} from the road, {stop} from a stop");
            for i in 0..data::SECRET_COUNT {
                let (sv, (sx, sy), _) = data::secret(i);
                assert!(sv != v || (sx - x).hypot(sy - y) > 120.0, "{h:?} stands on secret {i}");
            }
        }
    }
}
