//! Journey map art: for each of the ten venues, the building as it stands on the map
//! ([`scene`]) and the landscape band behind it ([`land`]).
//!
//! The game draws the Journey as one long panorama scrolled sideways, venue after venue, from
//! a humble café at dawn to a royal palace at night. The game paints the sky (a gradient per
//! venue, see [`SKY`]), then each venue's land band, then its own road with the stage stops,
//! then the venue's scene standing above the road.
//!
//! * [`scene`]: viewBox [`SCENE_W`]×[`SCENE_H`], transparent background, the building standing
//!   on a small patch of ground whose base sits at y ≈ 420 (nothing important below 430).
//! * [`land`]: viewBox [`LAND_W`]×[`LAND_H`], transparent above the scenery (the sky shows
//!   through), opaque ground at the bottom, both side edges fading out so neighbours blend.

mod early;
mod late;

pub const SCENE_W: u32 = 640;
pub const SCENE_H: u32 = 440;
pub const LAND_W: u32 = 1600;
pub const LAND_H: u32 = 560;

/// Sky of each venue, top and horizon colors: the journey runs from dawn to a royal night.
pub const SKY: [(&str, &str); 10] = [
    ("#9fb8c9", "#f2d9b0"), // Corner Café: early morning
    ("#6f9cc4", "#cfe3ea"), // Harbor Tavern: bright morning over the sea
    ("#86a9c6", "#f3d79a"), // Vineyard Terrace: golden afternoon
    ("#5b4a7a", "#f0a26a"), // Carnival Hall: sunset
    ("#3c3561", "#c9789a"), // Grand Hotel: dusk
    ("#1f3352", "#5f8a9c"), // Riviera Club: blue hour over the sea
    ("#1c2638", "#51607a"), // Mountain Lodge: snowy evening
    ("#0b1024", "#1f2a4c"), // Night Express: night, moon and stars
    ("#0f0a1e", "#33204a"), // Opera House: night over the lit city
    ("#08060f", "#2a1a12"), // Hall of Masters: royal night, gold on black
];

/// The building of venue `n` (0..10) on the map.
pub fn scene(n: u8) -> String {
    if n < 5 { early::scene(n) } else { late::scene(n) }
}

/// The landscape behind venue `n` (0..10).
pub fn land(n: u8) -> String {
    if n < 5 { early::land(n) } else { late::land(n) }
}
