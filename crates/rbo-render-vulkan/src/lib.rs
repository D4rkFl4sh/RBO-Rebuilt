//! Native graphics backends and shared presentation. No guest executable code.
#![deny(unsafe_op_in_unsafe_fn)]
use ash::{vk, Entry};
use std::ffi::{CStr, CString};
mod pipeline;
mod frontend;
mod render_lane;
mod sand_edges;
pub mod renderer;
pub mod modern;
#[cfg(windows)]
pub mod d3d11;
pub mod presentation;
mod shader;
pub type Result<T> = std::result::Result<T, String>;

/// Own the loader until all instance/device function pointers have retired.
pub struct Context {
    _entry: Entry,
    instance: ash::Instance,
    device: ash::Device,
    physical: vk::PhysicalDevice,
    queue: vk::Queue,
    queue_family: u32,
    pub name: String,
}
impl Context {
    pub fn verify_graphics_pipeline(&mut self) -> Result<()> {
        pipeline::verify(self)
    }
    pub fn new() -> Result<Self> {
        // Vulkan's installed loader is supplied by the graphics driver.
        let entry = unsafe { Entry::load() }.map_err(|e| e.to_string())?;
        let name = CString::new("RBO-Rebuilt").unwrap();
        let app = vk::ApplicationInfo::default()
            .application_name(&name)
            .api_version(vk::API_VERSION_1_0);
        let extensions = [
            ash::khr::surface::NAME.as_ptr(),
            ash::khr::win32_surface::NAME.as_ptr(),
        ];
        let info = vk::InstanceCreateInfo::default()
            .application_info(&app)
            .enabled_extension_names(&extensions);
        let instance = unsafe { entry.create_instance(&info, None) }
            .map_err(|e| format!("Vulkan instance: {e:?}"))?;
        let result = (|| {
            let devices = unsafe { instance.enumerate_physical_devices() }
                .map_err(|e| format!("Vulkan adapters: {e:?}"))?;
            for physical in devices {
                let props = unsafe { instance.get_physical_device_properties(physical) };
                let extensions =
                    unsafe { instance.enumerate_device_extension_properties(physical) }
                        .map_err(|e| format!("Device extensions: {e:?}"))?;
                if !extensions.iter().any(|e| unsafe { CStr::from_ptr(e.extension_name.as_ptr()) } == ash::khr::swapchain::NAME) { continue; }
                let families =
                    unsafe { instance.get_physical_device_queue_family_properties(physical) };
                let Some(family) = families.iter().position(|q| {
                    q.queue_count > 0 && q.queue_flags.contains(vk::QueueFlags::GRAPHICS)
                }) else {
                    continue;
                };
                let priorities = [1.0];
                let queues = [vk::DeviceQueueCreateInfo::default()
                    .queue_family_index(family as u32)
                    .queue_priorities(&priorities)];
                let extensions = [ash::khr::swapchain::NAME.as_ptr()];
                let info = vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .enabled_extension_names(&extensions);
                let device = unsafe { instance.create_device(physical, &info, None) }
                    .map_err(|e| format!("Vulkan device: {e:?}"))?;
                let queue = unsafe { device.get_device_queue(family as u32, 0) };
                let name = unsafe { CStr::from_ptr(props.device_name.as_ptr()) }
                    .to_string_lossy()
                    .into_owned();
                return Ok((device, physical, queue, family as u32, name));
            }
            Err("No Vulkan graphics queue with swapchain support".to_string())
        })();
        match result {
            Ok((device, physical, queue, queue_family, name)) => Ok(Self {
                _entry: entry,
                instance,
                device,
                physical,
                queue,
                queue_family,
                name,
            }),
            Err(e) => {
                unsafe { instance.destroy_instance(None) };
                Err(e)
            }
        }
    }
    /// Execute a real GPU transfer, wait for its fence, and verify all bytes.
    /// This proves native submission/readback only, not textured game drawing.
    pub fn verify_transfer(&mut self) -> Result<()> {
        let d = &self.device;
        let info = vk::BufferCreateInfo::default()
            .size(4096)
            .usage(vk::BufferUsageFlags::TRANSFER_DST)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        let buffer =
            unsafe { d.create_buffer(&info, None) }.map_err(|e| format!("Buffer: {e:?}"))?;
        let mut memory = vk::DeviceMemory::null();
        let mut pool = vk::CommandPool::null();
        let mut fence = vk::Fence::null();
        let result = (|| {
            let req = unsafe { d.get_buffer_memory_requirements(buffer) };
            let props = unsafe {
                self.instance
                    .get_physical_device_memory_properties(self.physical)
            };
            let kind = (0..props.memory_type_count)
                .find(|&i| {
                    req.memory_type_bits & (1 << i) != 0
                        && props.memory_types[i as usize].property_flags.contains(
                            vk::MemoryPropertyFlags::HOST_VISIBLE
                                | vk::MemoryPropertyFlags::HOST_COHERENT,
                        )
                })
                .ok_or("No coherent host-visible Vulkan memory")?;
            let alloc = vk::MemoryAllocateInfo::default()
                .allocation_size(req.size)
                .memory_type_index(kind);
            memory =
                unsafe { d.allocate_memory(&alloc, None) }.map_err(|e| format!("Memory: {e:?}"))?;
            unsafe { d.bind_buffer_memory(buffer, memory, 0) }
                .map_err(|e| format!("Bind: {e:?}"))?;
            pool = unsafe {
                d.create_command_pool(
                    &vk::CommandPoolCreateInfo::default().queue_family_index(self.queue_family),
                    None,
                )
            }
            .map_err(|e| format!("Pool: {e:?}"))?;
            let cmd = unsafe {
                d.allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(1),
                )
            }
            .map_err(|e| format!("Command: {e:?}"))?[0];
            unsafe { d.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default()) }
                .map_err(|e| format!("Begin: {e:?}"))?;
            unsafe { d.cmd_fill_buffer(cmd, buffer, 0, 4096, 0x1234abcd) };
            let barriers = [vk::BufferMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::HOST_READ)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .buffer(buffer)
                .offset(0)
                .size(4096)];
            unsafe {
                d.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::HOST,
                    vk::DependencyFlags::empty(),
                    &[],
                    &barriers,
                    &[],
                )
            };
            unsafe { d.end_command_buffer(cmd) }.map_err(|e| format!("End: {e:?}"))?;
            fence = unsafe { d.create_fence(&vk::FenceCreateInfo::default(), None) }
                .map_err(|e| format!("Fence: {e:?}"))?;
            let commands = [cmd];
            let submits = [vk::SubmitInfo::default().command_buffers(&commands)];
            unsafe { d.queue_submit(self.queue, &submits, fence) }
                .map_err(|e| format!("Submit: {e:?}"))?;
            unsafe { d.wait_for_fences(&[fence], true, 10_000_000_000) }
                .map_err(|e| format!("Fence wait: {e:?}"))?;
            let pointer = unsafe { d.map_memory(memory, 0, 4096, vk::MemoryMapFlags::empty()) }
                .map_err(|e| format!("Map: {e:?}"))?;
            let matches = unsafe { std::slice::from_raw_parts(pointer.cast::<u32>(), 1024) }
                .iter()
                .all(|&v| v == 0x1234abcd);
            unsafe { d.unmap_memory(memory) };
            if !matches {
                return Err("Vulkan GPU readback mismatch".into());
            }
            Ok(())
        })();
        // Ensure pending work has stopped even on a timed-out fence before cleanup.
        unsafe {
            let _ = d.device_wait_idle();
            if fence != vk::Fence::null() {
                d.destroy_fence(fence, None);
            }
            if pool != vk::CommandPool::null() {
                d.destroy_command_pool(pool, None);
            }
            d.destroy_buffer(buffer, None);
            if memory != vk::DeviceMemory::null() {
                d.free_memory(memory, None);
            }
        }
        result
    }
}
impl Drop for Context {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}


/// Cache the host's parallel capacity so render preparation performs no
/// per-frame CPU topology query.
pub fn has_parallel_capacity() -> bool {
    static MULTICORE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *MULTICORE.get_or_init(|| std::thread::available_parallelism().is_ok_and(|n| n.get() > 1))
}
