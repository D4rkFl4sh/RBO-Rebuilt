//! Display-only substitutions for the speech bubble call at 0043BD8D.
//! Source keys are exact CP932 literals. No FOB offsets or patched resources.
use super::{Machine, Memory, Permission, Result};

const BASE: u32 = 0x7d00_0000;
const SLOT: usize = 64;
const LINES: [(&[u8], &str); 54] = [
    (b"\x8b\x7d\x8f\x8a\x8d\x55\x8c\x82\x81\x49", "Fatal Blow!"),
    (b"\x83\x49\x81\x5b\x83\x67\x83\x6f\x81\x5b\x83\x54\x81\x5b\x83\x4e\x81\x49", "Auto Berserk!"),
    (b"\x83\x6f\x83\x62\x83\x56\x83\x85\x81\x49", "Bash!"),
    (b"\x83\x7d\x83\x4f\x83\x69\x83\x80\x83\x75\x83\x8c\x83\x43\x83\x4e\x81\x49", "Magnum Break!"),
    (b"\x83\x76\x83\x8d\x83\x7b\x83\x62\x83\x4e\x81\x49", "Provoke!"),
    (b"\x83\x43\x83\x93\x83\x66\x83\x85\x83\x41\x81\x49", "Endure!"),
    (b"\x83\x7a\x81\x5b\x83\x8a\x81\x5b\x83\x89\x83\x43\x83\x67\x81\x49", "Holy Light!"),
    (b"\x83\x66\x81\x5b\x83\x82\x83\x93\x83\x78\x83\x43\x83\x93\x81\x49", "Demon Bane!"),
    (b"\x83\x71\x81\x5b\x83\x8b\x81\x49", "Heal!"),
    (b"\x83\x4c\x83\x85\x83\x41\x81\x5b\x81\x49", "Cure!"),
    (b"\x91\xac\x93\x78\x91\x9d\x89\xc1\x81\x49", "Increase Agi!"),
    (b"\x91\xac\x93\x78\x8c\xb8\x8f\xad\x81\x49", "Decrease Agi!"),
    (b"\x83\x56\x83\x4f\x83\x69\x83\x80\x83\x4e\x83\x8b\x83\x56\x83\x58\x81\x49", "Signum Crucis!"),
    (b"\x83\x47\x83\x93\x83\x57\x83\x46\x83\x89\x83\x58\x81\x49", "Angelus!"),
    (b"\x83\x75\x83\x8c\x83\x62\x83\x56\x83\x93\x83\x4f\x81\x49", "Blessing!"),
    (b"\x83\x6a\x83\x85\x81\x5b\x83\x7d\x81\x49", "Pneuma!"),
    (b"\x83\x65\x83\x8c\x83\x7c\x81\x5b\x83\x67\x81\x49", "Teleport!"),
    (b"\x96\xee\x82\xf0\x91\x95\x94\xf5\x82\xb5\x82\xc4\x82\xad\x82\xbe\x82\xb3\x82\xa2", "Please equip arrows."),
    (b"\x96\xee\x8d\xec\x90\xac\x81\x49", "Arrow Crafting!"),
    (b"\x83\x60\x83\x83\x81\x5b\x83\x57\x83\x41\x83\x8d\x81\x5b\x81\x49", "Charge Arrow!"),
    (b"\x8f\x57\x92\x86\x97\xcd\x8c\xfc\x8f\xe3\x81\x49", "Improve Concentration!"),
    (b"\x83\x5f\x83\x75\x83\x8b\x83\x58\x83\x67\x83\x8c\x83\x43\x83\x74\x83\x42\x83\x93\x83\x4f\x81\x49", "Double Strafe!"),
    (b"\x83\x41\x83\x8d\x81\x5b\x83\x56\x83\x83\x83\x8f\x81\x5b\x81\x49", "Arrow Shower!"),
    (b"\x83\x47\x83\x69\x83\x57\x81\x5b\x83\x52\x81\x5b\x83\x67\x81\x49", "Energy Coat!"),
    (b"\x83\x69\x83\x70\x81\x5b\x83\x80\x83\x72\x81\x5b\x83\x67\x81\x49", "Napalm Beat!"),
    (b"\x83\x5c\x83\x45\x83\x8b\x83\x58\x83\x67\x83\x89\x83\x43\x83\x4e\x81\x49", "Soul Strike!"),
    (b"\x83\x5a\x83\x43\x83\x74\x83\x65\x83\x42\x83\x45\x83\x48\x81\x5b\x83\x8b\x81\x49", "Safety Wall!"),
    (b"\x83\x58\x83\x67\x81\x5b\x83\x93\x83\x4a\x81\x5b\x83\x58\x81\x49", "Stone Curse!"),
    (b"\x83\x54\x83\x43\x83\x67\x81\x49", "Sight!"),
    (b"\x83\x74\x83\x40\x83\x43\x83\x41\x81\x5b\x83\x7b\x83\x8b\x83\x67\x81\x49\x81\x49", "Fire Bolt!!"),
    (b"\x83\x74\x83\x40\x83\x43\x83\x41\x81\x5b\x83\x7b\x81\x5b\x83\x8b\x81\x49", "Fire Ball!"),
    (b"\x83\x74\x83\x40\x83\x43\x83\x41\x81\x5b\x83\x45\x83\x48\x81\x5b\x83\x8b\x81\x49", "Fire Wall!"),
    (b"\x83\x52\x81\x5b\x83\x8b\x83\x68\x83\x7b\x83\x8b\x83\x67\x81\x49", "Cold Bolt!"),
    (b"\x83\x74\x83\x8d\x83\x58\x83\x67\x83\x5f\x83\x43\x83\x6f\x81\x5b\x81\x49", "Frost Diver!"),
    (b"\x83\x89\x83\x43\x83\x67\x83\x6a\x83\x93\x83\x4f\x83\x7b\x83\x8b\x83\x67\x81\x49", "Lightning Bolt!"),
    (b"\x83\x54\x83\x93\x83\x5f\x81\x5b\x83\x58\x83\x67\x81\x5b\x83\x80\x81\x49", "Thunder Storm!"),
    (b"\x83\x4a\x81\x5b\x83\x67\x83\x8c\x83\x7b\x83\x8a\x83\x85\x81\x5b\x83\x56\x83\x87\x83\x93\x81\x49", "Cart Revolution!"),
    (b"\x83\x89\x83\x45\x83\x68\x83\x7b\x83\x43\x83\x58\x81\x49", "Crazy Uproar!"),
    (b"\x83\x66\x83\x42\x83\x58\x83\x4a\x83\x45\x83\x93\x83\x67\x81\x49", "Discount!"),
    (b"\x83\x49\x81\x5b\x83\x6f\x81\x5b\x83\x60\x83\x83\x81\x5b\x83\x57\x81\x49", "Overcharge!"),
    (b"\x83\x76\x83\x62\x83\x56\x83\x85\x83\x4a\x81\x5b\x83\x67\x81\x49", "Pushcart!"),
    (b"\x98\x49\x93\x58\x8a\x4a\x90\xdd\x81\x49", "Vending!"),
    (b"\x83\x81\x83\x7d\x81\x5b\x83\x69\x83\x43\x83\x67\x81\x49", "Mammonite!"),
    (b"\x82\xa8\x82\xa4\x82\xab\x82\xe3\x82\xa4\x82\xc4\x82\xa0\x82\xc4\x81\x49", "First Aid!"),
    (b"\x82\xb5\x82\xf1\x82\xbe\x82\xd3\x82\xe8\x81\x49", "Play Dead!"),
    (b"\x8d\xbb\x82\xdc\x82\xab\x81\x49", "Throw Sand!"),
    (b"\x83\x6f\x83\x62\x83\x4e\x83\x58\x83\x65\x83\x62\x83\x76\x81\x49", "Back Slide!"),
    (b"\x90\xce\x93\x8a\x82\xb0\x81\x49", "Stone Fling!"),
    (b"\x90\xce\x8f\x45\x82\xa2\x81\x49", "Pick Stone!"),
    (b"\x83\x5f\x83\x75\x83\x8b\x83\x41\x83\x5e\x83\x62\x83\x4e\x81\x49", "Double Attack!"),
    (b"\x83\x58\x83\x65\x83\x42\x81\x5b\x83\x8b\x81\x49", "Steal!"),
    (b"\x83\x6e\x83\x43\x83\x66\x83\x42\x83\x93\x83\x4f\x81\x49", "Hiding!"),
    (b"\x83\x43\x83\x93\x83\x78\x83\x69\x83\x80\x81\x49", "Envenom!"),
    (b"\x89\xf0\x93\xc5\x81\x49", "Detoxify!"),
];

