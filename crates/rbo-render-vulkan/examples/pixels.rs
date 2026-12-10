use rbo_render_vulkan::{renderer::Renderer, Result};
fn main() -> Result<()> {
    let mut renderer = Renderer::new()?;
    renderer.target(1, 64, 64)?;
    renderer.clear(3, 0xff102030)?;
    let bytes = renderer.readback(1)?;
    assert!(bytes.chunks_exact(4).all(|v| v == [0x10, 0x20, 0x30, 0xff]));
    renderer.upload(2, 2, 2, &[0xff, 0x80, 0x40, 0xff].repeat(4))?;
    renderer.bind_texture(Some(2))?;
    renderer.viewport([0, 0, 64, 64, 0f32.to_bits(), 1f32.to_bits()]);
    let mut vertices = vec![];
    for (x, y, u, v) in [
        (0f32, 0f32, 0f32, 0f32),
        (64., 0., 1., 0.),
        (0., 64., 0., 1.),
        (64., 64., 1., 1.),
    ] {
        for word in [
            x.to_bits(),
            y.to_bits(),
            0.5f32.to_bits(),
            1f32.to_bits(),
            0xffffffff,
            0,
            u.to_bits(),
            v.to_bits(),
        ] {
            vertices.extend_from_slice(&word.to_le_bytes());
        }
    }
    renderer.draw(&vertices)?;
    let bytes = renderer.readback(1)?;
    for y in 1..63 {
        for x in 1..63 {
            let i = (y * 64 + x) * 4;
            assert_eq!(&bytes[i..i + 4], &[0xff, 0x80, 0x40, 0xff]);
        }
    }
    // Real GPU blending for every factor combination used by source materials.
    renderer.upload(3, 1, 1, &[80, 120, 160, 128])?;
    renderer.bind_texture(Some(3))?;
    renderer.state(27, 1)?;
    for (src, dst) in [(1, 1), (1, 2), (5, 6), (5, 2), (10, 4), (5, 1), (1, 6)] {
        renderer.clear(3, 0xff204060)?;
        renderer.state(19, src)?;
        renderer.state(20, dst)?;
        renderer.draw(&vertices)?;
        let bytes = renderer.readback(1)?;
        let actual = &bytes[(32 * 64 + 32) * 4..(32 * 64 + 32) * 4 + 4];
        for c in 0..3 {
            let source = [80f32, 120., 160.][c] / 255.;
            let dest = [32., 64., 96.][c] / 255.;
            let sf = match src {
                1 => 0.,
                5 => 128. / 255.,
                10 => 1. - dest,
                _ => unreachable!(),
            };
            let df = match dst {
                1 => 0.,
                2 => 1.,
                4 => 1. - source,
                6 => 1. - 128. / 255.,
                _ => unreachable!(),
            };
            let expected = ((source * sf + dest * df).clamp(0., 1.) * 255.).round() as i32;
            assert!(
                (actual[c] as i32 - expected).abs() <= 1,
                "blend{src}/{dst} channel{c}: {actual:?}"
            );
        }
    }
    renderer.state(27, 0)?;
    renderer.state(15, 1)?;
    renderer.state(24, 128)?;
    for comparison in 1..=8 {
        renderer.clear(3, 0xff204060)?;
        renderer.state(25, comparison)?;
        renderer.draw(&vertices)?;
        let bytes = renderer.readback(1)?;
        let p = &bytes[(32 * 64 + 32) * 4..(32 * 64 + 32) * 4 + 4];
        let pass = matches!(comparison, 3 | 4 | 7 | 8);
        assert_eq!(&p[..3], if pass { &[80, 120, 160] } else { &[32, 64, 96] });
    }
    println!("Vulkan {}: clear4096pixels + textured quad3844interior pixels +7source blend modes +8alpha comparisons verified",renderer.name);
    Ok(())
}
