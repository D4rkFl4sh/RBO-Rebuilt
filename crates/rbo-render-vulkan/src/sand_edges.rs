//! Presentation-only mirrored edge strips. They reuse original UVs at original
//! scale; no camera, source geometry, collision or world-bound writes occur.
fn get(v: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(v[offset..offset + 4].try_into().unwrap())
}
fn set(v: &mut [u8], offset: usize, value: f32) {
    v[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// At most two strips; no heap allocation or texture upload on the frame path.
/// Only a full-width landscape quad closing a margin is eligible. Depth may
/// differ between the top and bottom rows of the source ground plane.
pub(crate) fn mirrored(bytes: &[u8], margin: f32) -> [Option<[u8; 128]>; 2] {
    scenery_strips(bytes, margin, false, false)
}

/// The source scenery emitter also produces flat and atlas-cropped layers.
pub(crate) fn mirrored_scenery(bytes: &[u8], margin: f32) -> [Option<[u8; 128]>; 2] {
    scenery_strips(bytes, margin, true, false)
}

pub(crate) fn repeated_scenery(bytes: &[u8], margin: f32) -> [Option<[u8; 128]>; 2] {
    scenery_strips(bytes, margin, true, true)
}

fn scenery_strips(
    bytes: &[u8],
    margin: f32,
    source_scenery: bool,
    repeat: bool,
) -> [Option<[u8; 128]>; 2] {
    let mut out = [None, None];
    if bytes.len() != 128 || !margin.is_finite() || margin <= 0. {
        return out;
    }
    let v: [&[u8]; 4] = std::array::from_fn(|i| &bytes[i * 32..i * 32 + 32]);
    let (x0, x1, y0, y1, u0, u1) = (
        get(v[0], 0),
        get(v[1], 0),
        get(v[0], 4),
        get(v[2], 4),
        get(v[0], 24),
        get(v[1], 24),
    );
    if ![x0, x1, y0, y1, u0, u1].iter().all(|n| n.is_finite())
        || x1 - x0 < 32.
        || y1 - y0 < 16.
        || !(0. ..=1.).contains(&u0)
        || !(0. ..=1.).contains(&u1)
        || (u1 - u0).abs() < if source_scenery { 0.001 } else { 0.125 }
    {
        return out;
    }
    for (i, p) in v.iter().enumerate() {
        let row = i & !1;
        let rhw = get(v[row], 12);
        let expected_u = if i % 2 == 0 { u0 } else { u1 };
        if (get(p, 0) - if i % 2 == 0 { x0 } else { x1 }).abs() > 0.01
            || (get(p, 4) - if i < 2 { y0 } else { y1 }).abs() > 0.01
            || !(0. < rhw && (rhw < 1. || (source_scenery && rhw == 1.)))
            || (get(p, 12) - rhw).abs() > 0.000001
            || (get(p, 24) - expected_u).abs() > 0.0001
            || (get(p, 28) - get(v[row], 28)).abs() > 0.0001
        {
            return out;
        }
    }
    for (side, edge, left, right) in [(0, x0, -margin - 0.5, x0), (1, x1, x1, 640. + margin - 0.5)]
    {
        // Source vertex coordinates include the DX7 half-pixel convention.
        let eligible = if side == 0 {
            edge >= -margin - 0.5 && edge <= 2.5
        } else {
            edge >= 636.5 && edge <= 640. + margin - 0.5
        };
        let width = right - left;
        if !eligible || width <= 0.01 || width > x1 - x0 {
            continue;
        }
        let mut q: [u8; 128] = bytes.try_into().unwrap();
        let du = width / (x1 - x0) * (u1 - u0);
        for (i, p) in q.chunks_exact_mut(32).enumerate() {
            let is_left = i % 2 == 0;
            set(p, 0, if is_left { left } else { right });
            set(
                p,
                24,
                if repeat {
                    // Continue with the opposite end of this same tile.
                    // Keep the U gradient so planks and steps keep their direction.
                    match (side, is_left) {
                        (0, true) => u1 - du,
                        (0, false) => u1,
                        (1, true) => u0,
                        _ => u0 + du,
                    }
                } else if side == 0 {
                    if is_left {
                        u0 + du
                    } else {
                        u0
                    }
                } else if is_left {
                    u1
                } else {
                    u1 - du
                },
            );
            // Repeat the source edge tint/depth, retaining top/bottom interpolation.
            let source = v[(if i < 2 { 0 } else { 2 }) + side];
            p[8..24].copy_from_slice(&source[8..24]);
        }
        out[side] = Some(q);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_tiles_preserve_the_source_direction_on_both_sides() {
        let q = quad(-0.5, 639.5);
        let [left, right] = repeated_scenery(&q, 320. / 3.);
        for strip in [left.unwrap(), right.unwrap()] {
            assert!((get(&strip[32..], 24) - get(&strip, 24) - 1. / 6.).abs() < 0.001);
        }
    }
    fn quad(left: f32, right: f32) -> [u8; 128] {
        let mut q = [0; 128];
        for (i, v) in q.chunks_exact_mut(32).enumerate() {
            set(v, 0, if i % 2 == 0 { left } else { right });
            set(v, 4, if i < 2 { 50. } else { 479.5 });
            set(v, 8, 0.8);
            set(v, 12, 0.002);
            set(v, 24, (i % 2) as f32);
            set(v, 28, (i / 2) as f32);
            v[16..20].copy_from_slice(&0xffffffffu32.to_le_bytes());
        }
        q
    }
    #[test]
    fn mirrored_strips_keep_texture_density_and_do_not_change_original_quad() {
        let q = quad(-0.5, 639.5);
        let before = q;
        let [left, right] = mirrored(&q, 320. / 3.);
        let left = left.unwrap();
        let right = right.unwrap();
        assert_eq!(q, before);
        assert!((get(&left, 0) + 107.16667).abs() < 0.001);
        assert!((get(&left, 24) - 1. / 6.).abs() < 0.001);
        assert_eq!(get(&left[32..], 24), 0.);
        assert!((get(&right[32..], 24) - 5. / 6.).abs() < 0.001);
        for v in left.chunks_exact(32).chain(right.chunks_exact(32)) {
            assert_eq!(get(v, 12), 0.002);
            assert_eq!(get(v, 8), 0.8);
        }
    }
    #[test]
    fn clipped_ground_keeps_its_edge_uvs_and_depth_gradient() {
        let mut q = quad(-0.5, 720.);
        for (i, v) in q.chunks_exact_mut(32).enumerate() {
            set(v, 12, if i < 2 {0.002} else {0.003});
            set(v, 24, if i % 2 == 0 {0.25} else {0.75});
        }
        let [_, right] = mirrored(&q, 320. / 3.);
        let right = right.unwrap();
        assert_eq!(get(&right, 0), 720.);
        assert_eq!(get(&right, 24), 0.75);
        assert_eq!(get(&right[64..], 12), 0.003);
        assert!(get(&right[32..], 24) < 0.75);
    }
    #[test]
    fn source_scenery_extends_flat_atlas_layers_on_both_stage_one_edges() {
        let mut q = quad(-0.5, 679.);
        for (i, v) in q.chunks_exact_mut(32).enumerate() {
            set(v, 12, 1.);
            set(v, 24, if i % 2 == 0 { 0.25 } else { 0.35 });
        }
        assert_eq!(mirrored(&q, 320. / 3.), [None, None]);
        let [left, right] = mirrored_scenery(&q, 320. / 3.);
        let left = left.unwrap();
        let right = right.unwrap();
        assert_eq!(get(&left[32..], 24), 0.25);
        assert_eq!(get(&right, 24), 0.35);
        assert!(get(&left, 24) > 0.25);
        assert!(get(&right[32..], 24) < 0.35);
    }
    #[test]
    fn internal_quads_atlases_rotations_hud_and_degenerate_inputs_are_not_extended() {
        for mut q in [quad(100., 400.), quad(0., 0.), quad(-500., 1200.)] {
            assert!(mirrored(&q, 320. / 3.).iter().all(Option::is_none));
            set(&mut q, 12, 1.);
            assert!(mirrored(&q, 320. / 3.).iter().all(Option::is_none));
        }
        let mut q = quad(-0.5, 639.5);
        set(&mut q, 24, 0.25);
        assert!(mirrored(&q, 100.).iter().all(Option::is_none));
        let mut q = quad(-0.5, 639.5);
        set(&mut q[64..], 0, 8.);
        assert!(mirrored(&q, 100.).iter().all(Option::is_none));
        assert!(mirrored(&[], 100.).iter().all(Option::is_none));
    }
}