// The original bubble measures pairs of bytes. Use full-width CP932,
// including punctuation, before the engine measures and caches the text.
fn catalog() -> &'static [u8] {
    static DATA: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        let mut bytes = vec![0; SLOT * LINES.len()];
        for (slot, (_, english)) in bytes.chunks_exact_mut(SLOT).zip(LINES) {
            assert!(english.len() * 2 + 2 <= SLOT);
            for (pair, c) in slot.chunks_exact_mut(2).zip(english.bytes()) {
                let code: u16 = match c {
                    b'A'..=b'Z' => 0x8260 + u16::from(c - b'A'),
                    b'a'..=b'z' => 0x8281 + u16::from(c - b'a'),
                    b' ' => 0x8140,
                    b'!' => 0x8149,
                    b'.' => 0x8144,
                    _ => unreachable!("unsupported dialogue character"),
                };
                pair.copy_from_slice(&code.to_be_bytes());
            }
        }
        bytes
    })
}

fn substitute(memory: &mut Memory, argument: u32) -> Result<()> {
    let source = memory.read32(argument)?;
    let Ok(text) = memory.c_string(source, SLOT) else { return Ok(()) };
    let Some(index) = LINES.iter().position(|(jp, _)| *jp == text.as_slice()) else {
        return Ok(());
    };
    // A stable, read-only slot per line keeps simultaneous bubbles independent.
    // Never modify the script, its string pool, or the normal allocation sequence.
    let data = catalog();
    if memory.read(BASE, data.len()).ok() != Some(data)
        && memory.map(
            BASE, data.len() as u32, Permission::ReadOnly, "English WIP player dialogue", data,
        ).is_err()
    {
        return Ok(());
    }
    memory.write32(argument, BASE + (index * SLOT) as u32)
}

