//! Own legacy-object facade over native Vulkan. No COM device pointers here.
use super::{Reply, Request, Result, Session};
use rbo_runtime::{
    com32,
    graphics::{self, RenderPlan, TexturePlan},
    services::Write,
};
use std::collections::BTreeMap;
#[derive(Default)]
pub(super) struct State {
    skill_labels_uploaded: [bool; 3],
    lobby_note_uploaded: Option<u32>,
    replay_atlas_uploaded: Option<u32>,
    information_uploaded: [Option<u32>; 8],
    memory_report:Option<std::time::Instant>,
    pub(super) online_captured: u64,
    online_presented: u64,
    textures: BTreeMap<u32, Texture>,
    // Only the current, never-bound atlas may have outstanding writes.
    pending_upload: Option<u32>,
    conversion: Option<PreparedAtlas>,
    lock: Option<(u32, u32, Option<String>)>,
    pub(super) initial: u32,
    device: u32,
    transforms: BTreeMap<u32, [u32; 16]>,
}
// Host-owned texture. Guest surface identifiers never use this token.
// Columns follow the original atlas order, including entries outside the menu.
const SKILL_COLUMNS: [[&str; 16]; 6] = [
    ["First Aid", "Play Dead", "", "Moving HP Recovery", "Fatal Blow",
     "Auto Berserk", "Sword Mastery", "Two-Handed Sword Mastery",
     "Inc. HP Recovery", "Bash", "Magnum Break", "Provoke", "Endure", "", "", ""],
    ["Arrow Crafting", "Charge Arrow", "Owl's Eye", "Vulture's Eye",
     "Double Strafe", "Arrow Shower", "Improve Concentration", "", "", "", "", "", "", "", "", ""],
    ["Energy Coat", "SP Regeneration", "Napalm Beat", "Soul Strike", "Safety Wall",
     "Stone Curse", "Sight", "Fire Bolt", "Fire Ball", "Fire Wall", "Cold Bolt",
     "Frost Diver", "Lightning Bolt", "Thunder Storm", "", ""],
    ["Cart Revolution", "Change Cart", "Crazy Uproar", "Enlarge Weight Limit",
     "Discount", "Overcharge", "Pushcart", "Item Appraisal", "Vending", "Mammonite",
     "", "", "", "", "", ""],
    ["Throw Sand", "Back Slide", "Pick Stone", "Stone Fling", "Double Attack",
     "Improve Dodge", "Steal", "Hiding", "Envenom", "Detoxify", "", "", "", "", "", ""],
    ["Holy Light", "Divine Protection", "Demon Bane", "Heal", "Cure", "Increase Agi",
     "Decrease Agi", "Signum Crucis", "Angelus", "Blessing", "Pneuma", "Aqua Benedicta",
     "Ruwach", "Teleport", "Warp Portal", ""],
];
const SKILL_LABELS: u32 = u32::MAX;

fn skill_region(vertices: &[u8]) -> Option<(usize, usize)> {
    if vertices.len() != 128 { return None; }
    let mut bounds = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
    for vertex in vertices.chunks_exact(32) {
        let u = f32::from_bits(word(vertex, 24));
        let v = f32::from_bits(word(vertex, 28));
        if !u.is_finite() || !v.is_finite() { return None; }
        bounds = [bounds[0].min(u), bounds[1].min(v), bounds[2].max(u), bounds[3].max(v)];
    }
    for scale in [1., 512.] {
        let column = (bounds[0] * scale / 256.).round() as usize;
        let row = (bounds[1] * scale / 32.).round() as usize;
        if column >= 2 || row >= 16 { continue; }
        let x = (column * 256) as f32;
        let y = (row * 32) as f32;
        if bounds.into_iter().zip([x, y, x + 256., y + 32.])
            .all(|(actual, expected)| (actual * scale - expected).abs() <= 0.51)
        {
            return Some((column, row));
        }
    }
    None
}

