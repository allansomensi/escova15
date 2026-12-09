//! Checks shared by every module's tests.

/// Well formed, parseable by resvg, no text or images, finite numbers, unique ids, within the
/// size budget.
pub(crate) fn check(name: &str, s: &str, max: usize) {
    assert!(
        s.starts_with("<svg") && s.ends_with("</svg>"),
        "{name} is not a document"
    );
    assert!(s.len() < max, "{name} is {} bytes (budget {max})", s.len());
    assert!(
        !s.contains("NaN") && !s.contains("inf"),
        "{name} has bad numbers"
    );
    assert!(
        !s.contains("<text") && !s.contains("<image") && !s.contains("<style"),
        "{name} uses text, images or css"
    );
    let mut ids = std::collections::HashSet::new();
    for part in s.split(" id=\"").skip(1) {
        let id = part.split('"').next().unwrap_or_default();
        assert!(ids.insert(id.to_string()), "{name} repeats id {id}");
    }
    let tree = resvg::usvg::Tree::from_str(s, &resvg::usvg::Options::default())
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(tree.size().width() > 0.0);
}

pub(crate) fn render(s: &str, w: u32, h: u32) -> resvg::tiny_skia::Pixmap {
    let tree = resvg::usvg::Tree::from_str(s, &resvg::usvg::Options::default()).unwrap();
    let size = tree.size();
    let mut pm = resvg::tiny_skia::Pixmap::new(w, h).unwrap();
    let t =
        resvg::tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height());
    resvg::render(&tree, t, &mut pm.as_mut());
    pm
}
