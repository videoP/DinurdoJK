//! DinurdoJK: native Vulkan sparse-resident R8 AO and RGBA16F irradiance textures.
//!
//! A sampled + transfer-destination 2D image whose hardware blocks are
//! bound to device memory only when the caller asks for them. With
//! `residencyNonResidentStrict` (checked when the device is opened) every
//! unbound block samples as zero, so a zero-neutral texture (AO occlusion)
//! costs memory only where it is non-zero, with no shader indirection.
//!
//! The image is imported into WGPU like any other texture; WGPU owns layout
//! transitions and uploads (`queue.write_texture`). This module only binds
//! memory. A bind is asynchronous: write a block only after
//! [`SparseR8Image::bind_complete`] reports its ticket finished.
use super::{Device, Queue, Texture, TextureMemory};
use alloc::{boxed::Box, collections::BTreeSet, format, string::String, sync::Arc, vec::Vec};
use ash::vk;
use parking_lot::Mutex;

/// Device memory is allocated in chunks of this many sparse blocks
/// (typically 64 KiB each), never one allocation per block.
const CHUNK_BLOCKS: u64 = 64;

/// Image, memory and in-flight bind fences. Released by WGPU's texture drop
/// callback, i.e. once the GPU no longer uses the texture.
struct Backing {
    device: ash::Device,
    image: vk::Image,
    chunks: Vec<vk::DeviceMemory>,
    fences: Vec<vk::Fence>,
    released: bool,
}

impl Backing {
    unsafe fn release(&mut self) {
        if self.released {
            return;
        }
        self.released = true;
        unsafe {
            if !self.fences.is_empty() {
                // Bind operations only; they finish without further submissions.
                let _ = self.device.wait_for_fences(&self.fences, true, u64::MAX);
            }
            for fence in self.fences.drain(..) {
                self.device.destroy_fence(fence, None);
            }
            self.device.destroy_image(self.image, None);
            for memory in self.chunks.drain(..) {
                self.device.free_memory(memory, None);
            }
        }
    }
}

/// Opaque handle of one asynchronous bind batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SparseBindTicket(vk::Fence);

/// Renderer-side state of one sparse R8 image (see module docs).
pub struct SparseR8Image {
    backing: Arc<Mutex<Backing>>,
    width: u32,
    height: u32,
    granularity: [u32; 2],
    block_bytes: u64,
    memory_type: u32,
    /// Blocks already used in the newest chunk (CHUNK_BLOCKS = none free).
    chunk_used: u64,
    bound: BTreeSet<(u32, u32)>,
}

impl core::fmt::Debug for SparseR8Image {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SparseR8Image")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("granularity", &self.granularity)
            .field("bound_blocks", &self.bound.len())
            .finish_non_exhaustive()
    }
}

fn err(e: vk::Result) -> String {
    format!("Vulkan sparse R8: {e:?}")
}

fn memory_type(props: &vk::PhysicalDeviceMemoryProperties, bits: u32, flags: vk::MemoryPropertyFlags) -> Option<u32> {
    props
        .memory_types_as_slice()
        .iter()
        .enumerate()
        .find(|(i, t)| bits & (1u32 << *i) != 0 && t.property_flags.contains(flags))
        .map(|(i, _)| i as u32)
}

impl Device {
    /// False when the device was opened without sparse residency (unsupported
    /// hardware/queue, `DINURDO_VK_SPARSE_AO=0`, or an imported logical device).
    pub fn sparse_r8_enabled(&self) -> bool {
        self.shared.sparse_r8_enabled.get().copied().unwrap_or(false)
    }

    /// Create an unbound sparse 2D R8Unorm image (one mip, one layer) usable as
    /// `TEXTURE_BINDING | COPY_DST`. Import the returned texture into WGPU with
    /// `TextureUses::UNINITIALIZED` and the same descriptor.
    ///
    /// # Safety
    /// The texture must be imported into WGPU and retired through it; the
    /// native image and memory are released by the texture's drop callback.
    pub unsafe fn create_sparse_r8_image(
        &self,
        desc: &crate::TextureDescriptor<'_>,
    ) -> Result<(Texture, SparseR8Image), String> {
        if desc.format != wgt::TextureFormat::R8Unorm {
            return Err("sparse R8 requires R8Unorm".into());
        }
        unsafe { self.create_sparse_sampled_image(desc) }
    }

    /// Create an immutable-after-upload HDR irradiance atlas using the same
    /// strict-zero residency contract as AO. No storage writes: bake into a
    /// scratch tile or dense staging target, then upload converged tiles.
    ///
    /// # Safety
    /// Same import, queue and retirement contract as create_sparse_r8_image.
    pub unsafe fn create_sparse_rgba16f_image(
        &self,
        desc: &crate::TextureDescriptor<'_>,
    ) -> Result<(Texture, SparseR8Image), String> {
        if desc.format != wgt::TextureFormat::Rgba16Float {
            return Err("sparse GI requires Rgba16Float".into());
        }
        unsafe { self.create_sparse_sampled_image(desc) }
    }

