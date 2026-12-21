//! Initialize.
use crate::renderer::{
    comparison_sampler_entry, compose_world_shader, create_auto_exposure_bind_group,
    create_bloom_bind_groups, create_cloud_fallback_resources,
    create_color_lut_texture,
    create_depth_prepass_mask_pipeline, create_depth_prepass_pipeline, create_dof_bind_group,
    create_rain_depth_prepass_pipeline,
    create_gamma_post_bind_group,
    create_gamma_post_pipeline, create_hiz_build_bind_group, create_hiz_prepass_pipeline,
    create_hiz_reduce_bind_groups, create_planar_debug_pipeline,
    create_planar_reflection_resources, create_post_bind_group,
    create_shader_module_timed, create_shadow_mask_pipeline, create_shadow_pipeline,
    create_shadow_resources, create_shadow_translucent_pipeline, create_sky_admission_pipeline,
    create_ssao_temporal_bind_groups, create_ssao_temporal_pipeline,
    create_ssr_temporal_bind_groups, create_ssr_temporal_pipeline, create_ssr_visibility_resources,
    create_targets, create_texture_sampler, create_ui_pipeline, cube_texture_entry,
    depth_array_texture_entry, depth_cube_array_texture_entry, depth_texture_entry,
    empty_ui_font_texture, encode_screenshot_job, env_flag, load_texture_asset_or_missing,
    load_ui_font_texture, load_ui_loading_texture, load_ui_clean_font,
    load_ui_unknown_map_texture, mpsc, no_vsync_mode, nonfiltering_sampler_entry,
    sampler_entry, sampler_entry_stages, storage_buffer_entry, supported_msaa,
    texture_2d_array_entry, texture_3d_entry, texture_3d_entry_stages, texture_entry,
    texture_entry_stages, thread, timed_init_step, unfilterable_texture_entry,
    unfilterable_texture_entry_stages, uniform_entry, upload_texture, weather, ui, Arc,
    AutoExposureState, AutoExposureUniform, BTreeMap, CameraUniform, CloudLayerSettings,
    CloudRenderResolution, CloudRenderSettings, CloudSunSettings, CloudType, ColorLutPreset,
    CullDebugMode, CullDiagnosticsReadback, DebugVolumeRenderer, DeferredWorldBundles, DofMode, DofQuality,
    OceanVisibility,
    DofUniform, DynamicLightsMode, DynamicModelRenderer, DynamicShadowsMode,
    EntityShadowState, FramePlan, FrameTimeGraph, GammaPostUniform, GpuCullSettings, GpuProfiler, GrassRenderer,
    HashMap, InlineDrawScratch, Instant, JumpShadeState, LightingSettings, Mat4, Path, PbrSettings,
    PipelineJobManager, PlanarReflectionDebugMode, PlanarReflectionMode,
    PostAaSettings, PostCameraFxSettings, PostCloudShadowSettings, PostCloudShapingSettings,
    PostCloudSkyAmbientSettings, PostCloudTemporalSettings, PostCloudTemporalTuningSettings,
    PostCloudVariationSettings, PostCloudWindSettings, PostColorSettings, PostFilmSettings,
    PostGrainSettings, PostSceneSettings, PostUniform, PvsMode, RainIntensity, ReflectionQuality,
    Renderer, ScreenshotEncodeJob, ScreenshotOutput, SpectatorHighlightResources, SsaoTemporalUniform, SsrTemporalUniform,
    SunVisibilityMode, SurfaceDeformationGpu, SurfaceSpriteEffectRenderer, TextureData,
    TextureFilter, UiSnapshot, Vec3, VsyncMode, WeatherSystem, Window, WorldPipelineReuseCatalog, FALLBACK_SUN_COLOR,
    FALLBACK_SUN_DIRECTION, FALLBACK_SUN_INTENSITY, LOCAL_SHADOW_MAP_SIZE,
    MAX_CLOUD_FOREGROUND_BLADES, NO_WATER_SURFACE, PBR_PROFILE_MATERIALS,
    PBR_PROFILE_PARALLAX_OCCLUSION, PLANAR_REFLECTION_SLOTS, SCREEN_FX_BUFFER_BYTES,
    SHADOW_CASTER_CULL, UI_BUFFER_BYTES, UI_DYNAMIC_BUFFER_BYTES, UI_TRANSIENT_BUFFER_BYTES,
};
use crate::ui::GlowMode;
use bytemuck::Zeroable;
use wgpu::util::DeviceExt;
use super::{image_cache::DeviceImages, textures::upload_cached_texture};
use super::screen_slang::{self, ComputeShader};

/// CPU-only assets for the first UI. Decode while the same renderer requests
/// its adapter/device; GPU ownership and upload stay on the render thread.
struct StartupUiAssets {
    font: TextureData,
    /// `fonts/ocr_a`: JKA FONT_SMALL, still drawn by chat.
    hud: (TextureData, Option<ui::ProportionalFont>),
    clean: (TextureData, Option<ui::ProportionalFont>),
    splash: (TextureData, Option<[u32; 2]>),
    unknown: (TextureData, Option<[u32; 2]>),
}

impl StartupUiAssets {
    fn load(base: &Path, game: Option<&Path>, wide: bool) -> Self {
        let started = Instant::now();
        let result = Self {
            font: load_ui_font_texture(base, game),
            hud: super::overlay::load_ui_proportional_font(base, game, "ocr_a"),
            clean: load_ui_clean_font(base, game),
            splash: load_ui_loading_texture(base, game, None, wide),
            unknown: load_ui_unknown_map_texture(base, game, wide),
        };
        rverbose!(1, "[RENDER INIT] CPU UI assets {:.1} ms", started.elapsed().as_secs_f64() * 1000.0);
        result
    }
}

// Primary, planar and sky-portal cameras start with identical matrices and
// defaults; planar reflections keep their distinct render flag.
fn initial_camera_uniform(render_flags: [u32; 4]) -> CameraUniform {
    CameraUniform {
        view_proj: [[0.0; 4]; 4],
        camera_pos_time: [0.0; 4],
        clip_plane: [0.0; 4],
        render_flags,
        camera_forward: [0.0, 0.0, -1.0, 0.0],
        unjittered_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
        previous_unjittered_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
        jump_shade: [0.0; 4],
        foliage_wind: [0.0; 4],
    }
}

impl Renderer {
    pub(in crate::renderer) async fn new(
        window: Arc<Window>,
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
        base: &Path,
        game: Option<&Path>,
        desired_maximum_frame_latency: u32,
        hdr_output_mode: u32,
        _detail_texture_path: &str,
        gpu_adapter_mode: u8,
    ) -> Result<Self, String> {
        Box::pin(Self::new_inner(window, instance, Arc::new(surface), base, game,
            desired_maximum_frame_latency, hdr_output_mode, _detail_texture_path,
            gpu_adapter_mode, None)).await
    }

