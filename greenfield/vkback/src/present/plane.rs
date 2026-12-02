//! A second display plane over the title's frame. The Series S version presents two planes: its
//! frame (plane 0, the Present call's resource, 1920x1080) and a 3840x2160 RGBA8 plane with the
//! subtitles, prompts and menus, transparent elsewhere, handed to the display in the same barrier
//! (layout 31). The console's display composites both; showing only one left the picture black
//! (TASKS "Series S: cutscenes render black"). Its texels never have a colour above their alpha
//! (137k non-zero samples, 2026-12-02), so it is taken as premultiplied and blended ONE,
//! ONE_MINUS_SRC_ALPHA, by the overlay panel's blend draw (blend.rs): scaled into `img` (the
//! letterbox rectangle's size) by a linear blit, copied into `buf` (rows packed), read there by
//! device address. Both planes fill the screen (the plane parameters' placement is not read).
use crate::dev::{Buf, Dev};
use ash::vk;

pub struct Plane {
    dev: ash::Device,
    img: vk::Image,
    mem: vk::DeviceMemory,
    buf: Buf,
    /// The letterbox rectangle's size `img` and `buf` hold.
    pub size: (u32, u32),
}

impl Plane {
    /// For a letterbox rectangle of `w` x `h`; `img` is moved to GENERAL in `cb`.
    pub unsafe fn new(d: &Dev, cb: vk::CommandBuffer, (w, h): (u32, u32)) -> Result<Plane, String> {
        unsafe {
            let ci = vk::ImageCreateInfo::default()
                .image_type(vk::ImageType::TYPE_2D)
                .format(vk::Format::R8G8B8A8_UNORM)
                .extent(vk::Extent3D { width: w, height: h, depth: 1 })
                .mip_levels(1)
                .array_layers(1)
                .samples(vk::SampleCountFlags::TYPE_1)
                .tiling(vk::ImageTiling::OPTIMAL)
                .usage(vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::TRANSFER_DST);
            let img = d.dev.create_image(&ci, None).map_err(|e| format!("plane image: {e}"))?;
            let mem = match d.alloc(d.dev.get_image_memory_requirements(img), vk::MemoryPropertyFlags::DEVICE_LOCAL, false) {
                Ok(m) => m,
                Err(e) => {
                    d.dev.destroy_image(img, None);
                    return Err(format!("plane image memory: {e}"));
                }
            };
            if let Err(e) = d.dev.bind_image_memory(img, mem, 0) {
                d.dev.destroy_image(img, None);
                d.dev.free_memory(mem, None);
                return Err(format!("plane image bind: {e}"));
            }
            let buf = match d.buffer(w as u64 * h as u64 * 4, vk::BufferUsageFlags::TRANSFER_DST | vk::BufferUsageFlags::STORAGE_BUFFER, false) {
                Ok(b) => b,
                Err(e) => {
                    d.dev.destroy_image(img, None);
                    d.dev.free_memory(mem, None);
                    return Err(format!("plane buffer: {e}"));
                }
            };
            let b = vk::ImageMemoryBarrier::default()
                .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .old_layout(vk::ImageLayout::UNDEFINED)
                .new_layout(vk::ImageLayout::GENERAL)
                .image(img)
                .subresource_range(super::color_range());
            d.dev.cmd_pipeline_barrier(cb, vk::PipelineStageFlags::TOP_OF_PIPE, vk::PipelineStageFlags::TRANSFER, vk::DependencyFlags::empty(), &[], &[], &[b]);
            Ok(Plane { dev: d.dev.clone(), img, mem, buf, size: (w, h) })
        }
    }

