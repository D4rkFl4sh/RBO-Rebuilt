//! Synthetic CPU-only projection workloads. No window, assets or game state.
use super::*;
use std::time::Instant;

const PLAN: [[[u8; 2]; 3]; 3] = [
    [[20, 1], [24, 2], [0, 16]],
    [[21, 1], [17, 0], [25, 2]],
    [[22, 1], [18, 0], [26, 2]],
];
const SRC: u32 = 0x1100;
const DST: u32 = 0x1200;
const PTR: u32 = 0x1300;
const LIMIT: u32 = 0x1304;
const Y: u32 = 0x1308;
const SCALE: u32 = 0x1310;

fn fixture() -> Machine {
    let mut mem = Memory::default();
    mem.map(0x1000, 1024, Permission::ReadWrite, "projection", &[])
        .unwrap();
    for (addr, value) in [
        (PTR, 0x1000),
        (LIMIT, 1f32.to_bits()),
        (Y, 240),
        (Y + 4, 320),
        (SCALE, 500),
        (0x1038, 500f32.to_bits()),
    ] {
        mem.write32(addr, value).unwrap();
    }
    let mut m = Machine::from_image(mem, vec![], b"", false).unwrap();
    m.budget = u64::MAX;
    m
}

#[test]
fn paired_axes_match_separate_operations() {
    let (mut a, mut b) = (fixture(), fixture());
    rbo_numeric_x87::compiled_slice(|| {
        for i in 0..240u32 {
            for m in [&mut a, &mut b] {
                m.regs[1] = DST;
                m.regs[2] = u32::MAX - i;
                m.regs[6] = i;
                m.flags = 0xad7;
                m.fpu.control = 0x7f | [0, 0x200, 0x300][(i % 3) as usize] | ((i as u16 % 4) << 10);
                m.fpu.status = 0x4700 | ((i as u16 & 1) << 5);
                m.fpu.fld32((1.25 + i as f32).to_bits()).unwrap();
                m.memory.write32(DST, (i as f32 * 3.75).to_bits()).unwrap();
                m.memory
                    .write32(DST + 4, (-0.125 * i as f32).to_bits())
                    .unwrap();
                m.budget = m.steps + 20;
            }
            axes(&mut a);
            assert!(b.try_project_xy32(Y, SCALE, PTR).unwrap());
            let snapshot = |m: &Machine| {
                (
                    m.regs,
                    m.flags,
                    m.steps,
                    m.pc,
                    m.fpu.status,
                    m.fpu.top_bits().unwrap(),
                    m.memory.read(DST, 8).unwrap().to_vec(),
                )
            };
            assert_eq!(snapshot(&a), snapshot(&b));
            a.fpu.fstp32().unwrap();
            b.fpu.fstp32().unwrap();
        }
    });
}

#[test]
fn paired_axes_decline_without_partial_stores() {
    for case in 0..7 {
        let mut m = fixture();
        m.regs[1] = DST;
        m.fpu.fld32(3f32.to_bits()).unwrap();
        m.memory.write32(DST, 1f32.to_bits()).unwrap();
        match case {
            0 => m.budget = 19,
            1 => m.regs[1] = Y,
            2 => m.regs[1] = SCALE - 4,
            3 => m.regs[1] = PTR,
            4 => m.memory.write32(DST + 4, 0x7fc12345).unwrap(),
            5 => m.memory.release_range(PTR, 4).unwrap(),
            _ => m.regs[1] = u32::MAX - 3,
        }
        let snapshot = |m: &Machine| {
            (
                m.regs,
                m.flags,
                m.steps,
                m.pc,
                m.fpu.status,
                m.fpu.top_bits().unwrap(),
                m.memory.read(DST, 8).unwrap().to_vec(),
            )
        };
        let old = snapshot(&m);
        assert!(!m.try_project_xy32(Y, SCALE, PTR).unwrap());
        assert_eq!(old, snapshot(&m));
    }
}

#[test]
fn vertex_rows_match_individual_x87_stores() {
    let mut m = fixture();
    rbo_numeric_x87::compiled_slice(|| {
        for (i, (mat, xyz, _)) in inputs(240, 1, 1).into_iter().enumerate() {
            let mut words = [0; 32];
            words[..3].copy_from_slice(&xyz);
            words[16..27].copy_from_slice(&mat);
            let rows = PLAN.map(|row| row.map(|p| p.map(|k| words[k as usize])));
            m.fpu.control = 0x7f | [0, 0x200, 0x300][i % 3] | ((i as u16 % 4) << 10);
            m.fpu.status = 0x4700 | ((i as u16 & 1) << 5);
            let mut reference = m.fpu.clone();
            let z = 500f32.to_bits();
            let t = (500. + (i % 100) as f32).to_bits();
            let expected = [
                reference.try_sum_products32(&rows[0]).unwrap(),
                reference.try_sum_products32(&rows[1]).unwrap(),
                reference.try_depth_store_compare32(&rows[2], z, t).unwrap(),
            ];
            assert_eq!(m.fpu.try_vertex_transform32(&rows, z, t), Some(expected));
            assert_eq!(m.fpu.status, reference.status);
        }
    });
}

