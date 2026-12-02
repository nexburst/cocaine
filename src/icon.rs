//! Procedurally drawn soda-bottle icons for the menu bar.
//!
//! On macOS these are template images: only the alpha channel matters and the
//! system tints them to match light/dark menu bars. Linux top bars (e.g.
//! Ubuntu's Yaru) are dark and don't tint, so the bottle is drawn in white there.

pub const SIZE: u32 = 36; // drawn at 2x for Retina; macOS scales to 18pt

#[cfg(target_os = "macos")]
const INK: [u8; 3] = [0, 0, 0];
#[cfg(not(target_os = "macos"))]
const INK: [u8; 3] = [255, 255, 255];

/// Samples per pixel along each axis, for anti-aliased edges.
const AA: u32 = 4;

/// Bottle silhouette in icon units (0..36): neck, sloped shoulders, straight
/// body, rounded base.
const BOTTLE: &[(f32, f32)] = &[
    (16.0, 6.0),
    (20.0, 6.0),
    (20.0, 9.0),
    (23.0, 14.0),
    (23.0, 32.0),
    (21.5, 34.0),
    (14.5, 34.0),
    (13.0, 32.0),
    (13.0, 14.0),
    (16.0, 9.0),
];

/// The same shape inset by the outline stroke width (the neck stays solid).
const BOTTLE_INNER: &[(f32, f32)] = &[
    (17.9, 9.6),
    (18.1, 9.6),
    (21.0, 14.6),
    (21.0, 31.4),
    (20.6, 32.0),
    (15.4, 32.0),
    (15.0, 31.4),
    (15.0, 14.6),
];

/// The cap: (left, top, right, bottom).
const CAP: (f32, f32, f32, f32) = (15.0, 2.0, 21.0, 5.0);

/// Fizz rising beside the neck when active: (x, y, radius).
const BUBBLES: &[(f32, f32, f32)] = &[(27.0, 10.0, 1.9), (29.8, 5.0, 1.4), (25.2, 4.2, 1.0)];

/// Returns RGBA pixels for the bottle icon. `active` draws a full bottle with
/// fizz, otherwise an empty outline.
pub fn bottle(active: bool) -> Vec<u8> {
    let mut px = vec![0u8; (SIZE * SIZE * 4) as usize];
    for py in 0..SIZE {
        for pxl in 0..SIZE {
            let mut hits = 0;
            for sy in 0..AA {
                for sx in 0..AA {
                    let x = pxl as f32 + (sx as f32 + 0.5) / AA as f32;
                    let y = py as f32 + (sy as f32 + 0.5) / AA as f32;
                    if covered(x, y, active) {
                        hits += 1;
                    }
                }
            }
            if hits > 0 {
                let i = ((py * SIZE + pxl) * 4) as usize;
                px[i..i + 3].copy_from_slice(&INK);
                px[i + 3] = (hits * 255 / (AA * AA)) as u8;
            }
        }
    }
    px
}

fn covered(x: f32, y: f32, active: bool) -> bool {
    let in_cap = (CAP.0..CAP.2).contains(&x) && (CAP.1..CAP.3).contains(&y);
    let in_bottle = inside(BOTTLE, x, y);
    // The edges of the label, which make the body read as a bottle.
    let label = (19.0..20.0).contains(&y) || (26.0..27.0).contains(&y);

    if in_cap {
        return true;
    }
    if active {
        if in_bottle {
            return !label;
        }
        BUBBLES
            .iter()
            .any(|&(cx, cy, r)| (x - cx).powi(2) + (y - cy).powi(2) <= r * r)
    } else {
        // Outline only; here the label edges are drawn as lines instead of gaps.
        in_bottle && (!inside(BOTTLE_INNER, x, y) || label)
    }
}

/// Even-odd point-in-polygon test.
fn inside(poly: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_difference() {
        let on = bottle(true);
        let off = bottle(false);
        assert_eq!(on.len(), (SIZE * SIZE * 4) as usize);
        assert_eq!(off.len(), on.len());
        let ink = |v: &[u8]| v.chunks(4).map(|p| p[3] as u32).sum::<u32>();
        assert!(ink(&on) > ink(&off));
        assert!(ink(&off) > 0);
    }

    #[test]
    fn stays_inside_the_canvas_margins() {
        // Nothing touches the outermost pixel ring, so the icon isn't clipped.
        for active in [true, false] {
            let px = bottle(active);
            for i in 0..SIZE {
                for (x, y) in [(i, 0), (i, SIZE - 1), (0, i), (SIZE - 1, i)] {
                    let a = px[((y * SIZE + x) * 4 + 3) as usize];
                    assert_eq!(a, 0, "pixel ({x},{y}) is drawn (active={active})");
                }
            }
        }
    }

    /// Writes raw RGBA previews: ICON_PREVIEW_DIR=dir cargo test dump_preview -- --ignored
    #[test]
    #[ignore]
    fn dump_preview() {
        let dir = std::env::var("ICON_PREVIEW_DIR").unwrap();
        for (n, a) in [("on", true), ("off", false)] {
            std::fs::write(format!("{dir}/{n}.rgba"), bottle(a)).unwrap();
        }
    }
}