fn japanese_skill_atlas(texture: &Texture) -> Option<usize> {
    if word(&texture.descriptor, 12) != 512 || word(&texture.descriptor, 8) != 512 {
        return None;
    }
    const SIGNATURES: [(usize, [u64; 16]); 3] = [
        (272, [0, 68, 255, 255, 255, 255, 255, 255, 255, 255, 0, 0, 68, 255, 153, 68]),
        (16, [0, 0, 0, 0, 0, 117, 186, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (16, [0, 222, 222, 206, 255, 0, 255, 85, 255, 68, 255, 74, 186, 186, 186, 186]),
    ];
    SIGNATURES.iter().position(|&(y, expected)| matches_gray_row(texture, 9, y, expected))
}

fn matches_gray_row(texture: &Texture, x: usize, y: usize, expected: [u64; 16]) -> bool {
    let bytes_per_pixel = match word(&texture.descriptor, 84) {
        16 => 2,
        32 => 4,
        _ => return false,
    };
    let masks = [word(&texture.descriptor, 88), word(&texture.descriptor, 92), word(&texture.descriptor, 96)];
    let start = y * texture.pitch as usize + x * bytes_per_pixel;
    let Some(sample) = texture.pixels.get(start..start + 16 * bytes_per_pixel) else {
        return false;
    };
    sample.chunks_exact(bytes_per_pixel).zip(expected).all(|(pixel, value)| {
        let mut raw = [0; 4];
        raw[..bytes_per_pixel].copy_from_slice(pixel);
        let packed = u32::from_le_bytes(raw);
        masks.into_iter().all(|mask| {
            if mask == 0 { return false; }
            let shift = mask.trailing_zeros();
            let max = mask >> shift;
            let channel = (packed & mask) >> shift;
            // Allow rounding or truncation to one source-channel step.
            (u64::from(channel) * 255).abs_diff(u64::from(max) * value) <= 255
        })
    })
}

// Use the original font payload already loaded by the game. The font slot
// table is populated by 00434FE0. Check the DF_SOUW5_12 header before decoding.
fn ui_font(memory: &rbo_runtime::Memory, size: u8) -> Option<&[u8]> {
    let count = if size == 22 { 8222u16 } else { 7724u16 };
    let [lo, hi] = count.to_le_bytes();
    let expected = [lo, hi, size, 0, size, 0, 2, 4];
    const GLYPH_DATA: usize = 65_032;
    let stride = usize::from(size).pow(2) / 2;
    let slots = memory.read32(0xd7bb64).ok()?;
    (0..5).filter_map(|index| {
        let address = memory.read32(slots.checked_add(index * 8)?).ok()?;
        let header = memory.read(address, expected.len()).ok()?;
        if header != expected { return None; }
        let payload = memory.read(address, GLYPH_DATA + usize::from(count) * stride).ok()?;
        // DF and MS_G12 share a header. Distinguish their capital A.
        if size == 12 && payload[GLYPH_DATA + 157 * stride + 7] != 0x13 { return None; }
        Some(payload)
    }).next()
}

// Base ST_SEL_CHIP01..08. Two body rows distinguish the eight
// chips from each other and from other 512px UI and gameplay textures.
const INFORMATION_SIGNATURES: [[[u64; 16]; 2]; 8] = [
    [[0, 0, 117, 117, 117, 117, 117, 117, 117, 117, 117, 117, 68, 0, 0, 0], [255, 68, 186, 255, 0, 117, 255, 117, 68, 101, 255, 206, 68, 85, 255, 186]],
    [[2, 3, 5, 6, 7, 7, 7, 7, 7, 6, 5, 5, 5, 6, 6, 7], [68, 117, 186, 101, 16, 0, 0, 0, 0, 68, 255, 118, 3, 5, 5, 3]],
    [[0, 16, 170, 255, 255, 255, 255, 101, 170, 153, 117, 255, 118, 1, 68, 255], [255, 206, 68, 32, 0, 186, 255, 0, 0, 186, 255, 0, 0, 117, 255, 68]],
    [[0, 0, 255, 186, 0, 32, 255, 255, 153, 0, 68, 255, 117, 0, 117, 186], [10, 8, 5, 3, 255, 222, 68, 68, 186, 255, 117, 68, 170, 255, 68, 0]],
    [[0, 0, 238, 255, 0, 68, 255, 186, 255, 222, 186, 255, 68, 0, 255, 186], [0, 0, 0, 0, 186, 255, 68, 255, 255, 255, 255, 255, 255, 255, 186, 0]],
    [[0, 68, 255, 222, 238, 255, 206, 255, 206, 255, 153, 117, 68, 0, 186, 255], [255, 255, 255, 255, 0, 0, 68, 68, 255, 206, 238, 206, 206, 255, 0, 255]],
    [[0, 0, 137, 186, 186, 186, 186, 186, 186, 186, 186, 186, 48, 0, 0, 85], [117, 117, 186, 255, 68, 68, 255, 117, 32, 117, 117, 117, 117, 117, 117, 101]],
    [[2, 4, 5, 5, 3, 69, 255, 255, 238, 19, 4, 4, 4, 2, 137, 255], [0, 0, 0, 0, 0, 117, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255]],
];

const INFORMATION: [&str; 8] = [
    "Every adventurer must face this first trial. Learn the basics for the journey ahead.",
    "Tough monsters are waiting in the scorching desert. Stay alert or you'll become their next meal.",
    "Traps guard the resting places of the dead. This is your first big challenge. Don't let them surround you.",
    "Head for the orc village and defeat its leader to rescue the girl they captured. The burly orcs may put up a fight.",
    "Swarms of tough sea creatures will rush you. Focus your attacks and take them down quickly.",
    "Drive out the monsters beneath the city of magic. The key is dodging the swarms of poisonous mushrooms.",
    "They say no one has returned from these woods. Defeat the lord said to dwell in the maze. Good luck.",
    "Trouble! Canes are being snapped all over Prontera. Find the culprit and teach them a lesson. Watch out for dangerous monsters!",
];

fn information_chip(texture: &Texture) -> Option<usize> {
    if word(&texture.descriptor,12) != 512 || word(&texture.descriptor,8) != 512 {
        return None;
    }
    INFORMATION_SIGNATURES.iter().position(|s| {
        matches_gray_row(texture,18,141,s[0]) && matches_gray_row(texture,39,153,s[1])
    })
}

fn translated_information(texture: &Texture, font: &[u8], stage: usize) -> Option<Vec<u8>> {
    const LEFT: usize = 16;
    const RIGHT: usize = 320;
    const TOP: usize = 136;
    const BOTTOM: usize = 199;
    const FONT_CELL: usize = 12;
    const CELL_HEIGHT: usize = 13;
    const WIDTH_PERCENT: usize = 95;
    const LINE_HEIGHT: usize = 15;
    const STROKE_RADIUS: f32 = 1.5;
    const STROKE_EXTENT: isize = 2;
    const SHADOW_MARGIN: usize = 3;
    const SHADOW_OPACITY: u32 = 100;
    // Keep the clear region wide enough to erase the original Japanese,
    // but wrap the new lettering before the map's right border.
    const TEXT_RIGHT: usize = 280;
    const TEXT_WIDTH: usize = TEXT_RIGHT - LEFT;
    let mut pixels = rgba(texture).ok()?;
    let mut ink = vec![0u8; (RIGHT-LEFT)*(BOTTOM-TOP)];
    let stride = RIGHT-LEFT;
    let mut words = Vec::new();
    for text in INFORMATION[stage].split_ascii_whitespace() {
        let mut glyphs = Vec::new();
        for ch in text.bytes() {
            let code = match ch {
                b'A'..=b'Z' => 0x8260 + usize::from(ch-b'A'),
                b'a'..=b'z' => 0x8281 + usize::from(ch-b'a'),
                b'.' => 0x8144, b',' => 0x8143, b'!' => 0x8149, b'\'' => 0x8166,
                _ => return None,
            };
            let k = 8+2*(code-0x8100);
            let idx = usize::from(u16::from_le_bytes(font.get(k..k+2)?.try_into().ok()?));
            let start = 65032+idx*(FONT_CELL*FONT_CELL/2);
            let src = font.get(start..start+FONT_CELL*FONT_CELL/2)?;
            let coverage = |x:usize,y:usize| {
                let b = src[y*(FONT_CELL/2)+x/2];
                (if x%2 == 0 { b>>4 } else { b&15 })*17
            };
            let active = |c| (0..FONT_CELL).any(|r| coverage(c,r)>0);
            let first = (0..FONT_CELL).find(|&c| active(c))?;
            let last = (first..FONT_CELL).rfind(|&c| active(c))?;
            let span = last-first+1;
            let cols = (span*CELL_HEIGHT*WIDTH_PERCENT).div_ceil(FONT_CELL*100);
            let mut glyph = vec![0; CELL_HEIGHT*cols];
            for row in 0..CELL_HEIGHT {
                for col in 0..cols {
                    let mut sum = 0usize;
                    for sy in row*FONT_CELL/CELL_HEIGHT..((row+1)*FONT_CELL).div_ceil(CELL_HEIGHT) {
                        let dy = ((row+1)*FONT_CELL).min((sy+1)*CELL_HEIGHT)-(row*FONT_CELL).max(sy*CELL_HEIGHT);
                        for sx in col*span/cols..((col+1)*span).div_ceil(cols) {
                            let dx = ((col+1)*span).min((sx+1)*cols)-(col*span).max(sx*cols);
                            sum += usize::from(coverage(first+sx,sy))*dx*dy;
                        }
                    }
                    glyph[row*cols+col] = (sum*115/(FONT_CELL*span*100)).min(255) as u8;
                }
            }
            glyphs.push((cols,glyph));
        }
        words.push(glyphs);
    }
    // Measure and position glyphs in half texels so tracking does not
    // accumulate rounding errors across a line.
    const START_X: usize = 6;
    const WORD_GAP: usize = 6;
    const RIGHT_LIMIT: usize = (TEXT_WIDTH - SHADOW_MARGIN) * 2;
    let word_width = |glyphs: &[(usize, Vec<u8>)]| {
        glyphs.iter().map(|(width, _)| width * 2).sum::<usize>() + glyphs.len() - 1
    };
    let mut lines = 1;
    let mut cursor = START_X;
    for glyphs in &words {
        let needed = word_width(glyphs);
        if START_X + needed > RIGHT_LIMIT { return None; }
        if cursor + needed > RIGHT_LIMIT {
            lines += 1;
            cursor = START_X;
        }
        cursor += needed + WORD_GAP;
    }
    let pitch = if lines > 1 {
        LINE_HEIGHT.min((BOTTOM - TOP - 2 - CELL_HEIGHT - SHADOW_MARGIN) / (lines - 1))
    } else {
        LINE_HEIGHT
    };
    if pitch < 11 { return None; }
    let (mut x, mut y) = (START_X, 2);
    for glyphs in words {
        let needed = word_width(&glyphs);
        if x + needed > RIGHT_LIMIT {
            x = START_X;
            y += pitch;
        }
        for (width, glyph) in glyphs {
            for (row, src) in glyph.chunks_exact(width).enumerate() {
                let offset = (y + row) * stride + x / 2;
                for (col, &coverage) in src.iter().enumerate() {
                    let pixel = offset + col;
                    if x % 2 == 0 {
                        ink[pixel] = ink[pixel].saturating_add(coverage);
                    } else {
                        ink[pixel] = ink[pixel].saturating_add(coverage / 2);
                        ink[pixel + 1] = ink[pixel + 1].saturating_add(coverage.div_ceil(2));
                    }
                }
            }
            x += width * 2 + 1;
        }
        x += WORD_GAP - 1;
    }
    for (i,&white) in ink.iter().enumerate() {
        let (x,y) = (i%stride,i/stride);
        let mut border = 0u8;
        for dy in -STROKE_EXTENT..=STROKE_EXTENT {
            for dx in -STROKE_EXTENT..=STROKE_EXTENT {
                let distance = ((dx*dx + dy*dy) as f32).sqrt();
                let weight = (STROKE_RADIUS + 0.5 - distance).clamp(0.0, 1.0);
                if weight == 0.0 { continue; }
                let (Some(sx), Some(sy)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                    else { continue; };
                if sx < stride && sy < BOTTOM-TOP {
                    border = border.max((f32::from(ink[sy*stride+sx].saturating_mul(2)) * weight).round() as u8);
                }
            }
        }
        let foreground = white.max(border);
        // A soft black layer one texel down and right, below the outline.
        let mut blurred = 0u32;
        let weights = [1,2,3,2,1];
        for (ky, wy) in weights.into_iter().enumerate() {
            for (kx, wx) in weights.into_iter().enumerate() {
                if let (Some(sx), Some(sy)) = (
                    x.checked_add_signed(kx as isize - 3),
                    y.checked_add_signed(ky as isize - 3),
                ) {
                    if sx < stride && sy < BOTTOM-TOP {
                        blurred += u32::from(ink[sy*stride+sx])*wx*wy;
                    }
                }
            }
        }
        // Use the same opacity scale as Font Lab, where 65% is the baseline.
        let shadow = (blurred * 2 * SHADOW_OPACITY / (81 * 65))
            .min(255 * SHADOW_OPACITY / 100);
        let alpha = (u32::from(foreground) + (shadow*(255-u32::from(foreground))+127)/255) as u8;
        let color = if alpha == 0 {0} else {(255*u16::from(white)/u16::from(alpha)) as u8};
        let dst = ((TOP+y)*512+LEFT+x)*4;
        pixels[dst..dst+4].copy_from_slice(&[color,color,color,alpha]);
    }
    Some(pixels)
}

fn lobby_note_atlas(texture: &Texture) -> bool {
    word(&texture.descriptor, 12) == 1024 && word(&texture.descriptor, 8) == 1024
        && matches_gray_row(texture, 116, 553, [0,0,0,0,0,0,255,255,255,255,191,255,255,255,255,255])
        && matches_gray_row(texture, 116, 683, [0,0,0,0,0,0,85,0,0,0,0,0,0,0,101,117])
}

// C_CREATE01, stat rows beginning at Str. Extract only the ink, not the background.
fn stat_sheet(state: &State) -> Option<Vec<u8>> {
    let atlas = state.textures.values().find(|t| {
        word(&t.descriptor, 12) == 1024 && word(&t.descriptor, 8) == 1024
            && matches_gray_row(t, 11, 215, [0,0,117,255,117,0,117,255,117,32,222,255,255,170,255,117])
    })?;
    rgba(atlas).ok()
}

fn stat_letter(ch: u8) -> Option<(usize, usize, usize)> {
    Some(match ch {
        // SLOT shares its S and L with Str and Luk, including antialiasing.
        b'O' => (392,177,7), b'T' => (399,177,7),
        b'S' => (13,195,7), b't' => (70,285,6), b'f' => (63,285,5), b'r' => (27,195,7),
        b'A' => (13,210,7), b'g' => (20,210,7), b'i' => (29,210,3),
        b'V' => (13,225,7), b'I' => (15,240,3), b'n' => (20,240,7),
        b'D' => (13,255,7), b'e' => (20,255,7), b'x' => (27,255,7),
        b'L' => (13,270,7), b'u' => (20,270,7), b'k' => (27,270,7),
        b'P' => (13,285,7), b'o' => (20,285,7),
        _ => return None,
    })
}

// MS_G24 at 16px. Average coverage over each destination pixel, then
// apply 110% intensity. No stroke, extra tracking or horizontal squeeze.
fn menu_line(pixels: &mut [u8], font: &[u8], top: usize, label: &str) -> Option<()> {
    for y in top..top+16 {
        let start = (y*1024+120)*4;
        pixels[start..start+144*4].fill(0);
    }
    let mut pen = 126;
    for ch in label.bytes() {
        if ch == b' ' { pen += 6; continue; }
        let code = if ch.is_ascii_uppercase() { 0x160 + usize::from(ch-b'A') }
                   else { 0x181 + usize::from(ch-b'a') };
        let index = u16::from_le_bytes(font.get(8+2*code..10+2*code)?.try_into().ok()?) as usize;
        let start = 65032 + index*288;
        let glyph = font.get(start..start+288)?;
        let alpha = |x: usize,y: usize| {
            let byte = glyph[12*y+x/2];
            usize::from(if x%2 == 0 { byte>>4 } else { byte&15 }) * 17
        };
        let mut cols = (0..24).filter(|&x| (0..24).any(|y| alpha(x,y)>0));
        let left = cols.next()?;
        let width = cols.next_back().unwrap_or(left)+1-left;
        let dest = (width*2).div_ceil(3);
        if pen+dest > 264 { return None; }
        for y in 0usize..16 {
            for x in 0..dest {
                let mut sum = 0;
                for sy in y*3/2..(y*3+3).div_ceil(2) {
                    let wy = (y*3+3).min(2*sy+2)-(y*3).max(2*sy);
                    for sx in x*width/dest..((x+1)*width).div_ceil(dest) {
                        let wx = ((x+1)*width).min((sx+1)*dest)-(x*width).max(sx*dest);
                        sum += wx*wy*alpha(left+sx,sy);
                    }
                }
                let dst = ((top+y)*1024+pen+x)*4;
                pixels[dst+3] = ((sum*11+15*width)/(30*width)).min(255) as u8;
            }
        }
        pen += dest;
    }
    Some(())
}

const CONTROL: &str = "Player in control:";

// Atlas rectangles from the original lobby draw table. The one-player
// confirmation uses three sprites, including the shared count suffix.
fn translate_lobby_dialogues(pixels: &mut [u8], font: &[u8]) -> Option<()> {
    let regions: &[(usize,usize,usize,usize,&[(usize,&str)])] = &[
        (0,0,496,80,&[(4,"Welcome! How many of you are playing?"),(38,"(To join, hold a button on your controller.)")]),
        (0,80,496,80,&[(36,"(Once everyone's joined, let go of the button.)")]),
        (0,320,112,48,&[(6,"Just one…")]),
        (0,800,112,48,&[(6,"got it.")]),
        (496,0,496,80,&[(4,"Ha ha! They really got you."),(38,"Don't let it stop you. Try again!")]),
        (496,160,496,32,&[(3,"So, what'll it be?")]),
        (496,192,496,32,&[(3,"Next, you'll choose your destination on the map.")]),
        (496,224,496,32,&[(3,"Check stats and assign points.")]),
        (496,256,496,32,&[(3,"Quit and return to the title.")]),
        (496,416,496,48,&[(2,"So you're off, then…"),(24,"Make sure you come back alive, ya hear?")]),
        (496,464,496,80,&[(8,"Quit and return to the title?"),(40,"Confirm to quit. Cancel to stay.")]),
        (496,800,496,80,&[(10,"You made it! I knew you could."),(42,"Take it easy for today.")]),
    ];
    for &(left,top,w,h,lines) in regions {
        let mut ink = vec![0u8; w*h];
        for &(y,line) in lines {
            let mut pen = if left == 0 && top == 800 { 32 } else { 7 };
            for ch in line.chars() {
                let code = match ch {
                    'A'..='Z' => 0x8260 + ch as usize - 'A' as usize,
                    'a'..='z' => 0x8281 + ch as usize - 'a' as usize,
                    ' ' => { pen += 9; continue; }
                    '.' => 0x8144, ',' => 0x8143, '\'' => 0x8166, '!' => 0x8149,
                    '?' => 0x8148, '…' => 0x8163, '(' => 0x8169, ')' => 0x816a,
                    _ => return None,
                };
                let index = 8 + 2*(code-0x8100);
                let glyph = usize::from(u16::from_le_bytes(font.get(index..index+2)?.try_into().ok()?));
                if glyph >= 8222 { return None; }
                let start = 65_032 + glyph*242;
                let raw = font.get(start..start+242)?;
                let alpha = |x: usize, y: usize| {
                    let i = y*22+x;
                    let b = raw[i/2];
                    (if i%2 == 0 { b>>4 } else { b&15 }) * 17
                };
                let active = |x| (0..22).any(|y| alpha(x,y) != 0);
                let first = (0..22).find(|&x| active(x))?;
                let span = (first..22).rfind(|&x| active(x))? + 1 - first;
                let advance = (span*7*24).div_ceil(10*22);
                if pen + advance + 3 > w || y+24 > h { return None; }
                for row in 0..24 {
                    for col in 0..advance {
                        let (a,b) = (col*span,(col+1)*span);
                        let coverage: usize = (a/advance..b.div_ceil(advance)).map(|src| {
                            let overlap = b.min((src+1)*advance) - a.max(src*advance);
                            let source_row = row * 22;
                            let src_y = source_row / 24;
                            let fraction = source_row % 24;
                            let next_y = (src_y + 1).min(21);
                            let vertical = usize::from(alpha(first+src,src_y))*(24-fraction)
                                + usize::from(alpha(first+src,next_y))*fraction;
                            vertical * overlap
                        }).sum();
                        ink[(y+row)*w+pen+col] = ((coverage+span*12)/(span*24)) as u8;
                    }
                }
                pen += advance;
            }
        }
        let mut stroke = ink.clone();
        for (i,&alpha) in ink.iter().enumerate().filter(|(_,a)| **a != 0) {
            for dy in -3isize..=3 {
                for dx in -3isize..=3 {
                    let weight = (3.5 - ((dx*dx+dy*dy) as f32).sqrt()).clamp(0.0,1.0);
                    if let (Some(x),Some(y)) = ((i%w).checked_add_signed(dx),(i/w).checked_add_signed(dy)) {
                        if x < w && y < h {
                            stroke[y*w+x] = stroke[y*w+x].max((weight*f32::from(alpha)).round() as u8);
                        }
                    }
                }
            }
        }
        for i in 0..ink.len() {
            let a = stroke[i];
            let v = if a == 0 { 0 } else { (255*u16::from(ink[i])/u16::from(a)) as u8 };
            let dst = ((top+i/w)*1024+left+i%w)*4;
            pixels.get_mut(dst..dst+4)?.copy_from_slice(&[v,v,v,a]);
        }
    }
    Some(())
}

fn translated_lobby_note(memory: &rbo_runtime::Memory, texture: &Texture) -> Option<Vec<u8>> {
    let mut pixels = rgba(texture).ok()?;
    if let Some(font) = ui_font(memory, 22) {
        let mut translated = pixels.clone();
        if translate_lobby_dialogues(&mut translated, font).is_some() {
            pixels = translated;
        }
    }
    let menu = ui_font(memory, 24)?;
    for (top, label) in [(328, "Start Adventure"), (360, "Check Status"), (392, "Exit Game")] {
        menu_line(&mut pixels, menu, top, label)?;
    }
    let mut label = vec![0; 512 * 32 * 4];
    draw_skill_label(&mut label, None, ui_font(memory,12)?, 0, 0, CONTROL)?;
    let end = (0usize..180).rfind(|&x| (9..25).any(|y| label[(y*512+x)*4+3] != 0))? + 1;
    let width = end.checked_sub(8)?;
    if width > 150 { return None; }
    // The original prefix only spans 88 texels. Use empty atlas space below
    // the dialog for the wider English prefix, leaving 1P/2P/3P untouched.
    for y in 0..16 {
        let src = (9+y)*512*4;
        let dst = ((711+y+184)*1024+201)*4;
        pixels[dst-width*4..dst].copy_from_slice(&label[src+8*4..src+end*4]);
        let suffix = ((711+y)*1024+223)*4;
        pixels[suffix..suffix+63*4].fill(0);
    }
    Some(pixels)
}

fn control_quad(vertices: &[u8]) -> Option<[u8;128]> {
    let mut quad: [u8;128] = vertices.try_into().ok()?;
    let read = |v: &[u8], offset| f32::from_bits(word(v,offset));
    let scale = if read(vertices,24).abs() <= 1. { 1024. } else { 1. };
    let mut left = f32::INFINITY;
    let mut right = f32::NEG_INFINITY;
    let mut x_left = 0.;
    let mut x_right = 0.;
    for v in vertices.chunks_exact(32) {
        let u = read(v,24)*scale;
        if !(700.0..=736.0).contains(&(read(v,28)*scale)) { return None; }
        if u < left { left=u; x_left=read(v,0); }
        if u > right { right=u; x_right=read(v,0); }
    }
    if !(108.0..=118.0).contains(&left) || !(199.0..=208.0).contains(&right) { return None; }
    for v in quad.chunks_exact_mut(32) {
        if read(v,24)*scale == left {
            let x = x_left - 64.*(x_right-x_left)/(right-left);
            v[..4].copy_from_slice(&x.to_le_bytes());
            v[24..28].copy_from_slice(&((left-64.)/scale).to_le_bytes());
        }
        let t = read(v,28)+184./scale;
        v[28..32].copy_from_slice(&t.to_le_bytes());
    }
    Some(quad)
}

fn skill_bitmap(memory: &rbo_runtime::Memory, index: usize, stats: Option<&[u8]>) -> Option<Vec<u8>> {
    let font = ui_font(memory, 12)?;
    let mut pixels = vec![0; 512 * 512 * 4];

    for column in 0..2 {
        for (row, label) in SKILL_COLUMNS[index * 2 + column].iter().enumerate() {
            if label.is_empty() { continue; }
            let left = column * 256;
            let top = row * 32;
            draw_skill_label(&mut pixels, stats, font, left, top, label)?;
        }
    }
    Some(pixels)
}

fn draw_skill_label(pixels: &mut [u8], stats: Option<&[u8]>, font: &[u8], left_edge: usize, top: usize, label: &str) -> Option<()> {
    const GLYPH_DATA: usize = 65_032;
    const GLYPH_BYTES: usize = 72;
    // Full-width codes select the original glyphs. Trim unused columns
    // to give the skill name proportional spacing at its native height.
    let mut pen_x = 10;
    let mut ink = [[0u8; 256]; 16];
    for ch in label.bytes() {
        if let (Some(sheet), Some((sx, sy, width))) = (stats, stat_letter(ch)) {
            if pen_x + width > 256 { return None; }
            for y in 2..15 {
                for x in 0..width {
                    ink[y][pen_x+x] = sheet[((sy+y)*1024 + sx+x)*4];
                }
            }
            pen_x += width + 1;
            continue;
        }
        let code = match ch {
            b'A'..=b'Z' => 0x8260 + usize::from(ch - b'A'),
            b'a'..=b'z' => 0x8281 + usize::from(ch - b'a'),
            b'.' => 0x8144,
            b':' => 0x8146,
            b'\'' => 0x8166,
            b'-' => 0x817c,
            b' ' => {
                pen_x += if label == CONTROL { 5 } else { 4 };
                continue;
            }
            _ => return None,
        };
        let lookup = 8 + 2 * (code - 0x8100);
        let glyph = u16::from_le_bytes(font.get(lookup..lookup + 2)?.try_into().ok()?) as usize;
        if glyph >= 7724 { return None; }
        let start = GLYPH_DATA + glyph * GLYPH_BYTES;
        let glyph = font.get(start..start + GLYPH_BYTES)?;
        let alpha = |x: usize, y: usize| {
            let packed = glyph[y * 6 + x / 2];
            (if x % 2 == 0 { packed >> 4 } else { packed & 15 }) * 17
        };
        let mut columns = (0..12).filter(|&x| (0..12).any(|y| alpha(x, y) != 0));
        let left = columns.next()?;
        let right = columns.next_back().unwrap_or(left);
        let width = right - left + 1;
        let control = label == CONTROL;
        let condensed = if control { width } else { width.min(7) };
        let mut rows = (0..12).filter(|&y| (left..=right).any(|x| alpha(x,y) != 0));
        let first = if control { 0 } else { rows.next()? };
        let height = if control { 12 } else { rows.next_back().unwrap_or(first) + 1 - first };
        let lower = ch.is_ascii_lowercase() && !b"bdfhijklt".contains(&ch);
        let descender = b"gjpqy".contains(&ch);
        let start_y: usize = if control { 2 } else if ch == b'.' { 10 } else if lower { 5 } else { 2 };
        let end_y = if control { 14 } else if descender { 15 } else { 12 };
        if pen_x + condensed + 2 > ink[0].len() { return None; }
        let out_h = end_y-start_y;
        for y in start_y..end_y {
            let y0 = (y-start_y)*height;
            let y1 = y0+height;
            for x in 0..condensed {
                let x0 = x*width;
                let x1 = x0+width;
                let mut sum = 0;
                for sy in y0/out_h..y1.div_ceil(out_h) {
                    let wy = y1.min((sy+1)*out_h)-y0.max(sy*out_h);
                    for sx in x0/condensed..x1.div_ceil(condensed) {
                        let wx = x1.min((sx+1)*condensed)-x0.max(sx*condensed);
                        sum += usize::from(alpha(left+sx,first+sy))*wx*wy;
                    }
                }
                let area = width*height;
                ink[y][pen_x+x] = ((sum*5+area*2)/(area*4)).min(255) as u8;
            }
        }
        pen_x += condensed + 1;
    }
    paint_skill_ink(pixels, left_edge, top, &ink)
}

fn paint_skill_ink(pixels: &mut [u8], left_edge: usize, top: usize, ink: &[[u8; 256]; 16]) -> Option<()> {
    // Use the Agi reference placement and a two-texel black outline.
    for y in 0..ink.len() {
        for x in 0..ink[y].len() {
            let fill = ink[y][x];
            let stroke = ink[y.saturating_sub(2)..=(y + 2).min(ink.len() - 1)]
                .iter()
                .flat_map(|row| row[x.saturating_sub(2)..=(x + 2).min(row.len() - 1)].iter())
                .copied()
                .max()?;
            if stroke == 0 { continue; }
            let shade = ((u16::from(fill) * 255) / u16::from(stroke)) as u8;
            let offset = ((top + 9 + y) * 512 + left_edge + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[shade, shade, shade, stroke]);
        }
    }
    Some(())
}
fn replay_atlas(texture: &Texture) -> bool {
    word(&texture.descriptor, 12) == 1024 && word(&texture.descriptor, 8) == 1024
        && matches_gray_row(texture, 316, 785, [0,0,0,222,255,255,255,255,255,255,255,134,255,255,137,117])
        && matches_gray_row(texture, 316, 786, [0,0,16,255,255,68,0,0,0,0,0,85,255,255,0,0])
}

fn translated_replay(texture: &Texture, font: &[u8]) -> Option<Vec<u8>> {
    let mut pixels = rgba(texture).ok()?;
    // Only the replay labels in RESULT.IMG. PAGE, arrows and both numeral rows
    // use their original pixels. Each entry is restricted to its own cell.
    for (left, top, width, height, accent, text) in [
        (368,768,240,32,true,"Choose a save slot"),
        (0,800,144,32,true,"Replay File Info"),
        (144,800,48,32,false,"Date"),
        (192,800,64,32,false,"Stage"),
        (256,800,48,32,false,"Time"),
        (304,800,48,32,false,"Party"),
        (352,800,80,32,false,"Total Lv."),
        (432,800,48,32,false,"Dealt"),
        (480,800,48,32,false,"Hurt"),
        (624,848,336,32,true,"Save this replay?"),
        (624,880,336,32,true,"Overwrite this replay?"),
        (624,912,88,32,true,"Save"),
        (712,912,72,32,true,"Cancel"),
        (784,912,48,32,true,"Yes"),
        (832,912,64,32,true,"No"),
        (624,944,336,32,true,"Replay saved."),
        (624,976,336,32,true,"Exit without saving?"),
    ] {
        let radius: usize = if accent { 3 } else { 1 };
        let size = if accent { 14 } else { 12 };
        let mut ink = vec![0u8; width*height];
        let baseline = (height-size)/2;
        let mut pen = (radius+1) as f32;
        for ch in text.bytes() {
            let code = match ch {
                b'A'..=b'Z' => 0x160 + usize::from(ch-b'A'),
                b'a'..=b'z' => 0x181 + usize::from(ch-b'a'),
                b'?' => 0x48,
                b'.' => 0x44,
                b' ' => { pen += 4.0; continue; }
                _ => return None,
            };
            let index = usize::from(u16::from_le_bytes(font.get(8+2*code..10+2*code)?.try_into().ok()?));
            let glyph = font.get(65032+index*72..65032+(index+1)*72)?;
            let alpha = |x: usize,y: usize| {
                let b = glyph[y*6+x/2];
                (if x%2 == 0 { b>>4 } else { b&15 })*17
            };
            let active = |x| (0..12).any(|y| alpha(x,y)!=0);
            let first = (0..12).find(|&x| active(x))?;
            let span = (first..12).rfind(|&x| active(x))?+1-first;
            let scaled = (span as f32*size as f32/12.0*if accent {0.95} else {1.0}).round().max(1.0) as usize;
            for y in 0..size {
                let shift = ((size-1-y) as f32*0.180).round() as usize;
                let start = pen.round() as usize+shift;
                for x in 0..scaled {
                    if start+x+radius >= width { break; }
                    let a = (f32::from(alpha(first+x*span/scaled,y*12/size))*1.45).round().min(255.0) as u8;
                    let cell = &mut ink[(baseline+y)*width+start+x];
                    *cell = (*cell).max(a);
                }
            }
            pen += scaled as f32+if accent {0.0} else {1.7};
        }
        for y in 0..height {
            for x in 0..width {
                let fill = ink[y*width+x];
                let mut edge = fill;
                for row in y.saturating_sub(radius)..=(y+radius).min(height-1) {
                    for col in x.saturating_sub(radius)..=(x+radius).min(width-1) {
                        let distance = row.abs_diff(y).pow(2)+col.abs_diff(x).pow(2);
                        if distance <= radius*radius {
                            edge = edge.max(if accent {ink[row*width+col]} else {ink[row*width+col].saturating_mul(2)});
                        }
                    }
                }
                let pixel = ((top+y)*1024+left+x)*4;
                let t = y.saturating_sub(baseline) as f32/(size-1) as f32;
                let mix = if t < 0.67 {0.5*t/0.67} else {0.5+0.5*(t-0.67)/0.33};
                let color = if accent {[255.0-32.0*mix,255.0-200.0*mix,255.0-200.0*mix]} else {[255.0;3]};
                let outline = if accent {[85.0,11.0,11.0]} else {[0.0;3]};
                let rgb: [u8;3] = std::array::from_fn(|i| {
                    ((color[i]*f32::from(fill)+outline[i]*f32::from(edge-fill))/f32::from(edge.max(1))) as u8
                });
                pixels[pixel..pixel+4].copy_from_slice(&[rgb[0],rgb[1],rgb[2],edge]);
            }
        }
    }
    Some(pixels)
}

impl State {
    // Guest COM identifiers are recycled between scenes. The translated
    // lobby copy belongs to one particular set of pixels, not to the ID.
    fn invalidate_lobby(&mut self, id: u32) {
        for cached in &mut self.information_uploaded {
            if *cached == Some(id) { *cached = None; }
        }
        if self.replay_atlas_uploaded == Some(id) { self.replay_atlas_uploaded = None; }
        if self.lobby_note_uploaded == Some(id) {
            self.lobby_note_uploaded = None;
        }
    }

    fn lobby_source(&self, id: u32) -> Option<&Texture> {
        self.textures.get(&id).filter(|texture| lobby_note_atlas(texture))
    }

    pub(super) fn has_lock(&self) -> bool { self.lock.is_some() }
    pub(super) fn append_online_media(&self, objects: &mut BTreeMap<u32, rbo_runtime::online::media::MediaObject>) -> Result<()> {
        use rbo_runtime::online::media::MediaObject;
        // Vulkan textures own separate COM identities from the legacy
        // GraphicsObjects texture map. Export the same keys as the CPU shadows.
        for &object in self.textures.keys() {
            if objects.contains_key(&object) {
                return Err(format!("Duplicate Vulkan texture identity {object:08x} in native media registry"));
            }
            objects.insert(object, MediaObject::Surface);
        }
        Ok(())
    }
    pub(super) fn append_rollback_resources(&self, resources: &mut rbo_runtime::online::resources::MediaResources) -> Result<()> {
        if self.has_lock() { return Err("Texture capture requires an unlocked Vulkan boundary".into()); }
        for (&object, texture) in &self.textures {
            resources.insert_texture(object, rbo_runtime::online::resources::TextureResource::new(texture.descriptor.clone(), texture.pitch, texture.pixels.clone())?)?;
        }
        Ok(())
    }
}
struct Texture {
    descriptor: Vec<u8>,
    pixels: Vec<u8>,
    uploaded: bool,
    pitch: u32,
}
// One immutable candidate per pending surface, CPU only. No guest pointers,
 // texture IDs or renderer objects are sent to the background thread.
struct PreparedAtlas {
    id: u32,
    ready: std::sync::mpsc::Receiver<(Texture,Vec<u8>)>,
}
impl PreparedAtlas {
    fn start(id: u32, t: &Texture) -> Option<Self> {
        use std::sync::{OnceLock,mpsc};
        type Job = (Texture,mpsc::SyncSender<(Texture,Vec<u8>)>);
        static WORKER: OnceLock<Option<mpsc::SyncSender<Job>>> = OnceLock::new();
        if !(512*1024..=8*1024*1024).contains(&t.pixels.len()) ||
            !rbo_render_vulkan::has_parallel_capacity() { return None; }
        let tx = WORKER.get_or_init(|| {
            if std::env::var("RBO_ATLAS_EARLY").as_deref() == Ok("0") { return None; }
            let (tx,rx) = mpsc::sync_channel::<Job>(1);
            std::thread::Builder::new().name("rbo-atlas".into()).spawn(move || {
                while let Ok((snapshot,reply)) = rx.recv() {
                    if let Ok(bytes) = rgba(&snapshot) { let _ = reply.send((snapshot,bytes)); }
                }
            }).ok().map(|_|tx)
        }).as_ref()?;
        let (reply,ready) = mpsc::sync_channel(1);
        let snapshot = Texture { pixels:t.pixels.clone(), descriptor:t.descriptor.clone(),
            pitch:t.pitch, uploaded:false };
        tx.try_send((snapshot,reply)).ok()?;
        Some(Self { id,ready })
    }
    fn take(self, id:u32, live:&Texture) -> Option<Vec<u8>> {
        if self.id != id { return None; }
        let (original,rgba) = self.ready.try_recv().ok()?;
        (original.pitch == live.pitch && original.descriptor == live.descriptor &&
            original.pixels == live.pixels).then_some(rgba)
    }
}
fn word(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(d[i..i + 4].try_into().unwrap())
}
/// Read-only provenance fingerprints of base BG01.PAC landscape IMG payloads.
/// Excludes sky, wind and effects. No embedded image data or per-frame hashing.
fn stage02_landscape(width:u32,height:u32,pixels_sha256:&str)->bool{
    width==2048&&height==1024&&matches!(pixels_sha256,
      "714cd9d403e4caa67dd85a3e8d887a0d2102edb04c85b1146cc8d6ed2e48f754"|
      "84e9ba0877dd391eb38d9a98c362d3877e19c767bd600275a47e29d95539b50f"|
      "588c753e2ab24545270b697b150ecff5bc9fdd42bc87c9d270669976218133fc"|
      "a84d47134d1a915b6beeda93d22f691d0a851460e9a5c79d4fad2dcb78e2e5bd"|
      "6bc3e11e7af1128a5d49d36fb4c1ae113271e3ccd32b72bc9cbf3b5aad10130c"|
      "b325d387089081fff82d29fdcce8f816a7f747eefdb04f416e5fed2f0d01ac7d"|
      "a343d7eee41629757c572a64be5b55cebb29696bc968419de8f7d2ae1e2df9f4"|
      "d550235636af1e18ef66304673fee0573a08c8c2d59d22f7609d11abc2c66ecc")
}
/// Source may select a 16-bit upload format. Sampling the same 32 positions at
/// five RGB bits preserves recognition after RGB555/565 expansion. This hashes
/// only96 bytes, once at upload; no image pixels are retained or embedded here.
fn landscape_sample(w: u32, h: u32, rgba: &[u8]) -> Option<u8> {
    if !matches!((w,h), (2048,1024) | (1024,512)) || rgba.len() != w as usize*h as usize*4 {
        return None;
    }
    let mut sample = [0;96];
    for i in 0..32usize {
        let x = (i%8*2+1)*w as usize/16;
        let y = (i/8*2+1)*h as usize/8;
        let p = (y*w as usize+x)*4;
        for c in 0..3 { sample[i*3+c] = rgba[p+c]>>3; }
    }
    match ((w,h), rbo_runtime::image::digest(&sample).as_str()) {
        // BG01_01_01 through BG01_05_01: scenery, grass, path and cliff.
        ((2048,1024), "ca31632a3161321076eec615004bcc903541796ea116acd8e0f3ad2559ac8d95" |
          "b697b58e788ed660d06b7c09b88a65387174f3868ebddca5a9a1c85cd1e50f5c" |
          "d874318ee7515d9cb647d1c86c39ab1eee1a543bc84b1aa286e6b1c8c6465fb9" |
          "97a4a15b50ad8b1a0f84192041053e54c1b999a2ef0565554031624c042b5ae8" |
          "249f53c9c11f247e73f1acaba7f6f66bcc07513d2b25ec6da12da5ea6713cb00" |
          "eafb2e2bfc8a3f025a5314d7ec024d8f3bebb9f986016dd1d91b1f67608d31a8")
        | ((1024,512), "3d267f83bb880a4983cc2610b3bbf42a76a5c73dbae8d8c9feca69a06cc2f18c") => Some(1),
        // BG02_01: previous arena layers plus the smaller original landscape tile.
        ((2048,1024), "fe0c5623915e64f9521c5f04b2e0f8d9a82b0054b6531868a74ea3f50fa63eb1" |
          "6a581f384e899eee167aed0bb6a3ae798858db5e4fdf280bbc00640096c81982" |
          "f07c82fd2845265d28645339e308e12bc1d3ec00ceb8e3bd14e84be6b6d36510" |
          "d858a458dcfc032828b2671dd363d8e7786b0a211dedefc9a9c4212aced458e3" |
          "a4030ae2232566bade812a095b10789390e0d0163acbca222dcb322eef56ac83" |
          "7609ab1c5727a9a0fb5d3aabb22fb2f7d7c052c98c15b630a0aa5deac0e2cb59" |
          "dc2ad5b7350159fcbbc1303f576d8f90ca5c9b975c28090143b4e035e201b70e")
        | ((1024,512), "ed7dbc11016ee370451c4a72cb20110331c70217c5a45cec5eb84b812abb8039") => Some(2),
        // BG03_01_01 to BG03_01_04: cave and temple scenery. Skip the props tile.
        ((2048,1024), "fda6ded8438fd7a54c66315e59bdcf05992d9c8f4e8278926797e0cad498fc41" |
          "3245b1c2aad90ed35ec83abc527d961b3b1acf5078537edc52ea598e9d10351e" |
          "4921dbd9a6f3cf300a0867d7221a25c162f3e20ae1c18bf0d152a7ea74af1798" |
          "5d23954902ef12627a283b9fd7f1859bc04736e333975aa51b535700be866cc0") => Some(3),
        _ => None,
    }
}

fn upload_texture(render: &mut rbo_render_vulkan::modern::Renderer, id: u32, t: &Texture, digest: Option<&str>) -> Result<()> {
    upload_prepared(render,id,t,digest,None)
}
fn upload_prepared(render: &mut rbo_render_vulkan::modern::Renderer, id:u32, t:&Texture,
    digest:Option<&str>, prepared:Option<PreparedAtlas>) -> Result<()> {
    let (w,h) = (word(&t.descriptor,12),word(&t.descriptor,8));
    warm_texture_tables();
    // The renderer consumes its input before returning. Keep a bounded CPU
    // scratch allocation between uploads, never a texture identity or content.
    thread_local! { static SCRATCH: std::cell::Cell<Vec<u8>> = const { std::cell::Cell::new(Vec::new()) }; }
    let attempted = prepared.is_some();
    let early = prepared.and_then(|candidate| candidate.take(id,t));
    let hit = early.is_some();
    let bytes = if let Some(bytes) = early { bytes } else {
        let mut bytes = SCRATCH.with(|s| s.take());
        rgba_into(t, &mut bytes)?;
        bytes
    };
    if attempted { rbo_diagnostics::line(format_args!("RBO_ATLAS prepared={hit} bytes={}",bytes.len())); }
    let stage = landscape_sample(w,h,&bytes).or_else(|| {
        digest.filter(|sha| stage02_landscape(w,h,sha)).map(|_| 2)
    });
    render.upload(id,w,h,&bytes)?;
    if bytes.capacity() <= 16*1024*1024 { SCRATCH.with(|s| s.set(bytes)); }
    render.landscape_edges(id,stage);
    Ok(())
}
fn color_table(masks: [u32;4]) -> Option<&'static [[u8;4]]> {
    type Lookup = std::sync::OnceLock<Box<[[u8; 4]]>>;
    static RGB565: Lookup = Lookup::new();
    static RGB555: Lookup = Lookup::new();
    static ARGB1555: Lookup = Lookup::new();
    static ARGB4444: Lookup = Lookup::new();
    let slot = match masks {
        [0xf800, 0x7e0, 0x1f, 0] => Some(&RGB565),
        [0x7c00, 0x3e0, 0x1f, 0] => Some(&RGB555),
        [0x7c00, 0x3e0, 0x1f, 0x8000] => Some(&ARGB1555),
        [0xf00, 0xf0, 0xf, 0xf000] => Some(&ARGB4444),
        _ => None,
    };
    slot.map(|slot| slot.get_or_init(|| {
        (0..=65535u32).map(|value| masks.map(|mask| {
            if mask == 0 { return 255; }
            let shift = mask.trailing_zeros();
            let max = mask >> shift;
            ((((value & mask) >> shift) * 255 + max / 2) / max) as u8
        })).collect::<Vec<_>>().into_boxed_slice()
    }).as_ref())
}

pub(super) fn warm_texture_tables() {
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        let _ = std::thread::Builder::new().name("rbo-color-tables".into()).spawn(|| {
            for masks in [[0xf800,0x7e0,0x1f,0], [0x7c00,0x3e0,0x1f,0],
                          [0x7c00,0x3e0,0x1f,0x8000], [0xf00,0xf0,0xf,0xf000]] {
                let _ = color_table(masks);
            }
        });
    });
}