fn axes(m: &mut Machine) {
    assert!(m
        .try_project_axis32(&[0x40f843; 11], Y + 4, DST, SCALE, None, true)
        .unwrap());
    assert!(m
        .try_project_axis32(&[0x40f862; 9], Y, DST + 4, SCALE, Some(PTR), false)
        .unwrap());
}

// Each input is prepared before timing. Rotate and scale a quad for each
// actor part / fragment. Particles have a single point. Alpha is payload only.
fn inputs(count: usize, parts: usize, corners: usize) -> Vec<([u32; 11], [u32; 3], u8)> {
    let mut v = Vec::new();
    for i in 0..count * parts {
        let (s, c) = (i as f32 * 0.017).sin_cos();
        let k = 0.5 + (i % 32) as f32 / 32.0;
        let matrix = [c * k, s * k, 0., 0., -s * k, c * k, 0., 0., 0., 0., 1.].map(f32::to_bits);
        for j in 0..corners {
            let xyz = [
                (i % 640) as f32 + (j % 2) as f32 * 8.,
                (i % 480) as f32 + (j / 2) as f32 * 8.,
                (i % 100) as f32 + 1.,
            ];
            v.push((matrix, xyz.map(f32::to_bits), 255 - (i % 256) as u8));
        }
    }
    v
}

#[test]
#[ignore = "release projection stress test"]
fn bench_projection_stress() {
    let mut m = fixture();
    for (name, n, parts, corners) in [
        ("actors", 512, 8, 4),
        ("fragments", 1024, 1, 4),
        ("particles", 2048, 1, 1),
    ] {
        let data = inputs(n, parts, corners);
        let mut times = [Vec::new(), Vec::new()];
        let mut expected = None;
        for trial in 0..35 {
            for pass in 0..2 {
                let path = (trial + pass) % 2;
                let mut hash = 0u64;
                let start = Instant::now();
                rbo_numeric_x87::compiled_slice(|| {
                    for (matrix, xyz, alpha) in &data {
                        for (addr, values) in [(0x1000, &matrix[..]), (SRC, &xyz[..])] {
                            for (w, val) in m
                                .memory
                                .writable_bytes(addr, values.len() * 4)
                                .unwrap()
                                .chunks_exact_mut(4)
                                .zip(values)
                            {
                                w.copy_from_slice(&val.to_le_bytes());
                            }
                        }
                        m.regs[1] = DST;
                        m.regs[2] = SRC;
                        m.regs[6] = 4;
                        assert!(m
                            .try_vertex_depth32(&[0x40f818; 35], &PLAN, PTR, LIMIT)
                            .unwrap());
                        m.fpu.fld32(m.memory.read32(DST + 8).unwrap()).unwrap();
                        if path == 0 {
                            axes(&mut m);
                        } else {
                            assert!(m.try_project_xy32(Y, SCALE, PTR).unwrap());
                        }
                        m.fpu.fstp32().unwrap();
                        hash = hash.rotate_left(7)
                            ^ u64::from_le_bytes(
                                m.memory.read(DST, 8).unwrap().try_into().unwrap(),
                            )
                            ^ u64::from(*alpha);
                        std::hint::black_box(&m);
                    }
                });
                let elapsed = start.elapsed().as_nanos();
                assert_eq!(*expected.get_or_insert(hash), hash);
                if trial >= 4 {
                    times[path].push(elapsed);
                }
            }
        }
        for t in &mut times {
            t.sort_unstable();
        }
        println!(
            "{name} vertices={} ns/tick separate_xy={} paired_xy={} digest={:016x}",
            data.len(),
            times[0][15],
            times[1][15],
            expected.unwrap()
        );
    }
}

const fn matrix_plan<const N: usize, const T: usize>() -> [[[u8; 2]; T]; N] {
    let mut plan = [[[0; 2]; T]; N];
    let mut i = 0;
    while i < N {
        let mut k = 0;
        while k < T {
            plan[i][k] = [(i / T * 4 + k) as u8, (16 + k * 4 + i % T) as u8];
            k += 1;
        }
        i += 1;
    }
    plan
}

