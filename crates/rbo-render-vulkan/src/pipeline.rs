//! Driver validation of the owned vertex/fragment pipeline, without a window.
use crate::{shader, Context, Result};
use ash::vk;
struct Objects<'a> {
    d: &'a ash::Device,
    modules: Vec<vk::ShaderModule>,
    layout: vk::PipelineLayout,
    descriptor: vk::DescriptorSetLayout,
    pass: vk::RenderPass,
    pipeline: vk::Pipeline,
}
impl Drop for Objects<'_> {
    fn drop(&mut self) {
        unsafe {
            if self.pipeline != vk::Pipeline::null() {
                self.d.destroy_pipeline(self.pipeline, None);
            }
            if self.pass != vk::RenderPass::null() {
                self.d.destroy_render_pass(self.pass, None);
            }
            if self.layout != vk::PipelineLayout::null() {
                self.d.destroy_pipeline_layout(self.layout, None);
            }
            if self.descriptor != vk::DescriptorSetLayout::null() {
                self.d.destroy_descriptor_set_layout(self.descriptor, None);
            }
            for m in &self.modules {
                self.d.destroy_shader_module(*m, None);
            }
        }
    }
}
pub fn verify(context: &mut Context) -> Result<()> {
    let d = &context.device;
    let mut objects = Objects {
        d,
        modules: vec![],
        layout: vk::PipelineLayout::null(),
        descriptor: vk::DescriptorSetLayout::null(),
        pass: vk::RenderPass::null(),
        pipeline: vk::Pipeline::null(),
    };
    for (stage, entry) in [
        (naga::ShaderStage::Vertex, "vertex_main"),
        (naga::ShaderStage::Fragment, "fragment_main"),
    ] {
        let words = shader::compile(stage, entry)?;
        let module = unsafe {
            d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None)
        }
        .map_err(|e| format!("Shader: {e:?}"))?;
        objects.modules.push(module);
    }
    let bindings = [
        vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_type(vk::DescriptorType::SAMPLED_IMAGE)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT),
        vk::DescriptorSetLayoutBinding::default()
            .binding(1)
            .descriptor_type(vk::DescriptorType::SAMPLER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT),
        vk::DescriptorSetLayoutBinding::default()
            .binding(2)
            .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT),
    ];
    objects.descriptor = unsafe {
        d.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
            None,
        )
    }
    .map_err(|e| format!("Descriptors: {e:?}"))?;
    let sets = [objects.descriptor];
    objects.layout = unsafe {
        d.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default().set_layouts(&sets),
            None,
        )
    }
    .map_err(|e| format!("Layout: {e:?}"))?;
    let attachments = [vk::AttachmentDescription::default()
        .format(vk::Format::R8G8B8A8_UNORM)
        .samples(vk::SampleCountFlags::TYPE_1)
        .load_op(vk::AttachmentLoadOp::LOAD)
        .store_op(vk::AttachmentStoreOp::STORE)
        .initial_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        .final_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)];
    let colors = [vk::AttachmentReference::default()
        .attachment(0)
        .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)];
    let subpasses = [vk::SubpassDescription::default()
        .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
        .color_attachments(&colors)];
    objects.pass = unsafe {
        d.create_render_pass(
            &vk::RenderPassCreateInfo::default()
                .attachments(&attachments)
                .subpasses(&subpasses),
            None,
        )
    }
    .map_err(|e| format!("Render pass: {e:?}"))?;
    let stages = [
        vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::VERTEX)
            .module(objects.modules[0])
            .name(c"vertex_main"),
        vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::FRAGMENT)
            .module(objects.modules[1])
            .name(c"fragment_main"),
    ];
    let vertex_bindings = [vk::VertexInputBindingDescription {
        binding: 0,
        stride: 32,
        input_rate: vk::VertexInputRate::VERTEX,
    }];
    let attrs = [
        (0, 0, vk::Format::R32G32B32A32_SFLOAT),
        (1, 16, vk::Format::R8G8B8A8_UNORM),
        (2, 20, vk::Format::R8G8B8A8_UNORM),
        (3, 24, vk::Format::R32G32_SFLOAT),
    ]
    .map(
        |(location, offset, format)| vk::VertexInputAttributeDescription {
            location,
            binding: 0,
            format,
            offset,
        },
    );
    let vertex = vk::PipelineVertexInputStateCreateInfo::default()
        .vertex_binding_descriptions(&vertex_bindings)
        .vertex_attribute_descriptions(&attrs);
    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
        .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
    let viewports = [vk::Viewport {
        x: 0.0,
        y: 0.0,
        width: 640.0,
        height: 480.0,
        min_depth: 0.0,
        max_depth: 1.0,
    }];
    let scissors = [vk::Rect2D {
        offset: vk::Offset2D { x: 0, y: 0 },
        extent: vk::Extent2D {
            width: 640,
            height: 480,
        },
    }];
    let viewport = vk::PipelineViewportStateCreateInfo::default()
        .viewports(&viewports)
        .scissors(&scissors);
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(vk::CullModeFlags::NONE)
        .front_face(vk::FrontFace::CLOCKWISE)
        .line_width(1.0);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let blend_attachments = [vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(true)
        .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .color_blend_op(vk::BlendOp::ADD)
        .src_alpha_blend_factor(vk::BlendFactor::SRC_ALPHA)
        .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .alpha_blend_op(vk::BlendOp::ADD)
        .color_write_mask(vk::ColorComponentFlags::RGBA)];
    let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend_attachments);
    let info = [vk::GraphicsPipelineCreateInfo::default()
        .stages(&stages)
        .vertex_input_state(&vertex)
        .input_assembly_state(&assembly)
        .viewport_state(&viewport)
        .rasterization_state(&raster)
        .multisample_state(&multisample)
        .color_blend_state(&blend)
        .layout(objects.layout)
        .render_pass(objects.pass)
        .subpass(0)];
    match unsafe { d.create_graphics_pipelines(vk::PipelineCache::null(), &info, None) } {
        Ok(pipelines) => {
            objects.pipeline = pipelines[0];
            Ok(())
        }
        Err((partial, error)) => {
            for pipeline in partial {
                unsafe { d.destroy_pipeline(pipeline, None) }
            }
            Err(format!("Native Vulkan graphics pipeline: {error:?}"))
        }
    }
}