    unsafe fn create_sparse_sampled_image(
        &self,
        desc: &crate::TextureDescriptor<'_>,
    ) -> Result<(Texture, SparseR8Image), String> {
        unsafe {
            if !self.sparse_r8_enabled() {
                return Err("native sparse sampled texture unavailable".into());
            }
            let (w, h) = (desc.size.width, desc.size.height);
            if w == 0 || h == 0 || desc.size.depth_or_array_layers != 1 || desc.mip_level_count != 1
                || desc.sample_count != 1 || desc.dimension != wgt::TextureDimension::D2
                || !desc.view_formats.is_empty()
                || desc.usage != (wgt::TextureUses::RESOURCE | wgt::TextureUses::COPY_DST)
            {
                return Err("sparse texture requires sampled + copy-dst 2D, one mip/layer".into());
            }
            let raw = self.raw_device();
            let instance = self.shared_instance().raw_instance();
            let physical = self.raw_physical_device();
            let props = instance.get_physical_device_properties(physical);
            let memory = instance.get_physical_device_memory_properties(physical);
            let format = match desc.format {
                wgt::TextureFormat::R8Unorm => vk::Format::R8_UNORM,
                wgt::TextureFormat::Rgba16Float => vk::Format::R16G16B16A16_SFLOAT,
                _ => return Err("unsupported sparse sampled texture format".into()),
            };
            let usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
            let flags = vk::ImageCreateFlags::SPARSE_BINDING | vk::ImageCreateFlags::SPARSE_RESIDENCY;
            let fmt = instance.get_physical_device_format_properties(physical, format);
            if !fmt.optimal_tiling_features.contains(vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR) {
                return Err("native sparse sampled texture linear filtering unavailable".into());
            }
            let limits = instance
                .get_physical_device_image_format_properties(physical, format, vk::ImageType::TYPE_2D, vk::ImageTiling::OPTIMAL, usage, flags)
                .map_err(err)?;
            if w > limits.max_extent.width || h > limits.max_extent.height {
                return Err("sparse texture exceeds image format limits".into());
            }
            let formats = instance.get_physical_device_sparse_image_format_properties(
                physical, format, vk::ImageType::TYPE_2D, vk::SampleCountFlags::TYPE_1, usage, vk::ImageTiling::OPTIMAL,
            );
            if !formats.iter().any(|p| p.aspect_mask == vk::ImageAspectFlags::COLOR) {
                return Err("sparse sampled format unsupported".into());
            }
            let image = raw
                .create_image(
                    &vk::ImageCreateInfo::default()
                        .flags(flags)
                        .image_type(vk::ImageType::TYPE_2D)
                        .format(format)
                        .extent(vk::Extent3D { width: w, height: h, depth: 1 })
                        .mip_levels(1)
                        .array_layers(1)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .tiling(vk::ImageTiling::OPTIMAL)
                        .usage(usage)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE)
                        .initial_layout(vk::ImageLayout::UNDEFINED),
                    None,
                )
                .map_err(err)?;
            let fail = |message: &str| {
                raw.destroy_image(image, None);
                Err(String::from(message))
            };
            let requirements = raw.get_image_sparse_memory_requirements(image);
            // Ordinary image-block binds only: no opaque metadata or mip tail
            // (a single mip whose extent is a multiple of the block has none).
            if requirements.len() != 1
                || requirements[0].format_properties.aspect_mask != vk::ImageAspectFlags::COLOR
                || requirements[0].image_mip_tail_first_lod == 0
            {
                return fail("sparse texture requires an ordinary color mip without opaque metadata/tail");
            }
            let g = requirements[0].format_properties.image_granularity;
            if g.width == 0 || g.height == 0 || g.depth != 1 {
                return fail("unsupported sparse texture block granularity");
            }
            let req = raw.get_image_memory_requirements(image);
            if req.size > props.limits.sparse_address_space_size || req.alignment == 0 {
                return fail("sparse image address-space limit");
            }
            let Some(memory_type) = memory_type(&memory, req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL) else {
                return fail("no device-local sparse texture memory type");
            };
            let backing = Arc::new(Mutex::new(Backing {
                device: raw.clone(),
                image,
                chunks: Vec::new(),
                fences: Vec::new(),
                released: false,
            }));
            let owner = Arc::clone(&backing);
            let callback: crate::DropCallback = Box::new(move || owner.lock().release());
            let texture = self.texture_from_raw(image, desc, Some(callback), TextureMemory::External);
            Ok((
                texture,
                SparseR8Image {
                    backing,
                    width: w,
                    height: h,
                    granularity: [g.width, g.height],
                    block_bytes: req.alignment,
                    memory_type,
                    chunk_used: CHUNK_BLOCKS,
                    bound: BTreeSet::new(),
                },
            ))
        }
    }
}

