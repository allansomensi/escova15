//! Journey map art: one illustrated region per venue, stacked from the bottom of the map to
//! the top. The map scrolls vertically and the player climbs it: a humble Naples café at
//! dawn at the foot, a royal palace under the night sky at the summit.
//!
//! Each region ([`region`]) is a vintage illustrated-map tableau seen from a high oblique
//! view: the ground in plan with gentle perspective, buildings, trees and props standing
//! upright. The path climbs through it along [`path`] (the same curve the game uses to place
//! the four stage stops, see [`point`] and [`STOP_T`]), paved in the material of its place and
//! era. The venue's building stands beside the path near the top, inside [`venue_area`].
//!
//! Regions overlap by [`OVERLAP`]: the top and bottom [`OVERLAP`] units of each region fade to
//! transparent so neighbours crossfade, over the base color the game paints behind
//! ([`GROUND`]). The path leaves every region where the (mirrored) region above takes it up,
//! running straight up there, so it continues across regions.

mod early;
mod late;

use std::cell::{Cell, RefCell};
use std::sync::OnceLock;

/// Region size (viewBox).
pub const REGION_W: f32 = 1920.0;
pub const REGION_H: f32 = 1600.0;
/// Height of the faded band at the top and at the bottom of each region; neighbours overlap
/// by this much.
pub const OVERLAP: f32 = 160.0;

/// Whether an upright object standing (its base) at height `y` of a region would reach into a
/// faded band, where it would show through the neighbouring region. Such objects are left
/// out. At the top the band is wider: what stands there rises into it. The first region is
/// the foot of the map: nothing lies below it, so its bottom band is drawn in full.
pub(crate) fn in_seam(y: f32) -> bool {
    y < OVERLAP + 90.0 || (y > REGION_H - OVERLAP && !FOOT.with(Cell::get))
}

thread_local! {
    /// Whether the region being drawn is the foot of the map.
    static FOOT: Cell<bool> = const { Cell::new(false) };
}

/// Where on the path (0 = bottom edge, 1 = top edge) the four stage stops sit.
pub const STOP_T: [f32; 4] = [0.16, 0.38, 0.58, 0.78];

/// Dominant ground color of each region, which the game paints behind it so the faded edges
/// blend: the light goes from morning at the foot to night at the summit.
pub const GROUND: [&str; 10] = [
    "#7d7a5a", // Corner Café, Naples 1880s: morning, stone and olive
    "#4f6f78", // Harbor Tavern, Genoa 1888: bright morning by the sea
    "#7a6a3a", // Vineyard Terrace, Serra Gaúcha 1898: golden afternoon
    "#6a4a52", // Carnival Hall, Rio de Janeiro 1912: sunset
    "#3e3550", // Grand Hotel, Buenos Aires 1922: dusk
    "#2a4150", // Riviera Club, Sanremo 1931: blue hour
    "#2e3544", // Mountain Lodge, Gramado 1946: snowy evening
    "#151a2c", // Night Express, São Paulo–Rio 1950: night
    "#1a1426", // Opera House, Milan 1958: night over the lit city
    "#120d0a", // Hall of Masters, Caserta: royal night, gold on black
];

/// Where the road crosses each seam of the map (map x): `SEAM[n]` is where it enters region
/// `n` at its bottom edge, `SEAM[n + 1]` where it leaves at the top and the region above
/// takes it up. The seams fall on long, nearly straight runs between two bends, so the road
/// carries on across them as one road.
pub const SEAM: [f32; 11] = [
    640.0, 1300.0, 600.0, 1250.0, 690.0, 1320.0, 620.0, 1270.0, 670.0, 1290.0, 640.0,
];

/// The line the road takes through each venue, so that no two climb alike: its two bends
/// (x, y, lean of the road there, in radians from upright) and how wide it swings out of
/// each. As laid in an even region; the odd ones are mirrored.
const BENDS: [[f32; 8]; 10] = [
    [560.0, 1240.0, 0.0, 1360.0, 800.0, 0.0, 1.0, 1.0],
    [470.0, 1300.0, -0.5, 1410.0, 860.0, 0.25, 0.85, 1.1],
    [700.0, 1180.0, 0.8, 1320.0, 760.0, 0.35, 1.1, 0.8],
    [520.0, 1290.0, 0.0, 1430.0, 840.0, -0.3, 0.9, 1.25],
    [610.0, 1200.0, 0.3, 1310.0, 790.0, 0.0, 0.62, 0.66],
    [540.0, 1270.0, -0.25, 1390.0, 830.0, 0.2, 1.05, 1.05],
    [470.0, 1190.0, -0.45, 1330.0, 770.0, 0.45, 0.9, 1.0],
    [590.0, 1260.0, 0.4, 1400.0, 850.0, 0.1, 1.2, 0.85],
    [640.0, 1230.0, -0.2, 1300.0, 780.0, 0.3, 0.62, 1.0],
    [550.0, 1250.0, 0.1, 1370.0, 810.0, 0.0, 1.0, 1.0],
];

