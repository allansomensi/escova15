//! Small helpers for writing SVG paths.

/// Formats a number compactly (at most two decimals, no trailing zeros).
pub fn f(v: f32) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// Closed polygon path through `pts`.
pub fn poly(pts: &[(f32, f32)]) -> String {
    let mut d = String::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        d.push(if i == 0 { 'M' } else { 'L' });
        d.push_str(&f(*x));
        d.push(' ');
        d.push_str(&f(*y));
    }
    d.push('Z');
    d
}

/// Points of a star with `n` tips, the first tip at angle `rot` degrees.
pub fn star_pts(cx: f32, cy: f32, outer: f32, inner: f32, n: usize, rot: f32) -> Vec<(f32, f32)> {
    (0..n * 2)
        .map(|i| {
            let r = if i % 2 == 0 { outer } else { inner };
            let a = (rot + i as f32 * 180.0 / n as f32).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

/// Star path with `n` tips, the first tip at angle `rot` degrees.
pub fn star(cx: f32, cy: f32, outer: f32, inner: f32, n: usize, rot: f32) -> String {
    poly(&star_pts(cx, cy, outer, inner, n, rot))
}
