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
//! ([`GROUND`]). The path enters every region at the bottom centre and leaves at the top centre,
//! running straight up there, so it continues across regions.

mod early;
mod late;

/// Region size (viewBox).
pub const REGION_W: f32 = 1920.0;
pub const REGION_H: f32 = 1600.0;
/// Height of the faded band at the top and at the bottom of each region; neighbours overlap
/// by this much.
pub const OVERLAP: f32 = 160.0;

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

/// The path through region `n`: three cubic segments from the bottom centre to the top
/// centre, swinging left first in even regions and right first in odd ones. Region
/// coordinates (y down).
pub fn path(n: u8) -> [[(f32, f32); 4]; 3] {
    let p = [
        [(960.0, 1600.0), (960.0, 1460.0), (560.0, 1440.0), (560.0, 1240.0)],
        [(560.0, 1240.0), (560.0, 1020.0), (1360.0, 1040.0), (1360.0, 800.0)],
        [(1360.0, 800.0), (1360.0, 560.0), (960.0, 300.0), (960.0, 0.0)],
    ];
    if n.is_multiple_of(2) { p } else { p.map(|s| s.map(|(x, y)| (REGION_W - x, y))) }
}

/// The path as SVG path data.
pub fn path_d(n: u8) -> String {
    let p = path(n);
    let mut d = format!("M{} {}", p[0][0].0, p[0][0].1);
    for s in p {
        d += &format!(" C{} {} {} {} {} {}", s[1].0, s[1].1, s[2].0, s[2].1, s[3].0, s[3].1);
    }
    d
}

fn bezier(s: [(f32, f32); 4], t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (a * s[0].0 + b * s[1].0 + c * s[2].0 + d * s[3].0, a * s[0].1 + b * s[1].1 + c * s[2].1 + d * s[3].1)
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
    let lens: Vec<f32> = pts.windows(2).map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()).collect();
    let total: f32 = lens.iter().sum();
    let mut want = t.clamp(0.0, 1.0) * total;
    for (i, l) in lens.iter().enumerate() {
        if want <= *l {
            let k = if *l > 0.0 { want / l } else { 0.0 };
            return (pts[i].0 + (pts[i + 1].0 - pts[i].0) * k, pts[i].1 + (pts[i + 1].1 - pts[i].1) * k);
        }
        want -= l;
    }
    *pts.last().unwrap()
}

/// Where the venue's building stands in region `n`: (x, y, w, h), beside the path's last bend.
pub fn venue_area(n: u8) -> (f32, f32, f32, f32) {
    if n.is_multiple_of(2) { (120.0, 170.0, 740.0, 620.0) } else { (REGION_W - 120.0 - 740.0, 170.0, 740.0, 620.0) }
}

/// The illustrated region of venue `n` (0..10).
pub fn region(n: u8) -> String {
    if n < 5 { early::region(n) } else { late::region(n) }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5;
            assert!(near(point(n, 0.0), (960.0, 1600.0)), "region {n} starts off centre");
            assert!(near(point(n, 1.0), (960.0, 0.0)), "region {n} ends off centre");
        }
    }
}