/// The path through region `n`: three cubic segments from the bottom edge to the top edge,
/// swinging left first in even regions and right first in odd ones, upright where it meets
/// the edges. Region coordinates (y down).
pub fn path(n: u8) -> [[(f32, f32); 4]; 3] {
    let i = (n as usize).min(9);
    let even = n.is_multiple_of(2);
    let side = |x: f32| if even { x } else { REGION_W - x };
    let (b, t) = (side(SEAM[i]), side(SEAM[i + 1]));
    let [x1, y1, a1, x2, y2, a2, s1, s2] = BENDS[i];
    // the way the road heads at each bend, and how far its curve reaches from there
    let (d1, d2) = ((a1.sin(), -a1.cos()), (a2.sin(), -a2.cos()));
    let (l0, l1, l2, l3) = (
        (REGION_H - y1) * 0.5,
        (y1 - y2) * 0.5 * s1,
        (y1 - y2) * 0.55 * s2,
        y2 * 0.35 * s2,
    );
    let p = [
        [
            (b, REGION_H),
            (b, REGION_H - (REGION_H - y1) * 0.45),
            (x1 - d1.0 * l0, y1 - d1.1 * l0),
            (x1, y1),
        ],
        [
            (x1, y1),
            (x1 + d1.0 * l1, y1 + d1.1 * l1),
            (x2 - d2.0 * l2, y2 - d2.1 * l2),
            (x2, y2),
        ],
        [
            (x2, y2),
            (x2 + d2.0 * l3, y2 + d2.1 * l3),
            (t, y2 * 0.375),
            (t, 0.0),
        ],
    ];
    if even {
        p
    } else {
        p.map(|s| s.map(|(x, y)| (REGION_W - x, y)))
    }
}

/// The path as SVG path data.
pub fn path_d(n: u8) -> String {
    let p = path(n);
    let mut d = format!("M{} {}", p[0][0].0, p[0][0].1);
    for s in p {
        d += &format!(
            " C{} {} {} {} {} {}",
            s[1].0, s[1].1, s[2].0, s[2].1, s[3].0, s[3].1
        );
    }
    d
}

fn bezier(s: [(f32, f32); 4], t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        a * s[0].0 + b * s[1].0 + c * s[2].0 + d * s[3].0,
        a * s[0].1 + b * s[1].1 + c * s[2].1 + d * s[3].1,
    )
}

/// Point at `t` along the path of region `n`, by arc length (0 = bottom edge, 1 = top edge).
pub fn point(n: u8, t: f32) -> (f32, f32) {
    const STEPS: usize = 96;
    let segs = path(n);
    let mut pts = Vec::with_capacity(segs.len() * STEPS + 1);
    pts.push(segs[0][0]);
    for s in segs {
        for i in 1..=STEPS {
            pts.push(bezier(s, i as f32 / STEPS as f32));
        }
    }
    let lens: Vec<f32> = pts
        .windows(2)
        .map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt())
        .collect();
    let total: f32 = lens.iter().sum();
    let mut want = t.clamp(0.0, 1.0) * total;
    for (i, l) in lens.iter().enumerate() {
        if want <= *l {
            let k = if *l > 0.0 { want / l } else { 0.0 };
            return (
                pts[i].0 + (pts[i + 1].0 - pts[i].0) * k,
                pts[i].1 + (pts[i + 1].1 - pts[i].1) * k,
            );
        }
        want -= l;
    }
    *pts.last().unwrap()
}

/// Where the venue's building stands in region `n`: (x, y, w, h), beside the path's last bend.
pub fn venue_area(n: u8) -> (f32, f32, f32, f32) {
    if n.is_multiple_of(2) {
        (120.0, 170.0, 740.0, 620.0)
    } else {
        (REGION_W - 120.0 - 740.0, 170.0, 740.0, 620.0)
    }
}

