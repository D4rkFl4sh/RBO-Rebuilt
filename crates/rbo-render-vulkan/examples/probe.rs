fn main() -> Result<(), String> {
    let mut context = rbo_render_vulkan::Context::new()?;
    context.verify_transfer()?;
    context.verify_graphics_pipeline()?;
    println!("Owned Vulkan graphics pipeline accepted by driver: passed");
    println!("Vulkan device: {}\nGPU transfer and4096-byte readback: passed\nGame renderer connected: false",context.name);
    Ok(())
}