    /// Records the scale of `src` (`w` x `h`, GENERAL, last written by the title's work) into `buf`;
    /// returns its device address, ready for a fragment shader's read. The caller ordered the
    /// previous present's reads of `img` and `buf` before this (one present in flight: `fence`).
    pub unsafe fn record(&self, cb: vk::CommandBuffer, (src, w, h): (vk::Image, u32, u32)) -> u64 {
        let d = &self.dev;
        let (bw, bh) = self.size;
        let range = super::color_range();
        let layers = vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).layer_count(1);
        unsafe {
            // The title's last write to the plane -> the blit's read; the last present's blend read
            // of `buf` and copy out of `img` -> this blit's and copy's writes.
            let src_b = vk::ImageMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::MEMORY_WRITE)
                .dst_access_mask(vk::AccessFlags::TRANSFER_READ)
                .old_layout(vk::ImageLayout::GENERAL)
                .new_layout(vk::ImageLayout::GENERAL)
                .image(src)
                .subresource_range(range);
            let mb = vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE).dst_access_mask(vk::AccessFlags::TRANSFER_READ | vk::AccessFlags::TRANSFER_WRITE);
            d.cmd_pipeline_barrier(cb, vk::PipelineStageFlags::ALL_COMMANDS, vk::PipelineStageFlags::TRANSFER, vk::DependencyFlags::empty(), &[mb], &[], &[src_b]);
            let blit = vk::ImageBlit::default()
                .src_subresource(layers)
                .src_offsets([vk::Offset3D::default(), vk::Offset3D { x: w as i32, y: h as i32, z: 1 }])
                .dst_subresource(layers)
                .dst_offsets([vk::Offset3D::default(), vk::Offset3D { x: bw as i32, y: bh as i32, z: 1 }]);
            let filter = if (bw, bh) == (w, h) { vk::Filter::NEAREST } else { vk::Filter::LINEAR };
            d.cmd_blit_image(cb, src, vk::ImageLayout::GENERAL, self.img, vk::ImageLayout::GENERAL, &[blit], filter);
            let tt = vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::TRANSFER_WRITE).dst_access_mask(vk::AccessFlags::TRANSFER_READ);
            d.cmd_pipeline_barrier(cb, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::TRANSFER, vk::DependencyFlags::empty(), &[tt], &[], &[]);
            let region = vk::BufferImageCopy::default().image_subresource(layers).image_extent(vk::Extent3D { width: bw, height: bh, depth: 1 });
            d.cmd_copy_image_to_buffer(cb, self.img, vk::ImageLayout::GENERAL, self.buf.buf, &[region]);
            let to_fs = vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::TRANSFER_WRITE).dst_access_mask(vk::AccessFlags::SHADER_READ);
            d.cmd_pipeline_barrier(cb, vk::PipelineStageFlags::TRANSFER, vk::PipelineStageFlags::FRAGMENT_SHADER, vk::DependencyFlags::empty(), &[to_fs], &[], &[]);
        }
        self.buf.addr
    }
}

impl Drop for Plane {
    /// The caller made sure no present uses it any more (its fence is done, or the queue idle).
    fn drop(&mut self) {
        unsafe {
            self.dev.destroy_image(self.img, None);
            self.dev.free_memory(self.mem, None);
            self.dev.destroy_buffer(self.buf.buf, None);
            self.dev.free_memory(self.buf.mem, None);
        }
    }
}

impl super::Presenter {
    /// Blends plane `over` (GENERAL) over swapchain image `idx` (`dst`, TRANSFER_DST_OPTIMAL after
    /// the frame's blit, left so) at the letterbox rectangle `(x, y, w, h)`. Runs after the last
    /// present's fence was seen done (`show`), so `plane` may be remade here.
    pub(super) unsafe fn blend_plane(&mut self, d: &Dev, cb: vk::CommandBuffer, idx: usize, dst: vk::Image, over: (vk::Image, u32, u32, vk::Format), (x, y, w, h): (u32, u32, u32, u32)) -> Result<(), String> {
        let (src, ow, oh, fmt) = over;
        unsafe {
            let props = d.instance.get_physical_device_format_properties(d.phys, fmt);
            if !props.optimal_tiling_features.contains(vk::FormatFeatureFlags::BLIT_SRC) {
                return Err(format!("second present plane format {fmt:?} cannot be blitted"));
            }
            if self.blend.is_none() {
                self.blend = Some(super::blend::Blend::new(&d.dev, &self.images, self.format)?);
            }
            if self.plane.as_ref().is_none_or(|p| p.size != (w, h)) {
                self.plane = None;
                self.plane = Some(Plane::new(d, cb, (w, h))?);
            }
            let addr = self.plane.as_ref().unwrap().record(cb, (src, ow, oh));
            self.blend.as_ref().unwrap().record(cb, idx, dst, (self.extent.width, self.extent.height), addr, (x, y, w, h));
        }
        Ok(())
    }
}