fn rgba(t: &Texture) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    rgba_into(t, &mut bytes)?;
    Ok(bytes)
}
fn rgba_into(t: &Texture, out: &mut Vec<u8>) -> Result<()> {
    let d = &t.descriptor;
    let w = word(d, 12);
    let h = word(d, 8);
    let bits = word(d, 84);
    if !matches!(bits, 16 | 32) {
        return Err("Vulkan RGB texture bit count".into());
    }
    let masks = [word(d, 88), word(d, 92), word(d, 96), word(d, 100)];
    let row_bytes = w as usize * 4;
    out.resize(row_bytes * h as usize, 0);
    if row_bytes == 0 || h == 0 {
        return Ok(());
    }
    // Specialize common byte layouts and 16-bit masks once per image.
    // Same integer rounding as the generic path, including one-bit alpha.
    let table = if bits == 16 { color_table(masks) } else { None };
    let channels = masks.map(|mask| {
        let shift = mask.trailing_zeros();
        (mask, shift, mask.checked_shr(shift).unwrap_or(0))
    });
    let decode_rows = |first_row: usize, output: &mut [u8]| {
        for (row, dest) in output.chunks_exact_mut(row_bytes).enumerate() {
            let start = (first_row + row) * t.pitch as usize;
            let pixel_bytes = (bits / 8) as usize;
            let source = &t.pixels[start..start + w as usize * pixel_bytes];
            if let Some(table) = table {
                for (pixel, dst) in source.chunks_exact(2).zip(dest.chunks_exact_mut(4)) {
                    dst.copy_from_slice(&table[u16::from_le_bytes([pixel[0], pixel[1]]) as usize]);
                }
                continue;
            }
            if bits == 32 && masks == [0xff,0xff00,0xff0000,0xff000000] {
                dest.copy_from_slice(source);
                continue;
            }
            if bits == 32 && matches!(masks, [0xff0000, 0xff00, 0xff, 0 | 0xff000000]) {
                for (pixel, dst) in source.chunks_exact(4).zip(dest.chunks_exact_mut(4)) {
                    let alpha = if masks[3] == 0 { 255 } else { pixel[3] };
                    dst.copy_from_slice(&[pixel[2], pixel[1], pixel[0], alpha]);
                }
                continue;
            }
            for (pixel, dest) in source.chunks_exact(pixel_bytes).zip(dest.chunks_exact_mut(4)) {
                let value = if bits == 16 {
                    u16::from_le_bytes(pixel.try_into().unwrap()) as u32
                } else {
                    u32::from_le_bytes(pixel.try_into().unwrap())
                };
                for (index, &(mask, shift, max)) in channels.iter().enumerate() {
                    dest[index] = if mask == 0 {
                        if index == 3 { 255 } else { 0 }
                    } else {
                        ((((value & mask) >> shift) * 255 + max / 2) / max) as u8
                    };
                }
            }
        }
    };
    // Large uploads can amortize a worker. Each half reads the same immutable
    // texture and writes to independent rows of the final upload buffer.
    if out.len() >= 512 * 1024 && h >= 2 && rbo_render_vulkan::has_parallel_capacity() {
        let middle = h as usize / 2;
        let parallel = std::thread::scope(|scope| {
            let (top, bottom) = out.split_at_mut(middle * row_bytes);
            if std::thread::Builder::new().spawn_scoped(scope, || decode_rows(0, top)).is_err() {
                return false;
            }
            decode_rows(middle, bottom);
            true
        });
        if !parallel {
            decode_rows(0, out);
        }
    } else {
        decode_rows(0, out);
    }
    Ok(())
}
/// Present the latest complete confirmed frame independently of the source
/// update clock. Some(true) is a new source frame; Some(false) is a repeat.
pub(super) fn present_online_latest(s: &Session, allow_repeat: bool) -> Result<Option<bool>> {
    let (renderer, hwnd) = {
        let objects = s.objects.borrow();
        if objects.graphics.vulkan.online_captured == 0 || !objects.fixed_client_ready ||
            (!allow_repeat && objects.graphics.vulkan.online_captured == objects.graphics.vulkan.online_presented) {
            return Ok(None);
        }
        let renderer = objects.graphics.modern.as_ref().and_then(|adapter| adapter.vulkan.clone());
        (renderer, objects.windows.first().copied())
    };
    let (Some(renderer), Some(hwnd)) = (renderer, hwnd) else { return Ok(None); };
    if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd) } != 0 {
        return Ok(None);
    }
    let mut client = windows_sys::Win32::Foundation::RECT::default();
    if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client) } == 0 {
        return Err("Cannot read online presentation client size".into());
    }
    if client.right <= 0 || client.bottom <= 0 {
        return Ok(None);
    }
    if !renderer.borrow_mut().present_online_frame(client.right as u32, client.bottom as u32)? {
        return Ok(None);
    }
    let now = std::time::Instant::now();
    let mut objects = s.objects.borrow_mut();
    objects.graphics.present_count += 1;
    let state = &mut objects.graphics.vulkan;
    let unique = state.online_presented != state.online_captured;
    state.online_presented = state.online_captured;
    if state.memory_report.is_none_or(|last| now.duration_since(last).as_secs() >= 10) {
        state.memory_report = Some(now);
        drop(objects);
        crate::session_metrics::native_memory();
        renderer.borrow().log_storage();
    }
    Ok(Some(unique))
}