/// Cloud art size (viewBox).
pub const CLOUD_W: f32 = 640.0;
pub const CLOUD_H: f32 = 280.0;
/// Cloud shapes the game draws (see [`cloud`]).
pub const CLOUDS: u8 = 4;

/// A cumulus for the mist between two venues on the map, variant `i` of [`CLOUDS`]: billows
/// over a flat base, lit from above in two tones, white and cool grey so the game can tint
/// it with the light of each venue's hour. `soft` blurs it, for the out-of-focus clouds that
/// pass in front of the map.
pub fn cloud(i: u8, soft: bool) -> String {
    use crate::kit::f;
    let mut seed = 0x9e37_79b9u32.wrapping_mul(u32::from(i % CLOUDS) * 2 + 5) | 1;
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 8) as f32 / 16_777_216.0
    };
    let base = 230.0;
    // billows of mixed sizes, tallest around an off-centre crown, smaller ones on the flanks
    let k = 8 + (i % 3) as usize;
    let crown = 0.36 + 0.28 * rnd();
    let bumps: Vec<(f32, f32, f32)> = (0..k)
        .map(|j| {
            let t = (j as f32 + 0.5 + (rnd() - 0.5) * 0.5) / k as f32;
            let arch = (1.0 - ((t - crown) / 0.66).powi(2)).max(0.0);
            let r = 26.0 + 78.0 * arch * (0.55 + 0.6 * rnd());
            (70.0 + t * 500.0, base - r * 0.55 - 34.0 * arch * arch, r)
        })
        .collect();
    let circles = |s: f32, dx: f32, dy: f32| -> String {
        bumps
            .iter()
            .map(|(x, y, r)| {
                format!(
                    r#"<circle cx="{}" cy="{}" r="{}"/>"#,
                    f(x + dx * r),
                    f(y + dy * r),
                    f(r * s)
                )
            })
            .collect()
    };
    let x0 = bumps
        .iter()
        .map(|b| b.0 - b.2 * 0.8)
        .fold(f32::MAX, f32::min);
    let x1 = bumps
        .iter()
        .map(|b| b.0 + b.2 * 0.8)
        .fold(f32::MIN, f32::max);
    let blur = if soft { 14.0 } else { 2.2 };
    let body = format!(
        r##"<defs><linearGradient id="cs" gradientUnits="userSpaceOnUse" x1="0" y1="40" x2="0" y2="{base}"><stop offset="0" stop-color="#ffffff"/><stop offset=".5" stop-color="#f3f4f8"/><stop offset=".82" stop-color="#d7dae7"/><stop offset="1" stop-color="#b4bad0"/></linearGradient><linearGradient id="cl" gradientUnits="userSpaceOnUse" x1="0" y1="30" x2="0" y2="{lit}"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#ffffff" stop-opacity="0"/></linearGradient><filter id="cb" x="-15%" y="-30%" width="130%" height="160%"><feGaussianBlur stdDeviation="{blur}"/></filter></defs><g filter="url(#cb)"><g fill="url(#cs)">{body}<rect x="{rx}" y="{ry}" width="{rw}" height="56" rx="28"/></g><g fill="url(#cl)" opacity=".55">{lit_bumps}</g></g>"##,
        base = f(base),
        lit = f(base - 50.0),
        blur = f(blur),
        body = circles(1.0, 0.0, 0.0),
        rx = f(x0),
        ry = f(base - 56.0),
        rw = f(x1 - x0),
        lit_bumps = circles(0.8, -0.12, -0.18),
    );
    crate::doc(CLOUD_W as u32, CLOUD_H as u32, &body)
}

/// The illustrated region of venue `n` (0..10). Building it also records what moves in it
/// (see [`life`]).
pub fn region(n: u8) -> String {
    NOTES.with(|v| v.borrow_mut().clear());
    FOOT.with(|f| f.set(n == 0));
    let svg = if n < 5 {
        early::region(n)
    } else {
        late::region(n)
    };
    let notes = NOTES.with(|v| std::mem::take(&mut *v.borrow_mut()));
    if let Some(cell) = LIFE.get(n as usize) {
        cell.get_or_init(|| notes);
    }
    svg
}

// ───────────────────────── what moves ─────────────────────────

/// A box in region coordinates: [x0, y0, x1, y1].
pub type Box4 = [f32; 4];