#[test]
#[ignore = "isolated matrix and projection timing"]
fn bench_stage6_geometry() {
    let m = &mut fixture();
    m.regs[4] = super::INITIAL_SP - 32;
    for (offset, address) in [(4, DST), (8, 0x1000), (12, SRC)] {
        m.memory.write32(m.regs[4] + offset, address).unwrap();
    }
    for i in 0..16 {
        m.memory
            .write32(0x1000 + 4 * i, (0.5 + i as f32 / 7.).to_bits())
            .unwrap();
        m.memory
            .write32(SRC + 4 * i, (1.5 - i as f32 / 13.).to_bits())
            .unwrap();
    }
    for name in ["projection", "matrix4x4", "affine3x3"] {
        let mut trials = Vec::new();
        for trial in 0..12 {
            let start = Instant::now();
            rbo_numeric_x87::compiled_slice(|| {
                for _ in 0..50_000 {
                    let m = std::hint::black_box(&mut *m);
                    match name {
                        "projection" => {
                            m.regs[1] = DST;
                            m.memory.write32(DST, 125f32.to_bits()).unwrap();
                            m.memory.write32(DST + 4, 25f32.to_bits()).unwrap();
                            m.fpu.fld32(42f32.to_bits()).unwrap();
                            assert!(m.try_project_xy32(Y, SCALE, PTR).unwrap());
                            m.fpu.fstp32().unwrap();
                        }
                        "matrix4x4" => assert!(m
                            .try_matrix4x4_products32(&[0x4103e3; 196], &matrix_plan::<16, 4>())
                            .unwrap()),
                        _ => assert!(m
                            .try_affine3x3_products32(&[0x410676; 85], &matrix_plan::<9, 3>())
                            .unwrap()),
                    }
                }
            });
            if trial > 0 {
                trials.push(start.elapsed().as_nanos() as f64 / 50_000.);
            }
        }
        trials.sort_by(f64::total_cmp);
        println!("{name}: {:.2} ns/call", trials[5]);
    }
}

#[test]
fn matrix_batch_matches_independent_ordered_stores() {
    fn compare<const N: usize, const T: usize>() {
        for precision in [0, 0x200, 0x300] {
            for rounding in [0, 0x400, 0x800, 0xc00] {
                let mut reference = crate::x87::X87State::default();
                reference.control = 0x7f | precision | rounding;
                reference.status = 0x4700;
                let mut batch = reference.clone();
                let mut input = std::array::from_fn(|i| ((i as f32 - 15.0) / 13.0).to_bits());
                input[0] = (-0.0f32).to_bits();
                let plan = matrix_plan::<N, T>();
                let expected = plan.map(|row| {
                    let pairs = row.map(|p| p.map(|i| input[i as usize]));
                    reference.try_sum_products32(&pairs).unwrap()
                });
                assert_eq!(
                    batch.try_matrix_product_rows32(&input, &plan),
                    Some(expected)
                );
                assert_eq!(batch.status, reference.status);
                assert!(batch.is_empty());
            }
        }
    }
    rbo_numeric_x87::compiled_slice(|| {
        compare::<9, 3>();
        compare::<16, 4>();
    });
}

// Independent lowering of the reviewed 0045F9DA compare and adjacent branches.
fn counter_reference(m: &mut Machine) -> Result<u32> {
    m.tick(0x45f9da)?;
    m.regs[6] = m.memory.read32(m.regs[4].wrapping_add(16))?;
    m.tick(0x45f9de)?;
    m.regs[2] = m.memory.read32(m.regs[4].wrapping_add(20))?;
    m.tick(0x45f9e2)?;
    m.regs[1] = m.regs[6];
    m.tick(0x45f9e4)?;
    m.regs[0] = m.regs[2];
    m.tick(0x45f9e6)?;
    m.regs[1] = m.add(m.regs[1], m.regs[3], 32);
    m.tick(0x45f9e8)?;
    m.regs[0] = m.adc(m.regs[0], m.regs[7], 32);
    m.tick(0x45f9ea)?;
    m.sub(m.regs[2], m.regs[0], 32);
    m.tick(0x45f9ec)?;
    if ((m.flags >> 7) ^ (m.flags >> 11)) & 1 != 0 {
        return Ok(0x45fa1b);
    }
    m.tick(0x45f9ee)?;
    if m.flags & 64 == 0 {
        return Ok(0x45f9f4);
    }
    m.tick(0x45f9f0)?;
    m.sub(m.regs[6], m.regs[1], 32);
    m.tick(0x45f9f2)?;
    Ok(if m.flags & 65 != 0 {
        0x45fa1b
    } else {
        0x45f9f4
    })
}

#[test]
fn counter_interval_matches_signed_high_and_unsigned_low_branches() {
    let (mut scalar, mut fused) = (fixture(), fixture());
    let words = [0, 1, 0x7fffffff, 0x80000000, 0xfffffffe, 0xffffffff];
    for lo in words {
        for hi in words {
            for delta_lo in words {
                for delta_hi in words {
                    for m in [&mut scalar, &mut fused] {
                        m.regs = [0, 0, 0, delta_lo, 0x1100, 0, 0, delta_hi];
                        m.memory.write32(0x1110, lo).unwrap();
                        m.memory.write32(0x1114, hi).unwrap();
                    }
                    let target = counter_reference(&mut scalar).unwrap();
                    assert_eq!(fused.try_counter_interval_compare(), Some(target));
                    assert_eq!(
                        (fused.regs, fused.flags, fused.steps, fused.pc),
                        (scalar.regs, scalar.flags, scalar.steps, scalar.pc)
                    );
                }
            }
        }
    }
    for (sp, budget) in [
        (0x1100, fused.steps + 7),
        (0xfffffff8, u64::MAX),
        (0x13ec, u64::MAX),
    ] {
        fused.regs[4] = sp;
        fused.budget = budget;
        let state = (fused.regs, fused.steps, fused.flags, fused.pc);
        assert_eq!(fused.try_counter_interval_compare(), None);
        assert_eq!((fused.regs, fused.steps, fused.flags, fused.pc), state);
    }
}

