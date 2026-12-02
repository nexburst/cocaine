//! Procedurally drawn coffee-cup template icons for the menu bar.
//!
//! On macOS these are template images: only the alpha channel matters and the
//! system tints them to match light/dark menu bars. Linux top bars (e.g.
//! Ubuntu's Yaru) are dark and don't tint, so the cup is drawn in white there.

pub const SIZE: u32 = 36; // drawn at 2x for Retina; macOS scales to 18pt

#[cfg(target_os = "macos")]
const INK: [u8; 4] = [0, 0, 0, 255];
#[cfg(not(target_os = "macos"))]
const INK: [u8; 4] = [255, 255, 255, 255];

/// Returns RGBA pixels for the cup icon. `active` draws a full cup with steam,
/// otherwise an empty outline.
pub fn cup(active: bool) -> Vec<u8> {
    let n = SIZE as i32;
    let mut px = vec![0u8; (SIZE * SIZE * 4) as usize];
    let mut set = |x: i32, y: i32| {
        if (0..n).contains(&x) && (0..n).contains(&y) {
            let i = ((y * n + x) * 4) as usize;
            px[i..i + 4].copy_from_slice(&INK);
        }
    };

    // Cup body: x 5..=24, y 13..=31 with rounded bottom corners.
    let (left, right, top, bottom) = (5, 24, 13, 31);
    let stroke = 3;
    for y in top..=bottom {
        for x in left..=right {
            // round the bottom corners
            let corner = 4;
            let dy = y - (bottom - corner);
            if dy > 0 {
                let dx = if x < left + corner {
                    left + corner - x
                } else if x > right - corner {
                    x - (right - corner)
                } else {
                    0
                };
                if dx * dx + dy * dy > corner * corner {
                    continue;
                }
            }
            let edge =
                x < left + stroke || x > right - stroke || y > bottom - stroke || y < top + 2;
            if active || edge {
                set(x, y);
            }
        }
    }

    // Handle: ring to the right of the body.
    let (cx, cy) = (25.0f32, 20.5f32);
    for y in 13..=29 {
        for x in 24..=33 {
            let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
            if (3.5..=6.5).contains(&d) && x > right {
                set(x, y);
            }
        }
    }

    // Steam when active: three short wavy lines.
    if active {
        for base_x in [9, 14, 19] {
            for y in 2..=10 {
                let wobble = if (y / 3) % 2 == 0 { 0 } else { 1 };
                set(base_x + wobble, y);
                set(base_x + wobble + 1, y);
            }
        }
    }

    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_difference() {
        let on = cup(true);
        let off = cup(false);
        assert_eq!(on.len(), (SIZE * SIZE * 4) as usize);
        assert_eq!(off.len(), on.len());
        let count = |v: &[u8]| v.chunks(4).filter(|p| p[3] > 0).count();
        assert!(count(&on) > count(&off));
        assert!(count(&off) > 0);
    }
}
