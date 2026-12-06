//! Journey scenes and lands (placeholder until drawn).

use super::{LAND_H, LAND_W, SCENE_H, SCENE_W};
use crate::doc;

pub(super) fn scene(_n: u8) -> String {
    doc(SCENE_W, SCENE_H, r##"<rect x="220" y="240" width="200" height="180" fill="#3a2418"/>"##)
}

pub(super) fn land(_n: u8) -> String {
    doc(LAND_W, LAND_H, r##"<rect x="0" y="420" width="1600" height="140" fill="#2a3a22"/>"##)
}