#[test]
#[ignore = "isolated timer compare benchmark"]
fn bench_counter_interval() {
    let mut m = fixture();
    m.regs[4] = 0x1100;
    m.memory.write32(0x1110, 0xfffffff0).unwrap();
    m.memory.write32(0x1114, 0x7fffffff).unwrap();
    let mut samples = [Vec::new(), Vec::new()];
    for trial in 0..12 {
        for pass in 0..2 {
            let mode = (trial + pass) % 2;
            let start = Instant::now();
            for i in 0..200_000 {
                m.regs[3] = i & 31;
                m.regs[7] = if i % 2 == 0 { 0 } else { 0xffffffff };
                let m = std::hint::black_box(&mut m);
                std::hint::black_box(if mode == 0 {
                    counter_reference(m).unwrap()
                } else {
                    m.try_counter_interval_compare().unwrap()
                });
            }
            if trial > 0 {
                samples[mode].push(start.elapsed().as_nanos() as f64 / 200_000.);
            }
        }
    }
    for times in &mut samples {
        times.sort_by(f64::total_cmp);
    }
    println!(
        "timer ns/call scalar={:.2} grouped={:.2}",
        samples[0][5], samples[1][5]
    );
}

#[test]
fn scratch_affine_ignores_padding_and_keeps_ordered_x87_state() {
    let mut m = fixture();
    m.memory
        .map(
            0x808ccc,
            44,
            Permission::ReadWrite,
            "scratch matrix",
            &[0x5a; 44],
        )
        .unwrap();
    m.regs[4] = 0x1300;
    for (offset, address) in [(4, DST), (8, 0x1000), (12, SRC)] {
        m.memory.write32(0x1300 + offset, address).unwrap();
    }
    let mut input = [0; 32];
    for (base, offset) in [(0x1000, 0), (SRC, 16)] {
        for i in 0..11 {
            let word = if i % 4 == 3 {
                0x7fc11111
            } else {
                ((i + offset) as f32 / 13.0 - 1.0).to_bits()
            };
            m.memory.write32(base + i as u32 * 4, word).unwrap();
            input[offset + i] = word;
        }
    }
    let plan = matrix_plan::<9, 3>();
    let rows = plan.map(|row| row.map(|pair| pair.map(|i| input[i as usize])));
    let mut reference = m.fpu.clone();
    let expected = reference.try_product_rows32(&rows).unwrap();
    assert!(m.try_scratch_affine3x3(&[0x41052c; 84], &plan).unwrap());
    assert_eq!(
        (m.regs[0], m.regs[1], m.steps, m.pc, m.dot_statistics()),
        (DST, SRC, 84, 0x41052c, [9, 9])
    );
    assert_eq!(m.fpu.status, reference.status);
    for i in 0..11 {
        let word = if i % 4 == 3 {
            0x5a5a5a5a
        } else {
            expected[i / 4 * 3 + i % 4]
        };
        assert_eq!(m.memory.read32(0x808ccc + i as u32 * 4).unwrap(), word);
    }
}

#[test]
fn checked_copy_preserves_padding_and_residual_registers() {
    let mut m = fixture();
    m.memory.map(0x808ccc, 44, Permission::ReadWrite, "copy", &[0x40;44]).unwrap();
    m.memory.write32(0x808ccc+36, 1).unwrap();
    m.memory.write32(0x808ccc+40, 2).unwrap();
    m.regs[0] = 0x808ccc + 4;
    assert!(!m.try_affine_copy_return());
    m.regs[0] = DST;
    m.fpu.status = 0x2220;
    m.budget = 18;
    assert!(!m.try_affine_copy_return());
    m.budget = 19;
    assert!(m.try_affine_copy_return());
    assert_eq!((m.regs[1], m.regs[2], m.pc, m.fpu.status), (1,2,0x410582,0x2020));
    for offset in [0,16,32] {
        assert_eq!(m.memory.read(DST+offset,12).unwrap(),m.memory.read(0x808ccc+offset,12).unwrap());
        assert_eq!(m.memory.read32(DST+offset+12).unwrap(),0);
    }
}

#[test]
fn conversion_return_preserves_all_frame_bytes() {
    let (mut a, mut b) = (fixture(), fixture());
    for value in [-1.5f32, 0.0, -0.0, 1234.5, -1024.0] {
        for m in [&mut a, &mut b] {
            m.regs[4] = INITIAL_SP;
            m.memory.write32(INITIAL_SP, 0x456789).unwrap();
            m.fpu.fld32(value.to_bits()).unwrap();
        }
        assert!(a.try_truncate_i64_frame(&[0x470132;16]).unwrap());
        assert_eq!(b.try_truncate_return(), Some(a.pop32().unwrap()));
        assert_eq!((a.regs,a.flags,a.steps,a.pc,a.fpu.status),(b.regs,b.flags,b.steps,b.pc,b.fpu.status));
        assert_eq!(a.memory.read(INITIAL_SP-16,20).unwrap(),b.memory.read(INITIAL_SP-16,20).unwrap());
    }
}