impl SparseR8Image {
    /// Hardware block size in texels.
    pub fn granularity(&self) -> [u32; 2] {
        self.granularity
    }

    /// Bytes of device memory backing bound blocks.
    pub fn resident_bytes(&self) -> u64 {
        self.bound.len() as u64 * self.block_bytes
    }

    /// Bytes of device memory allocated (bound blocks plus the free tail of the newest chunk).
    pub fn allocated_bytes(&self) -> u64 {
        self.backing.lock().chunks.len() as u64 * CHUNK_BLOCKS * self.block_bytes
    }

    /// Whether the block containing texel (x, y) has backing memory.
    pub fn is_bound(&self, x: u32, y: u32) -> bool {
        self.bound.contains(&(x / self.granularity[0], y / self.granularity[1]))
    }

    /// Bind memory to every not-yet-bound block overlapping the texel rects
    /// `[x, y, width, height]`. Returns `None` when nothing needed binding.
    /// Newly bound memory is fresh (zeroed by the OS on allocation) until the
    /// caller writes it after the ticket completes.
    ///
    /// # Safety
    /// `queue` must be the queue of the device that created this image.
    pub unsafe fn bind(&mut self, queue: &Queue, rects: &[[u32; 4]]) -> Result<Option<SparseBindTicket>, String> {
        let [gx, gy] = self.granularity;
        let mut wanted = BTreeSet::new();
        for &[x, y, w, h] in rects {
            if w == 0 || h == 0 || x >= self.width || y >= self.height {
                continue;
            }
            let x1 = (x + w).min(self.width) - 1;
            let y1 = (y + h).min(self.height) - 1;
            for by in y / gy..=y1 / gy {
                for bx in x / gx..=x1 / gx {
                    if !self.bound.contains(&(bx, by)) {
                        wanted.insert((bx, by));
                    }
                }
            }
        }
        if wanted.is_empty() {
            return Ok(None);
        }
        let mut backing = self.backing.lock();
        if backing.released {
            return Err("sparse R8 image already released".into());
        }
        let raw = backing.device.clone();
        let sub = vk::ImageSubresource::default().aspect_mask(vk::ImageAspectFlags::COLOR).mip_level(0).array_layer(0);
        let mut binds = Vec::with_capacity(wanted.len());
        for &(bx, by) in &wanted {
            if self.chunk_used >= CHUNK_BLOCKS {
                let chunk = unsafe {
                    raw.allocate_memory(
                        &vk::MemoryAllocateInfo::default()
                            .allocation_size(CHUNK_BLOCKS * self.block_bytes)
                            .memory_type_index(self.memory_type),
                        None,
                    )
                }
                .map_err(err)?;
                backing.chunks.push(chunk);
                self.chunk_used = 0;
            }
            let memory = *backing.chunks.last().expect("chunk allocated above");
            let (x, y) = (bx * gx, by * gy);
            binds.push(
                vk::SparseImageMemoryBind::default()
                    .subresource(sub)
                    .offset(vk::Offset3D { x: x as i32, y: y as i32, z: 0 })
                    .extent(vk::Extent3D { width: gx.min(self.width - x), height: gy.min(self.height - y), depth: 1 })
                    .memory(memory)
                    .memory_offset(self.chunk_used * self.block_bytes),
            );
            self.chunk_used += 1;
        }
        // Reclaim fences of finished binds before adding another.
        let mut index = 0;
        while index < backing.fences.len() {
            if unsafe { raw.get_fence_status(backing.fences[index]) } == Ok(true) {
                let fence = backing.fences.swap_remove(index);
                unsafe { raw.destroy_fence(fence, None) };
            } else {
                index += 1;
            }
        }
        let fence = unsafe { raw.create_fence(&vk::FenceCreateInfo::default(), None) }.map_err(err)?;
        let image_binds = [vk::SparseImageMemoryBindInfo::default().image(backing.image).binds(&binds)];
        let info = vk::BindSparseInfo::default().image_binds(&image_binds);
        let result = {
            let _raw = queue.raw_lock.lock();
            unsafe { raw.queue_bind_sparse(queue.raw, &[info], fence) }
        };
        if let Err(error) = result {
            unsafe { raw.destroy_fence(fence, None) };
            return Err(err(error));
        }
        backing.fences.push(fence);
        self.bound.extend(wanted);
        Ok(Some(SparseBindTicket(fence)))
    }

    /// Whether a bind batch finished; its blocks may be written afterwards.
    pub fn bind_complete(&self, ticket: SparseBindTicket) -> bool {
        let backing = self.backing.lock();
        if backing.released {
            return false;
        }
        // A fence reclaimed by a later `bind` had already signalled.
        if !backing.fences.contains(&ticket.0) {
            return true;
        }
        unsafe { backing.device.get_fence_status(ticket.0) }.unwrap_or(false)
    }
}
