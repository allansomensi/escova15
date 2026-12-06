//! Journey regions (placeholder until drawn).

use super::{path_d, REGION_H, REGION_W};
use crate::doc;

pub(super) fn region(n: u8) -> String {
    let body = format!(
        r##"<rect width="{REGION_W}" height="{REGION_H}" fill="{g}"/><path d="{d}" fill="none" stroke="#8a7458" stroke-width="90"/>"##,
        g = super::GROUND[n as usize],
        d = path_d(n)
    );
    doc(REGION_W as u32, REGION_H as u32, &body)
}