fn offset_fixture() -> Machine {
    let mut m = fixture();
    m.memory.write32(PTR, 0x1000).unwrap();
    m.memory.write32(0x1030, 26.25f32.to_bits()).unwrap();
    m.memory.write32(0x1034, (-12.5f32).to_bits()).unwrap();
    m.memory.write32(0x1038, 17.75f32.to_bits()).unwrap();
    m.regs[0] = 0x1000;
    m.regs[1] = DST + 32;
    m
}

fn separate_offsets(m: &mut Machine) {
    assert!(m
        .try_project_offset32(
            &[0x40f887; 10],
            Y + 4,
            0x1030,
            0x1038,
            SCALE,
            DST,
            Some(PTR)
        )
        .unwrap());
    assert!(m
        .try_project_offset32(&[0x40f8a5; 9], Y + 4, 0x1034, 0x1038, SCALE, DST + 4, None)
        .unwrap());
}

#[test]
fn combined_projection_matches_two_passes_and_declines_atomically() {
    let (mut a, mut b) = (offset_fixture(), offset_fixture());
    rbo_numeric_x87::compiled_slice(|| {
        for i in 0..240u32 {
            for m in [&mut a, &mut b] {
                m.regs[1] = DST;
                m.regs[2] = u32::MAX - i;
                m.regs[6] = i;
                m.flags = 0xad7;
                m.fpu.control = 0x7f | [0, 0x200, 0x300][(i % 3) as usize] | ((i as u16 % 4) << 10);
                m.fpu.status = 0x4700 | ((i as u16 & 1) << 5);
                m.fpu.fld32((1.25 + i as f32).to_bits()).unwrap();
                m.memory.write32(DST, (i as f32 * 3.75).to_bits()).unwrap();
                m.memory.write32(DST + 4, (-0.125 * i as f32).to_bits()).unwrap();
                m.budget = m.steps + 40;
            }
            assert!(a.try_project_xy32(Y, SCALE, PTR).unwrap());
            a.tick(0x40f864).unwrap();
            a.fpu.store_register(0, true).unwrap();
            assert!(a.try_project_offsets32(Y+4, SCALE, PTR).unwrap());
            assert!(b.try_project_translated32(Y, SCALE, PTR));
            assert_eq!(a.memory.read(DST, 8).unwrap(), b.memory.read(DST, 8).unwrap());
            assert_eq!((a.regs,a.flags,a.steps,a.pc,a.fpu.status), (b.regs,b.flags,b.steps,b.pc,b.fpu.status));
            assert!(b.fpu.is_empty());
        }
    });
    b.fpu.fld32(1f32.to_bits()).unwrap();
    b.regs[1] = DST;
    b.budget = b.steps + 40;
    b.memory.write32(0x1038, 0).unwrap();
    let before = (b.regs,b.flags,b.steps,b.pc,b.fpu.status,b.fpu.top_bits().unwrap());
    let bytes = b.memory.read(DST, 8).unwrap().to_vec();
    assert!(!b.try_project_translated32(Y, SCALE, PTR));
    assert_eq!(before, (b.regs,b.flags,b.steps,b.pc,b.fpu.status,b.fpu.top_bits().unwrap()));
    assert_eq!(bytes.as_slice(), b.memory.read(DST, 8).unwrap());
}

#[test]
fn paired_offsets_match_separate_stores_and_state() {
    let (mut a, mut b) = (offset_fixture(), offset_fixture());
    rbo_numeric_x87::compiled_slice(|| {
        for i in 0..240 {
            for m in [&mut a, &mut b] {
                m.fpu.control = 0x7f | [0, 0x200, 0x300][i % 3] | ((i as u16 % 4) << 10);
                m.fpu.status = 0x4700 | ((i as u16 & 1) << 5);
                m.memory
                    .write32(DST, ((i as f32 - 120.) / 3.).to_bits())
                    .unwrap();
                m.memory
                    .write32(DST + 4, (-0.125 * i as f32).to_bits())
                    .unwrap();
                m.memory
                    .write32(
                        0x1038,
                        (1.25 + i as f32)
                            .copysign(if i % 2 == 0 { 1. } else { -1. })
                            .to_bits(),
                    )
                    .unwrap();
                m.budget = m.steps + 19;
            }
            separate_offsets(&mut a);
            assert!(b.try_project_offsets32(Y + 4, SCALE, PTR).unwrap());
            let state = |m: &Machine| {
                (
                    m.regs,
                    m.flags,
                    m.steps,
                    m.pc,
                    m.fpu.status,
                    m.fpu.len(),
                    m.memory.read(DST, 8).unwrap().to_vec(),
                )
            };
            assert_eq!(state(&a), state(&b));
        }
    });
    for scenario in 0..7 {
        let mut m = offset_fixture();
        match scenario {
            0 => m.budget = 18,
            1 => m.memory.write32(PTR, 0x1010).unwrap(),
            2 => m.regs[1] = 0x1034 + 32,
            3 => m.regs[1] = PTR + 32,
            4 => m.memory.write32(DST + 4, 0x7fc00000).unwrap(),
            5 => m.memory.release_range(0x1038, 4).unwrap(),
            _ => m.memory.write32(0x1034, 1).unwrap(),
        }
        let before = (
            m.regs,
            m.flags,
            m.steps,
            m.pc,
            m.fpu.status,
            m.memory.read(DST, 8).unwrap().to_vec(),
        );
        assert!(!m.try_project_offsets32(Y + 4, SCALE, PTR).unwrap());
        assert_eq!(
            (
                m.regs,
                m.flags,
                m.steps,
                m.pc,
                m.fpu.status,
                m.memory.read(DST, 8).unwrap().to_vec()
            ),
            before
        );
    }
}