/// Something in a region that the game brings to life over the still art. Boxes and points
/// are in region coordinates.
#[derive(Clone, Debug, PartialEq)]
pub enum Life {
    /// Foliage swaying in the wind: the box of a tree (or a palm, a vine), its foot on the
    /// bottom edge, which stays still. `k` scales the sway (1 for an ordinary tree); it is
    /// negative for a tree whose crown is not green (a jacaranda in bloom), so the game moves
    /// whatever colour lies in the box instead of only the green of the leaves.
    Sway { b: Box4, k: f32 },
    /// A flag: the cloth's box, flying from a pole on its left edge (`dir` 1) or on its right
    /// edge (`dir` -1).
    Flag { b: Box4, dir: f32 },
    /// Cloth hanging from its top edge (awning valances, laundry, bunting, sails): its lower
    /// part stirs.
    Hang { b: Box4 },
    /// Open water, wholly inside the box: ripples and glints of light.
    Water { b: Box4 },
    /// Falling water (a cascade): it streams down the box.
    Fall { b: Box4 },
    /// A boat afloat, rocking on the swell.
    Float { b: Box4 },
    /// A chimney or a funnel that smokes, from its mouth; `k` scales the plume.
    Smoke { x: f32, y: f32, k: f32 },
    /// A light that flickers (a gas lamp, a lantern, a fire): its centre and the radius of its
    /// glow; `fire` for an open flame.
    Lamp { x: f32, y: f32, r: f32, fire: bool },
    /// A window that someone lives behind: its pane. `lit` in the art, it goes dark now and
    /// then; dark in the art, it lights up now and then.
    Window { b: Box4, lit: bool },
    /// A fountain playing: the centre and half width of its basin, and the height its jet
    /// rises to.
    Fountain { x: f32, y: f32, r: f32, top: f32 },
}

thread_local! {
    static NOTES: RefCell<Vec<Life>> = const { RefCell::new(Vec::new()) };
}

static LIFE: [OnceLock<Vec<Life>>; 10] = [const { OnceLock::new() }; 10];

/// Whether a `#rrggbb` colour is a leafy green (green above red and blue).
pub(crate) fn green(c: &str) -> bool {
    let v = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0);
    let (r, g, b) = (v >> 16 & 0xff, v >> 8 & 0xff, v & 0xff);
    g > r && g > b
}

/// Records something that moves, standing (its base) at height `y`; left out in the faded
/// bands like the objects themselves (see [`in_seam`]).
pub(crate) fn note(y: f32, l: Life) {
    if !in_seam(y) {
        NOTES.with(|v| v.borrow_mut().push(l));
    }
}

/// Records one window in `one_in` as living (see [`Life::Window`]), chosen by where it is so
/// the choice never changes; `base` is the foot of its building.
pub(crate) fn note_window(base: f32, b: Box4, lit: bool, one_in: u32) {
    let h = ((b[0] * 7.3) as i32 as u32).wrapping_mul(2_654_435_761)
        ^ ((b[1] * 3.1) as i32 as u32).wrapping_mul(40_503);
    if (h >> 7).is_multiple_of(one_in.max(1)) {
        note(base, Life::Window { b, lit });
    }
}

/// Records something that moves whatever its height (flat features: water, lanes).
pub(crate) fn note_flat(l: Life) {
    NOTES.with(|v| v.borrow_mut().push(l));
}

/// Records the open water inside `poly` as boxes that lie wholly on it (a coarse grid,
/// merged along rows), away from the faded bands.
pub(crate) fn note_water(poly: &[(f32, f32)]) {
    note_water_except(poly, &[]);
}

/// [`note_water`], leaving out what rises out of the water (an island, a headland), given
/// by boxes.
pub(crate) fn note_water_except(poly: &[(f32, f32)], land: &[Box4]) {
    let inside = |x: f32, y: f32| {
        let mut c = false;
        let mut j = poly.len() - 1;
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[j]);
            if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                c = !c;
            }
            j = i;
        }
        c
    };
    note_water_by(|x, y| {
        inside(x, y)
            && !land
                .iter()
                .any(|b| x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3])
    });
}

/// [`note_water`] for the water where `wet` holds.
pub(crate) fn note_water_by(wet: impl Fn(f32, f32) -> bool) {
    const CW: f32 = 60.0;
    const CH: f32 = 40.0;
    let cell = |x: f32, y: f32| {
        [
            (0.0, 0.0),
            (CW, 0.0),
            (0.0, CH),
            (CW, CH),
            (CW * 0.5, CH * 0.5),
        ]
        .iter()
        .all(|(dx, dy)| wet(x + dx, y + dy))
    };
    let mut y = OVERLAP + 20.0;
    while y + CH <= REGION_H - OVERLAP - 20.0 {
        let mut x = -CW;
        let mut run: Option<f32> = None;
        while x <= REGION_W {
            let ok = cell(x, y);
            match (ok, run) {
                (true, None) => run = Some(x),
                (false, Some(x0)) => {
                    note_flat(Life::Water {
                        b: [x0, y, x, y + CH],
                    });
                    run = None;
                }
                _ => {}
            }
            x += CW;
        }
        if let Some(x0) = run {
            note_flat(Life::Water {
                b: [x0, y, x, y + CH],
            });
        }
        y += CH;
    }
}