impl Machine {
    pub fn localize_player_bubble(&mut self) -> Result<()> {
        if std::env::var_os("RBO_GAME_LANGUAGE").as_deref() != Some(std::ffi::OsStr::new("english-wip")) {
            return Ok(());
        }
        // Third argument of 0043BC70, before CALL pushes the return address.
        substitute(&mut self.memory, self.regs[4] + 8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_player_lines_use_distinct_terminated_slots() -> Result<()> {
        let mut memory = Memory::default();
        memory.map(0x1000, 128, Permission::ReadWrite, "test arguments", &[])?;
        for (index, (jp, en)) in LINES.iter().enumerate() {
            memory.write32(0x1000, 0x1010)?;
            memory.write(0x1010, &[0; SLOT])?;
            memory.write(0x1010, jp)?;
            substitute(&mut memory, 0x1000)?;
            let ptr = memory.read32(0x1000)?;
            assert_eq!(ptr, BASE + (index * SLOT) as u32);
            assert_eq!(memory.c_string(ptr, SLOT)?.len(), 2 * en.len());
            assert_eq!(memory.read(0x1010, jp.len())?, *jp);
        }
        memory.write32(0x1000, 0x1010)?;
        memory.write(0x1010, b"NPC dialog\0")?;
        substitute(&mut memory, 0x1000)?;
        assert_eq!(memory.read32(0x1000)?, 0x1010);
        Ok(())
    }
}