#[test]
#[ignore = "isolated vertex translation timing"]
fn bench_paired_offsets() {
    let mut m = offset_fixture();
    let mut samples = [Vec::new(), Vec::new()];
    for trial in 0..16 {
        for mode in [trial % 2, 1 - trial % 2] {
            let start = Instant::now();
            rbo_numeric_x87::compiled_slice(|| {
                for i in 0..50_000 {
                    m.memory.write32(DST, (i as f32 / 32.).to_bits()).unwrap();
                    m.memory
                        .write32(DST + 4, (i as f32 / -64.).to_bits())
                        .unwrap();
                    let m = std::hint::black_box(&mut m);
                    if mode == 0 {
                        separate_offsets(m);
                    } else {
                        assert!(m.try_project_offsets32(Y + 4, SCALE, PTR).unwrap());
                    }
                }
            });
            if trial >= 3 {
                samples[mode].push(start.elapsed().as_nanos() as f64 / 50_000.);
            }
        }
    }
    for set in &mut samples {
        set.sort_by(f64::total_cmp);
    }
    println!(
        "offsets ns per vertex separate={:.2} paired={:.2}",
        samples[0][6], samples[1][6]
    );
}

fn frame_record_fixture() -> Machine {
    let mut m = fixture();
    m.memory
        .map(
            0x269a580,
            8,
            Permission::ReadWrite,
            "frame record base",
            &[],
        )
        .unwrap();
    m.memory.write32(0x269a584, 0x1100).unwrap();
    m.memory.write32(0x1110 + 8, 8).unwrap();
    m.memory.write32(0x1110 + 12, 0x1200).unwrap();
    m.memory.write32(0x1200, 7).unwrap();
    m.regs[3] = 0;
    m.regs[4] = INITIAL_SP - 64;
    m.regs[6] = 16;
    m
}

// Match the old head and slot branches for the first active entry.
fn live_record_reference(m: &mut Machine, probe: bool) -> u32 {
    if probe {
        let stack = m.regs[4];
        assert!(m
            .scan_idle_records32(
                0x269a584,
                0x269a580,
                stack + 20,
                stack + 24,
                0x45cb9c,
                0x45cab6,
                0x45cba2
            )
            .is_none());
    }
    m.tick(0x45cab6).unwrap();
    m.regs[1] = m.memory.read32(0x269a584).unwrap();
    m.tick(0x45cabc).unwrap();
    m.regs[7] = m.logic(0, 32);
    m.tick(0x45cabe).unwrap();
    m.regs[6] = m.add(m.regs[6], m.regs[1], 32);
    m.tick(0x45cac0).unwrap();
    m.sub(m.memory.read32(m.regs[6] + 8).unwrap(), m.regs[3], 32);
    m.tick(0x45cac3).unwrap();
    assert_ne!(m.flags & 64, 64);
    if probe {
        assert!(m
            .scan_empty_i32_slots(
                m.regs[6] + 8,
                m.regs[6] + 12,
                7,
                0,
                2,
                0x45cb7b,
                0x45cac9,
                0x45cb81
            )
            .is_none());
    }
    m.tick(0x45cac9).unwrap();
    m.regs[2] = m.memory.read32(m.regs[6] + 12).unwrap();
    m.tick(0x45cacc).unwrap();
    m.regs[0] = m.memory.read32(m.regs[2]).unwrap();
    m.tick(0x45cacf).unwrap();
    m.sub(m.regs[0], u32::MAX, 32);
    m.tick(0x45cad2).unwrap();
    assert_ne!(m.flags & 64, 64);
    0x45cad8
}

