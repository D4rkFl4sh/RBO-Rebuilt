//! Offscreen API comparisons use owned synthetic pixels, never game resources.
use super::*;
use crate::modern::Renderer as Api;

fn quad(x: f32, y: f32, w: f32, h: f32, color: u32, z: f32) -> [u8; 128] {
    let mut bytes = [0; 128];
    for (i, v) in bytes.chunks_exact_mut(32).enumerate() {
        for (offset, value) in [
            (0, x + if i % 2 == 0 { 0. } else { w }),
            (4, y + if i < 2 { 0. } else { h }),
            (8, z),
            (12, 1.),
            (24, if i % 2 == 0 { 0. } else { 1. }),
            (28, if i < 2 { 0. } else { 1. }),
        ] {
            v[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        v[16..20].copy_from_slice(&color.to_le_bytes());
    }
    bytes
}
fn canvas(api: &str) -> Api {
    let mut r = Api::new(api).unwrap();
    assert!(!r.name.is_empty());
    assert!(r.supports_depth16());
    r.target(1, 32, 24).unwrap();
    r.viewport([0, 0, 32, 24, 0f32.to_bits(), 1f32.to_bits()]);
    r
}
fn close(actual: &[u8], expected: &[u8]) {
    assert_eq!(actual.len(), expected.len());
    for (i, (a, b)) in actual.iter().zip(expected).enumerate() {
        assert!(a.abs_diff(*b) <= 1, "byte {i}: {a} != {b}");
    }
}

#[test]
fn hardware_shader_and_asymmetric_pixels_match_vulkan() {
    let mut results = Vec::new();
    for api in ["vulkan", "d3d11"] {
        let mut r = canvas(api);
        r.clear(3, 0xff102030).unwrap();
        r.draw(&quad(-0.5, -0.5, 9., 6., 0xffff0000, 0.)).unwrap();
        r.draw(&quad(19.5, 14.5, 12., 9., 0xff00ff00, 0.)).unwrap();
        results.push(r.readback(1).unwrap());
    }
    assert_eq!(&results[1][..4], &[255, 0, 0, 255]);
    assert_eq!(
        &results[1][(20 * 32 + 24) * 4..(20 * 32 + 24) * 4 + 4],
        &[0, 255, 0, 255]
    );
    close(&results[1], &results[0]);
}
#[test]
fn textures_alpha_depth_and_ordered_batches_match_vulkan() {
    let mut results = Vec::new();
    for api in ["vulkan", "d3d11"] {
        let mut r = canvas(api);
        r.clear(3, 0xff102030).unwrap();
        r.upload(
            3,
            2,
            2,
            &[
                255, 0, 0, 255, 0, 255, 0, 0, 0, 0, 255, 128, 255, 255, 255, 255,
            ],
        )
        .unwrap();
        r.bind_texture(Some(3)).unwrap();
        r.state(15, 1).unwrap();
        r.state(25, 5).unwrap();
        r.state(24, 32).unwrap();
        r.draw(&quad(-0.5, -0.5, 16., 12., 0xffffffff, 0.5))
            .unwrap();
        r.bind_texture(None).unwrap();
        r.state(15, 0).unwrap();
        r.state(7, 1).unwrap();
        r.state(14, 1).unwrap();
        r.state(23, 2).unwrap();
        r.draw(&quad(15.5, -0.5, 16., 24., 0xff0000ff, 0.4))
            .unwrap();
        r.draw(&quad(15.5, -0.5, 16., 24., 0xffff0000, 0.8))
            .unwrap();
        r.state(7, 0).unwrap();
        r.state(27, 1).unwrap();
        r.state(19, 5).unwrap();
        r.state(20, 6).unwrap();
        for _ in 0..3 {
            r.draw(&quad(3.5, 15.5, 8., 6., 0x4000ff00, 0.)).unwrap();
        }
        r.clear(2, 0).unwrap();
        r.draw(&quad(7.5, 17.5, 2., 3., 0x80ff0000, 0.)).unwrap();
        results.push(r.readback(1).unwrap());
    }
    close(&results[1], &results[0]);
}
#[test]
fn target_copies_captures_upload_lifetime_and_validation() {
    let mut r = canvas("d3d11");
    r.clear(3, 0xff123456).unwrap();
    r.ensure_target(2, 32, 24).unwrap();
    r.copy_target(1, 2, [4, 3, 12, 11], [15, 9]).unwrap();
    let p = r.readback(2).unwrap();
    let i = (10 * 32 + 16) * 4;
    assert_eq!(&p[i..i + 4], &[0x12, 0x34, 0x56, 255]);
    assert_eq!(&p[..4], &[0; 4]);
    assert!(r.copy_target(1, 2, [-1, 0, 8, 8], [0, 0]).is_err());
    assert!(r.copy_target(1, 1, [0, 0, 8, 8], [0, 0]).is_err());
    assert!(r.upload(1, 2, 2, &[0; 4]).is_err());
    r.upload(8, 1, 1, &[255, 0, 0, 255]).unwrap();
    r.bind_texture(Some(8)).unwrap();
    r.draw(&quad(-0.5, -0.5, 4., 4., 0xffffffff, 0.)).unwrap();
    r.upload(8, 1, 1, &[0, 0, 255, 255]).unwrap();
    r.draw(&quad(7.5, -0.5, 4., 4., 0xffffffff, 0.)).unwrap();
    r.release_texture(8);
    let p = r.readback(1).unwrap();
    assert_eq!(&p[..4], &[255, 0, 0, 255]);
    assert_eq!(&p[8 * 4..8 * 4 + 4], &[0, 0, 255, 255]);
}
#[test]
fn native_wide_and_four_by_three_captures_match_vulkan() {
    for wide in [false, true] {
        let mut results = Vec::new();
        for api in ["vulkan", "d3d11"] {
            let mut r = Api::new(api).unwrap();
            r.presentation(crate::presentation::Presentation::new(wide, [1280, 720]).unwrap())
                .unwrap();
            r.scene(Some(6));
            r.target(1, 640, 480).unwrap();
            r.draw_anchored(&quad(-128., -128., 1024., 768., 0xff00ff00, 0.), Some(9))
                .unwrap();
            r.draw(&quad(0., 0., 640., 480., 0xffff0000, 0.)).unwrap();
            r.ensure_target(2, 640, 480).unwrap();
            r.copy_target(1, 2, [0, 0, 640, 480], [0, 0]).unwrap();
            results.push(r.readback(2).unwrap());
            r.ensure_target(3, 32, 24).unwrap();
            r.copy_target(1, 3, [0, 0, 32, 24], [0, 0]).unwrap();
            assert_eq!(r.readback(3).unwrap().len(), 32 * 24 * 4);
        }
        close(&results[1], &results[0]);
    }
}
#[test]
fn movie_uses_one_reusable_texture_and_presentation_stays_four_by_three() {
    let mut r = Renderer::new().unwrap();
    assert!(r.movie_frame(&[0; 4]).is_err());
    let p = [12, 34, 56, 255].repeat(640 * 480);
    r.movie_frame(&p).unwrap();
    let first = r.movie.as_ref().unwrap().clone();
    r.movie_frame(&p).unwrap();
    assert!(Arc::ptr_eq(&first, r.movie.as_ref().unwrap()));
    assert_eq!(r.gpu.readback(&first.image).unwrap(), p);
    r.movie_close();
    assert!(r.movie.is_none());
    let (v, c) = crate::presentation::Presentation::default().output([640, 480], [1280, 720], None);
    assert_eq!(v, [160., 0., 960., 720.]);
    assert_eq!(c, [160, 0, 960, 720]);
}
#[test]
fn presenter_keeps_movie_orientation_aspect_and_black_margins() {
    let gpu = gpu::Gpu::new(crate::modern::GpuPreference::Automatic).unwrap();
    let image = gpu
        .image(
            2,
            2,
            Some(&[
                255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 255,
            ]),
        )
        .unwrap();
    let dst = gpu.target(1280, 720).unwrap();
    let output = crate::presentation::Presentation::default().output([640, 480], [1280, 720], None);
    gpu.compose(&dst.color, &image, 1280, 720, output, None);
    let pixels = gpu.readback(&dst.image).unwrap();
    for (x, y, c) in [
        (0, 360, [0, 0, 0, 255]),
        (159, 360, [0, 0, 0, 255]),
        (640, 50, [255, 0, 0, 255]),
        (640, 670, [0, 0, 255, 255]),
        (1120, 360, [0, 0, 0, 255]),
    ] {
        let i = (y * 1280 + x) * 4;
        assert_eq!(&pixels[i..i + 4], &c);
    }
    // Presentation shaders must not leak into subsequent game draws.
    let mut r = canvas("d3d11");
    r.draw(&quad(-0.5, -0.5, 32., 24., 0xff00ff00, 0.)).unwrap();
    assert!(r
        .readback(1)
        .unwrap()
        .chunks_exact(4)
        .all(|p| p == [0, 255, 0, 255]));
}


#[test]
fn cached_online_frame_is_immutable_until_next_confirmed_capture() {
    let mut renderer = Renderer::new().unwrap();
    renderer.target(1, 32, 32).unwrap();
    renderer.clear(3, 0xff123456).unwrap();
    renderer.capture_online_frame(1).unwrap();
    let cached = renderer.online_frame.as_ref().unwrap().0.clone();
    renderer.clear(3, 0xffabcdef).unwrap();
    renderer.flush().unwrap();
    assert!(renderer.gpu.readback(&cached.image).unwrap().chunks_exact(4)
        .all(|pixel| pixel == [0x12, 0x34, 0x56, 255]));
    renderer.capture_online_frame(1).unwrap();
    assert!(Arc::ptr_eq(&cached, &renderer.online_frame.as_ref().unwrap().0));
    assert!(renderer.gpu.readback(&cached.image).unwrap().chunks_exact(4)
        .all(|pixel| pixel == [0xab, 0xcd, 0xef, 255]));
}
