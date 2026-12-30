//! Group: explicitly reviewed DX7->DX9 initialization contracts. This is not a
//! blanket enum cast or a general renderer. Unknown values fail before APIs.
use crate::Result;
// Reviewed DX7 states expand to at most two ordered native changes.
#[derive(Debug)]
pub struct StateChanges((u32,u32),Option<(u32,u32)>);
impl IntoIterator for StateChanges {
    type Item = (u32,u32);
    type IntoIter = std::iter::Chain<std::iter::Once<Self::Item>,std::option::IntoIter<Self::Item>>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter { std::iter::once(self.0).chain(self.1) }
}
impl PartialEq<Vec<(u32,u32)>> for StateChanges {
    fn eq(&self, other:&Vec<(u32,u32)>) -> bool {
        std::iter::once(self.0).chain(self.1).eq(other.iter().copied())
    }
}
pub enum RenderPlan {
    Perspective,
    Native(StateChanges),
}
pub fn render_state(state: u32, value: u32) -> Result<RenderPlan> {
    match (state, value) {
        (4, 1) => Ok(RenderPlan::Perspective),
        // BOTHSRCALPHA sets BOTH factors, not just obsolete source factor12.
        (19, 12) => Ok(RenderPlan::Native(StateChanges((19, 5),Some((20, 6))))),
        // All seven source410DE0 branches, including the ZERO/ONE mask mode.
        // Preserve each factor: SRC={ZERO,SRCALPHA,INVDESTCOLOR},
        // DEST={ZERO,ONE,INVSRCCOLOR,INVSRCALPHA}; no replacement blend mode.
        (19, 1 | 5 | 10)
        | (20, 1 | 2 | 4 | 6)
        | (7, 0 | 1)
        | (14, 0 | 1)
        | (15, 0 | 1)
        | (16, 0)
        | (27, 1)
        | (26, 1)
        | (29, 1)
        | (8, 3)
        | (9, 2)
        | (22, 1)
        // Source4111B4 forwards a command-selected D3DCMPFUNC. Preserve all
        // eight legal comparisons; never force a dynamic comparison to ALWAYS.
        | (23, 1..=8)
        | (24, 0..=255)
        | (25, 7)
        // Source411270: queued stencil enable/reference/compare/KEEP, plus
        // source411B2D's stencil writer (ALWAYS/DECRSAT) and412240's restore.
        // Compare is command data with the shared DX7/9 D3DCMPFUNC enum1..8.
        | (52, 0 | 1)
        | (53, 1)
        | (54, 1)
        | (55, 1 | 5)
        | (56, 1..=8)
        | (57, 1 | 0xff)
        | (58 | 59, u32::MAX) => Ok(RenderPlan::Native(StateChanges((state, value),None))),
        _ => Err(format!("Unverified graphics render state{state}={value}")),
    }
}
pub enum TexturePlan {
    Stage(u32, u32),
    Sampler(StateChanges),
}
pub fn texture_state(stage: u32, state: u32, value: u32) -> Result<TexturePlan> {
    if stage != 0 {
        return Err("Only initial texture stage0 verified".into());
    }
    match (state, value) {
        (1, 4) | (2, 2) | (3, 0) | (4, 4) | (5, 2) | (6, 0) => Ok(TexturePlan::Stage(state, value)),
        (12, 3) => Ok(TexturePlan::Sampler(StateChanges((1, 3),Some((2, 3))))), // ADDRESS -> U and V.
        (16, filter @ (1 | 2)) => Ok(TexturePlan::Sampler(StateChanges((5, filter),None))), // source410EF0 POINT/LINEAR MAG.
        (17, filter @ (1 | 2)) => Ok(TexturePlan::Sampler(StateChanges((6, filter),None))), // source410EF0 POINT/LINEAR MIN.
        _ => Err(format!("Unverified graphics texture state{state}={value}")),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn obsolete_compound_states_expand_and_unreviewed_values_fail() {
        assert!(
            matches!(render_state(19,12).unwrap(),RenderPlan::Native(v) if v==vec![(19,5),(20,6)])
        );
        assert!(
            matches!(texture_state(0,12,3).unwrap(),TexturePlan::Sampler(v) if v==vec![(1,3),(2,3)])
        );
        for (s, v) in [(4, 0), (19, 0), (52, 2), (55, 2), (0, 0), (15, 2), (24, 256)] {
            assert!(render_state(s, v).is_err());
        }
        assert!(texture_state(1, 16, 1).is_err());
        assert!(texture_state(0, 16, 0).is_err());
        assert!(texture_state(0, 18, 1).is_err());
    }
    #[test]
    fn queued_stencil_states_preserve_comparison_and_writer_restore_values() {
        let pairs=[(52,0),(52,1),(53,1),(54,1),(55,1),(55,5),(57,1),(57,255),(58,u32::MAX),(59,u32::MAX)];
        for (state,value) in pairs.into_iter().chain((1..=8).map(|v|(56,v))) {
            assert!(matches!(render_state(state,value).unwrap(),RenderPlan::Native(v) if v==vec![(state,value)]));
        }
        for (state,values) in [(52,vec![2,u32::MAX]),(53,vec![0,5]),(54,vec![0,5]),(55,vec![0,2,3,4,6,7,8]),(56,vec![0,9,u32::MAX]),(57,vec![0,2,254,256,u32::MAX])] {
            for value in values {assert!(render_state(state,value).is_err(),"state{state}={value}");}
        }
    }
    #[test]
    fn scene_depth_comparison_preserves_typed_command_values_and_rejects_invalid_enums() {
        for value in 1..=8 {
            assert!(matches!(render_state(23,value).unwrap(),RenderPlan::Native(v) if v==vec![(23,value)]));
        }
        for value in [0,9,u32::MAX] {
            assert!(render_state(23,value).is_err());
        }
        // The numeric value2 is not blanket permission for other state enums.
        for state in [7,14,15,22,25] {assert!(render_state(state,2).is_err());}
    }
    #[test]
    fn source_material_blend_factors_preserve_zero_one_and_color_modes() {
        for (state,values) in [(19,vec![1,5,10]),(20,vec![1,2,4,6])] {
            for value in &values {assert!(matches!(render_state(state,*value).unwrap(),RenderPlan::Native(v) if v==vec![(state,*value)]));}
            for value in 0..=17 {if !values.contains(&value) && !(state==19 && value==12) {assert!(render_state(state,value).is_err());}}
            assert!(render_state(state,u32::MAX).is_err());
        }
    }
    #[test]
    fn source_point_and_linear_filters_map_to_mag_and_min_without_extra_stages() {
        for (state,sampler) in [(16,5),(17,6)] {
            for filter in [1,2] {assert!(matches!(texture_state(0,state,filter).unwrap(),TexturePlan::Sampler(v) if v==vec![(sampler,filter)]));}
            for filter in [0,3,4,u32::MAX] {assert!(texture_state(0,state,filter).is_err());}
            assert!(texture_state(1,state,2).is_err());
        }
    }
}