/// What moves in region `n`, once its art has been built by [`region`].
pub fn life(n: u8) -> Option<&'static [Life]> {
    LIFE.get(n as usize)?.get().map(|v| v.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_region_records_what_moves_in_it() {
        for n in 0..10u8 {
            let _ = region(n);
            let life = life(n).expect("recorded with the art");
            let count = |f: fn(&Life) -> bool| life.iter().filter(|l| f(l)).count();
            assert!(
                count(|l| matches!(l, Life::Sway { .. })) > 3,
                "region {n} has no trees swaying"
            );
            assert!(
                count(|l| matches!(
                    l,
                    Life::Lamp { .. }
                        | Life::Smoke { .. }
                        | Life::Water { .. }
                        | Life::Flag { .. }
                        | Life::Hang { .. }
                )) > 0,
                "region {n} is still"
            );
            for l in life {
                let b = match l {
                    Life::Sway { b, .. }
                    | Life::Flag { b, .. }
                    | Life::Hang { b }
                    | Life::Water { b }
                    | Life::Fall { b }
                    | Life::Float { b }
                    | Life::Window { b, .. } => *b,
                    Life::Smoke { x, y, .. } | Life::Lamp { x, y, .. } => {
                        [*x, *y, *x + 1.0, *y + 1.0]
                    }
                    Life::Fountain { x, y, r, top } => {
                        assert!(
                            top < y,
                            "region {n}: a fountain's jet rises above its basin: {l:?}"
                        );
                        [*x - *r, *top, *x + *r, *y]
                    }
                };
                assert!(b[0] < b[2] && b[1] < b[3], "region {n}: empty box {l:?}");
                assert!(
                    b[0] > -400.0
                        && b[2] < REGION_W + 400.0
                        && b[1] > -400.0
                        && b[3] < REGION_H + 400.0,
                    "region {n}: {l:?} is off the map"
                );
            }
        }
        // the fountains play, and the venues with lamps on have windows that live
        for n in [1u8, 3, 4, 5, 8, 9] {
            assert!(
                life(n)
                    .unwrap()
                    .iter()
                    .any(|l| matches!(l, Life::Fountain { .. })),
                "region {n} has no fountain playing"
            );
        }
        for n in [3u8, 4, 5, 6, 8] {
            assert!(
                life(n)
                    .unwrap()
                    .iter()
                    .filter(|l| matches!(l, Life::Window { .. }))
                    .count()
                    >= 6,
                "region {n} has no living windows"
            );
        }
        // the water: the bay of Naples, the harbour of Genoa, the sea at Sanremo
        for n in [0u8, 1, 5] {
            assert!(
                life(n)
                    .unwrap()
                    .iter()
                    .any(|l| matches!(l, Life::Water { .. })),
                "region {n} has no water"
            );
        }
    }

    #[test]
    fn the_path_always_climbs_and_joins_its_neighbours() {
        for n in 0..10 {
            let mut last = f32::MAX;
            for i in 0..=200 {
                let (x, y) = point(n, i as f32 / 200.0);
                assert!(y <= last + 0.01, "region {n} goes down at {i}");
                assert!((0.0..=REGION_W).contains(&x));
                last = y;
            }
            let near =
                |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5;
            assert!(
                near(point(n, 0.0), (path(n)[0][0].0, REGION_H)),
                "region {n} starts off its edge"
            );
            if n < 9 {
                // it leaves where the region above takes it up, heading the same way
                let (top, above) = (point(n, 1.0), point(n + 1, 0.0));
                assert!(
                    near(top, (above.0, 0.0)),
                    "region {n} does not join region {}",
                    n + 1
                );
                let (a, b) = (point(n, 0.995), point(n + 1, 0.005));
                assert!(
                    (a.0 - top.0).abs() < 2.0 && (b.0 - above.0).abs() < 2.0,
                    "region {n} meets its neighbour at an angle"
                );
            }
        }
    }
}
