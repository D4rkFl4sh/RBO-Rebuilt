//! Compile owned fixed-function replacements to SPIR-V; no game code involved.
use crate::Result;
pub fn compile(stage: naga::ShaderStage, entry: &str) -> Result<Vec<u32>> {
    let source = include_str!("shaders.wgsl");
    let module = naga::front::wgsl::parse_str(source).map_err(|e| e.emit_to_string(source))?;
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .map_err(|e| e.to_string())?;
    // Vulkan already maps NDC Y down through its positive-height viewport.
    // Suppress Naga's default coordinate adjustment for this DX-style shader.
    let mut options = naga::back::spv::Options::default();
    options
        .flags
        .remove(naga::back::spv::WriterFlags::ADJUST_COORDINATE_SPACE);
    naga::back::spv::write_vec(
        &module,
        &info,
        &options,
        Some(&naga::back::spv::PipelineOptions {
            shader_stage: stage,
            entry_point: entry.to_string(),
        }),
    )
    .map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    #[test]
    fn owned_fixed_function_shaders_validate_and_compile() {
        for (stage, entry) in [
            (naga::ShaderStage::Vertex, "vertex_main"),
            (naga::ShaderStage::Fragment, "fragment_main"),
        ] {
            let words = super::compile(stage, entry).unwrap();
            assert_eq!(words[0], 0x07230203);
            assert!(words.len() > 100);
        }
    }
}