    pub(in crate::renderer) fn new_scene(
        primary: &Renderer, game: Option<&Path>, size: winit::dpi::PhysicalSize<u32>,
    ) -> impl std::future::Future<Output = Result<Self, String>> + Send + 'static {
        let mut config = primary.config.clone();
        config.width = size.width.max(1);
        config.height = size.height.max(1);
        let window = primary.window.clone();
        let surface = primary.surface.clone();
        let base = primary.base.clone();
        let game = game.map(Path::to_path_buf);
        let shared = (primary.adapter.clone(), Arc::clone(&primary.image_cache), config);
        async move {
            Box::pin(Self::new_inner(window, wgpu::Instance::default(), surface,
                &base, game.as_deref(), 1, 0, "", 0, Some(shared))).await
        }
    }

    async fn new_inner(
        window: Arc<Window>, instance: wgpu::Instance, surface: Arc<wgpu::Surface<'static>>,
        base: &Path, game: Option<&Path>, desired_maximum_frame_latency: u32,
        hdr_output_mode: u32, _detail_texture_path: &str, gpu_adapter_mode: u8,
        shared: Option<(wgpu::Adapter, Arc<DeviceImages>, wgpu::SurfaceConfiguration)>,
    ) -> Result<Self, String> {
        let offscreen = shared.is_some();
        let size = shared.as_ref().map_or_else(|| window.inner_size(), |(_,_,c)|
            winit::dpi::PhysicalSize::new(c.width, c.height));
        let wide_ui = size.width as f32 / size.height.max(1) as f32 >= 1.5;
        let ui_assets = if offscreen { None } else {
            let base = base.to_path_buf();
            let game = game.map(Path::to_path_buf);
            thread::Builder::new().name("startup-ui-assets".into())
                .spawn(move || StartupUiAssets::load(&base, game.as_deref(), wide_ui)).ok()
        };
        // Per-phase wall times for the "[RENDER INIT] phases" line, so startup
        // regressions show which section grew instead of one opaque total.
        let mut init_phase = Instant::now();
        let mut init_marks: Vec<(&'static str, f64)> = Vec::new();
        macro_rules! init_mark {
            ($name:expr) => {{
                init_marks.push(($name, init_phase.elapsed().as_secs_f64() * 1000.0));
                init_phase = Instant::now();
            }};
        }
        let adapter_started = Instant::now();
        let adapter = if let Some((adapter,_,_)) = &shared { adapter.clone() }
            else { crate::renderer::gpu_adapter::select(&instance, &surface, gpu_adapter_mode).await? };
        rverbose!(
            1,
            "[RENDER INIT] adapter request {:.1} ms",
            adapter_started.elapsed().as_secs_f64() * 1000.0
        );
        crate::renderer::configure_igpu_depth_ab(&adapter);
        let info = adapter.get_info();
        eprintln!("[GPU] Requested {} ({}) -> selected {} ({:?}, {:?})",
            crate::renderer::gpu_adapter::label(gpu_adapter_mode), gpu_adapter_mode,
            info.name, info.device_type, info.backend);
        rverbose!(
            1,
            "GPU: {} ({:?}, {:?})",
            info.name,
            info.backend,
            info.device_type
        );
        rverbose!(
            1,
            "GPU driver: {} {} (vendor 0x{:04x}, device 0x{:04x})",
            info.driver,
            info.driver_info,
            info.vendor,
            info.device
        );
        let adapter_features = adapter.features();
        // Request timestamp-query capability up front when the adapter supports it so
        // the profiler can be switched on from the menu without recreating the wgpu
        // device. Query writes, resolves and readbacks stay disabled on the normal
        // maximum-FPS path until GPU TIMESTAMPS is explicitly enabled.
        let indirect_supported = adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::INDIRECT_EXECUTION);
        rverbose!(
            1,
            "Indirect execution: {}",
            if indirect_supported {
                "supported"
            } else {
                "unavailable"
            }
        );
        let adapter_specific_formats = wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES;
        let wireframe_feature = wgpu::Features::POLYGON_MODE_LINE;
        let multi_draw_count_feature = wgpu::Features::MULTI_DRAW_INDIRECT_COUNT;
        let timestamp_feature = wgpu::Features::TIMESTAMP_QUERY;
        let timestamp_encoder_feature = wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        let timestamp_pass_feature = wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES;
        let bc_compression_feature = wgpu::Features::TEXTURE_COMPRESSION_BC;
        let ray_query_feature = wgpu::Features::EXPERIMENTAL_RAY_QUERY;
        let depth_clip_control_feature = wgpu::Features::DEPTH_CLIP_CONTROL;
        let ray_tracing_supported = adapter_features.contains(ray_query_feature);
        let bc_compression_supported = adapter_features.contains(bc_compression_feature);
        let wireframe_supported = adapter_features.contains(wireframe_feature);
        let gpu_compaction_supported =
            indirect_supported && adapter_features.contains(multi_draw_count_feature);
        // Normal gameplay still pays no per-frame timestamp-query cost. When the
        // runtime profiler is enabled, use in-pass timestamps when supported so
        // grass can be measured independently inside the World interval.
        let timestamp_supported = adapter_features.contains(timestamp_feature)
            && adapter_features.contains(timestamp_encoder_feature);
        let timestamp_inside_encoders = timestamp_supported;
        let timestamp_inside_passes =
            timestamp_supported && adapter_features.contains(timestamp_pass_feature);
        let mut required_features = wgpu::Features::empty();
        // Niagara river water/velocity grids are R32f and use hardware bilinear
        // sampling. Request advertised support; river creation rejects devices
        // without it instead of substituting lower-precision/manual filtering.
        required_features |= adapter_features & wgpu::Features::FLOAT32_FILTERABLE;
        // Use the half-size, alpha-free HDR format for the cached visible sky
        // when supported. On other GPUs it falls back to Rgba16Float.
        required_features |= adapter_features & wgpu::Features::RG11B10UFLOAT_RENDERABLE;
        // Directional shadow casters must not be clipped by the cascade's depth
        // range (Bevy's UNCLIPPED_DEPTH_ORTHO): occluders between the sun and the
        // cascade would otherwise vanish from the map.
        let depth_clip_control_supported = adapter_features.contains(depth_clip_control_feature);
        if depth_clip_control_supported {
            required_features |= depth_clip_control_feature;
        }
        if adapter_features.contains(adapter_specific_formats) {
            required_features |= adapter_specific_formats;
        }
        if wireframe_supported {
            required_features |= wireframe_feature;
        }
        if gpu_compaction_supported {
            required_features |= multi_draw_count_feature;
        }
        if bc_compression_supported {
            required_features |= bc_compression_feature;
        }
        // The reef issues one multi_draw_indexed_indirect per pipeline with per-mesh first_instance; without this
        // feature it keeps its per-mesh draw_indexed loop.
        required_features |= adapter_features & wgpu::Features::INDIRECT_FIRST_INSTANCE;
        if timestamp_supported {
            required_features |= timestamp_feature | timestamp_encoder_feature;
            if timestamp_inside_passes {
                required_features |= timestamp_pass_feature;
            }
        }
        if ray_tracing_supported {
            required_features |= ray_query_feature;
            // Split radiance cascades (Chandra hash cache): 64-bit probe keys
            // with CAS insertion and float atomic deposits. Adapter-reported only.
            required_features |= adapter_features & (wgpu::Features::SHADER_INT64
                | wgpu::Features::SHADER_INT64_ATOMIC_ALL_OPS | wgpu::Features::SHADER_FLOAT32_ATOMIC);
        }
        // Vulkan only (DX12/GL adapters never report it): persisted pipeline cache.
        required_features |= adapter_features & wgpu::Features::PIPELINE_CACHE;
        // Request the feature at device creation so shader input modes can
        // switch at runtime. Shared devices are checked before use.
        if !offscreen && matches!(info.backend, wgpu::Backend::Vulkan | wgpu::Backend::Dx12) {
            required_features |= adapter_features & wgpu::Features::PASSTHROUGH_SHADERS;
        }
        // Query support is optional and only used while the FPS diagnostic graph
        // is enabled. Requesting the capability does not execute queries.
        required_features |= adapter_features & wgpu::Features::PIPELINE_STATISTICS_QUERY;
        // Permit D3D11 KMT external-memory import for the optional Vulkan Spout2
        // stream sender. This requests only an adapter-advertised capability;
        // it does not create shared resources or affect non-streaming frames.
        #[cfg(windows)]
        if adapter.get_info().backend == wgpu::Backend::Vulkan {
            required_features |= adapter_features & wgpu::Features::VULKAN_EXTERNAL_MEMORY_WIN32;
        }
        rverbose!(
            1,
            "Wireframe polygon mode: {}",
            if wireframe_supported {
                "supported"
            } else {
                "unavailable"
            }
        );
        rverbose!(
            1,
            "GPU indirect compaction: {}",
            if gpu_compaction_supported {
                "supported"
            } else {
                "unavailable (falling back to per-batch indirect draws)"
            }
        );
        rverbose!(
            1,
            "PBR companion BC compression: {}",
            if bc_compression_supported {
                "supported"
            } else {
                "unavailable"
            }
        );
        rverbose!(
            1,
            "Hardware ray queries: {}",
            if ray_tracing_supported {
                "supported (RT Shadows available)"
            } else {
                "unavailable on this adapter/backend"
            }
        );
        rverbose!(
            1,
            "GPU timestamps: {}{}",
            if timestamp_supported {
                "supported"
            } else {
                "unavailable (encoder timestamps required)"
            },
            if timestamp_inside_passes {
                " (encoder + in-pass grass timing)"
            } else if timestamp_supported {
                " (encoder-only; grass GPU sub-timing unavailable)"
            } else {
                ""
            }
        );
        let device_started = Instant::now();
        // Diagnostic A/B switch: compare allocator policies with the same binary
        // and settings, without keeping a second executable or build cache.
        let memory_hints = if std::env::var("JKA_GPU_MEMORY_HINTS").as_deref() == Ok("compact") {
            // Smaller blocks reduce stranded reservations after map changes,
            // but measured +260..330 ms of texture creation per map load on
            // ffa3 (RTX 3060), so they are opt-in.
            wgpu::MemoryHints::Manual {
                suballocated_device_memory_block_size: (4 << 20)..(16 << 20),
            }
        } else {
            wgpu::MemoryHints::Performance
        };
        println!("GPU memory allocator policy: {memory_hints:?}");
        let device_descriptor = wgpu::DeviceDescriptor {
            label: Some("DinurdoJK renderer"),
            required_features,
            required_limits: adapter.limits(),
            experimental_features: if ray_tracing_supported {
                // wgpu 29 gates the native ray-query API behind its explicit
                // experimental-feature token as well as EXPERIMENTAL_RAY_QUERY.
                unsafe { wgpu::ExperimentalFeatures::enabled() }
            } else {
                wgpu::ExperimentalFeatures::disabled()
            },
            memory_hints,
            trace: wgpu::Trace::Off,
        };
        let image_cache = if let Some((_, image_cache, _)) = &shared {
            Arc::clone(image_cache)
        } else if let Some((device, queue)) = super::dlss::try_request_device(&adapter, &device_descriptor, base) {
            // NGX-capable NVIDIA Vulkan device (DX12 uses ordinary device creation).
            DeviceImages::new(device, queue)
        } else {
            let (device, queue) = adapter
                .request_device(&device_descriptor)
                .await
                .map_err(|e| format!("GPU device creation failed: {e}"))?;
            DeviceImages::new(device, queue)
        };
        let device = image_cache.device.clone();
        let queue = image_cache.queue.clone();
        super::dlss::detect_dx12_support(&adapter, &device);
        rverbose!(
            1,
            "[RENDER INIT] device request {:.1} ms",
            device_started.elapsed().as_secs_f64() * 1000.0
        );
        if !offscreen { crate::pipeline_cache::install(&device, &info, base)?; }
        super::world::shader_input::install_cache_root(base)?;
        init_mark!("adapter+device");

        // A lost device (TDR, driver reset, removed adapter) otherwise shows up
        // only as downstream validation noise or a dead screen. `Destroyed` is
        // the normal teardown notification and is logged as such. Everything
        // else is latched in `DEVICE_LOST` so the render loop stops on this
        // frame instead of submitting into a dead device until some third-party
        // assertion fires with an unrelated message.
        if !offscreen {
        super::clear_device_lost();
        device.set_device_lost_callback(|reason, message| match reason {
            wgpu::DeviceLostReason::Destroyed => {
                rverbose!(1, "[GPU] device destroyed: {message}");
            }
            reason => {
                super::note_device_lost(format!("{reason:?}: {message}"));
                eprintln!("[GPU DEVICE LOST] reason={reason:?}: {message}");
            }
        });

        // Diagnostics should print the actual wgpu validation reason instead of
        // collapsing it into the generic CurrentSurfaceTexture::Validation path.
        // The normal maximum-FPS path installs no callback.
        if env_flag("JKA_SURFACE_DIAG") {
            device.on_uncaptured_error(Arc::new(|error| {
                eprintln!("[JKA WGPU ERROR] {error:?}");
            }));
        }

        }
        let caps = surface.get_capabilities(&adapter);
        let display_info = surface.display_hdr_info(&adapter);
        let output_selection = super::hdr_output::select(&caps, hdr_output_mode, Some(&display_info))
            .ok_or("Display has no compatible HDR or SDR output format")?;
        // Genuine packed 16-bit Vulkan swapchain only. Unsupported surface
        // formats are reported and keep the original 32-bit presentation path.
        // No hidden offscreen RGB565 -> 32-bit conversion or additional pass.
        let requested_rgb565 = super::rgb565_requested() != 0;
        let rgb565_format = wgpu::TextureFormat::Rgb565Unorm;
        let rgb565_surface_advertised = caps.formats.contains(&rgb565_format)
            && caps.color_spaces(rgb565_format).contains(
                wgpu::SurfaceColorSpace::Srgb.to_color_spaces().unwrap()
            );
        let rgb565_attachment_blend = if requested_rgb565 && info.backend == wgpu::Backend::Vulkan {
            let features = adapter.get_texture_format_features(rgb565_format);
            features.allowed_usages.contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
                && features.flags.contains(wgpu::TextureFormatFeatureFlags::BLENDABLE)
        } else {
            false
        };
        let rgb565_usable = requested_rgb565 && !offscreen && hdr_output_mode == 0
            && info.backend == wgpu::Backend::Vulkan
            && rgb565_surface_advertised && rgb565_attachment_blend;
        super::RGB565_EFFECTIVE.store(rgb565_usable, std::sync::atomic::Ordering::Relaxed);
        if requested_rgb565 {
            eprintln!(
                "[RGB565] requested=1 effective={} backend={:?} surface_advertised={} blendable={} hdr={} offscreen={} swapchain={:?} bits_per_color_pixel={}",
                u8::from(rgb565_usable), info.backend, rgb565_surface_advertised,
                rgb565_attachment_blend, hdr_output_mode, offscreen,
                if rgb565_usable { rgb565_format } else { output_selection.format },
                if rgb565_usable { 16 } else { 32 }
            );
        }
        let output_selection = if rgb565_usable {
            super::hdr_output::Selection {
                format: rgb565_format,
                color_space: wgpu::SurfaceColorSpace::Srgb,
                encoding: 3,
            }
        } else {
            output_selection
        };
        let surface_format = output_selection.format;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .unwrap_or(wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format: surface_format,
                color_space: output_selection.color_space,
                width: size.width.max(1), height: size.height.max(1),
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: 2,
                alpha_mode: caps.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Opaque),
                view_formats: Vec::new(),
            });
        config.format = surface_format;
        config.color_space = output_selection.color_space;
        // TaystJK's Vulkan swapchain is VK_COMPOSITE_ALPHA_OPAQUE.
        if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
            config.alpha_mode = wgpu::CompositeAlphaMode::Opaque;
        }
        let surface_linear_present = caps.formats.contains(&surface_format.remove_srgb_suffix());
        config.present_mode = no_vsync_mode(&caps.present_modes);
        config.desired_maximum_frame_latency = desired_maximum_frame_latency.clamp(1, 3);
        let native_hdr_selected = !offscreen && super::hdr_output::requires_compositor(output_selection);
        let screenshot_supported = native_hdr_selected || caps.usages.contains(wgpu::TextureUsages::COPY_SRC);
        if caps.usages.contains(wgpu::TextureUsages::COPY_SRC) {
            config.usage |= wgpu::TextureUsages::COPY_SRC;
        }
        // No TEXTURE_BINDING on the swapchain: a sampled presentation image
        // costs every frame's submit (NVIDIA/Vulkan clear-only probe: submit
        // 0.047 -> 0.074 ms). Blue Water scene capture uses the lazy
        // sampleable-scene path instead, only on frames that read the scene.
        // r_earlySubmit copies the offscreen frame into the acquired image.
        if caps.usages.contains(wgpu::TextureUsages::COPY_DST) {
            config.usage |= wgpu::TextureUsages::COPY_DST;
        }
        // Surface::configure reports validation through wgpu's device error
        // machinery. Capture the initial configure error instead of letting the
        // default uncaptured-error handler panic the render thread. That is
        // especially important during backend restarts: the app can immediately
        // roll back to the last known-good renderer instead of waiting on the
        // video confirmation timeout with a dead screen.
        if let Some((_,_,scene_config)) = &shared { config = scene_config.clone(); }
        let present_config = super::context::presentation_config(&config, surface_linear_present);
        // Cached eligibility: never consult the presentation environment or
        // recompute the surface configuration in the per-frame HUD path.
        let surface_unorm_alias_supported = !offscreen && !native_hdr_selected
            && config.format.is_srgb()
            && present_config.format == config.format.remove_srgb_suffix()
            && present_config.view_formats.contains(&config.format);
        if !offscreen {
        let error_scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        rverbose!(1, "Swapchain: {:?} view {:?} alpha {:?}", present_config.format, config.format, present_config.alpha_mode);
        surface.configure(&device, &present_config);
        if let Some(error) = error_scope.pop().await {
            eprintln!("[SURFACE CONFIG FAILURE] GPU={:?} backend={:?} vendor={:#06x} device={:#06x} driver={:?} driver_info={:?}",
                info.name, info.backend, info.vendor, info.device, info.driver, info.driver_info);
            eprintln!("[SURFACE CONFIG FAILURE] initial_window_size={}x{} requested={config:?} actual_request={present_config:?} hdr_requested={hdr_output_mode} rgb565_requested={requested_rgb565}",
                size.width, size.height);
            eprintln!("[SURFACE CONFIG FAILURE] initial_caps={caps:?} display_hdr={display_info:?}");
            // Do not call winit's inner_size() again: on Win32 it panics if
            // GetClientRect fails, which is possible when the surface is lost.
            #[cfg(windows)]
            {
                use windows_sys::Win32::{Foundation::RECT, UI::WindowsAndMessaging::{
                    GetClientRect, IsIconic, IsWindow, IsWindowVisible,
                }};
                use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
                match window.window_handle() {
                    Ok(handle) => match handle.as_raw() {
                        RawWindowHandle::Win32(handle) => {
                            let hwnd = handle.hwnd.get() as *mut std::ffi::c_void;
                            // SAFETY: HWND is borrowed from the live Window; these
                            // Win32 queries accept invalid handles and report failure.
                            let valid = unsafe { IsWindow(hwnd) } != 0;
                            if valid {
                                let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                                let client_size = (unsafe { GetClientRect(hwnd, &mut rect) } != 0)
                                    .then(|| (rect.right - rect.left, rect.bottom - rect.top));
                                let visible = unsafe { IsWindowVisible(hwnd) } != 0;
                                let minimized = unsafe { IsIconic(hwnd) } != 0;
                                eprintln!("[SURFACE CONFIG FAILURE] hwnd_valid=true client_size={client_size:?} visible={visible} minimized={minimized}");
                            } else {
                                eprintln!("[SURFACE CONFIG FAILURE] hwnd_valid=false");
                            }
                        }
                        _ => eprintln!("[SURFACE CONFIG FAILURE] non-Win32 window handle"),
                    },
                    Err(error) => eprintln!("[SURFACE CONFIG FAILURE] window handle unavailable: {error}"),
                }
            }
            return Err(format!("Surface configuration failed: {error}"));
        }
        }
        let surface_configured_at = Instant::now();
        let hdr_output = if native_hdr_selected {
            // No FP16 compositor, extra output submission or native-HDR UI
            // target when the actual presentation surface is SDR.
            config.format = wgpu::TextureFormat::Rgba16Float;
            let mut output = super::hdr_output::HdrOutput::new(&device, output_selection, hdr_output_mode, config.width, config.height);
            output.detected_peak = display_info.luminance.and_then(|l| l.max_nits);
            Some(output)
        } else { None };
        rverbose!(
            1,
            "Present mode: {:?}; surface: {:?}",
            config.present_mode,
            config.format
        );
        rverbose!(
            1,
            "Screenshot readback: {}",
            if screenshot_supported {
                "supported"
            } else {
                "unavailable for this surface"
            }
        );

        let surface_supported_msaa = supported_msaa(&adapter, config.format);
        let hdr_supported_msaa = supported_msaa(&adapter, wgpu::TextureFormat::Rgba16Float);
        rverbose!(1, "MSAA supported: {surface_supported_msaa:?}");
        rverbose!(1, "HDR Rgba16Float MSAA supported: {hdr_supported_msaa:?}");
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA post-process layout"),
            entries: &[
                texture_entry(0),
                sampler_entry(1),
                uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
                unfilterable_texture_entry(3),
                texture_entry(4),
                storage_buffer_entry(5, true, wgpu::ShaderStages::FRAGMENT),
                texture_entry(6),
                texture_entry(7),
                texture_entry(8),
                texture_3d_entry(9),
                sampler_entry(10),
                texture_entry(11),
                texture_entry(12),
                unfilterable_texture_entry(13),
                texture_entry(14),
                texture_3d_entry(15),
                sampler_entry(16),
                texture_entry(17),
                unfilterable_texture_entry(18),
                texture_entry(19),
                texture_entry(20),
                texture_entry(21),
                depth_texture_entry(22),
                texture_entry(23),
                storage_buffer_entry(24, true, wgpu::ShaderStages::FRAGMENT),
                unfilterable_texture_entry(25),
                depth_texture_entry(26),
                texture_entry(27), // JK2MV gamma/overbright LUT (same pass)
                texture_entry(28), // Tesseract 1x1 in-cloud fog probe, dummy otherwise
                texture_3d_entry(29), // Ponlai display-grade LUT (tone mapping 6)
            ],
        });
        let post_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA post-process shader"),
                source: wgpu::ShaderSource::Wgsl(
                    weather::with_weather_surface(&weather::with_post_settings(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/post.wgsl"))))
                    .into(),
                ),
            },
        );
        let post_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA post-process pipeline layout"),
            bind_group_layouts: &[Some(&post_layout)],
            immediate_size: 0,
        });
        let mut pipeline_jobs = PipelineJobManager::new();
        // Full post is requested on demand by FramePlan, not during startup.
        // No heavyweight post compilation for Minimal + compact
        // grading, even when those paths render for the entire session.
        let msaa_samples = 1;
        let targets = create_targets(
            &device,
            config.width,
            config.height,
            config.format,
            msaa_samples,
            false,
            false,
            false,
            false,
            false,
            false,
            false,
            false,
            CloudRenderResolution::Half,
            (config.width, config.height),
        );

        init_mark!("surface config+caps");
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA camera uniform"),
            contents: bytemuck::bytes_of(&initial_camera_uniform([0; 4])),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let planar_camera_buffers: Vec<wgpu::Buffer> = (0..PLANAR_REFLECTION_SLOTS)
            .map(|slot| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(&format!("JKA planar reflection camera uniform {slot}")),
                    contents: bytemuck::bytes_of(&initial_camera_uniform([1, 0, 0, 0])),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                })
            })
            .collect();
        let surface_deformation = SurfaceDeformationGpu::new(&device);
        let camera_layout_entries = crate::foliage::camera_layout_entries();
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("camera layout"),
            entries: &camera_layout_entries,
        });
        let surface_layout_entries = [
                texture_entry(0),
                sampler_entry(1),
                texture_entry(2),
                sampler_entry(3),
                uniform_entry(4, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
                texture_entry(5),
                texture_entry(6),
                texture_entry(7),
                texture_entry(8),
                texture_entry(9),
                texture_entry(10),
                sampler_entry(11),
                texture_entry(12),
                texture_entry(13),
                texture_entry(14),
                uniform_entry(15, wgpu::ShaderStages::VERTEX_FRAGMENT),
                texture_entry(16),
                texture_entry(17),
                texture_entry(18),
                cube_texture_entry(19),
                sampler_entry(20),
                texture_entry(36), // Rend2 environment BRDF integration LUT.
                uniform_entry(
                    21,
                    wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ),
                texture_entry(22),
                texture_entry(23),
                sampler_entry(24),
                texture_entry_stages(
                    25,
                    wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ),
                texture_entry_stages(
                    26,
                    wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ),
                sampler_entry_stages(
                    27,
                    wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ),
                sampler_entry(28),
                texture_entry(29),
                texture_entry(30),
                sampler_entry(31),
                uniform_entry(32, wgpu::ShaderStages::VERTEX_FRAGMENT),
                uniform_entry(33, wgpu::ShaderStages::VERTEX_FRAGMENT),
                wgpu::BindGroupLayoutEntry { binding: 34, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None },
                texture_entry(35),
                texture_entry(38), // Independent adaptive celestial detail atlas.
                wgpu::BindGroupLayoutEntry { binding: 37, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None },
            ];
        let surface_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("BSP surface layout"),
            entries: &surface_layout_entries,
        });
        // Secondary companion-view camera retains a lightweight world shader,
        // independent of the now Unified-only main renderer.
        let fast_camera_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("JKA fast camera layout"),
                entries: &crate::foliage::camera_layout_entries(),
            });
        let fast_surface_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("JKA fast BSP surface layout"),
                entries: &[
                    texture_entry(0),
                    sampler_entry(1),
                    texture_entry(2),
                    sampler_entry(3),
                    uniform_entry(4, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
                    texture_entry(5),
                    texture_entry(6),
                    texture_entry(7),
                    texture_entry(8),
                    texture_entry(9),
                    texture_entry(10),
                    sampler_entry(11),
                    sampler_entry(31),
                    uniform_entry(32, wgpu::ShaderStages::VERTEX_FRAGMENT),
                    uniform_entry(33, wgpu::ShaderStages::VERTEX_FRAGMENT),
                wgpu::BindGroupLayoutEntry { binding: 34, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None },
                texture_entry(35),
                texture_entry(38), // Independent adaptive celestial detail atlas.
                            uniform_entry(
                        21,
                        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ),
                    texture_entry(22),
                    texture_entry(23),
                    sampler_entry(24),
                    texture_entry_stages(
                        25,
                        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ),
                    texture_entry_stages(
                        26,
                        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ),
                    sampler_entry_stages(
                        27,
                        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ),
                ],
            });
        let sky_portal_camera_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("JKA sky portal camera uniform"),
                contents: bytemuck::bytes_of(&initial_camera_uniform([0; 4])),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let planar_reflection_layout_entries = [
                    texture_2d_array_entry(0),
                    sampler_entry(1),
                    uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
                ];
        let planar_reflection_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA planar reflection layout"),
            entries: &planar_reflection_layout_entries,
        });
        let planar_reflection = create_planar_reflection_resources(
            &device,
            &planar_reflection_layout,
            1,
            1,
            false,
        )?;
        init_mark!("camera layouts/buffers/planar reflection");
        let planar_debug_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA planar reflection debug preview shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/planar_debug.wgsl")).into()),
            },
        );
        let planar_debug_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA planar reflection debug preview pipeline layout"),
                bind_group_layouts: &[Some(&planar_reflection_layout)],
                immediate_size: 0,
            });
        let planar_debug_pipeline = create_planar_debug_pipeline(
            &device,
            &planar_debug_pipeline_layout,
            &planar_debug_shader,
            config.format,
        );
        let cluster_compute_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("JKA clustered-light compute layout"),
                entries: &[
                    storage_buffer_entry(0, true, wgpu::ShaderStages::COMPUTE),
                    storage_buffer_entry(1, false, wgpu::ShaderStages::COMPUTE),
                    uniform_entry(2, wgpu::ShaderStages::COMPUTE),
                ],
            });
        // Preserve the pre-area/GI descriptor interface as well as its shader.
        // This makes the all-OFF path use the same group-2 bindings as the old
        // renderer rather than merely branching out of the new resources.
        let lighting_layout_lean_entries = [
                    storage_buffer_entry(
                        0,
                        true,
                        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ),
                    storage_buffer_entry(1, true, wgpu::ShaderStages::FRAGMENT),
                    uniform_entry(2, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
                    uniform_entry(3, wgpu::ShaderStages::FRAGMENT),
                    depth_cube_array_texture_entry(4),
                    comparison_sampler_entry(5),
                    texture_3d_entry_stages(
                        6,
                        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ),
                    texture_3d_entry_stages(
                        7,
                        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ),
                    sampler_entry_stages(
                        8,
                        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ),
                    uniform_entry(9, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
                    storage_buffer_entry(
                        16,
                        true,
                        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ),
                    storage_buffer_entry(17, true, wgpu::ShaderStages::FRAGMENT),
                    // Static BSP AO atlas: per-vertex coordinates, R8 occlusion.
                    storage_buffer_entry(18, true, wgpu::ShaderStages::VERTEX),
                    texture_entry(19),
                    wgpu::BindGroupLayoutEntry { binding: 20, visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None },
                    storage_buffer_entry(21, true, wgpu::ShaderStages::FRAGMENT),
                ];
        let lighting_layout_lean = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA clustered-light render layout (lean baseline)"),
            entries: &lighting_layout_lean_entries,
        });
        let lighting_layout_entries = [
                storage_buffer_entry(
                    0,
                    true,
                    wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ),
                storage_buffer_entry(1, true, wgpu::ShaderStages::FRAGMENT),
                uniform_entry(2, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
                uniform_entry(3, wgpu::ShaderStages::FRAGMENT),
                depth_cube_array_texture_entry(4),
                comparison_sampler_entry(5),
                texture_3d_entry_stages(
                    6,
                    wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ),
                texture_3d_entry_stages(
                    7,
                    wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ),
                sampler_entry_stages(8, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
                uniform_entry(9, wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT),
                texture_3d_entry(10),
                texture_3d_entry_stages(11, wgpu::ShaderStages::VERTEX_FRAGMENT),
                uniform_entry(12, wgpu::ShaderStages::VERTEX_FRAGMENT),
                texture_3d_entry(13),
                uniform_entry(14, wgpu::ShaderStages::FRAGMENT),
                storage_buffer_entry(
                    16,
                    true,
                    wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ),
                storage_buffer_entry(17, true, wgpu::ShaderStages::FRAGMENT),
                storage_buffer_entry(18, true, wgpu::ShaderStages::VERTEX),
                texture_entry(19),
                // Independent packed RNM world atlas; never aliases the realtime receiver.
                wgpu::BindGroupLayoutEntry { binding: 20, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None },
                storage_buffer_entry(21, true, wgpu::ShaderStages::FRAGMENT),
        ];
        let lighting_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA clustered-light render layout"),
            entries: &lighting_layout_entries,
        });
        let mut shadow_receiver_layout_entries = vec![
                    depth_array_texture_entry(0),
                    comparison_sampler_entry(1),
                    uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
                    uniform_entry(3, wgpu::ShaderStages::FRAGMENT),
                    // Vertex: snow weather ground WPO weights by sky exposure.
                    unfilterable_texture_entry_stages(
                        4,
                        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ),
                    uniform_entry(
                        5,
                        wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ),
                    nonfiltering_sampler_entry(6, wgpu::ShaderStages::FRAGMENT),
                    depth_array_texture_entry(7),
                    // Forward cloud shadows (forward_cloud_shadows.slang).
                    texture_entry(18),
                    sampler_entry(19),
                    uniform_entry(20, wgpu::ShaderStages::FRAGMENT),
                ];
        shadow_receiver_layout_entries.extend(super::lighting::shadow_resources::TidewaterReceiverBinding::layout_entries(21));
        // Reflected water light (water_caustics.slang).
        shadow_receiver_layout_entries.extend(super::lighting::water_caustics::WaterCausticsBinding::layout_entries(32, wgpu::ShaderStages::FRAGMENT));
        let shadow_receiver_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA cascaded-shadow receiver layout"),
            entries: &shadow_receiver_layout_entries,
        });
        // Group 5 holds an immutable pre-water scene snapshot.
        let cloud_shadow_layout = crate::ocean::optics::layout(&device);
        let shadow_caster_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("JKA cascaded-shadow caster layout"),
                entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX)],
            });
        let shadow_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA cascaded-shadow caster shader"),
                source: wgpu::ShaderSource::Wgsl(crate::material_flags::shadow_shader().into()),
            },
        );
        let shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA cascaded-shadow caster pipeline layout"),
                bind_group_layouts: &[Some(&shadow_caster_layout)],
                immediate_size: 0,
            });
        let shadow_mask_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA alpha-tested shadow caster pipeline layout"),
                bind_group_layouts: &[Some(&shadow_caster_layout), Some(&surface_layout)],
                immediate_size: 0,
            });
        let shadow_pipeline = create_shadow_pipeline(
            &device,
            &shadow_pipeline_layout,
            &shadow_shader,
            false,
            SHADOW_CASTER_CULL,
            depth_clip_control_supported,
        );
        let shadow_mask_pipeline = create_shadow_mask_pipeline(
            &device,
            &shadow_mask_pipeline_layout,
            &shadow_shader,
            false,
            depth_clip_control_supported,
        );
        let bevy_shadow_pipeline = create_shadow_pipeline(
            &device,
            &shadow_pipeline_layout,
            &shadow_shader,
            true,
            SHADOW_CASTER_CULL,
            depth_clip_control_supported,
        );
        let bevy_shadow_sky_pipeline =
            create_sky_admission_pipeline(&device, &shadow_pipeline_layout, &shadow_shader, true);
        let bevy_shadow_mask_pipeline = create_shadow_mask_pipeline(
            &device,
            &shadow_mask_pipeline_layout,
            &shadow_shader,
            true,
            depth_clip_control_supported,
        );
        let bevy_shadow_translucent_pipeline = create_shadow_translucent_pipeline(
            &device,
            &shadow_mask_pipeline_layout,
            &shadow_shader,
            true,
            depth_clip_control_supported,
        );
        // Grass owns the canonical GodotGrass Perlin/domain-warp wind texture.
        // Create it before weather so rain can reuse that exact GPU resource rather
        // than generating or uploading a second copy of the same noise.
        init_mark!("shadow layouts+pipelines");
        let grass_renderer = GrassRenderer::new(
            &device,
            &queue,
            &camera_layout,
            &shadow_receiver_layout,
            &shadow_caster_layout,
            gpu_compaction_supported,
            config.format,
            msaa_samples,
        );
        init_mark!("grass renderer");
        let surface_sprite_effect_renderer =
            SurfaceSpriteEffectRenderer::new(&device, &camera_layout, config.format, msaa_samples);
        let weather_assets = match jka_assets::pk3::AssetSearchPath::open_game(base, game) {
            Ok(assets) => Some(assets),
            Err(error) => {
                eprintln!("[JKA WEATHER] RainyGlass disabled: asset VFS unavailable: {error}");
                None
            }
        };
        let mut weather = WeatherSystem::new(
            &device,
            &queue,
            &camera_layout,
            config.format,
            msaa_samples,
            grass_renderer.wind_noise_texture(),
        );
        let vanilla_wake_gpu = super::world::vanilla_wake::VanillaWakeGpu::new(&device);
        let camera_bind_group = crate::foliage::scene_camera_group(&device, Some("camera bind group"), &camera_layout, &camera_buffer,
                        &weather.rain.gpu.wind_noise_view, &weather.rain.gpu.wind_noise_sampler, Some(vanilla_wake_gpu.bindings()));
        let entity_shadow = EntityShadowState::new(&device, &camera_layout,
            &weather.rain.gpu.wind_noise_view, &weather.rain.gpu.wind_noise_sampler);
        let fast_camera_bind_group = crate::foliage::scene_camera_group(&device, Some("JKA fast camera bind group"), &fast_camera_layout, &camera_buffer,
                        &weather.rain.gpu.wind_noise_view, &weather.rain.gpu.wind_noise_sampler, Some(vanilla_wake_gpu.bindings()));
        let planar_camera_bind_groups: Vec<wgpu::BindGroup> = planar_camera_buffers
            .iter()
            .enumerate()
            .map(|(slot, buffer)| {
                crate::foliage::scene_camera_group(&device, Some(&format!("JKA planar reflection camera bind group {slot}")), &camera_layout, buffer,
                        &weather.rain.gpu.wind_noise_view, &weather.rain.gpu.wind_noise_sampler, Some(vanilla_wake_gpu.bindings()))
            })
            .collect();
        let sky_portal_camera_bind_group = crate::foliage::scene_camera_group(&device, Some("JKA sky portal camera bind group"), &camera_layout, &sky_portal_camera_buffer,
                        &weather.rain.gpu.wind_noise_view, &weather.rain.gpu.wind_noise_sampler, Some(vanilla_wake_gpu.bindings()));
        init_mark!("sprites+weather");
        let shadow_resources = create_shadow_resources(
            &device,
            &shadow_receiver_layout,
            &shadow_caster_layout,
            shadow_pipeline,
            shadow_mask_pipeline,
            bevy_shadow_pipeline,
            bevy_shadow_mask_pipeline,
            bevy_shadow_translucent_pipeline,
            bevy_shadow_sky_pipeline,
            weather.fog.legacy_control_buffer(),
        );
        init_mark!("shadow resources");
        let cluster_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA clustered-light builder"),
                source: wgpu::ShaderSource::Wgsl(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/cluster_lights.wgsl")).into()),
            },
        );
        let cluster_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA clustered-light compute pipeline layout"),
                bind_group_layouts: &[Some(&camera_layout), Some(&cluster_compute_layout)],
                immediate_size: 0,
            });
        let cluster_compute_pipeline =
            screen_slang::compute(&device, ComputeShader::ClusterLights, &wgpu::ComputePipelineDescriptor {
                label: Some("JKA clustered-light compute pipeline"),
                layout: Some(&cluster_pipeline_layout),
                module: &cluster_shader,
                entry_point: Some("cs_main"),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::get().as_ref(),
            });
        let lighting_settings_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("JKA clustered-light settings"),
                contents: bytemuck::bytes_of(&LightingSettings {
                    values: [0, 0, config.width.max(1), config.height.max(1)],
                    local_shadows: [0, 0, LOCAL_SHADOW_MAP_SIZE, 0],
                    feature_flags: [0; 4],
                    map_ambient: [0.0; 4],
                    map_minlight: [0.0; 4],
                    baked_sun_direction_strength: [0.0; 4],
                    baked_sun_radiance: [0.0; 4],
                    original_sun_shadow_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                    original_sun_shadow_params: [0.0, 0.0, 0.0, 1.0],
                    baked_indirect_adjust: [1.0, 1.0, 2.5, 0.48],
                    baked_indirect_curve: [1.0, 1.0, 0.0, 0.0],
                    baked_sun_debug_mode: [0; 4],
                    runtime_sun_direction: [0.0, 1.0, 0.0, 0.0],
                    runtime_sun_radiance: [0.0; 4],
                }),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let pbr_settings_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA PBR enhancement settings"),
            contents: bytemuck::bytes_of(&PbrSettings {
                values: [
                    u32::from(PBR_PROFILE_MATERIALS),
                    u32::from(PBR_PROFILE_PARALLAX_OCCLUSION),
                    40,
                    0,
                ],
                deluxe: [1.0, 1.0, 0.0, 0.0],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let world_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA BSP shader"),
                source: wgpu::ShaderSource::Wgsl(
                    compose_world_shader(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/bsp.wgsl"))).into(),
                ),
            },
        );
        let world_shader_lean = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA BSP shader (lean baseline)"),
                source: wgpu::ShaderSource::Wgsl(
                    compose_world_shader(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/bsp_lean.wgsl"))).into(),
                ),
            },
        );
        let fast_world_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA BSP shader (companion camera)"),
                source: wgpu::ShaderSource::Wgsl(
                    format!(
                        "{}\n{}\n{}",
                        include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/bsp_fast.wgsl")),
                        crate::foliage::surface_shader(),
                        include_str!("../sky_fractal.wgsl")
                    )
                    .into(),
                ),
            },
        );
        init_mark!("buffers+shader modules");
        let ocean_layout = crate::ocean::OceanGpu::create_render_layout(&device);
        let ocean_interaction = crate::ocean::interaction::InteractionGpu::new(&device);
        let ocean_optics = crate::ocean::optics::Resources::new(
            &device,
            &cloud_shadow_layout,
            &ocean_layout,
            (1, 1, msaa_samples, config.format),
        );
        let ocean_inert_bind_group =
            crate::ocean::OceanGpu::create_inert_render_bind_group(&device, &ocean_layout);
        let missing_texture_data = crate::materials::missing_texture_data();
        let ocean_spray_albedo_data = load_texture_asset_or_missing(
            base,
            game,
            "textures/japro/sea_spray",
            false,
            true,
            true,
            "Ocean sea spray",
            &missing_texture_data,
        );
        let ocean_spray_albedo = upload_texture(&device, &queue, &ocean_spray_albedo_data);
        let lake_normal_data = super::textures::try_load_texture_asset(
            base, game, "textures/japro/water_normal", false, false, false, "Lake normal map",
        );
        let lake_normal = if let Some(data) = lake_normal_data {
            blue_water_gpu::lakes::LakePipeline::normal_map(
                &device, &queue, &data.rgba, data.width, data.height,
            )
        } else {
            eprintln!("Lake normal map: missing textures/japro/water_normal; using flat normal");
            blue_water_gpu::lakes::LakePipeline::normal_map(
                &device, &queue, &[128, 128, 255, 255], 1, 1,
            )
        };
        init_mark!("ocean optics+spray");
        // Detail textures are permanently AUTO and intentionally lazy. Renderer
        // startup must not scan/decode the DT_* library before a BSP even exists.
        // This neutral 1x1 is only a safe binding fallback until the current map's
        // MATERIAL_* plan requests real detail images.
        let detail_texture_auto = true;
        let detail_texture_data = TextureData {
            label: "neutral AUTO BSP detail fallback".to_owned(),
            source: None,
            width: 1,
            height: 1,
            rgba: (vec![128, 128, 128, 255]).into(),
            rgba16f: None,
            mip_level_count: 1,
            clamp: false,
            srgb: true,
        };
        let detail_texture = upload_texture(&device, &queue, &detail_texture_data);
        let detail_auto_textures = HashMap::new();
        let world_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA BSP pipeline layout"),
                bind_group_layouts: &[
                    Some(&camera_layout),
                    Some(&surface_layout),
                    Some(&lighting_layout),
                    Some(&shadow_receiver_layout),
                    Some(&planar_reflection_layout),
                    Some(&cloud_shadow_layout),
                    Some(&ocean_layout),
                ],
                immediate_size: 0,
            });
        let world_pipeline_layout_lean =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA BSP pipeline layout (lean baseline)"),
                bind_group_layouts: &[
                    Some(&camera_layout),
                    Some(&surface_layout),
                    Some(&lighting_layout_lean),
                    Some(&shadow_receiver_layout),
                    Some(&planar_reflection_layout),
                ],
                immediate_size: 0,
            });
        if !offscreen && device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS)
            && matches!(info.backend, wgpu::Backend::Vulkan | wgpu::Backend::Dx12)
        {
            super::world::shader_input::register_native_layout(
                &world_pipeline_layout_lean,
                &[
                    &camera_layout_entries, &surface_layout_entries,
                    &lighting_layout_lean_entries, &shadow_receiver_layout_entries,
                    &planar_reflection_layout_entries,
                ],
            );
        }
        if !offscreen && info.backend == wgpu::Backend::Vulkan
            && device.features().contains(wgpu::Features::PASSTHROUGH_SHADERS)
        {
            super::world::shader_input::clear_rt_layouts();
            super::world::shader_input::register_enhanced_layout(
                &world_pipeline_layout,
                &[
                    &camera_layout_entries, &surface_layout_entries, &lighting_layout_entries,
                    &shadow_receiver_layout_entries, &planar_reflection_layout_entries,
                    &crate::ocean::optics::layout_entries(false, false),
                    &crate::ocean::OceanGpu::render_layout_entries(),
                ],
            );
        }
        let fast_world_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA BSP pipeline layout (companion camera)"),
                bind_group_layouts: &[Some(&fast_camera_layout), Some(&fast_surface_layout)],
                immediate_size: 0,
            });
        let wireframe_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA wireframe overlay shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/wireframe.wgsl")).into()),
            },
        );
        let wireframe_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA wireframe overlay pipeline layout"),
                bind_group_layouts: &[Some(&camera_layout)],
                immediate_size: 0,
            });
        // Debug line pipelines are intentionally cold/lazy. Normal gameplay never
        // creates them, and changing the category mask only compiles a family the
        // first frame that family is actually requested.
        let wireframe_pipeline = Default::default();
        let debug_volume_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA trigger/clip debug volume shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("../volume_debug.wgsl").into()),
            },
        );
        let surface_inspector_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA surface inspector shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/surface_inspector.wgsl")).into()),
            },
        );
        // Diagnostic-only: compiled by ensure_lazy_scene_pipelines on first use.
        let surface_inspector_pipeline = None;

        let ui_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA UI shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/ui.wgsl")).into()),
            },
        );
        let ui_texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA UI font layout"),
            entries: &[
                texture_entry(0),
                sampler_entry(1),
                texture_entry(2),
                texture_entry(3),
                texture_entry(4),
                texture_entry(5),
                texture_entry(6),
                texture_entry(7),
                texture_entry(8),
                texture_entry(9),
                texture_entry(10),
                texture_entry(11),
                texture_entry(12),
            ],
        });
        let ui_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA UI pipeline layout"),
            bind_group_layouts: &[Some(&ui_texture_layout)],
            immediate_size: 0,
        });
        let ui_pipeline =
            create_ui_pipeline(&device, &ui_pipeline_layout, &ui_shader, config.format,
                Some(super::ui_slang::UiShader::Ui));
        // CGame screen-space effects (for example CG_SaberClashFlare) must use
        // their authored JKA shader stage/blend, not the normal alpha-only HUD
        // pipeline. Pipelines are compiled lazily on the first requested blend.
        let screen_fx_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA CGame screen FX shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/screen_fx.wgsl")).into()),
            },
        );
        let screen_fx_texture_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("JKA CGame screen FX texture layout"),
                entries: &[texture_entry(0), sampler_entry(1)],
            });
        let screen_fx_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA CGame screen FX pipeline layout"),
                bind_group_layouts: &[Some(&screen_fx_texture_layout)],
                immediate_size: 0,
            });
        let screen_fx_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("JKA CGame screen FX sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let screen_fx_repeat_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("JKA CGame screen FX repeat sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let screen_fx_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA CGame screen FX vertices"),
            size: SCREEN_FX_BUFFER_BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // Lazy rendering: no per-frame work until authored HUD shaders are
        // actually visible; the shared 2D FX PSOs are still compiled on demand.
        let ui_icon_shader_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA standalone HUD shader stages"),
            size: (crate::renderer::UI_SHADER_MAX_VERTICES * std::mem::size_of::<crate::ui::UiVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        init_mark!("detail/wireframe/UI pipelines");
        let ui_assets = ui_assets.and_then(|worker| worker.join().ok())
            .unwrap_or_else(|| StartupUiAssets::load(base, game, wide_ui));
        let ui_font_data = ui_assets.font;
        let ui_font = upload_cached_texture(&image_cache, &ui_font_data);
        let (ui_small_font_data, ui_small_font_metrics) = ui_assets.hud;
        let ui_small_font = upload_cached_texture(&image_cache, &ui_small_font_data);
        let (ui_clean_font_data, ui_clean_font_metrics) = ui_assets.clean;
        let ui_clean_font = upload_cached_texture(&image_cache, &ui_clean_font_data);
        // The fallback slot is a transparent 1x1 until the first non-JKA
        // character is seen. No Jura/Noto file or atlas is opened at startup.
        let ui_jura_font = upload_cached_texture(&image_cache,
            &empty_ui_font_texture("lazy Unicode fallback (not loaded)"));
        let ui_jura_metrics = Some(ui::UnicodeFallbackFont {
            colored: std::collections::HashSet::new(),
            glyphs: std::collections::HashMap::new(),
            cap_heights: std::collections::HashMap::new(),
            failed: std::collections::HashSet::new(), height: 64, cap_height: 42.0,
        });
        let ui_unicode_worker = super::unicode_fonts::UnicodeFontWorker::new(base, game);
        // Filled in the background the first time a scoreboard is shown.
        let ui_avatars = upload_cached_texture(&image_cache, &empty_ui_font_texture("JKA UI avatar atlas (not loaded)"));
        let ui_remap_thumbs = upload_cached_texture(&image_cache, &empty_ui_font_texture("Shader Remaps thumbnails (not loaded)"));
        let (ui_splash_data, ui_splash_size) = ui_assets.splash;
        let ui_splash = upload_cached_texture(&image_cache, &ui_splash_data);
        // The movement key atlas (27 TGAs) is only drawn while cg_movementKeys is
        // on; set_ui loads it the first time that happens.
        let ui_keys = upload_texture(
            &device,
            &queue,
            &empty_ui_font_texture("JKA UI movement key atlas (not loaded)"),
        );
        // Lagometer frame / phone jack: read on first use, like the key atlas.
        let ui_icons = upload_texture(
            &device,
            &queue,
            &empty_ui_font_texture("JKA UI icon atlas (not loaded)"),
        );
        let ui_team_icons = upload_texture(
            &device,
            &queue,
            &empty_ui_font_texture("JKA UI team overlay atlas (not loaded)"),
        );
        let ui_chat_emojis = upload_texture(
            &device, &queue,
            &empty_ui_font_texture("JKA chat emoji atlas (not loaded)"),
        );
        let ui_ext_images = upload_texture(
            &device,
            &queue,
            &empty_ui_font_texture("JKA UI extension image atlas (not loaded)"),
        );
        // Keep the MP unknown-map art resident from renderer startup. Map-load UI
        // can bind this immediately, present it once, and only then resolve the
        // real levelshot. Slow PK3/image I/O can no longer expose the clear color.
        let (ui_unknown_map_data, ui_unknown_map_size) = ui_assets.unknown;
        let ui_unknown_map = upload_cached_texture(&image_cache, &ui_unknown_map_data);
        init_mark!("UI textures");
        let ui_font_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("JKA UI font sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let ui_images = [
            &ui_font, &ui_small_font, &ui_splash, &ui_keys, &ui_icons,
            &ui_team_icons, &ui_ext_images, &ui_clean_font, &ui_avatars,
            &ui_remap_thumbs, &ui_jura_font, &ui_chat_emojis,
        ];
        let ui_bind_group = super::overlay::create_ui_texture_group(
            &device, &ui_texture_layout, &ui_font_sampler, ui_images, false);
        let ui_encoded_bind_group = super::overlay::create_ui_texture_group(
            &device, &ui_texture_layout, &ui_font_sampler, ui_images, true);
        let ui_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA retained UI vertices"),
            size: UI_BUFFER_BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ui_dynamic_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA hot HUD vertices"),
            size: UI_DYNAMIC_BUFFER_BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ui_transient_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("JKA transient UI vertices"),
            size: UI_TRANSIENT_BUFFER_BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // egui is used for the modern Setup -> Video panel. It is kept as a
        // separate late overlay so the game/world renderer and legacy HUD/menu
        // remain untouched, and it costs nothing when the Video panel is closed.
        init_mark!("UI buffers");
        super::EGUI_LINEAR_FRAMEBUFFER.store(
            hdr_output.is_none() && config.format.is_srgb(),
            std::sync::atomic::Ordering::Relaxed,
        );
        let egui_renderer = egui_wgpu::Renderer::new(
            &device,
            if hdr_output.is_some() { wgpu::TextureFormat::Rgba8Unorm } else { config.format },
            egui_wgpu::RendererOptions::default(),
        );

        init_mark!("egui renderer");
        let texture_filter = TextureFilter::Trilinear;
        let repeat_sampler = create_texture_sampler(&device, false, texture_filter);
        let clamp_sampler = create_texture_sampler(&device, true, texture_filter);
        // Companion maps are low-frequency material data. Keeping this pair at
        // fixed trilinear filtering avoids inheriting expensive 8x/16x AF from
        // the base-color sampler while preserving mipmapped linear filtering.
        let pbr_repeat_sampler = create_texture_sampler(&device, false, TextureFilter::Trilinear);
        let pbr_clamp_sampler = create_texture_sampler(&device, true, TextureFilter::Trilinear);
        let lightmap_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("lightmap sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        // Quake 3 / JKA outer skybox faces are sampled linearly without using
        // the normal world-texture mip selection. Keep this sampler independent
        // from r_textureMode so changing wall filtering does not blur the sky.
        let sky_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("JKA skybox sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 0.0,
            ..Default::default()
        });
        let white = upload_texture(
            &device,
            &queue,
            &TextureData {
                label: "white fallback".into(),
                source: None,
                width: 1,
                height: 1,
                rgba: (vec![255, 255, 255, 255]).into(),
                rgba16f: None,
                mip_level_count: 1,
                clamp: true,
                srgb: true,
            },
        );
        let screen_fx_white_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("JKA CGame screen FX white bind group"),
            layout: &screen_fx_texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&white.view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&screen_fx_sampler),
                },
            ],
        });
        let missing = upload_texture(&device, &queue, &missing_texture_data);
        init_mark!("samplers+white/missing textures");
        let dynamic_model_renderer =
        DynamicModelRenderer::new(
            Arc::clone(&image_cache),
            &camera_layout,
            &cloud_shadow_layout,
            config.format,
            msaa_samples,
            &white,
        );
        dynamic_model_renderer.prewarm_core_model_pipelines(&mut pipeline_jobs, &device);
        let spectator_highlight = SpectatorHighlightResources::new(
            &device,
            &dynamic_model_renderer,
            config.format,
            config.width,
            config.height,
        );
        init_mark!("dynamic model renderer");
        let flat_normal = upload_texture(
            &device,
            &queue,
            &TextureData {
                label: "flat normal fallback".into(),
                source: None,
                width: 1,
                height: 1,
                rgba: (vec![128, 128, 255, 255]).into(),
                rgba16f: None,
                mip_level_count: 1,
                clamp: true,
                srgb: false,
            },
        );

        init_mark!("cluster+lighting buffers (pre-post)");
        // Only used while TAA is enabled; compiled by ensure_lazy_scene_pipelines.
        let taa_post_pipeline = None;
        // Full-resolution temporal SSAO; no bilateral spatial upsample.
        let ssao_temporal_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("JKA temporal SSAO layout"),
                entries: &[
                    unfilterable_texture_entry(0),
                    texture_entry(1),
                    sampler_entry(2),
                    uniform_entry(3, wgpu::ShaderStages::FRAGMENT),
                ],
            });
        let ssao_temporal_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA temporal SSAO shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/ssao_temporal.wgsl")).into()),
            },
        );
        let ssao_temporal_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA temporal SSAO pipeline layout"),
                bind_group_layouts: &[Some(&ssao_temporal_layout)],
                immediate_size: 0,
            });

        // Port Bevy's hybrid SSR ray refinement and FidelityFX's temporal
        // reflection history as a separate half-resolution pass. The expensive
        // ray march runs at one quarter of the output pixels; the main post pass
        // only performs a four-tap depth-aware upsample and composite.
        let ssr_temporal_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("JKA temporal SSR layout"),
                entries: &[
                    texture_entry(0),
                    sampler_entry(1),
                    unfilterable_texture_entry(2),
                    texture_entry(3),
                    unfilterable_texture_entry(4),
                    uniform_entry(5, wgpu::ShaderStages::FRAGMENT),
                    // Share the same static weather-surface field/uniform used by
                    // BSP shading so SSR sees the wet-adjusted surface response.
                    unfilterable_texture_entry(6),
                    nonfiltering_sampler_entry(7, wgpu::ShaderStages::FRAGMENT),
                    uniform_entry(8, wgpu::ShaderStages::FRAGMENT),
                    // Cached per-surface reflection eligibility from the depth prepass.
                    texture_entry(9),
                    // Resolved final scene depth used to reject a BSP reflection
                    // when a dynamic entity/ocean surface owns the pixel instead.
                    unfilterable_texture_entry(10),
                ],
            });
        let ssr_temporal_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA half-resolution temporal SSR shader"),
                source: wgpu::ShaderSource::Wgsl(
                    weather::with_bound_weather_surface(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/ssr_temporal.wgsl")))
                        .into(),
                ),
            },
        );
        let ssr_temporal_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA temporal SSR pipeline layout"),
                bind_group_layouts: &[Some(&ssr_temporal_layout)],
                immediate_size: 0,
            });

        // Gamma is common even in otherwise-minimal configurations. Keep a tiny
        // specialized pipeline for the gamma-only case so advanced post features
        // add zero shader/resource work when disabled. The full fused post path
        // remains unchanged whenever any other post effect is active.
        let gamma_post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA gamma-only post layout"),
            entries: &[
                texture_entry(0),
                sampler_entry(1),
                uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
                texture_3d_entry(3),
                sampler_entry(4),
                texture_entry(5), // JK2MV gamma/overbright LUT
                texture_3d_entry(6), // Ponlai frame-grade LUT
            ],
        });
        let gamma_post_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA gamma-only post shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!(concat!(env!("OUT_DIR"), "/djk_shaders/post_gamma.wgsl")).into()),
            },
        );
        let gamma_post_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA gamma-only post pipeline layout"),
                bind_group_layouts: &[Some(&gamma_post_layout)],
                immediate_size: 0,
            });
        // Every always-on post/screen-space pipeline is independent once its
        // shader and layout exist. Their driver compiles dominate startup, so
        // overlap them instead of stalling this thread on one after another
        // (wgpu pipeline creation is thread-safe; see compile_pipeline_jobs).
        let post_compile_started = Instant::now();
        let (
            ssao_temporal_pipeline,
            ssr_temporal_pipeline,
            ssr_visibility_resources,
            gamma_post_pipeline,
        ) = thread::scope(|scope| {
            let ssao_temporal = std::thread::Builder::new().name("pipeline-init-ssao-temporal".into()).spawn_scoped(scope, || {
                timed_init_step("SSAO temporal pipeline", || {
                    create_ssao_temporal_pipeline(
                        &device,
                        &ssao_temporal_pipeline_layout,
                        &ssao_temporal_shader,
                    )
                })
            }).expect("spawn named worker");
            let ssr_temporal = std::thread::Builder::new().name("pipeline-init-ssr-temporal".into()).spawn_scoped(scope, || {
                timed_init_step("SSR temporal pipeline", || {
                    create_ssr_temporal_pipeline(
                        &device,
                        &ssr_temporal_pipeline_layout,
                        &ssr_temporal_shader,
                    )
                })
            }).expect("spawn named worker");
            let ssr_visibility = std::thread::Builder::new().name("pipeline-init-ssr-visibility".into()).spawn_scoped(scope, || {
                timed_init_step("SSR visibility resources", || {
                    create_ssr_visibility_resources(&device, &targets, msaa_samples)
                })
            }).expect("spawn named worker");
            let gamma_post = std::thread::Builder::new().name("pipeline-init-gamma-post".into()).spawn_scoped(scope, || {
                timed_init_step("gamma post pipeline", || {
                    create_gamma_post_pipeline(
                        &device,
                        &gamma_post_pipeline_layout,
                        &gamma_post_shader,
                        config.format,
                    )
                })
            }).expect("spawn named worker");
            let joined = |name: &str| format!("{name} pipeline compile thread panicked");
            (
                ssao_temporal.join().expect(&joined("SSAO")),
                ssr_temporal.join().expect(&joined("SSR")),
                ssr_visibility.join().expect(&joined("SSR visibility")),
                gamma_post.join().expect(&joined("gamma post")),
            )
        });
        rverbose!(
            1,
            "[RENDER INIT] post/screen-space pipelines (4) compiled in parallel: {:.1} ms wall",
            post_compile_started.elapsed().as_secs_f64() * 1000.0
        );
        let (ssr_visibility_layout, ssr_visibility_pipeline, ssr_visibility_bind_group) =
            ssr_visibility_resources
                .map_or((None, None, None), |(layout, pipeline, bind_group)| {
                    (Some(layout), Some(pipeline), Some(bind_group))
                });
        let post_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("JKA post-process sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (color_lut_texture, color_lut_view) = create_color_lut_texture(
            &device,
            &queue,
            ColorLutPreset::Off,
            1.0,
            Default::default(),
            Default::default(),
            1.0,
            base,
            game,
        );
        let color_lut_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("JKA color LUT sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let gamma = 1.0;
        let (jk2_gamma_lut_texture, jk2_gamma_lut_view) =
            super::brightness_settings::create_jk2_gamma_lut(&device, &queue, gamma);
        let ponlai_grade_lut_view = super::environment::ponlai::display_gpu::frame_grade_lut(&device, &queue);
        // Finalized cloud path is lazy: the shared post pipeline is compiled once,
        // while the heavy 96^3 noise/cached-FBM texture is only generated and
        // uploaded if volumetric clouds are actually enabled.
        let cloud_noise_fallback = create_cloud_fallback_resources(&device, &queue);
        // Bloom/halation share a low-resolution highlight pyramid. The pyramid is
        // generated only while either effect is enabled; the maximum-FPS path
        // does not allocate the targets and records no bloom passes.
        let bloom_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA bloom downsample layout"),
            entries: &[texture_entry(0), texture_entry(1), sampler_entry(2), uniform_entry(3, wgpu::ShaderStages::FRAGMENT)],
        });
        init_mark!("post shaders/pipelines");
        let bloom_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA bloom downsample pipeline layout"),
                bind_group_layouts: &[Some(&bloom_layout)],
                immediate_size: 0,
            });
        // The two bloom pipelines compile on first use.
        let bloom_mode_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA bloom extraction mode"),
            contents: bytemuck::cast_slice(&[0u32; 4]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // Fast DOF follows Bevy's Gaussian mode structurally: one horizontal
        // separable pass here, with the vertical pass fused into post.wgsl.
        // Resources only exist while DOF is enabled.
        let dof_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA Gaussian DOF layout"),
            entries: &[
                texture_entry(0),
                sampler_entry(1),
                unfilterable_texture_entry(2),
                uniform_entry(3, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let dof_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA Gaussian DOF pipeline layout"),
            bind_group_layouts: &[Some(&dof_layout)],
            immediate_size: 0,
        });
        let dof_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA Gaussian DOF uniform"),
            contents: bytemuck::bytes_of(&DofUniform {
                focus_strength: [4096.0, 0.0, config.width as f32, config.height as f32],
                quality: [DofQuality::Adaptive.shader_value(), 0.0, 0.0, 0.0],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let post_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA post-process uniform"),
            contents: bytemuck::bytes_of(&PostUniform {
                color: PostColorSettings {
                    gamma,
                    tone_mapping: 0.0,
                    bloom: 0.0,
                    ssao: 0.0,
                },
                aa: PostAaSettings {
                    fxaa: 0.0,
                    viewport_width: config.width as f32,
                    viewport_height: config.height as f32,
                    taa: 0.0,
                },
                taa_params: [0.0; 4],
                scene: PostSceneSettings {
                    contact_shadows: 0.0,
                    volumetric_fog: 0.0,
                    ssr: 0.0,
                    history_valid: 0.0,
                },
                film: PostFilmSettings {
                    halation: 0.0,
                    chromatic_aberration: 0.0,
                    vignette: 0.0,
                    lut_strength: 0.0,
                },
                grain: PostGrainSettings {
                    strength: 0.0,
                    grain_size: 1.0,
                    time: 0.0,
                    exposure: 0.0,
                },
                exposure_controls: [0.0; 4],
                camera_fx: PostCameraFxSettings {
                    motion_blur_scale: 0.0,
                    depth_of_field: 0.0,
                    dof_focus_distance: 4096.0,
                    dof_quality: DofQuality::Adaptive.shader_value(),
                },
                legacy_fog: [0.0; 4],
                clouds: CloudRenderSettings {
                    values: [0.0, 0.0, 0.55, 0.55],
                },
                cloud_layer: CloudLayerSettings {
                    values: [2400.0, 1200.0, 120.0, 20.0_f32.to_radians()],
                },
                cloud_sun: CloudSunSettings {
                    direction_intensity: [
                        FALLBACK_SUN_DIRECTION[0],
                        FALLBACK_SUN_DIRECTION[1],
                        FALLBACK_SUN_DIRECTION[2],
                        FALLBACK_SUN_INTENSITY,
                    ],
                    color_density: [
                        FALLBACK_SUN_COLOR[0],
                        FALLBACK_SUN_COLOR[1],
                        FALLBACK_SUN_COLOR[2],
                        1.0,
                    ],
                },
                cloud_shadow: PostCloudShadowSettings {
                    values: [0.0, 0.75, 0.0, 0.0],
                },
                cloud_shaping: PostCloudShapingSettings {
                    values: [0.35, 0.25, 0.0, 0.5],
                },
                cloud_sky_ambient: PostCloudSkyAmbientSettings {
                    values: [0.45, 0.55, 0.75, 1.0],
                },
                cloud_temporal_tuning: PostCloudTemporalTuningSettings {
                    values: [0.85, 1.0, 1.0, 0.0],
                },
                cloud_variation: PostCloudVariationSettings {
                    values: [0.4, 0.333, 0.0, 0.0],
                },
                cloud_temporal: PostCloudTemporalSettings {
                    values: [0.0, 0.0, 0.88, 0.0],
                },
                cloud_wind: PostCloudWindSettings::zeroed(),
                rain: [
                    0.0,
                    RainIntensity::Rain.shader_value(),
                    RainIntensity::Rain.haze_strength(),
                    0.0,
                ],
                weather_occlusion: [0.0; 4],
                weather_look: [0.0; 4],
                legacy_weather: [0.0; 4],
                snow_haze: [0.0; 4],
                underwater: [NO_WATER_SURFACE, 1.0, 0.0, 0.0],
                cloud_foreground: [0.0; 4],
                cloud_blades: [[0.0; 4]; MAX_CLOUD_FOREGROUND_BLADES * 2],
                camera_pos_time: [0.0; 4],
                prev_camera_pos_time: [0.0; 4],
                view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                inv_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                cloud_inv_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                cloud_prev_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                prev_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                motion_prev_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                ponlai_grade: [[0.0; 4]; 14],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let auto_exposure_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("JKA auto-exposure layout"),
                entries: &[
                    unfilterable_texture_entry_stages(0, wgpu::ShaderStages::COMPUTE),
                    storage_buffer_entry(1, false, wgpu::ShaderStages::COMPUTE),
                    uniform_entry(2, wgpu::ShaderStages::COMPUTE),
                ],
            });
        init_mark!("bloom/dof");
        let auto_exposure_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA auto-exposure shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("../auto_exposure.wgsl").into()),
            },
        );
        let auto_exposure_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA auto-exposure pipeline layout"),
                bind_group_layouts: &[Some(&auto_exposure_layout)],
                immediate_size: 0,
            });
        let auto_exposure_pipeline =
            screen_slang::compute(&device, ComputeShader::AutoExposure, &wgpu::ComputePipelineDescriptor {
                label: Some("JKA auto-exposure compute pipeline"),
                layout: Some(&auto_exposure_pipeline_layout),
                module: &auto_exposure_shader,
                entry_point: Some("cs_main"),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::get().as_ref(),
            });
        let auto_exposure_state_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("JKA auto-exposure state"),
                contents: bytemuck::bytes_of(&AutoExposureState {
                    exposure_ev: 0.0,
                    average_luminance: 1.0,
                    target_ev: 0.0,
                    reserved: 0.0,
                }),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
            });
        let auto_exposure_settings_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("JKA auto-exposure settings"),
                contents: bytemuck::bytes_of(&AutoExposureUniform {
                    params: [0.0, 0.0, -2.0, 2.0],
                    adaptation: [0.18, 1.5, 3.0, 0.0],
                }),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let auto_exposure_bind_group = create_auto_exposure_bind_group(
            &device,
            &auto_exposure_layout,
            &targets.scene_view,
            &auto_exposure_state_buffer,
            &auto_exposure_settings_buffer,
        );

        let ssao_temporal_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA temporal SSAO uniform"),
            contents: bytemuck::bytes_of(&SsaoTemporalUniform {
                viewport_history: [config.width as f32, config.height as f32, 0.0, 0.0],
                camera_pos_time: [0.0; 4],
                previous_camera_pos: [0.0; 4],
                view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                inv_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                prev_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let ssao_temporal_bind_groups = create_ssao_temporal_bind_groups(
            &device,
            &ssao_temporal_layout,
            &targets.linear_depth_view,
            targets.ssao_history.as_ref(),
            &post_sampler,
            &ssao_temporal_buffer,
        );
        let ssr_temporal_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA temporal SSR uniform"),
            contents: bytemuck::bytes_of(&SsrTemporalUniform {
                viewport_history: [config.width as f32, config.height as f32, 0.0, 0.0],
                camera_pos_time: [0.0; 4],
                previous_camera_pos: [0.0; 4],
                view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                inv_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                prev_view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let ssr_temporal_bind_groups = create_ssr_temporal_bind_groups(
            &device,
            &ssr_temporal_layout,
            &targets.scene_view,
            &targets.linear_depth_view,
            targets.ssr_history.as_ref(),
            &post_sampler,
            &ssr_temporal_buffer,
            &shadow_resources.weather_height_view,
            &shadow_resources.weather_sampler,
            &shadow_resources.weather_surface_buffer,
            &targets.reflection_mask_view,
            targets.ssr_visibility_view.as_ref(),
        );

        let portal_depth = crate::renderer::portal_depth::PortalDepth::new(&device);
        let post_bind_groups = std::array::from_fn(|history_index| {
            std::array::from_fn(|ssao_index| {
                std::array::from_fn(|ssr_index| {
                    std::array::from_fn(|cloud_index| {
                        let ssao_view = targets
                            .ssao_history
                            .as_ref()
                            .map_or(&targets.scene_view, |history| &history.views[ssao_index]);
                        let (ssr_radiance_view, ssr_depth_view) =
                            targets.ssr_history.as_ref().map_or(
                                (&targets.scene_view, &targets.linear_depth_view),
                                |history| {
                                    (
                                        &history.radiance_views[ssr_index],
                                        &history.depth_views[ssr_index],
                                    )
                                },
                            );
                        create_post_bind_group(
                            &device,
                            &post_layout,
                            &targets.scene_view,
                            &targets.linear_depth_view,
                            &targets.history_views[history_index],
                            ssao_view,
                            ssr_radiance_view,
                            ssr_depth_view,
                            &post_sampler,
                            &post_buffer,
                            &weather.fog.resources.buffer,
                            targets.bloom.as_ref(),
                            targets.dof.as_ref(),
                            &color_lut_view,
                            &color_lut_sampler,
                            &jk2_gamma_lut_view,
                            &ponlai_grade_lut_view,
                            &cloud_noise_fallback.detail_view,
                            &cloud_noise_fallback.sampler,
                            &targets.cloud_transfer_views[cloud_index],
                            &white.view,
                            &targets.scene_view,
                            &targets.rain_haze_mask_view,
                            &cloud_noise_fallback.weather_view,
                            &targets.motion_vector_view,
                            &targets.ao_depth_view,
                            &targets.reflection_mask_view,
                            &auto_exposure_state_buffer,
                            targets.ssr_visibility_view.as_ref().unwrap_or(&white.view),
                            portal_depth.view(),
                        )
                    })
                })
            })
        });
        let gamma_post_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("JKA gamma-only post uniform"),
            // GammaPostUniform, then the per-frame GammaPonlaiGrade (off).
            contents: &[bytemuck::bytes_of(&GammaPostUniform {
                values: [gamma, 0.0, 0.0, 0.0],
                flags: [0.0; 4],
            }), bytemuck::bytes_of(&<super::uniforms::GammaPonlaiGrade as bytemuck::Zeroable>::zeroed())].concat(),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bloom_bind_groups = create_bloom_bind_groups(
            &device,
            &bloom_layout,
            &post_sampler,
            &targets.scene_view,
            targets.authored_glow.as_ref().map(|target| &target.view),
            targets.bloom.as_ref(),
            &bloom_mode_buffer,
        );
        let dof_bind_group = create_dof_bind_group(
            &device,
            &dof_layout,
            &targets.scene_view,
            &targets.linear_depth_view,
            &post_sampler,
            &dof_buffer,
            targets.dof.as_ref(),
        );

        // The in-scene cloud multiplier cannot sample the active scene attachment.
        // Bind unrelated, already-allocated history as the unused post scene input.
        // Use the same cloud noise, depth, policy and uniform resources as post.
        let legacy_fog_bind_group = create_post_bind_group(
            &device,
            &post_layout,
            &targets.history_views[0],
            &targets.linear_depth_view,
            &targets.history_views[0],
            &targets.history_views[0],
            &targets.history_views[0],
            &targets.linear_depth_view,
            &post_sampler,
            &post_buffer,
            &weather.fog.resources.buffer,
            targets.bloom.as_ref(),
            targets.dof.as_ref(),
            &color_lut_view,
            &color_lut_sampler,
            &jk2_gamma_lut_view,
            &ponlai_grade_lut_view,
            &cloud_noise_fallback.detail_view,
            &cloud_noise_fallback.sampler,
            &targets.cloud_transfer_views[0],
            &white.view,
            &shadow_resources.weather_height_view,
            &targets.rain_haze_mask_view,
            &cloud_noise_fallback.weather_view,
            &targets.motion_vector_view,
            &targets.ao_depth_view,
            &targets.reflection_mask_view,
            &auto_exposure_state_buffer,
            targets.ssr_visibility_view.as_ref().unwrap_or(&white.view),
            portal_depth.view(),
        );
        let gamma_post_bind_group = create_gamma_post_bind_group(
            &device,
            &gamma_post_layout,
            &targets.scene_view,
            &post_sampler,
            &gamma_post_buffer,
            &color_lut_view,
            &color_lut_sampler,
            &jk2_gamma_lut_view,
            &ponlai_grade_lut_view,
        );
        let gpu_profiler = GpuProfiler::new(
            &device,
            &queue,
            timestamp_supported,
            timestamp_inside_encoders,
            timestamp_inside_passes,
        );

        init_mark!("auto-exposure..pre-depth");
        let depth_prepass_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA AO depth prepass shader"),
                source: wgpu::ShaderSource::Wgsl(crate::material_flags::depth_shader().into()),
            },
        );
        let depth_prepass_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA AO depth prepass pipeline layout"),
            bind_group_layouts: &[
                Some(&camera_layout),
                Some(&surface_layout),
                Some(&planar_reflection_layout),
            ],
            immediate_size: 0,
        });
        let depth_prepass_mask_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA alpha-tested depth prepass pipeline layout"),
                bind_group_layouts: &[
                    Some(&camera_layout),
                    Some(&surface_layout),
                    Some(&planar_reflection_layout),
                ],
                immediate_size: 0,
            });
        let depth_prepass_pipeline =
            create_depth_prepass_pipeline(&device, &depth_prepass_layout, &depth_prepass_shader, false);
        let depth_prepass_mask_pipeline = create_depth_prepass_mask_pipeline(
            &device,
            &depth_prepass_mask_layout,
            &depth_prepass_shader,
            false,
        );
        let rain_depth_prepass_pipeline = create_rain_depth_prepass_pipeline(
            &device,
            &depth_prepass_layout,
            &depth_prepass_shader,
            false,
        );
        let rain_depth_prepass_mask_pipeline = create_rain_depth_prepass_pipeline(
            &device,
            &depth_prepass_mask_layout,
            &depth_prepass_shader,
            true,
        );

        let hiz_prepass_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("JKA Hi-Z early depth pipeline layout"),
            bind_group_layouts: &[Some(&camera_layout), Some(&surface_layout)],
            immediate_size: 0,
        });
        let hiz_prepass_pipeline =
            create_hiz_prepass_pipeline(&device, &hiz_prepass_layout, &depth_prepass_shader, false);
        let hiz_prepass_mask_pipeline =
            create_hiz_prepass_pipeline(&device, &hiz_prepass_layout, &depth_prepass_shader, true);

        let hiz_build_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA Hi-Z build layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::R32Float,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });
        let hiz_build_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA Hi-Z build shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("../hiz_build.wgsl").into()),
            },
        );
        let hiz_build_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA Hi-Z build pipeline layout"),
                bind_group_layouts: &[Some(&hiz_build_layout)],
                immediate_size: 0,
            });
        let hiz_build_pipeline = screen_slang::compute(&device, ComputeShader::HizBuild, &wgpu::ComputePipelineDescriptor {
            label: Some("JKA Hi-Z build pipeline"),
            layout: Some(&hiz_build_pipeline_layout),
            module: &hiz_build_shader,
            entry_point: Some("cs_main"),
            compilation_options: Default::default(),
            cache: crate::pipeline_cache::get().as_ref(),
        });
        let hiz_build_bind_group =
            create_hiz_build_bind_group(&device, &hiz_build_layout, &targets);

        let hiz_reduce_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA Hi-Z reduce layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::R32Float,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });
        let hiz_reduce_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA Hi-Z reduce shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("../hiz_reduce.wgsl").into()),
            },
        );
        let hiz_reduce_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA Hi-Z reduce pipeline layout"),
                bind_group_layouts: &[Some(&hiz_reduce_layout)],
                immediate_size: 0,
            });
        let hiz_reduce_pipeline =
            screen_slang::compute(&device, ComputeShader::HizReduce, &wgpu::ComputePipelineDescriptor {
                label: Some("JKA Hi-Z reduce pipeline"),
                layout: Some(&hiz_reduce_pipeline_layout),
                module: &hiz_reduce_shader,
                entry_point: Some("cs_main"),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::get().as_ref(),
            });
        let hiz_reduce_bind_groups =
            create_hiz_reduce_bind_groups(&device, &hiz_reduce_layout, &targets);

        let gpu_cull_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA GPU cull layout"),
            entries: &[
                storage_buffer_entry(0, true, wgpu::ShaderStages::COMPUTE),
                storage_buffer_entry(1, false, wgpu::ShaderStages::COMPUTE),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                uniform_entry(3, wgpu::ShaderStages::COMPUTE),
                storage_buffer_entry(4, true, wgpu::ShaderStages::COMPUTE),
                storage_buffer_entry(5, false, wgpu::ShaderStages::COMPUTE),
                storage_buffer_entry(6, false, wgpu::ShaderStages::COMPUTE),
                storage_buffer_entry(7, false, wgpu::ShaderStages::COMPUTE),
                storage_buffer_entry(8, false, wgpu::ShaderStages::COMPUTE),
                storage_buffer_entry(9, false, wgpu::ShaderStages::COMPUTE),
            ],
        });
        init_mark!("depth prepass/hiz");
        let gpu_cull_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA GPU cull shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("../gpu_cull.wgsl").into()),
            },
        );
        let gpu_cull_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA GPU cull pipeline layout"),
                bind_group_layouts: &[Some(&camera_layout), Some(&gpu_cull_layout)],
                immediate_size: 0,
            });
        let gpu_cull_pipeline = screen_slang::compute(&device, ComputeShader::GpuCull, &wgpu::ComputePipelineDescriptor {
            label: Some("JKA GPU cull pipeline"),
            layout: Some(&gpu_cull_pipeline_layout),
            module: &gpu_cull_shader,
            entry_point: Some("cs_main"),
            compilation_options: Default::default(),
            cache: crate::pipeline_cache::get().as_ref(),
        });
        let gpu_cull_early_pipeline =
            screen_slang::compute(&device, ComputeShader::GpuCull, &wgpu::ComputePipelineDescriptor {
                label: Some("JKA Hi-Z early draw-list pipeline"),
                layout: Some(&gpu_cull_pipeline_layout),
                module: &gpu_cull_shader,
                entry_point: Some("cs_early"),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::get().as_ref(),
            });
        let gpu_cull_settings_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("JKA GPU cull settings"),
                contents: bytemuck::bytes_of(&GpuCullSettings {
                    viewport_mips_flags: [
                        targets.hiz_width,
                        targets.hiz_height,
                        targets.hiz_mip_count,
                        0,
                    ],
                    active_compaction: [0, 0, u32::from(gpu_compaction_supported), 0],
                }),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });

        let cull_debug_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("JKA cull debug layout"),
            entries: &[storage_buffer_entry(0, true, wgpu::ShaderStages::VERTEX)],
        });
        init_mark!("gpu cull");
        let cull_debug_shader = create_shader_module_timed(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some("JKA cull debug shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("../cull_debug.wgsl").into()),
            },
        );
        let cull_debug_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("JKA cull debug pipeline layout"),
                bind_group_layouts: &[Some(&camera_layout), Some(&cull_debug_layout)],
                immediate_size: 0,
            });
        // Diagnostic-only: compiled by ensure_lazy_scene_pipelines on first use.
        let cull_debug_pipeline = None;
        let cull_diagnostics_readback = CullDiagnosticsReadback::new(&device);
        let ocean_visibility = OceanVisibility::new(&device);

        // Weather owns persistent precipitation GPU state. The haze binding is
        // attached here because it depends on post-process targets created later
        // than the core weather pipelines.
        weather.rain.rebuild_haze_bind_group(
            &device,
            &post_buffer,
            &targets.linear_depth_view,
            &targets.rain_haze_mask_view,
        );
        let (screenshot_worker_tx, screenshot_job_rx) = mpsc::channel::<ScreenshotEncodeJob>();
        let (screenshot_result_tx, screenshot_worker_rx) =
            mpsc::channel::<Result<ScreenshotOutput, String>>();
        thread::Builder::new()
            .name("screenshot-encode".into())
            .spawn(move || {
                while let Ok(job) = screenshot_job_rx.recv() {
                    let result = encode_screenshot_job(job);
                    if screenshot_result_tx.send(result).is_err() {
                        break;
                    }
                }
            })
            .map_err(|error| format!("could not start screenshot worker: {error}"))?;

        init_marks.push((
            "remaining pipelines/targets",
            init_phase.elapsed().as_secs_f64() * 1000.0,
        ));
        let phases = || init_marks
            .iter()
            .map(|(name, ms)| format!("{name} {ms:.1}"))
            .collect::<Vec<_>>()
            .join(" | ");
        // A slow start explains itself in latest.log without r_verbose.
        if init_marks.iter().map(|(_, ms)| ms).sum::<f64>() > 3000.0 {
            eprintln!("[RENDER INIT SLOW] phases (ms): {}", phases());
        } else {
            rverbose!(1, "[RENDER INIT] phases: {}", phases());
        }
        let capsule_shadows = super::lighting::capsule_shadows::CapsuleShadows::new(base);
        let mut renderer = Self {
            model_frame_log: crate::model_frame_log::ModelFrameLog::new(
                jka_assets::pk3::game_write_directory(base, game).join("hitch"),
            ),
            base: base.to_path_buf(),
            adapter,
            window,
            surface,
            offscreen_output: None,
            studio_scenes: HashMap::new(),
            studio_last_scene: None,
            studio_last_depth: false,
            studio_entity_mask: None,
            studio_revision: 0,
            scene_time: None,
            photo_capture_active: false,
            view_projection_gpu: None,
            weather_server_time_ms: None,
            vanilla_water_tint_time_ms: None,
            river_wake_debug_subject: None,
            studio_settings_signature: String::new(),
            scene_depth_capture: false,
            device,
            queue,
            image_cache,
            pipeline_jobs,
            world_pipeline_catalog: WorldPipelineReuseCatalog::default(),
            scene_pipeline_compat: (config.format, msaa_samples),
            hdr_output,
            config,
            surface_config_generation: 1,
            surface_config_reason: "initial",
            surface_configured_at,
            ray_tracing_supported,
            ray_traced_shadows: None,
            size,
            present_modes: caps.present_modes,
            scene_rebuild_pending: false,
            supported_msaa: surface_supported_msaa,
            hdr_supported_msaa,
            vsync: VsyncMode::Off,
            msaa_samples,
            targets,
            camera_buffer,
            camera_layout,
            camera_bind_group,
            fast_camera_layout,
            fast_camera_bind_group,
            companion_scene_targets: HashMap::new(),
            companion_scene_generation: 0,
            companion_scene_next_sequence: 1,
            companion_scene_ready: Vec::new(),
            planar_camera_buffers,
            planar_camera_bind_groups,
            sky_portal_camera_buffer,
            sky_portal_camera_bind_group,
            surface_layout,
            fast_surface_layout,
            surface_deformation,
            planar_reflection_layout,
            planar_reflection,
            weather,
            weather_assets,
            grass_renderer,
            surface_sprite_effect_renderer,
            world_flares: Default::default(),
            world_flares_sky: Default::default(),
            world_flares_planar: std::array::from_fn(|_| Default::default()),
            world_flares_mode: 0,
            ocean_layout,
            ocean_interaction,
            ocean_optics_layout: cloud_shadow_layout,
            ocean_optics,
            glass_world: None,
            ocean_inert_bind_group,
            ocean_spray_albedo,
            lake_normal,
            source_water_normal: None,
            detail_texture,
            detail_texture_auto,
            detail_texture_game: game.map(Path::to_path_buf),
            detail_auto_textures,
            ocean: None,
            authored_oceans: Vec::new(),
            ocean_spray_pipeline: None,
            live_rivers: Vec::new(),
            river_promotion_claims: Vec::new(),
            river_promotion_active: 0,
            ninja_blood: Default::default(),
            ninja_fire: Default::default(),
            ninja_fog: Default::default(),
            ninja_snow_volume: Default::default(),
            ninja_snow_berms: Default::default(),
            ninja_lava: Default::default(),
            ninja_slime: crate::renderer::ninja_lava::NinjaLavaState::slime(),
            ninja_lava_steam: Default::default(),
            ninja_lava_embers: Default::default(),
            river_drains: Vec::new(),
            vanilla_wake_gpu,
            vanilla_wake_mode: 0,
            vanilla_wake_contacts: Arc::new(Vec::new()),
            river_actors: Arc::new(Vec::new()),
            river_ninja_history: None,
            river_ninja_entities: None,
            river_ninja_textures: None,
            river_ninja_caustics: None,
            ocean_ninja_underwater: None,
            river_interaction: (false, 1.0),
            river_surface: None,
            authored_ocean_definitions: Vec::new(),
            water_boxes: Vec::new(),
            camera_water_surface: NO_WATER_SURFACE,
            dive_lamp_view: None,
            free_spectator: false,
            camera_water: Default::default(),
            eye_wave_slot: None,
            eye_wave_offset: 0.0,
            eye_wave_correction: None,
            eye_wave_log: Default::default(),
            ocean_enabled: false,
            marine_fish: Default::default(),
            ocean_sky_extend: true,
            ocean_sky_infinite: true,
            ocean_extension_mask: 0,
            coastal_enabled: false,
            coastal_pool: 0,
            coastal_atlas: None,
            upstream_shore_source: None,
            ocean_visibility,
            ocean_hidden_time: 0.0,
            ocean_settings: crate::ocean::OceanSettings::default(),
            sailing_sea: None,
            promoted_ocean_overrides: Vec::new(),
            ocean_vortices: Vec::new(),
            world_pipeline_layout,
            world_pipeline_layout_lean,
            fast_world_pipeline_layout,
            world_shader,
            world_shader_lean,
            fast_world_shader,
            wireframe_supported,
            wireframe_mask: 0,
            patch_curve_error: 250.0,
            bsp_model_lod_scale: 5.0,
            bsp_model_lod_bias: 0,
            bsp_model_lod_debug: false,
            bsp_model_lod_enabled: false,
            patch_no_curves: false,
            patch_speeds: 0,
            shader_complexity_enabled: false,
            shader_complexity_target: None,
            pvs_mode: PvsMode::Auto,
            face_plane_cull: false,
            wireframe_pipeline_layout,
            wireframe_shader,
            wireframe_pipeline,
            world_wireframe_pipelines: BTreeMap::new(),
            surface_inspector_shader,
            surface_inspector_pipeline,
            debug_volumes: DebugVolumeRenderer::default(),
            debug_volume_shader,
            inspector_vertex_range: None,
            inspector_entity_num: None,
            blob_mark_buffer: jka_assets::bsp::MarkBuffer::default(),
            ui_pipeline,
            ui_encoded_pipeline: None,
            ui_encoded_format: None,
            ui_shader,
            ui_pipeline_layout,
            screen_fx_shader,
            screen_fx_texture_layout,
            screen_fx_pipeline_layout,
            screen_fx_sampler,
            screen_fx_repeat_sampler,
            screen_fx_white_bind_group,
            screen_fx_pipelines: HashMap::new(),
            screen_fx_encoded_pipelines: HashMap::new(),
            screen_fx_textures: HashMap::new(),
            screen_fx_vertex_buffer,
            screen_fx_vertex_count: 0,
            screen_fx_source: Vec::new(),
            vanilla_water_tint: None,
            screen_fx_batches: Vec::new(),
            enemy_icon_resolver: None,
            enemy_icon_key: None,
            enemy_icon_materials: Vec::new(),
            enemy_icon_edges: None,
            ui_icon_shader_resolver: None,
            ui_icon_shader_materials: HashMap::new(),
            ui_icon_shader_buffer,
            ui_icon_shader_vertices: Vec::new(),
            ui_icon_shader_batches: Vec::new(),
            hud_shader_sources: Vec::new(),
            hud_shader_gpu: None,
            ui_texture_layout,
            ui_bind_group,
            ui_encoded_bind_group,
            _ui_font: ui_font,
            _ui_jura_font: ui_jura_font,
            _ui_chat_emojis: ui_chat_emojis,
            ui_chat_emoji_job: None,
            ui_chat_emoji_scope: None,
            ui_chat_emoji_loaded: false,
            ui_jura_metrics: ui_jura_metrics.map(std::sync::Arc::new),
            ui_unicode_worker,
            _ui_small_font: ui_small_font,
            _ui_clean_font: ui_clean_font,
            ui_clean_font_metrics: ui_clean_font_metrics.map(std::sync::Arc::new),
            _ui_avatars: ui_avatars,
            _ui_remap_thumbs: ui_remap_thumbs,
            ui_remap_thumbs_live: false,
            ui_avatar_atlas: None,
            ui_avatar_job: None,
            ui_avatar_loaded_keys: Vec::new(),
            ui_avatar_scope: None,
            ui_avatar_cache: Arc::new(std::sync::Mutex::new(Default::default())),
            studio_race_font: None,
            _ui_splash: ui_splash,
            _ui_keys: ui_keys,
            ui_keys_loaded: false,
            _ui_icons: ui_icons,
            ui_icons_loaded: false,
            ui_icon_scope: None,
            ui_icon_job: None,
            _ui_team_icons: ui_team_icons,
            ui_team_icon_key: Vec::new(),
            _ui_ext_images: ui_ext_images,
            ui_ext_image_key: Vec::new(),
            ui_ext_requested_images: Vec::new(),
            ui_ext_requested_hud_style: 0,
            ui_ext_image_loader: None,
            ui_binding_is_unknown_map: false,
            _ui_unknown_map: ui_unknown_map,
            ui_unknown_map_size,
            ui_splash_size,
            ui_loading_image_key: None,
            ui_pending_levelshot: None,
            ui_small_font_metrics,
            _ui_font_sampler: ui_font_sampler,
            frame_time_graph: FrameTimeGraph::default(),
            tile_cost_overlay: None,
            ui_vertex_buffer,
            ui_vertex_count: 0,
            ui_retained_vertices: Vec::new(),
            ui_dynamic_vertex_buffer,
            ui_dynamic_vertex_count: 0,
            ui_dynamic_stable_vertex_count: 0,
            ui_dynamic_vertices: Vec::with_capacity(2048),
            ui_transient_vertex_buffer,
            ui_transient_vertex_count: 0,
            ui_transient_stable_vertex_count: 0,
            ui_transient_vertices: Vec::with_capacity(4096),
            player_names: None,
            ui_trace: env_flag("JKA_UI_TRACE"),
            ui_state: UiSnapshot::default(),
            stream_output: super::stream_output::StreamOutput::default(),
            egui_renderer,
            egui_paint_jobs: Vec::new(),
            egui_pixels_per_point: 1.0,
            egui_active: false,
            egui_present_token: None,
            egui_pending_free: Vec::new(),
            asset_preview_mode: false,
            asset_preview_viewport: None,
            studio_world_viewport: None,
            studio_resize_source_size: None,
            studio_transition_gpu: None,
            studio_export_size: None,
            studio_export_target: None,
            studio_export_preview_at: None,
            studio_export_shown: None,
            studio_capture_queue: std::collections::VecDeque::new(),
            studio_capture_bake_wait: None,
            studio_readback_slots: Vec::new(),
            studio_readbacks: std::collections::VecDeque::new(),
            studio_capture_results: std::collections::VecDeque::new(),
            studio_unpacker: None,
            studio_unpacking: Vec::new(),
            studio_readback_generation: 0,
            studio_lens: None,
            studio_lens_gpu: None,
            asset_preview_background: None,
            preview_present: None,
            menu_backdrop: None,
            neon_menu: Default::default(),
            world: None,
            collision_world_pipeline: None,
            collision_world_job: None,
            studio_active_world: None,
            studio_cached_worlds: Vec::new(),
            world_videos: Vec::new(),
            dynamic_model_renderer,
            world_encoded_blend: None,
            encoder_finish_threads: 0,
            igpu_ab_mode: 0,
            encoder_finisher: None,
            spectator_highlight,
            white,
            missing,
            flat_normal,
            repeat_sampler,
            clamp_sampler,
            pbr_repeat_sampler,
            pbr_clamp_sampler,
            lightmap_sampler,
            sky_sampler,
            texture_filter,
            picmip: 0,
            texture_compression: 0,
            detail_textures_enabled: false,
            map_has_snow_surfaces: false,
            map_has_water: false,
            model_wet_latched: false,
            jump_shade: JumpShadeState::Off,
            detail_texture_fade: false,
            detail_texture_fade_distance: 512.0,
            gamma,
            overbright_bits: 0,
            jk2_legacy_color: false,
            baked_brightness: crate::renderer::brightness::BakedBrightness::default(),
            gamma_method: crate::gamma::GammaMethod::Shader,
            hardware_gamma_active: false,
            ui_gamma_native: None,
            ui_gamma_egui: None,
            hdr_enabled: false,
            tone_mapping_enabled: false,
            tone_mapping_strength: 0.0,
            auto_exposure_enabled: false,
            auto_exposure_strength: 0.0,
            glow_mode: GlowMode::Off,
            halation_enabled: false,
            ssao_enabled: false,
            ao_fields_enabled: false,
            ao_fields: super::ao_fields::AoFields::new(base),
            capsule_shadow_mode: 0,
            character_shadow_cameras: None,
            character_shadow_map_size: 256,
            character_shadow_softness: 1.0,
            character_shadow_max_tiles: 64,
            character_shadow_blur_quality: 0,
            capsule_shadow_max_lights: 2,
            capsule_shadow_direct_strength: 1.25,
            capsule_shadows,
            static_bsp_ao_enabled: false,
            static_bsp_ao_texel: 4,
            static_bsp_ao_samples: 32,
            static_bsp_ao_strength: 100,
            static_bsp_ao_range: 100,
            static_bsp_ao_current_cell: false,
            static_ao_pending: None,
            static_ao_deferred_force_rebuild: false,
            static_ao_restart: false,
            fxaa_enabled: false,
            smaa_enabled: false,
            taa_enabled: false,
            dlss_requested: false,
            dlss_failed: false,
            dlss_mode: Default::default(),
            dlss_model: Default::default(),
            dlss: Default::default(),
            rt_taa_mode: 1,
            contact_shadows_enabled: false,
            scene_post_effects: None,
            relighting_mode: 0,
            sun_override: false,
            sky_sun_custom: false,
            sun_yaw: 314.25595,
            sun_pitch: 57.04725,
            sun_intensity: 250.0,
            sun_shadow_strength: 0.6,
            sun_lighting: false,
            sun_light_scale: 1.0,
            sun_color: [1.0, 1.0, 1.0],
            sun_visibility: SunVisibilityMode::SkyPortals,
            entity_sun_lighting: false,
            baked_sun_removal: 0.0,
            baked_sun_removal_auto: false,
            baked_sun_removal_contour: false,
            baked_sun_cache: true,
            baked_sun_angular_diameter: -1.0,
            baked_moon_angular_diameter: -1.0,
            baked_sun_aa: 3,
            baked_local_method: 3,
            baked_sky_method: 1,
            lightmap_signal: 0,
            sun_receiver_normals: 1,
            sun_terminator: false,
            sky_world_bake_ab: 1,
            sky_world_light_isolation: true,
            sky_world_gain_mode: 2,
            sky_world_lighting_strength: 1.0,
            relight_sun_color_mode: 0,
            relight_sky_color_mode: 0,
            relight_sky_color: [1.0; 3],
            sun_bake_deferred: false,
            relight_slider_held: false,
            sky_time_playing: false,
            baked_sun_debug_mode: 0,
            baked_sun_shadow_map: true,
            baked_sun_edge_softness: 2.5,
            baked_sun_direct_limit: 0.48,
            baked_indirect_scale: 1.0,
            relight_ambient_auto: true,
            relight_ambient: 0.025,
            baked_indirect_saturation: 1.0,
            baked_indirect_power: 1.0,
            baked_indirect_highlight_preserve: 1.0,
            sky_fractal_override: false,
            sky_backend: 0,
            ponlai_hour: 15.0,
            ponlai_cache_root: jka_assets::pk3::dinurdojk_cache_directory(base).join("sky").join("ponlai"),
            ponlai_selection: Default::default(),
            blue_sky_diag: 0,
        blue_water_environment: crate::blue_water_environment::Settings::default(),
            cloud_portal_depth: 0,
            portal_depth,
            blue_water_sky: None,
            ponlai_cached_sky: None,
            ponlai_host: None,
            ponlai_relight: Default::default(),
            relight_sky: Default::default(),
            ponlai_bloom: Default::default(),
            ponlai_shadow_pipelines: None,
            ponlai_shadow_pending: None,
            // Match the startup targets until the video settings are applied.
            clouds_enabled: false,
            ponlai_clouds_enabled: false,
            cloud_type: CloudType::Storm,
            cloud_quality: 1.0,
            cloud_coverage: 0.3,
            cloud_height: 4600.0,
            cloud_thickness: 1200.0,
            weather_wind: crate::ocean::AtmosphericWind {
                speed: 167.0,
                direction: 220.0,
                gust: 0.2,
                shift: 0.0,
            },
            cloud_shadows_enabled: true,
            cloud_render_resolution: CloudRenderResolution::Full,
            cloud_temporal_enabled: true,
            cloud_temporal_depth_fix: true,
            cloud_shear: 0.2,
            cloud_base_variation: 1.0,
            cloud_shape_evolution: false,
            cloud_terrain_interaction: false,
            cloud_empty_skip: false,
            cloud_aerial: 0.0,
            cloud_sky_ambient_enabled: false,
            cloud_history_blend: 0.85,
            cloud_motion_reject: 1.0,
            cloud_history_depth_reject: false,
            cloud_thickness_variation: 0.75,
            cloud_size: 0.333,
            cloud_sky_average: [0.45, 0.55, 0.75],
            grass_enabled: true,
            grass_precompute_enabled: true,
            grass_mid_lod_enabled: true,
            grass_front_to_back_enabled: true,
            contact_shadow_debug: 0,
            ssr_debug: 0,
            cloud_history_valid: false,
            cloud_history_key: None,
            cloud_history_read_index: 0,
            cloud_temporal_frame_index: 0,
            reflection_quality: ReflectionQuality::Off,
            reflection_debug_enabled: false,
            ssr_enabled: false,
            chromatic_aberration_strength: 0.0,
            vignette_enabled: false,
            film_grain_strength: 0.0,
            motion_blur_strength: 0.0,
            depth_of_field_strength: 0.0,
            dof_mode: DofMode::default(),
            crt_scope: ui::CrtScope::Off,
            crt_style: ui::CrtStyle::LottesFast,
            crt_quality: ui::CrtQuality::Fast,
            crt_reference: ui::CrtReferenceResolution::P480,
            crt_mask: ui::CrtMask::GrilleLite,
            crt_scanline: 0.5,
            crt_sharpness: 2.5,
            crt_mask_intensity: 0.5,
            crt_curvature: 0.02,
            crt_corner: 3.0,
            crt_resources: None,
            dof_quality: DofQuality::Adaptive,
            dof_focus_distance: 4096.0,
            dof_focus_valid: false,
            dof_plan_underwater: false,
            plan_has_rivers: false,
            motion_blur_runtime_scale: 0.0,
            previous_frame_time: 0.0,
            color_lut_preset: ColorLutPreset::Off,
            color_lut_strength: 1.0,
            color_grade: Default::default(),
            split_toning: Default::default(),
            color_lut_effective_strength: 0.0,
            _color_lut_texture: color_lut_texture,
            color_lut_view,
            color_lut_sampler,
            _jk2_gamma_lut_texture: jk2_gamma_lut_texture,
            jk2_gamma_lut_view,
            ponlai_grade_lut_view,
            jk2_gamma_lut_key: (gamma.to_bits(), 0),
            jk2_gamma_baked: false,
            cloud_noise_fallback,
            frame_plan: FramePlan::default(),
            foliage_wind_enabled: true,
            indirect_supported,
            gpu_compaction_supported,
            world_compact_min_draws: 1,
            compact_group_scratch: Vec::new(),
            face_plane_cull_scratch: Vec::new(),
            cpu_compact_indirect_scratch: Vec::new(),
            shitter_gray_draw_scratch: Vec::new(),
            shitter_inline_draw_scratch: Default::default(),
            cpu_compact_count_scratch: Vec::new(),
            cpu_compact_uploaded: None,
            reflection_compact_scratch: Vec::new(),
            reflection_compact_groups: Vec::new(),
            inline_visible_scratch: Vec::new(),
            post_ocean_transparent_scratch: Vec::new(),
            pre_optics_overlay_scratch: Vec::new(),
            inline_pose_scratch: Vec::new(),
            inline_cull_bounds_stale: false,
            inline_draw_scratch: InlineDrawScratch::default(),
            deferred_world_bundles: DeferredWorldBundles::default(),
            gpu_driven_enabled: false,
            draw_inline_models: true,
            inline_transform_mode: crate::ui::InlineTransformMode::Cpu,
            inline_transform_workers: None,
            inline_vertex_scratch: Vec::new(),
            draw_bsp_model_surfaces: true,
            world_stage_probe: 0,
            competitive_ab: 0,
            configured_gpu_driven: false,
            configured_hiz_occlusion: false,
            configured_fast_sky: 0,
            fast_sky: 0,
            sky_perf_probe: 0,
            hiz_occlusion_enabled: false,
            dynamic_lights_mode: DynamicLightsMode::Off,
            dynamic_light_debug: false,
            fragment_shader_mode: 5,
            shader_input_mode: 5,
            world_sort_mode: 0,
            ui_transient_tail_uploaded: None,
            sky_box_pipelines: None,
            sky_box_prewarm: None,
            planar_sky_box_pipelines: None,
            sky_cloud_pipelines: HashMap::new(),
            sky_cloud_world: None,
            color_clear_mode: 1,
            early_submit_enabled: false,
            present_copy_enabled: false,
            acquire_probe_started: None,
            acquire_probe_seconds: 0,
            acquire_probe_frames: 0,
            acquire_probe_acquire_ms: 0.0,
            acquire_probe_submit_ms: 0.0,
            surface_linear_present,
            surface_unorm_alias_supported,
            early_present_target: None,
            tinted_glass_enabled: false,
            tinted_glass_debug: 0,
            rt_samples: 2,
            dynamic_light_falloff: 0,
            rt_trace_rate: 2,
            clustered_lighting_enabled: false,
            map_light_simulation_enabled: false,
            debug_world_vertex_alpha_one: false,
            classic_fullbright: false,
            classic_vertex_light: false,
            classic_lightmap_only: false,
            transient_lights: Vec::new(),
            cloud_foreground: Vec::new(),
            dynamic_light_brightness: 1.0,
            added_map_light_sources_mask: 0,
            added_map_light_strengths: [0; 4],
            glow_light_estimate: 0,
            baked_local_sources: crate::renderer::lighting::lightmap_local::DEFAULT_SOURCES,
            baked_local_shadows: false,
            lamp_shadow_debug_pending: false,
            lamp_shadow_debug_post_encode_pending: false,
            irradiance_volume_enabled: false,
            local_light_shadows_enabled: false,
            settings_batch_open: false,
            variant_activation_pending: false,
            world_variant_pending: None,
            pbr_enabled: true,
            material_map_debug: 0,
            pbr_cubemaps: true,
            pom_enabled: true,
            hmm_fade: [256.0, 192.0],
            deluxe_mapping_enabled: true,
            deluxe_specular: 1.0,
            bc_compression_supported,
            cascaded_shadows_enabled: false,
            cascaded_shadow_mode: DynamicShadowsMode::Off,
            requested_cascaded_shadow_mode: DynamicShadowsMode::Off,
            cached_sun_preview_hold: false,
            entity_shadow,
            cull_debug_mode: CullDebugMode::Off,
            planar_reflection_mode: PlanarReflectionMode::Off,
            planar_reflection_debug_mode: PlanarReflectionDebugMode::Off,
            last_planar_debug_selection: None,
            planar_slot_history: [None; PLANAR_REFLECTION_SLOTS],
            planar_debug_pipeline,
            history_valid: false,
            camera_history_valid: false,
            previous_view_proj: Mat4::IDENTITY,
            previous_unjittered_view_proj: Mat4::IDENTITY,
            previous_cloud_view_proj: Mat4::IDENTITY,
            previous_camera_position: Vec3::ZERO,
            taa_frame_index: 0,
            ssao_history_valid: false,
            ssao_history_read_index: 0,
            ssr_history_valid: false,
            ssr_history_read_index: 0,
            ssr_frame_index: 0,
            depth_prepass_pipeline,
            depth_prepass_mask_pipeline,
            realtime_sky_normals: None,
            rc_preview: None,
            rc_cached_preview: None,
            world_gi_status: None,
            world_gi_background_in_flight: std::collections::VecDeque::new(),
            world_gi_bake_budget: 131_072,
            world_gi_timing: Default::default(),
            world_gi_receiver_controls: [1.0f32.to_bits(), 0],
            rain_depth_prepass_pipeline,
            rain_depth_prepass_mask_pipeline,
            hiz_prepass_pipeline,
            hiz_prepass_mask_pipeline,
            hiz_build_layout,
            hiz_build_pipeline,
            hiz_build_bind_group,
            hiz_reduce_layout,
            hiz_reduce_pipeline,
            hiz_reduce_bind_groups,
            gpu_cull_layout,
            gpu_cull_pipeline,
            gpu_cull_early_pipeline,
            gpu_cull_settings_buffer,
            cull_debug_layout,
            cull_debug_pipeline_layout,
            cull_debug_shader,
            cull_debug_pipeline,
            cluster_compute_layout,
            cluster_compute_pipeline,
            lighting_layout,
            lighting_layout_lean,
            shadow_receiver_layout,
            shadow_caster_layout,
            lighting_settings_buffer,
            pbr_settings_buffer,
            shadow_resources,
            auto_exposure_layout,
            auto_exposure_pipeline,
            auto_exposure_state_buffer,
            auto_exposure_settings_buffer,
            auto_exposure_bind_group,
            post_layout,
            post_shader,
            post_pipeline_layout,
            post_pipeline: None,
            thermal_post_pipeline: None,
            thermal_depth_pipeline: None,
            thermal_depth_mask_pipeline: None,
            nir_depth_pipeline: None,
            nir_depth_mask_pipeline: None,
            nir_post_pipeline: None,
            nir_taa_pipeline: None,
            thermal_taa_pipeline: None,
            post_specialize: true,
            post_specialized: HashMap::new(),
            legacy_global_fog_pipeline: None,
            legacy_fog_bind_group,
            rain_post_pipeline: None,
            taa_post_pipeline,
            thermal_vision: 0,
            rt_taa_resources: None,
            post_sampler,
            post_buffer,
            post_bind_groups,
            history_read_index: 0,
            ssao_temporal_layout,
            ssao_temporal_pipeline,
            ssao_temporal_buffer,
            ssao_temporal_bind_groups,
            ssr_temporal_layout,
            ssr_temporal_pipeline,
            ssr_temporal_buffer,
            ssr_temporal_bind_groups,
            _ssr_visibility_layout: ssr_visibility_layout,
            ssr_visibility_pipeline,
            ssr_visibility_bind_group,
            bloom_layout,
            bloom_pipeline_layout,
            bloom_extract_pipeline: None,
            bloom_downsample_pipeline: None,
            bloom_mode_buffer,
            bloom_bind_groups,
            dof_layout,
            dof_pipeline_layout,
            dof_pipeline: None,
            dof_buffer,
            dof_bind_group,
            gamma_post_layout,
            gamma_post_pipeline,
            gamma_post_buffer,
            gamma_post_bind_group,
            smaa_target: None,
            gpu_profiler,
            cull_diagnostics_readback,
            surface_diag_pending: env_flag("JKA_SURFACE_DIAG"),
            frame_diag_pending: env_flag("JKA_SURFACE_DIAG"),
            screenshot_supported,
            screenshot_requested: None,
            screenshot_result: None,
            screenshot_readback_buffer: None,
            video_depth_readback_buffer: None,
            screenshot_worker_tx,
            screenshot_worker_rx,
            started: Instant::now(),
        };
        if offscreen { renderer.offscreen_output = Some(renderer.make_offscreen_output()); }
        Ok(renderer)
    }
}