#[test]
fn first_live_slot_preserves_callback_inputs() {
    for (count, compare) in [(1, 0), (8, 2), (4097, 0), (0x7fffffff, 0x80000000)] {
        for slot in [0, 1, 17, 0x7fffffff, 0x80000000, 0xfffffffe] {
            let (mut a, mut b) = (frame_record_fixture(), frame_record_fixture());
            for m in [&mut a, &mut b] {
                m.memory.write32(0x1118, count).unwrap();
                m.memory.write32(0x1200, slot).unwrap();
                m.regs[3] = compare;
                m.flags = 0xed7;
                m.budget = 9;
            }
            assert_eq!(
                b.try_frame_record_head(),
                Some(live_record_reference(&mut a, false))
            );
            assert_eq!(
                (b.regs, b.flags, b.steps, b.pc),
                (a.regs, a.flags, a.steps, a.pc)
            );
        }
    }
    for scenario in 0..5 {
        let mut m = frame_record_fixture();
        match scenario {
            0 => m.budget = 8,
            1 => m.memory.write32(0x1200, u32::MAX).unwrap(),
            2 => m.regs[3] = 8,
            3 => m.memory.release_range(0x1200, 4).unwrap(),
            _ => m.regs[6] = u32::MAX,
        }
        let before = (m.regs, m.flags, m.steps, m.pc);
        assert_eq!(m.try_frame_record_head(), None);
        assert_eq!((m.regs, m.flags, m.steps, m.pc), before);
    }
}

#[test]
#[ignore = "isolated record head benchmark"]
fn bench_live_record_head() {
    let mut m = frame_record_fixture();
    let mut samples = [Vec::new(), Vec::new()];
    for trial in 0..14 {
        for path in [trial % 2, 1 - trial % 2] {
            let start = Instant::now();
            for i in 0..100_000 {
                m.regs[6] = 16;
                m.memory.write32(0x1200, i).unwrap();
                let m = std::hint::black_box(&mut m);
                let next = if path == 0 {
                    live_record_reference(m, true)
                } else {
                    m.try_frame_record_head().unwrap()
                };
                std::hint::black_box(next);
            }
            if trial >= 3 {
                samples[path].push(start.elapsed().as_nanos() as f64 / 100_000.);
            }
        }
    }
    for times in &mut samples {
        times.sort_by(f64::total_cmp);
    }
    println!(
        "first live slot scalar={:.2} ns grouped={:.2} ns",
        samples[0][5], samples[1][5]
    );
}

#[test]
fn live_slot_continuation_preserves_empty_scan_and_partial_budget() {
    let (mut scalar, mut grouped) = (frame_record_fixture(), frame_record_fixture());
    for m in [&mut scalar, &mut grouped] {
        m.regs[6] = 0x1110;
        m.regs[7] = 3;
        m.memory.write32(0x120c, 17).unwrap();
        m.flags = 0xed7;
        m.budget = 4;
    }
    scalar.tick(0x45cac9).unwrap();
    scalar.regs[2] = scalar.memory.read32(0x111c).unwrap();
    scalar.tick(0x45cacc).unwrap();
    scalar.regs[0] = scalar.memory.read32(0x120c).unwrap();
    scalar.tick(0x45cacf).unwrap();
    scalar.sub(scalar.regs[0], u32::MAX, 32);
    scalar.tick(0x45cad2).unwrap();
    let snapshot = |m: &Machine| (m.regs, m.flags, m.steps, m.pc);
    assert_eq!(grouped.try_frame_slot(), Some(0x45cad8));
    assert_eq!(snapshot(&grouped), snapshot(&scalar));
    grouped.budget = grouped.steps + 3;
    let before = snapshot(&grouped);
    assert_eq!(grouped.try_frame_slot(), None);
    assert_eq!(snapshot(&grouped), before);

    for m in [&mut scalar, &mut grouped] {
        m.memory.write(0x1200, &[255; 32]).unwrap();
        m.regs[7] = 0;
        m.budget = u64::MAX;
    }
    let expected =
        scalar.scan_empty_i32_slots(0x1118, 0x111c, 7, 0, 2, 0x45cb7b, 0x45cac9, 0x45cb81);
    assert_eq!(expected, Some(0x45cb81));
    assert_eq!(grouped.try_frame_slot(), expected);
    assert_eq!(snapshot(&grouped), snapshot(&scalar));
}

fn empty_frame_fixture(allocated: bool) -> Machine {
    let mut m = frame_record_fixture();
    m.memory.write32(0x269a580, 8).unwrap();
    m.memory.write(0x1200, &[255; 32]).unwrap();
    for i in 0..8 {
        m.memory
            .write32(0x1108 + 32 * i, if allocated { 8 } else { 0 })
            .unwrap();
        m.memory.write32(0x110c + 32 * i, 0x1200).unwrap();
    }
    m
}