pub(super) fn invoke(s: &Session, r: &Request) -> Result<Option<Reply>> {
    invoke_with_context(s, r, None)
}

pub(super) fn invoke_with_context(s: &Session, r: &Request, context: Option<rbo_runtime::online::media::MediaContext>) -> Result<Option<Reply>> {
    let renderer = {
        s.objects
            .borrow()
            .graphics
            .modern
            .as_ref()
            .and_then(|a| a.vulkan.clone())
    };
    let Some(renderer) = renderer else {
        return Ok(None);
    };
    let device_id = match r {
        Request::Direct3DScene { object, .. }
        | Request::Direct3DClear { object, .. }
        | Request::Direct3DBindTexture { object, .. }
        | Request::Direct3DIndexedQuad { object, .. }
        | Request::Direct3DIndexedTriangle { object, .. }
        | Request::Direct3DRenderState { object, .. }
        | Request::Direct3DTextureState { object, .. }
        | Request::Direct3DSetTransform { object, .. }
        | Request::Direct3DSetViewport { object, .. }
        | Request::Direct3DDisableStencil { object }
        | Request::Direct3DClearTexture { object }
        | Request::Direct3DBindRenderTarget { object, .. }
        | Request::Direct3DDeviceRelease { object } => Some(*object),
        _ => None,
    };
    if let Some(id) = device_id {
        if !s.objects.borrow().graphics.devices.contains_key(&id) {
            return Err("Unknown/released Vulkan device".into());
        }
    }
    // Loading writes an atlas in many Lock/Unlock pairs. Keep the latest
    // pixels in its existing CPU shadow and submit once when changing surfaces
    // or starting rendering. Never postpone an update to a resident texture.
    if matches!(r, Request::DrawSurfaceLock { .. } | Request::Direct3DScene { .. }) {
        let mut o = s.objects.borrow_mut();
        let state = &mut o.graphics.vulkan;
        if let Some(id) = state.pending_upload {
            if !matches!(r, Request::DrawSurfaceLock { object, .. } if *object == id) {
                let t = state.textures.get_mut(&id).ok_or("Missing pending texture")?;
                upload_prepared(&mut renderer.borrow_mut(), id, t, None, state.conversion.take())?;
                t.uploaded = true;
                state.pending_upload = None;
            }
        }
    }
    let result = match r {
        Request::OnlineSurfaceCreate { parent, object, descriptor } => {
            com32::rollback_offscreen_dimensions(descriptor)?;
            // Native memory placement is cosmetic for the modern renderer.
            // If the source's video-memory attempt fails, retry its documented
            // system-memory fallback using the same reserved COM identity.
            let expected = {
                let state = s.objects.borrow();
                state.free_com.last().copied().map_or_else(|| com32::object_slot(state.next_com), Ok)?
            };
            if expected != *object {
                return Err("Confirmed offscreen COM identity differs from rollback allocation".into());
            }
            let create = |descriptor: Vec<u8>| super::draw_surfaces::invoke(s, &Request::CreateDrawSurface {
                object: *parent, descriptor, destination: *object,
            });
            let mut reply = create(descriptor.clone())?;
            let caps = word(descriptor, 104);
            if reply.value != 0 && caps & 0x4000 != 0 {
                super::super::recycle_com_object(s, *object)?;
                let mut fallback = descriptor.clone();
                fallback[104..108].copy_from_slice(&((caps & !0x4000) | 0x800).to_le_bytes());
                reply = create(fallback)?;
            }
            if reply.value != 0 {
                return Err(format!("Confirmed offscreen creation failed HRESULT={:08x} caps={caps:08x}", reply.value));
            }
            if reply.writes.len() != 2
                || reply.writes[0].address != *object || reply.writes[0].bytes != object.to_le_bytes()
                || reply.writes[1].address != *object || reply.writes[1].bytes != com32::SURFACE_VTABLE.to_le_bytes()
            {
                return Err("Confirmed offscreen creation returned a different object".into());
            }
            // Preserve the requested logical dimensions/caps in the facade.
            s.objects.borrow_mut().graphics.surfaces.get_mut(object)
                .ok_or("Confirmed offscreen surface missing")?.requested = descriptor.clone();
            Reply::value(0)
        }
        Request::OnlineSurfaceRelease { object } => {
            {
                let o = s.objects.borrow();
                let surface = o.graphics.surfaces.get(object).ok_or("Unknown confirmed offscreen surface")?;
                com32::rollback_offscreen_dimensions(&surface.requested)?;
                if surface.primary || o.graphics.vulkan.lock.as_ref().is_some_and(|lock| lock.0 == *object) {
                    return Err("Cannot release primary or locked confirmed surface".into());
                }
            }
            renderer.borrow_mut().release_target(*object)?;
            let reply = super::draw_surfaces::invoke(s, &Request::DrawSurfaceRelease { object: *object })?;
            if reply.value != 0 || !reply.writes.is_empty() {
                return Err("Confirmed offscreen release reference count differs".into());
            }
            super::super::recycle_com_object(s, *object)?;
            Reply::value(0)
        }
        Request::OnlineTextureCreate { parent, object, descriptor } => {
            super::pointer(s,*parent)?;
            super::draw_textures::validate_descriptor(descriptor)?;
            let (w,h,bits)=(word(descriptor,12),word(descriptor,8),word(descriptor,84));
            let pitch=(w*(bits/8)+3)&!3;
            let identity=super::super::reserve_com_object(s)?;
            if identity!=*object {return Err("Confirmed texture COM identity differs from rollback allocation".into());}
            let t=Texture{descriptor:descriptor.clone(),pixels:vec![0;pitch as usize*h as usize],pitch,uploaded:false};
            if s.objects.borrow_mut().graphics.vulkan.textures.insert(identity,t).is_some(){return Err("Duplicate confirmed texture".into());}
            Reply::value(0)
        }
        Request::OnlineTextureRelease { object } => {
            let mut o=s.objects.borrow_mut();
            let state=&mut o.graphics.vulkan;
            if state.lock.as_ref().is_some_and(|lock|lock.0==*object) || state.textures.remove(object).is_none(){return Err("Invalid confirmed texture release".into());}
            state.invalidate_lobby(*object);
            if state.pending_upload==Some(*object){state.pending_upload=None;state.conversion=None;}
            drop(o);
            renderer.borrow_mut().release_texture(*object);
            super::super::recycle_com_object(s,*object)?;
            Reply::value(0)
        }
        Request::OnlineTextureUpload { object, pixels } => {
            let mut o = s.objects.borrow_mut();
            let state = &mut o.graphics.vulkan;
            if state.lock.is_some() { return Err("Confirmed upload while a native texture is locked".into()); }
            state.invalidate_lobby(*object);
            let texture = state.textures.get_mut(object).ok_or("Unknown confirmed texture identity")?;
            if texture.pixels.len() != pixels.0.len() { return Err("Confirmed texture upload size mismatch".into()); }
            texture.pixels.copy_from_slice(&pixels.0);
            let digest = ((word(&texture.descriptor,12),word(&texture.descriptor,8)) == (2048,1024))
                .then(|| rbo_runtime::image::digest(&pixels.0));
            upload_texture(&mut renderer.borrow_mut(), *object, texture, digest.as_deref())?;
            texture.uploaded = true;
            if state.pending_upload == Some(*object) { state.pending_upload = None; state.conversion = None; }
            Reply::value(0)
        }
        Request::CreateDirect3DDevice {
            object,
            guid,
            surface,
            destination,
        } => {
            let (w, h, expected, valid) = {
                let o = s.objects.borrow();
                let d = &o
                    .graphics
                    .surfaces
                    .get(surface)
                    .ok_or("Unknown Vulkan source render surface")?
                    .requested;
                (
                    word(d, 12),
                    word(d, 8),
                    o.graphics.modern.as_ref().unwrap().descriptor(),
                    o.graphics.modern_objects.contains(object),
                )
            };
            if !valid || guid.as_slice() != &expected[196..212] {
                return Err("Vulkan device source GUID/parent mismatch".into());
            }
            let presentation={let host=s.host.borrow();rbo_render_vulkan::presentation::Presentation::new(host.native_widescreen(),host.display_size().unwrap_or([640,480]))?.with_aspect_ratio(host.keep_aspect_ratio())};
            renderer.borrow_mut().presentation(presentation)?;
            if let Some((w,h,rgba))=s.host.borrow().bezel()?{renderer.borrow_mut().bezel(w,h,&rgba)?;}
            renderer.borrow_mut().target(*surface, w, h)?;
            let guest = super::super::reserve_com_object(s)?;
            let mut o = s.objects.borrow_mut();
            o.graphics.vulkan.initial = *surface;
            o.graphics.vulkan.device = guest;
            o.graphics.devices.insert(
                guest,
                super::d3d_devices::Device {
                    pointer: 0,
                    modern: true,
                    target: *surface,
                    target_description: Some([22, 1, 1, 0, 0, 0, w, h]),
                    depth_description: Some([80, 1, 2, 0, 0, 0, w, h]),
                    depth_surface: 0,
                },
            );
            let mut reply = Reply::with_bytes(0, *destination, guest.to_le_bytes().to_vec());
            reply.writes.push(Write {
                address: guest,
                bytes: com32::D3D_DEVICE_VTABLE.to_le_bytes().to_vec(),
            });
            reply
        }
        Request::CreateDrawSurface {
            object,
            descriptor,
            destination,
        } if descriptor.len() == 124 && word(descriptor, 104) & 0x1000 != 0 => {
            super::pointer(s, *object)?;
            super::draw_textures::validate_descriptor(descriptor)?;
            let (w, h, bits) = (
                word(descriptor, 12),
                word(descriptor, 8),
                word(descriptor, 84),
            );
            if w == 0 || h == 0 || w > 4096 || h > 4096 || !matches!(bits, 16 | 32) {
                return Err("Vulkan source texture descriptor invalid".into());
            }
            let guest = super::super::reserve_com_object(s)?;
            let pitch = (w * (bits / 8) + 3) & !3;
            let t = Texture {
                descriptor: descriptor.clone(),
                pixels: vec![0; pitch as usize * h as usize],
                pitch,
                // A newly created texture is often overwritten before its first bind.
                uploaded: false,
            };
            s.objects
                .borrow_mut()
                .graphics
                .vulkan
                .textures
                .insert(guest, t);
            let mut reply = Reply::with_bytes(0, *destination, guest.to_le_bytes().to_vec());
            reply.writes.push(Write {
                address: guest,
                bytes: com32::SURFACE_VTABLE.to_le_bytes().to_vec(),
            });
            reply
        }
        Request::DrawSurfaceGetDesc {
            object,
            destination,
        } if s
            .objects
            .borrow()
            .graphics
            .vulkan
            .textures
            .contains_key(object) =>
        {
            Reply::with_bytes(
                0,
                *destination,
                s.objects.borrow().graphics.vulkan.textures[object]
                    .descriptor
                    .clone(),
            )
        }
        Request::DrawSurfaceClearBlack { object }
            if s.objects
                .borrow()
                .graphics
                .vulkan
                .textures
                .contains_key(object) =>
        {
            let mut o = s.objects.borrow_mut();
            o.graphics.vulkan.invalidate_lobby(*object);
            let t = o.graphics.vulkan.textures.get_mut(object).unwrap();
            t.pixels.fill(0);
            if t.uploaded {
                renderer.borrow_mut().upload(*object, word(&t.descriptor, 12), word(&t.descriptor, 8), &rgba(t)?)?;
            }
            Reply::value(0)
        }
        Request::DrawSurfaceClearBlack { object } if context.is_some() && s.objects.borrow()
            .graphics.surfaces.get(object).is_some_and(|surface|
                com32::rollback_offscreen_dimensions(&surface.requested).is_ok()) =>
        {
            let (width, height) = {
                let o = s.objects.borrow();
                let [w, h] = com32::rollback_offscreen_dimensions(&o.graphics.surfaces[object].requested)?;
                (w, h)
            };
            let mut render = renderer.borrow_mut();
            render.ensure_target(*object, width, height)?;
            render.clear_offscreen_black(*object)?;
            Reply::value(0)
        }
        Request::DrawSurfaceRelease { object }
            if s.objects
                .borrow()
                .graphics
                .vulkan
                .textures
                .contains_key(object) =>
        {
            if s.objects
                .borrow()
                .graphics
                .vulkan
                .lock
                .as_ref()
                .is_some_and(|v| v.0 == *object)
            {
                return Err("Release of locked Vulkan texture".into());
            }
            renderer.borrow_mut().release_texture(*object);
            {
                let mut o = s.objects.borrow_mut();
                let state = &mut o.graphics.vulkan;
                if state.pending_upload == Some(*object) {
                    state.conversion = None;
                    state.pending_upload = None;
                }
                state.invalidate_lobby(*object);
                state.textures.remove(object);
            }
            // The texture and its binding are gone; retire the guest identity
            // as well, so a long session does not exhaust the bounded pool.
            let mut reply=Reply::value(0);
            reply.writes.push(super::super::recycle_com_object(s,*object)?);
            reply
        }
        Request::DrawSurfaceLock {
            object,
            destination,
            flags,
        } => {
            if *flags != 0x4800 || s.objects.borrow().graphics.vulkan.lock.is_some() {
                return Err("Vulkan Lock flags/nesting outside contract".into());
            }
            // Live texture locks already populate the complete guest shadow.
            // Return only the descriptor instead of cloning and replaying the
            // same image a second time. Probes and readbacks keep full replies.
            if s.manual_menu {
                let mut objects = s.objects.borrow_mut();
                let state = &mut objects.graphics.vulkan;
                if let Some(t) = state.textures.get(object) {
                    let shadow = rbo_runtime::memory::TEXTURE_LOCK_SHADOW;
                    let len = t.pixels.len();
                    let mut desc = t.descriptor.clone();
                    let mut machine = s.machine.borrow_mut();
                    machine.memory.validate_write(*destination,124)?;
                    if len <= 1024*1024 && (word(&desc,12),word(&desc,8)) != (2048,1024) {
                        machine.memory.map_local_texture_lock(*object,&t.pixels)?;
                    } else {
                        machine.memory.map_texture_lock(&t.pixels)?;
                    }
                    desc[4..8].copy_from_slice(&0x10180fu32.to_le_bytes());
                    desc[16..20].copy_from_slice(&t.pitch.to_le_bytes());
                    desc[36..40].copy_from_slice(&shadow.to_le_bytes());
                    state.lock = Some((*object,len as u32,None));
                    return Ok(Some(Reply::with_bytes(0,*destination,desc)));
                }
            }
            let (mut desc, bytes, readback) = {
                let o = s.objects.borrow();
                if let Some(t) = o.graphics.vulkan.textures.get(object) {
                    let mut d = t.descriptor.clone();
                    d[16..20].copy_from_slice(&t.pitch.to_le_bytes());
                    (d, t.pixels.clone(), false)
                } else {
                    let d = o
                        .graphics
                        .surfaces
                        .get(object)
                        .ok_or("Unknown Vulkan lock surface")?
                        .requested
                        .clone();
                    drop(o);
                    let mut bytes = renderer.borrow_mut().readback(*object)?;
                    for p in bytes.chunks_exact_mut(4) {
                        p.swap(0, 2);p[3]=255;
                    }
                    let mut d = d;
                    let pitch = word(&d, 12) * 4;
                    d[16..20].copy_from_slice(&pitch.to_le_bytes());
                    (d, bytes, true)
                }
            };
            let hash = if readback {
                Some(rbo_runtime::image::digest(&bytes))
            } else {
                None
            };
            desc[4..8].copy_from_slice(&0x10180fu32.to_le_bytes());
            desc[36..40].copy_from_slice(&rbo_runtime::memory::TEXTURE_LOCK_SHADOW.to_le_bytes());
            s.machine
                .borrow()
                .memory
                .validate_write(*destination, 124)?;
            s.machine.borrow_mut().memory.map_texture_lock(&bytes)?;
            s.objects.borrow_mut().graphics.vulkan.lock = Some((*object, bytes.len() as u32, hash));
            let mut reply = Reply::with_bytes(0, *destination, desc);
            reply.writes.push(Write {
                address: rbo_runtime::memory::TEXTURE_LOCK_SHADOW,
                bytes,
            });
            reply
        }
        Request::DrawSurfaceUnlock { object, .. }
        | Request::DrawSurfaceUnlockLocal { object, .. } => {
            let (locked, length, readback) = s
                .objects
                .borrow()
                .graphics
                .vulkan
                .lock
                .clone()
                .ok_or("No Vulkan lock")?;
            if locked != *object {
                return Err("Vulkan unlock identity mismatch".into());
            }
            let machine = s.machine.borrow();
            let pixels = machine.memory.read(rbo_runtime::memory::TEXTURE_LOCK_SHADOW, length as usize)?;
            if machine.memory.texture_lock_bytes()?.len() != pixels.len() {
                return Err("Vulkan unlock length mismatch".into());
            }
            let digest = match r {
                Request::DrawSurfaceUnlockLocal { snapshot, .. } => {
                    if !s.manual_menu || readback.is_some() || !machine.memory.is_local_texture(*object)
                        || !snapshot.matches(pixels)
                    {
                        return Err("Local texture changed across Unlock".into());
                    }
                    None
                }
                Request::DrawSurfaceUnlock { sha256, .. } => {
                    if machine.memory.texture_lock_digest()? != sha256.as_str()
                        || readback.as_ref().is_some_and(|v| v != sha256)
                    {
                        return Err("Vulkan unlock digest mismatch/readback modified".into());
                    }
                    Some(sha256.as_str())
                }
                _ => unreachable!(),
            };
            if readback.is_none() {
                let mut o = s.objects.borrow_mut();
                let state = &mut o.graphics.vulkan;
                state.invalidate_lobby(*object);
                let t = state.textures.get_mut(object).ok_or("Texture released during Lock")?;
                if pixels.len() != t.pixels.len() {
                    return Err("Texture shadow size changed".into());
                }
                t.pixels.copy_from_slice(pixels);
                let (w, h) = (word(&t.descriptor, 12), word(&t.descriptor, 8));
                // Landscape recognition needs this exact Unlock's digest.
                if !t.uploaded && (w, h) != (2048, 1024) {
                    state.pending_upload = Some(*object);
                    state.conversion = PreparedAtlas::start(*object, t);
                } else {
                    upload_texture(&mut renderer.borrow_mut(), *object, t, digest)?;
                    t.uploaded = true;
                }
            }
            drop(machine);
            s.machine.borrow_mut().memory.unmap_texture_lock(length)?;
            s.objects.borrow_mut().graphics.vulkan.lock = None;
            Reply::value(0)
        }
        Request::Direct3DDeviceRelease { object } => {
            s.objects
                .borrow_mut()
                .graphics
                .devices
                .remove(object)
                .ok_or("Unknown Vulkan device release")?;
            Reply::value(0)
        }
        Request::Direct3DScene { begin, .. } => {
            let offline = context.is_none();
            let (scene, camera) = if let Some(ctx) = context {
                (ctx.scene, ctx.camera)
            } else {
                let m = s.machine.borrow();
                (m.memory.read32(crate::session_metrics::SCENE).ok(), m.visual.camera)
            };
            let mut r = renderer.borrow_mut();
            r.scene_mode(scene, offline);
            r.camera(camera);
            if !*begin { r.end_scene(); }
            Reply::value(0)
        },
        Request::Direct3DSetTransform { state, matrix, .. } => {
            s.objects
                .borrow_mut()
                .graphics
                .vulkan
                .transforms
                .insert(*state, *matrix);
            Reply::value(0)
        }
        Request::Direct3DSetViewport { viewport, .. } => {
            renderer.borrow_mut().viewport(*viewport);
            Reply::value(0)
        }
        Request::Direct3DDisableStencil { .. } => {
            renderer.borrow_mut().state(52, 0)?;
            Reply::value(0)
        }
        Request::Direct3DClearTexture { .. } => {
            renderer.borrow_mut().bind_texture(None)?;
            Reply::value(0)
        }
        Request::Direct3DBindTexture { texture, .. } => {
            // Preserve the zero surface (including opaque formats) when bound
            // before the first Unlock. All subsequent uploads remain ordered.
            let mut o = s.objects.borrow_mut();
            let state = &mut o.graphics.vulkan;
            if let Some(t) = state.textures.get_mut(texture) {
                if !t.uploaded {
                    upload_prepared(&mut renderer.borrow_mut(), *texture, t, None, state.conversion.take())?;
                    t.uploaded = true;
                    if state.pending_upload == Some(*texture) {
                        state.pending_upload = None;
                    }
                }
            }
            drop(o);
            renderer.borrow_mut().bind_texture(Some(*texture))?;
            Reply::value(0)
        }
        Request::Direct3DRenderState { state, value, .. } => {
            if let RenderPlan::Native(states) = graphics::render_state(*state, *value)? {
                let mut renderer = renderer.borrow_mut();
                for (k, v) in states {
                    renderer.state(k, v)?;
                }
            }
            Reply::value(0)
        }
        Request::Direct3DTextureState {
            stage,
            state,
            value,
            ..
        } => {
            if let TexturePlan::Sampler(states) = graphics::texture_state(*stage, *state, *value)? {
                let mut renderer = renderer.borrow_mut();
                for (k, v) in states {
                    if matches!(k, 5 | 6) {
                        renderer.filter(k, v == 2);
                    }
                }
            }
            Reply::value(0)
        }
        Request::Direct3DClear { flags, color, .. } => {
            Reply::value(renderer.borrow_mut().clear(*flags, *color)?)
        }
        Request::Direct3DIndexedQuad { vertices, .. }
        | Request::Direct3DIndexedTriangle { vertices, .. } => {
            let metadata=if let Some(context)=context{context.metadata}else{let m=s.machine.borrow();if m.visual.wide{let ptr=m.memory.read32(m.regs[4].checked_add(16).ok_or("Visual draw stack overflow")?)?;m.visual.metadata(ptr)}else{Default::default()}};
            let mut renderer = renderer.borrow_mut();
            let original = renderer.bound_texture();
            let mut replacement = None;
            if context.is_none() {
                if let Some((column, row)) = skill_region(vertices) {
                    if std::env::var_os("RBO_GAME_LANGUAGE").as_deref() == Some(std::ffi::OsStr::new("english-wip")) {
                        let mut objects = s.objects.borrow_mut();
                        let graphics = &mut objects.graphics.vulkan;
                        if let Some(atlas) = original.and_then(|id| graphics.textures.get(&id)) {
                            if let Some(index) = japanese_skill_atlas(atlas) {
                                let id = SKILL_LABELS - index as u32;
                                if !SKILL_COLUMNS[index * 2 + column][row].is_empty() {
                                    if !graphics.skill_labels_uploaded[index] {
                                        if let Some(bitmap) = skill_bitmap(&s.machine.borrow().memory, index, stat_sheet(graphics).as_deref()) {
                                            renderer.upload(id, 512, 512, &bitmap)?;
                                            graphics.skill_labels_uploaded[index] = true;
                                            rbo_diagnostics::line(format_args!("RBO_LOCALIZATION skill_atlas={} skill_style=Agi fallback=DF_SOUW5_12", index + 1));
                                        }
                                    }
                                    if graphics.skill_labels_uploaded[index] { replacement = Some(id); }
                                }
                            }
                        }
                    }
                }
            }
            if replacement.is_none() && context.is_none() &&
                std::env::var_os("RBO_GAME_LANGUAGE").as_deref() == Some(std::ffi::OsStr::new("english-wip"))
            {
                let mut objects = s.objects.borrow_mut();
                let graphics = &mut objects.graphics.vulkan;
                if let Some(id) = original {
                    let machine = s.machine.borrow();
                    if machine.memory.read32(crate::session_metrics::SCENE).ok() == Some(6) {
                        if let Some(texture) = graphics.textures.get(&id) {
                            if let Some(stage) = information_chip(texture) {
                                let translated = SKILL_LABELS - 4 - stage as u32;
                                if graphics.information_uploaded[stage] != Some(id) {
                                    if let Some(pixels) = ui_font(&machine.memory,12)
                                        .and_then(|font| translated_information(texture,font,stage))
                                    {
                                        renderer.upload(translated,512,512,&pixels)?;
                                        graphics.information_uploaded[stage] = Some(id);
                                    }
                                }
                                if graphics.information_uploaded[stage] == Some(id) {
                                    replacement = Some(translated);
                                }
                            }
                        }
                    }
                    if let Some(texture) = graphics.textures.get(&id).filter(|t| replay_atlas(t)) {
                        let translated = SKILL_LABELS - 12;
                        if graphics.replay_atlas_uploaded != Some(id) {
                            if let Some(pixels) = ui_font(&machine.memory, 12)
                                .and_then(|font| translated_replay(texture, font))
                            {
                                renderer.upload(translated, 1024, 1024, &pixels)?;
                                graphics.replay_atlas_uploaded = Some(id);
                            }
                        }
                        if graphics.replay_atlas_uploaded == Some(id) { replacement = Some(translated); }
                    }
                    let translated = SKILL_LABELS - 3;
                    // Check the current atlas even on a cache hit. A recycled
                    // texture may now contain the gameplay HUD or another menu.
                    if let Some(texture) = graphics.lobby_source(id) {
                        if graphics.lobby_note_uploaded == Some(id) {
                            replacement = Some(translated);
                        } else if let Some(pixels) = translated_lobby_note(&machine.memory, texture) {
                            renderer.upload(translated, 1024, 1024, &pixels)?;
                            graphics.lobby_note_uploaded = Some(id);
                            replacement = Some(translated);
                        }
                    }
                }
            }
            if let Some(id) = replacement {
                renderer.bind_texture(Some(id))?;
                let extended = if id == SKILL_LABELS - 3 { control_quad(vertices) } else { None };
                let adjusted = extended.as_ref().map_or(&vertices[..], |quad| &quad[..]);
                let draw = renderer.draw_landscape_edges(adjusted,metadata.anchor,metadata.background_projection,metadata.world_scale,metadata.landscape_edges);
                let restore = renderer.bind_texture(original);
                draw?;
                restore?;
            } else {
                renderer.draw_landscape_edges(vertices,metadata.anchor,metadata.background_projection,metadata.world_scale,metadata.landscape_edges)?;
            }
            Reply::value(0)
        }
        Request::Direct3DBindRenderTarget { surface, .. } => {
            let (w, h) = {
                let o = s.objects.borrow();
                let d = &o
                    .graphics
                    .surfaces
                    .get(surface)
                    .ok_or("Vulkan render target surface missing")?
                    .requested;
                (word(d, 12), word(d, 8))
            };
            renderer.borrow_mut().target(*surface, w, h)?;
            renderer.borrow_mut().bind_target(*surface)?;
            Reply::value(0)
        }
        Request::DrawSurfaceCopy{object,source,destination,source_rect} => {
            let (w,h)={let o=s.objects.borrow();let g=&o.graphics;
                if !g.surfaces.contains_key(source){return Err("BltFast source is not a live surface".into());}
                let d=&g.surfaces.get(object).ok_or("BltFast destination is not a live surface")?;
                if d.primary{return Err("BltFast primary destination not reviewed".into());}
                (word(&d.requested,12),word(&d.requested,8))};
            let mut renderer=renderer.borrow_mut();
            renderer.target_size(*source)?; // Never invent missing source pixels.
            renderer.ensure_target(*object,w,h)?;
            renderer.copy_target(*source,*object,*source_rect,*destination)?;
            Reply::value(0)
        }
        Request::DrawSurfacePresent {
            object,
            source,
            source_rect,
            ..
        } => {
            if !s
                .objects
                .borrow()
                .graphics
                .surfaces
                .get(object)
                .is_some_and(|v| v.primary)
            {
                return Err("Vulkan presentation requires own primary".into());
            }
            let size = renderer.borrow().target_size(*source)?;
            if *source_rect != [0, 0, size[0] as i32, size[1] as i32] {
                return Err("Vulkan presentation source rectangle mismatch".into());
            }
            let (hwnd, ready) = {
                let o = s.objects.borrow();
                (
                    *o.windows.first().ok_or("Vulkan own HWND missing")?,
                    o.fixed_client_ready,
                )
            };
            let mut requested = s.host.borrow().display_size().unwrap_or([640, 480]);
            if !ready {
                let mode=s.host.borrow().window_mode();
                if mode==crate::display_mode::Mode::Windowed {
                    let actual = crate::callback_probe::resize_window_client(hwnd, requested)?;
                    if actual != requested {
                        eprintln!("RBO_DISPLAY requested_client={requested:?} actual_client={actual:?}");
                    }
                    requested = actual;
                }
                let display=crate::display_mode::apply(hwnd,mode,requested)?;
                if mode!=crate::display_mode::Mode::Windowed{requested=[(display.rect.right-display.rect.left)as u32,(display.rect.bottom-display.rect.top)as u32];}
                s.objects.borrow_mut().display=Some(display);
                if requested.contains(&0) {
                    let mut renderer = renderer.borrow_mut();
                    renderer.flush()?;
                    renderer.finish_frame();
                    return Ok(Some(Reply::value(0)));
                }
                let instance = unsafe {
                    windows_sys::Win32::System::LibraryLoader::GetModuleHandleA(std::ptr::null())
                };
                unsafe {
                    renderer.borrow_mut().attach_window(
                        hwnd as isize,
                        instance as isize,
                        requested[0],
                        requested[1],
                    )
                }?;
                s.objects.borrow_mut().fixed_client_ready = true;
            }
            if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd) } != 0 {
                {let mut renderer=renderer.borrow_mut();renderer.flush()?;renderer.finish_frame();}
                let mut o=s.objects.borrow_mut();
                o.metrics.set_minimized(true,std::time::Instant::now());
                return Ok(Some(Reply::value(0)));
            }
            let mut client = windows_sys::Win32::Foundation::RECT::default();
            if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client) } == 0 {
                return Err("Cannot read the presentation client size".into());
            }
            if client.right <= 0 || client.bottom <= 0 {
                let mut renderer = renderer.borrow_mut();
                renderer.flush()?;
                renderer.finish_frame();
                return Ok(Some(Reply::value(0)));
            }
            if context.is_some() {
                renderer.borrow_mut().capture_online_frame(*source)?;
                s.objects.borrow_mut().graphics.vulkan.online_captured += 1;
                return Ok(Some(Reply::value(0)));
            }
            let location = if s.objects.borrow().metrics.profiling_gameplay() {
                crate::gameplay_metrics::location(&s.machine.borrow().memory)
            } else {
                None
            };
            renderer.borrow_mut().profile_location(location);
            let present_start = std::time::Instant::now();
            let presented = renderer
                .borrow_mut()
                .present(*source, client.right as u32, client.bottom as u32)?;
            let present_finished = std::time::Instant::now();
            if presented {
                let mut o = s.objects.borrow_mut();
                o.graphics.present_count += 1;
                let now=std::time::Instant::now();
                let load_sample = o.metrics.awaiting_first_present();
                if load_sample || o.graphics.vulkan.memory_report.is_none_or(|last| now.duration_since(last).as_secs() >= 10) {
                    o.graphics.vulkan.memory_report = Some(now);
                    crate::session_metrics::native_memory();
                    if load_sample {
                        use windows_sys::Win32::Foundation::{GetLastError, SetLastError};
                        let last_error = unsafe { GetLastError() };
                        renderer.borrow().log_storage();
                        unsafe { SetLastError(last_error) };
                    }
                }
                o.metrics.set_minimized(false,now);
                o.metrics.presented(now);
                if context.is_none() {
                    o.metrics.observe_logic(s.machine.borrow().logic_updates,now);
                    let machine=s.machine.borrow();
                    o.metrics.observe_gameplay(&machine.memory,machine.logic_updates,now,Some(now.saturating_duration_since(present_start)));
                }
            }
            if presented && context.is_none() {
                let machine = s.machine.borrow();
                if let Some(deadline) = machine.offline_replay_deadline()
                    .filter(|d| d.saturating_duration_since(std::time::Instant::now())
                        > std::time::Duration::from_micros(450))
                {
                    let location = location.or_else(|| crate::gameplay_metrics::location(&machine.memory));
                    // Leave room for input and timer polling. A slow presentation
                    // consumes its own budget, with no dropped simulation ticks.
                    // A full scene submission is a poor predictor of a resident blit.
                    // Consume the last sample once, so a resize/stall cannot latch.
                    let mut estimate = s.objects.borrow_mut().metrics.replay_cost.take()
                        .unwrap_or_else(|| present_finished.duration_since(present_start))
                        .max(std::time::Duration::from_micros(150));
                    for _ in 0..3 {
                        let start = std::time::Instant::now();
                        if location.is_none() || deadline.saturating_duration_since(start)
                            <= estimate + std::time::Duration::from_micros(450) { break; }
                        if !renderer.borrow_mut().replay_scene(*source, client.right as u32,
                            client.bottom as u32)? { break; }
                        let now = std::time::Instant::now();
                        estimate = now.duration_since(start);
                        let mut objects = s.objects.borrow_mut();
                        objects.graphics.present_count += 1;
                        objects.metrics.presented(now);
                        objects.metrics.observe_logic(machine.logic_updates, now);
                        objects.metrics.observe_replay(location, machine.logic_updates,now,estimate);
                    }
                }
            }
            Reply::value(0)
        }
        _ => return Ok(None),
    };
    Ok(Some(result))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recycled_hud_texture_cannot_use_lobby_translation() {
        let mut state = State::default();
        let id = 42;
        state.lobby_note_uploaded = Some(id);
        state.invalidate_lobby(id + 1);
        assert_eq!(state.lobby_note_uploaded, Some(id));
        // Simulate a stale cache entry even if a release notification is missed.
        let mut hud = texture(32, [0xff0000, 0xff00, 0xff, 0xff000000], 0);
        hud.descriptor[8..12].copy_from_slice(&1024u32.to_le_bytes());
        hud.descriptor[12..16].copy_from_slice(&1024u32.to_le_bytes());
        hud.pitch = 4096;
        hud.pixels = vec![0; 4096 * 1024];
        state.textures.insert(id, hud);
        assert!(state.lobby_source(id).is_none());
        state.invalidate_lobby(id);
        assert_eq!(state.lobby_note_uploaded, None);
    }

    #[test]fn landscape_fingerprints_exclude_sky_effects_other_assets_and_wrong_dimensions(){
        let ground="714cd9d403e4caa67dd85a3e8d887a0d2102edb04c85b1146cc8d6ed2e48f754";
        assert!(stage02_landscape(2048,1024,ground));assert!(!stage02_landscape(1024,1024,ground));
        for sha in["d25fa59b3c05482a403fa12e73707e4a16dbd007490a3a3a6dd696ec7f92f39b","98ae631dcbf4d10bcb94d524542632fb708536d536c06ac07b0f17e800fb1d7d","e614b57ebf83b31e302ff2c36afd3980e5f1fea27c78cee2f63e1646a368213e","unknown"]{assert!(!stage02_landscape(2048,1024,sha));}
    }
    #[test]
    fn pending_atlas_disallows_recycled_or_modified_content() {
        let image = || texture(16,[0xf800,0x7e0,0x1f,0],0x1234);
        let job = || {
            let (tx,ready) = std::sync::mpsc::sync_channel(1);
            tx.send((image(),vec![17;8])).unwrap();
            PreparedAtlas { id:11,ready }
        };
        assert!(job().take(12,&image()).is_none());
        let mut live=image();
        live.pixels[0]^=1;
        assert!(job().take(11,&live).is_none());
        assert_eq!(job().take(11,&image()),Some(vec![17;8]));
    }

    fn texture(bits: u32, masks: [u32; 4], value: u32) -> Texture {
        let mut descriptor = vec![0; 124];
        for (i, v) in [
            (8, 2u32),
            (12, 1),
            (84, bits),
            (88, masks[0]),
            (92, masks[1]),
            (96, masks[2]),
            (100, masks[3]),
        ] {
            descriptor[i..i + 4].copy_from_slice(&v.to_le_bytes());
        }
        let mut pixels = vec![0xa5; 16];
        for i in [0, 8] {
            pixels[i..i + (bits / 8) as usize]
                .copy_from_slice(&value.to_le_bytes()[..(bits / 8) as usize]);
        }
        Texture {
            descriptor,
            pixels,
            pitch: 8,
            uploaded: false,
        }
    }
    #[test]
    fn vulkan_texture_registry_matches_rollback_shadows() {
        use rbo_runtime::online::{media::MediaObject, resources::MediaResources};
        use rbo_runtime::threads::rollback::{ClockOrigin, RollbackExecution};
        let session = super::super::tests::session();
        let first = super::super::super::reserve_com_object(&session).unwrap();
        let second = super::super::super::reserve_com_object(&session).unwrap();
        for object in [first, second] {
            let mut image = texture(32, [0xff0000, 0xff00, 0xff, 0xff000000], 0);
            image.descriptor[..4].copy_from_slice(&124u32.to_le_bytes());
            session.objects.borrow_mut().graphics.vulkan.textures.insert(object, image);
            session.machine.borrow_mut().memory.write32(object, com32::SURFACE_VTABLE).unwrap();
        }
        let state = session.objects.borrow();
        let mut identities = BTreeMap::new();
        state.graphics.append_online_media(&mut identities).unwrap();
        assert_eq!(identities.get(&first), Some(&MediaObject::Surface));
        assert_eq!(identities.get(&second), Some(&MediaObject::Surface));
        let mut resources = MediaResources::default();
        state.graphics.append_rollback_resources(&mut resources).unwrap();
        drop(state);
        let execution = RollbackExecution::adopt_shared(
            session.machine.clone(), session.dispatch, Default::default(), Default::default(),
            ClockOrigin::default(),
        ).unwrap();
        let execution = execution.with_media(identities).unwrap();
        assert!(execution.with_media_resources(resources).is_ok());
    }

    #[test]
    fn rgb_formats_preserve_alpha_channel_order_and_row_padding() {
        for (bits, masks, value, expected) in [
            (
                32,
                [0xff0000, 0xff00, 0xff, 0xff000000],
                0x80112233,
                [17, 34, 51, 128],
            ),
            (
                32,
                [0xff0000, 0xff00, 0xff, 0],
                0x80112233,
                [17, 34, 51, 255],
            ),
            (16, [0xf800, 0x7e0, 0x1f, 0], 0xf800, [255, 0, 0, 255]),
            (16, [0x7c00, 0x3e0, 0x1f, 0], 0x1f, [0, 0, 255, 255]),
            (16, [0x7c00, 0x3e0, 0x1f, 0x8000], 0x7c00, [255, 0, 0, 0]),
            (16, [0x7c00, 0x3e0, 0x1f, 0x8000], 0xfc00, [255, 0, 0, 255]),
            (16, [0xf00, 0xf0, 0xf, 0xf000], 0x8f00, [255, 0, 0, 136]),
        ] {
            assert_eq!(
                rgba(&texture(bits, masks, value)).unwrap(),
                expected.repeat(2)
            );
        }
    }
    #[test]
    fn large_texture_preserves_odd_rows_and_pitch_across_worker_boundary() {
        let mut image = texture(16, [0xf800, 0x7e0, 0x1f, 0], 0);
        let (width, height) = (513_u32, 257_u32);
        image.descriptor[8..12].copy_from_slice(&height.to_le_bytes());
        image.descriptor[12..16].copy_from_slice(&width.to_le_bytes());
        image.pitch = width * 2 + 6;
        image.pixels = vec![0xa5; (image.pitch * height) as usize];
        for (y, row) in image.pixels.chunks_exact_mut(image.pitch as usize).enumerate() {
            let bits = if y % 2 == 0 { 0xf800_u16 } else { 0x1f_u16 };
            for pixel in row[..width as usize * 2].chunks_exact_mut(2) {
                pixel.copy_from_slice(&bits.to_le_bytes());
            }
        }
        let output = rgba(&image).unwrap();
        assert_eq!(output.len(), (width * height * 4) as usize);
        for (y, row) in output.chunks_exact(width as usize * 4).enumerate() {
            let expected = if y % 2 == 0 { [255, 0, 0, 255] } else { [0, 0, 255, 255] };
            assert!(row.chunks_exact(4).all(|pixel| pixel == expected));
        }
    }
    #[test]
    fn vulkan_blt_fast_copies_live_surfaces_in_order_and_rejects_bad_bounds(){
        let s=super::super::tests::session();
        // Descriptor-only fixture has no native COM ownership to release.
        struct FixtureCleanup<'a>(&'a Session);
        impl Drop for FixtureCleanup<'_>{fn drop(&mut self){self.0.objects.borrow_mut().graphics.surfaces.clear();}}
        let _cleanup=FixtureCleanup(&s);
        let adapter=super::super::d3d9_adapter::Adapter::new().unwrap();
        let renderer=adapter.vulkan.as_ref().unwrap().clone();
        s.objects.borrow_mut().graphics.modern=Some(std::rc::Rc::new(adapter));
        let source=0x76010000;let destination=0x76010010;
        for id in [source,destination]{
            let mut desc=vec![0;124];desc[8..12].copy_from_slice(&64u32.to_le_bytes());desc[12..16].copy_from_slice(&64u32.to_le_bytes());
            s.objects.borrow_mut().graphics.surfaces.insert(id,super::super::draw_surfaces::Surface{pointer:0,primary:false,requested:desc,depth_format:None});
        }
        renderer.borrow_mut().target(source,64,64).unwrap();renderer.borrow_mut().clear(3,0xff123456).unwrap();
        let request=Request::DrawSurfaceCopy{object:destination,source,destination:[0,0],source_rect:[0,0,64,64]};
        assert_eq!(invoke(&s,&request).unwrap().unwrap().value,0);
        renderer.borrow_mut().clear(3,0xffabcdef).unwrap();
        assert!(renderer.borrow_mut().readback(destination).unwrap().chunks_exact(4).all(|p|p==[0x12,0x34,0x56,255]));
        assert!(renderer.borrow_mut().readback(source).unwrap().chunks_exact(4).all(|p|p==[0xab,0xcd,0xef,255]));
        assert!(invoke(&s,&Request::DrawSurfaceCopy{object:destination,source,destination:[1,0],source_rect:[0,0,64,64]}).is_err());
        s.objects.borrow_mut().graphics.surfaces.remove(&source);
        assert!(invoke(&s,&request).is_err());
    }
    #[test]
    fn offscreen_target_release_preserves_queued_copy_and_recreates_clean_target() {
        let mut renderer = rbo_render_vulkan::modern::Renderer::new("vulkan").unwrap();
        let (source, destination, copy) = (1, 2, 3);
        renderer.target(source, 64, 64).unwrap();
        renderer.clear(3, 0xff123456).unwrap();
        renderer.ensure_target(destination, 64, 64).unwrap();
        renderer.copy_target(source, destination, [0, 0, 64, 64], [0, 0]).unwrap();
        renderer.ensure_target(copy, 64, 64).unwrap();
        renderer.copy_target(destination, copy, [0, 0, 64, 64], [0, 0]).unwrap();
        assert!(renderer.release_target(source).is_err());
        renderer.release_target(destination).unwrap();
        assert!(renderer.target_size(destination).is_err());
        renderer.ensure_target(destination, 32, 32).unwrap();
        renderer.clear_offscreen_black(destination).unwrap();
        assert!(renderer.readback(copy).unwrap().chunks_exact(4).all(|pixel| pixel == [0x12, 0x34, 0x56, 255]));
        assert_eq!(renderer.target_size(destination).unwrap(), [32, 32]);
        assert!(renderer.readback(destination).unwrap().chunks_exact(4).all(|pixel| pixel[..3] == [0, 0, 0]));
    }
    #[test]
    fn released_vulkan_textures_reuse_guest_identity_across_a_long_session(){
        let s=super::super::tests::session();
        let adapter=super::super::d3d9_adapter::Adapter::new().unwrap();
        s.objects.borrow_mut().graphics.modern=Some(std::rc::Rc::new(adapter));
        for _ in 0..4200 {
            let object=super::super::super::reserve_com_object(&s).unwrap();
            s.objects.borrow_mut().graphics.vulkan.textures.insert(object,texture(32,[0xff0000,0xff00,0xff,0xff000000],0));
            let reply=invoke(&s,&Request::DrawSurfaceRelease{object}).unwrap().unwrap();
            for w in reply.writes{s.machine.borrow_mut().memory.write(w.address,&w.bytes).unwrap();}
            assert_eq!(s.machine.borrow().memory.read32(object).unwrap(),0);
        }
        assert_eq!(s.objects.borrow().next_com,1);
        assert_eq!(s.objects.borrow().free_com.len(),1);
        assert!(s.objects.borrow().graphics.vulkan.textures.is_empty());
    }
    #[test]
    fn local_unlock_checks_every_byte_and_keeps_the_lock_on_mismatch() {
        let mut s = super::super::tests::session();
        s.manual_menu = true;
        let adapter = super::super::d3d9_adapter::Adapter::new().unwrap();
        s.objects.borrow_mut().graphics.modern = Some(std::rc::Rc::new(adapter));
        let object = super::super::super::reserve_com_object(&s).unwrap();
        s.objects.borrow_mut().graphics.vulkan.textures.insert(
            object, texture(32, [0xff0000, 0xff00, 0xff, 0xff000000], 0));
        let destination = rbo_runtime::machine::STACK_BASE;
        let lock = Request::DrawSurfaceLock { object, destination, flags: 0x4800 };
        let reply = invoke(&s, &lock).unwrap().unwrap();
        assert_eq!(reply.writes.len(),1);
        assert_eq!(reply.writes[0].address,destination);
        let shadow = rbo_runtime::memory::TEXTURE_LOCK_SHADOW;
        let (unlock, cleanup) = {
            let mut m = s.machine.borrow_mut();
            let sp = m.regs[4];
            m.memory.write32(sp + 4, object).unwrap();
            m.memory.write32(sp + 8, 0).unwrap();
            m.memory.write8(shadow + 15, 77).unwrap();
            rbo_runtime::services::import_request(
                &m, "RBOCOM", Some("IDirectDrawSurface7::Unlock")).unwrap()
        };
        assert_eq!(cleanup, 8);
        assert!(matches!(&unlock, Request::DrawSurfaceUnlockLocal { .. }));
        for pos in [0, 8, 15] {
            let old = s.machine.borrow().memory.read8(shadow + pos).unwrap();
            s.machine.borrow_mut().memory.write8(shadow + pos, old ^ 1).unwrap();
            assert!(invoke(&s, &unlock).is_err());
            s.machine.borrow_mut().memory.write8(shadow + pos, old).unwrap();
        }
        invoke(&s, &unlock).unwrap().unwrap();
        assert_eq!(s.objects.borrow().graphics.vulkan.textures[&object].pixels[15], 77);
        assert!(!s.machine.borrow().memory.is_local_texture(object));
        assert!(invoke(&s, &unlock).is_err());
        invoke(&s, &Request::DrawSurfaceRelease { object }).unwrap();
    }

    #[test]
    fn vulkan_lock_upload_checks_hash_identity_and_retires_shadow() {
        let s = super::super::tests::session();
        let adapter = super::super::d3d9_adapter::Adapter::new().unwrap();
        s.objects.borrow_mut().graphics.modern = Some(std::rc::Rc::new(adapter));
        let object = super::super::super::reserve_com_object(&s).unwrap();
        let destination = rbo_runtime::machine::STACK_BASE;
        s.objects
            .borrow_mut()
            .graphics
            .vulkan
            .textures
            .insert(object, texture(32, [0xff0000, 0xff00, 0xff, 0xff000000], 0));
        let baseline = s.machine.borrow().memory.mapped_bytes();
        let request = Request::DrawSurfaceLock {
            object,
            destination,
            flags: 0x4800,
        };
        assert_eq!(invoke(&s, &request).unwrap().unwrap().value, 0);
        assert!(invoke(&s, &request).is_err());
        assert!(invoke(&s, &Request::DrawSurfaceRelease { object }).is_err());
        assert!(invoke(
            &s,
            &Request::DrawSurfaceUnlock {
                object,
                sha256: String::new()
            }
        )
        .is_err());
        s.machine
            .borrow_mut()
            .memory
            .write(rbo_runtime::memory::TEXTURE_LOCK_SHADOW, &[10, 20, 30, 128])
            .unwrap();
        let hash = rbo_runtime::image::digest(
            s.machine
                .borrow()
                .memory
                .read(rbo_runtime::memory::TEXTURE_LOCK_SHADOW, 16)
                .unwrap(),
        );
        assert_eq!(
            invoke(
                &s,
                &Request::DrawSurfaceUnlock {
                    object,
                    sha256: hash
                }
            )
            .unwrap()
            .unwrap()
            .value,
            0
        );
        assert_eq!(s.machine.borrow().memory.mapped_bytes(), baseline);
        assert_eq!(
            s.objects.borrow().graphics.vulkan.textures[&object].pixels[..4],
            [10, 20, 30, 128]
        );
        assert_eq!(s.objects.borrow().graphics.vulkan.pending_upload, Some(object));
        invoke(&s, &request).unwrap();
        let shadow = rbo_runtime::memory::TEXTURE_LOCK_SHADOW;
        let hash = {
            let mut m = s.machine.borrow_mut();
            assert_eq!(m.memory.read(shadow, 4).unwrap(), &[10, 20, 30, 128]);
            m.memory.write(shadow + 4, &[1, 2, 3, 4]).unwrap();
            rbo_runtime::image::digest(m.memory.read(shadow, 16).unwrap())
        };
        invoke(&s, &Request::DrawSurfaceUnlock { object, sha256: hash }).unwrap();
        assert!(!s.objects.borrow().graphics.vulkan.textures[&object].uploaded);
        assert_eq!(s.objects.borrow().graphics.vulkan.textures[&object].pixels[..8],
            [10, 20, 30, 128, 1, 2, 3, 4]);
        invoke(&s, &Request::DrawSurfaceRelease { object }).unwrap();
        assert_eq!(s.objects.borrow().graphics.vulkan.pending_upload, None);
        assert!(s.objects.borrow().graphics.vulkan.textures.is_empty());
    }
}