#[test]
#[ignore = "before/after traversal and source vertex benchmark"]
fn bench_stage6_followup() {
    for (label, allocated) in [("empty-records", false), ("allocated-empty", true)] {
        let mut m = empty_frame_fixture(allocated);
        let stack = m.regs[4];
        for path in [0, 1] {
            let mut samples = Vec::new();
            for trial in 0..11 {
                let start = Instant::now();
                for _ in 0..100_000 {
                    m.regs[0] = 8;
                    m.regs[6] = 0;
                    m.memory.write(stack + 20, &[0; 8]).unwrap();
                    let m = std::hint::black_box(&mut m);
                    let next = if path == 0 {
                        m.scan_idle_records32(
                            0x269a584,
                            0x269a580,
                            stack + 20,
                            stack + 24,
                            0x45cb9c,
                            0x45cab6,
                            0x45cba2,
                        )
                    } else {
                        m.try_frame_record_head()
                    };
                    assert_eq!(next, Some(0x45cba2));
                }
                if trial > 1 {
                    samples.push(start.elapsed().as_nanos() as f64 / 100_000.);
                }
            }
            samples.sort_by(f64::total_cmp);
            println!("{label} path={path} median={:.2}", samples[4]);
        }
    }
    for path in [0, 1] {
        let mut samples = Vec::new();
        let mut m = fixture();
        for trial in 0..12 {
            let start = Instant::now();
            rbo_numeric_x87::compiled_slice(|| {
                for _ in 0..50_000 {
                    let m = std::hint::black_box(&mut m);
                    m.regs[1] = SRC;
                    m.regs[2] = DST;
                    m.regs[6] = 4;
                    m.memory.write32(DST, 123.5f32.to_bits()).unwrap();
                    m.memory.write32(DST + 4, (-35.25f32).to_bits()).unwrap();
                    m.fpu.fld32(42f32.to_bits()).unwrap();
                    if path == 0 {
                        source_projection_reference(m);
                    } else {
                        assert!(m.try_project_source_xy32(Y, SCALE).unwrap());
                    }
                }
            });
            if trial > 0 {
                samples.push(start.elapsed().as_nanos() as f64 / 50_000.);
            }
        }
        samples.sort_by(f64::total_cmp);
        println!("source-projection path={path} median={:.2}", samples[5]);
    }
}

fn source_projection_reference(m: &mut Machine) {
    use crate::x87::Binary;
    let vertex = m.regs[2];
    for (index, origin, pcs) in [
        (
            0,
            Y + 4,
            &[
                0x40f74d, 0x40f753, 0x40f75b, 0x40f75e, 0x40f760, 0x40f766, 0x40f768, 0x40f76b,
            ],
        ),
        (
            4,
            Y,
            &[
                0x40f76d, 0x40f773, 0x40f776, 0x40f778, 0x40f77a, 0x40f780, 0x40f782, 0x40f785,
            ],
        ),
    ] {
        m.tick(pcs[0]).unwrap();
        m.fpu
            .fild32(m.memory.read32(origin).unwrap() as i32)
            .unwrap();
        m.tick(pcs[1]).unwrap();
        m.fpu
            .fld32(m.memory.read32(vertex + index).unwrap())
            .unwrap();
        if index == 0 {
            m.tick(0x40f755).unwrap();
            m.regs[1] = m.add(m.regs[1], 32, 32);
            m.tick(0x40f758).unwrap();
            m.regs[2] = m.add(m.regs[2], 32, 32);
        }
        m.tick(pcs[2]).unwrap();
        m.fpu
            .binary_register(0, 1, Binary::Subtract, false, false)
            .unwrap();
        if index == 0 {
            m.tick(0x40f75d).unwrap();
            m.regs[6] = m.dec(m.regs[6], 32);
        }
        m.tick(pcs[3]).unwrap();
        m.fpu
            .binary_register(0, 2, Binary::Divide, false, false)
            .unwrap();
        m.tick(pcs[4]).unwrap();
        m.fpu
            .integer_binary(m.memory.read32(SCALE).unwrap() as i32, Binary::Multiply)
            .unwrap();
        m.tick(pcs[5]).unwrap();
        m.fpu
            .binary_register(0, 1, Binary::Add, false, false)
            .unwrap();
        m.tick(pcs[6]).unwrap();
        m.fstp32(vertex + index).unwrap();
        m.tick(pcs[7]).unwrap();
        m.fpu.store_register(0, true).unwrap();
    }
    m.tick(0x40f787).unwrap();
    m.fpu.store_register(0, true).unwrap();
}

#[test]
fn source_xy_matches_original_order_and_pops_depth() {
    let (mut a, mut b) = (fixture(), fixture());
    rbo_numeric_x87::compiled_slice(|| {
        for i in 0..240u32 {
            for m in [&mut a, &mut b] {
                m.regs[1] = u32::MAX - i;
                m.regs[2] = DST;
                m.regs[6] = i;
                m.fpu.control = 0x7f | [0, 0x200, 0x300][(i % 3) as usize] | ((i as u16 % 4) << 10);
                m.fpu.status = 0x6f20;
                m.fpu.fld32((i as f32 + 1.25).to_bits()).unwrap();
                m.memory.write32(DST, (i as f32 / 7.).to_bits()).unwrap();
                m.memory
                    .write32(DST + 4, (-35.25f32 - i as f32).to_bits())
                    .unwrap();
                m.budget = m.steps + 20;
            }
            source_projection_reference(&mut a);
            assert!(b.try_project_source_xy32(Y, SCALE).unwrap());
            let snap = |m: &Machine| {
                (
                    m.regs,
                    m.pc,
                    m.steps,
                    m.flags,
                    m.fpu.status,
                    m.fpu.len(),
                    m.memory.read(DST, 8).unwrap().to_vec(),
                )
            };
            assert_eq!(snap(&a), snap(&b));
        }
    });
}
