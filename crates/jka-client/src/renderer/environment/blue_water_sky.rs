//! The original atmosphere on JKA's device; BSP sky polygons authorize display.
use crate::{camera::Camera, scene::GpuVertex};
use ::blue_water_sky::{Sky, SkyScene, SkyTargets, SkyView, math};
use crate::renderer::diagnostics::profiling::{GpuPass, GpuProfiler};

/// Only structural changes require a build. Sun, wind, coverage and weather
/// intensity remain ordinary per-frame uniforms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct AtmosphereConfig {
    target: (u32, u32, u32, wgpu::TextureFormat),
    quality: u8,
    cloud_quality: u8,
    clouds: bool,
    weather: bool,
    aerial: bool,
    // Latched r_picmip; changes cached visible sky allocation, never the
    // low-resolution Blue Water lighting environment used by water/models.
    picmip: u32,
}

impl AtmosphereConfig {
    fn same_lighting_resources(self, requested: Self) -> bool {
        Self { aerial: requested.aerial, ..self } == requested
    }

    fn supports(self, requested: Self) -> bool {
        self.same_lighting_resources(requested) && (self.aerial || !requested.aerial)
    }
}

/// A view-space aerial volume may be reused only for identical sky inputs
/// and an identical (including TAA jitter) camera. When the view is stationary
/// and sky time advances, cap reuse to one 60 Hz interval so moving celestial
/// lighting never stays frozen. The compositing pass still uses live scene depth.
#[derive(Clone, Copy, PartialEq)]
struct AerialReuseKey {
    scene: SkyScene,
    settings: crate::blue_water_environment::Settings,
    position: [f32; 3],
    camera_to_world: [f32; 16],
    projection: [f32; 16],
}

fn aerial_reuse_time_valid(last: f32, now: f32) -> bool {
    last.is_finite() && now.is_finite() && now >= last
        && now - last < (1.0 / 60.0)
}

// The native flat-BSP (Shitter) renderer draws no authored sky surfaces.
// Likewise, r_fastsky replaces the sky with a clear color. Neither should
// request an atmosphere solely because the saved r_skyBackend is Blue Water.
// Cloud, weather, water, and sky-driven lighting remain separate consumers.
fn native_sky_surface_visible(sky_backend: u8, fast_sky: u8, flat_bsp_world: bool) -> bool {
    sky_backend == 1 && fast_sky == 0 && !flat_bsp_world
}

impl crate::renderer::Renderer {
    /// Static relighting owns its environment independently of the visible sky
    /// backend. Quantize the direction to avoid restarting on tiny sun drift;
    /// cloud motion is frozen in the GI snapshot, not part of its identity.
    pub(in crate::renderer) fn native_relight_environment_key(&self) -> Option<u64> {
        if self.sky_backend == 0 || !self.sun_override || !matches!(self.relighting_mode, 1 | 2) || self.sky_world_lighting_strength <= 0.0 {
            return None;
        }
        // Ponlai's environment is its displayed cube's (ponlai_relight): its key, 0 until filtered.
        if self.sky_backend == 2 {
            return Some(self.ponlai_relight_key());
        }
        let s = self.blue_water_environment.sanitize();
        let sun = self.active_sun();
        let q = |v: f32, scale: f32| (v * scale).round() as i32;
        let mut h = 0x534b595f47495f33u64;
        let values = [
            q(sun.direction[0], 200.0), q(sun.direction[1], 200.0), q(sun.direction[2], 200.0),
            sun.intensity.to_bits() as i32, s.quality as i32,
            s.rayleigh.to_bits() as i32, s.turbidity.to_bits() as i32,
            s.mie.to_bits() as i32, s.mie_g.to_bits() as i32, s.multiple.to_bits() as i32,
            s.moon_phase.to_bits() as i32, s.moon_custom as i32,
            s.moon_elevation.to_bits() as i32, s.moon_azimuth.to_bits() as i32,
            s.effective_moon_intensity().to_bits() as i32, s.night_sky.to_bits() as i32,
            self.clouds_enabled as i32, q(self.cloud_coverage, 100.0),
            s.cloud_quality as i32, s.genus as i32, s.high_genus as i32,
            s.altitude.to_bits() as i32, s.thickness.to_bits() as i32,
            s.horizon.to_bits() as i32, s.ambient.to_bits() as i32, s.base_shadow.to_bits() as i32,
            s.high_amount.to_bits() as i32, s.high_altitude.to_bits() as i32,
            s.cloud_altitude_rebase as i32,
        ];
        for value in values { h = (h ^ u64::from(value as u32)).wrapping_mul(0x100000001b3); }
        Some(h)
    }

    pub(in crate::renderer) fn native_sky_surface_visible(&self) -> bool {
        native_sky_surface_visible(
            self.sky_backend,
            self.fast_sky,
            crate::renderer::collision_world_only() && self.world.is_some(),
        )
    }

    /// Poll once before recording a frame. Requested settings stay untouched;
    /// absence of a compatible result means the authored sky keeps drawing.
    pub(in crate::renderer) fn ensure_native_atmosphere(&mut self, camera: &Camera) {
        use crate::pipeline_jobs::{hash_config, PipelineJobKey};
        let sky_visible = self.native_sky_surface_visible();
        // Vanilla owns authored lighting. Blue Water may still be requested by
        // explicitly selected Blue Water clouds/weather, but never by Vanilla relighting.
        let relighting_environment = self.sky_backend != 0 && self.sun_override && self.sky_world_lighting_strength > 0.0;
        let requested = sky_visible || relighting_environment || (self.sky_backend != 0 && self.blue_water_environment.world_lighting > 0.0)
            || self.blue_water_environment.weather_backend == 1
            || (self.clouds_enabled)
            // Water may still need the environment map when Shitter hides the
            // BSP sky; that is a real consumer, unlike the saved sky preference.
            || (self.sky_backend == 1 && self.ocean_enabled && self.ocean_settings.backend != 0);
        if !requested {
            self.pipeline_jobs.cancel_slot("native-atmosphere", 0);
            if self.blue_water_sky.take().is_some() {
                self.rebuild_frame_plan();
            }
            return;
        }
        let settings = self.blue_water_environment.sanitize();
        let config = AtmosphereConfig {
            target: (self.targets.render_size.0, self.targets.render_size.1, self.msaa_samples, self.scene_format()),
            quality: settings.quality,
            cloud_quality: settings.cloud_quality,
            clouds: self.clouds_enabled,
            weather: settings.weather_backend == 1,
            aerial: sky_visible,
            picmip: self.picmip.min(16),
        };
        // Hiding the dome does not retire its lighting tables or rebuild them
        // without aerial support. Showing it again can reuse the same resource.
        if self.blue_water_sky.as_ref().is_some_and(|sky| sky.config.supports(config)) {
            return;
        }
        let key = PipelineJobKey::new("native-atmosphere", 0, hash_config(&config));
        if let Some(atmosphere) = self.pipeline_jobs.take_ready::<AtmosphereRenderer>(key) {
            self.blue_water_sky = Some(atmosphere);
            self.history_valid = false;
            self.ssr_history_valid = false;
            self.ssao_history_valid = false;
            self.rebuild_frame_plan();
            rverbose!(1, "[ENVIRONMENT READY] atmosphere activated at frame boundary {config:?}");
            return;
        }
        // A lighting-only atmosphere remains usable while its visible-sky
        // pipelines are prepared. Format/size/cloud changes still retire it.
        let keep_lighting = self.blue_water_sky.as_ref()
            .is_some_and(|sky| sky.config.same_lighting_resources(config));
        let was_active = !keep_lighting && self.blue_water_sky.take().is_some();
        if was_active {
            self.history_valid = false;
            self.rebuild_frame_plan();
        }
        if self.pipeline_jobs.is_compiling(key) {
            return;
        }
        let sun = self.active_sun();
        let sea_plane = self.world.as_ref().and_then(|world| world.ocean_surfaces.iter().max_by(|a, b| {
            let area = |s: &crate::ocean::OceanSurface|
                (s.maximum[0] - s.minimum[0]) * (s.maximum[1] - s.minimum[1]);
            area(a).total_cmp(&area(b))
        })).map_or(0.0, |surface| surface.plane_height);
        let render_scale = self.cloud_render_resolution.scale();
        let (device, queue, camera, coverage, wind) = (
            self.device.clone(), self.queue.clone(), *camera, self.cloud_coverage,
            [self.weather_wind.speed, self.weather_wind.direction],
        );
        self.pipeline_jobs.request(key, "native atmosphere", move || {
            let started = std::time::Instant::now();
            let mut atmosphere = AtmosphereRenderer::build(&device, &queue, config, settings);
            // Fill immutable noise and warm size-dependent targets/tables on
            // the worker too. Queue ordering makes these writes precede every
            // subsequent frame using the published resource; no render-thread
            // device wait or empty placeholder draw is necessary.
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("native atmosphere preparation"),
            });
            atmosphere.prepare(&device, &queue, &mut encoder, None, false,
                config.target, &camera, [0.0; 2],
                0.0, sun.direction.map(|value| -value), sea_plane, config.aerial, config.clouds, coverage,
                wind, settings, render_scale, sun.intensity, 0.0, false);
            atmosphere.render_image(&device, &queue, &mut encoder, None);
            queue.submit([encoder.finish()]);
            // The view may have moved while compilation ran. First use must
            // start fresh temporal histories using the current frame's camera.
            atmosphere.last_view = None;
            atmosphere.last_time = 0.0;
            atmosphere.aerial_reuse = None;
            rverbose!(1, "[ENVIRONMENT PREPARED] atmosphere worker {:.1} ms {config:?}",
                started.elapsed().as_secs_f64() * 1000.0);
            atmosphere
        });
    }
}

pub(in crate::renderer) struct AtmosphereRenderer {
    config: AtmosphereConfig,
    pub sky: Sky,
    pub(in crate::renderer) cached_relight_environment_key: Option<u64>,
    pub clouds: ::blue_water_clouds::CloudLayer,
    weather: ::blue_water_clouds::weather::Weather,
    weather_reactive: Option<::blue_water_clouds::reactive::WeatherReactive>,
    weather_post: ::blue_water_clouds::post::PostProcess,
    exposure: super::blue_water_exposure::NativeExposure,
    scene: super::blue_water_scene::Scene,
    settings: crate::blue_water_environment::Settings,
    last_time: f32,
    /// Raw host time at the previous frame, and the total time the clouds were paused for (alt-tab, stalls).
    last_raw_time: f32,
    time_paused: f32,
    frozen_time: Option<f32>,
    pub aerial: ::blue_water_render::AerialVolume,
    air_composite: super::blue_water_air::AirComposite,
    aerial_pass: ::blue_water_clouds::aerial::AerialPerspective,
    frame_camera: Option<::blue_water_render::CameraUniforms>,
    map_height: f32,
    /// Renderer-space unit vector toward the sun; w = 1 when valid (opaque air shelter).
    air_sun: [f32; 4],
    last_view: Option<(math::Vec3, math::Vec3, f32)>,
    last_scene: Option<SkyScene>,
    aerial_reuse: Option<(AerialReuseKey, f32)>,
    probe: Option<wgpu::TextureView>,
    sea_heights: Option<wgpu::TextureView>,
    preview_strike: Option<math::Vec3>,
    show_atmosphere: bool,
    /// Authored JKA sky polygons are drawn (r_skyBackend 0, r_fastsky 0, not the
    /// flat-BSP world). The cached cloud panorama then composites clouds only
    /// over the authored sky stages instead of replacing the whole sky.
    vanilla_sky_surfaces: bool,
    /// The sky time is changing (sky slider held, r_skyTimeScale playing): draw live, bake on hold.
    pub time_live: bool,
    clouds_active: bool,
    key: (u32, u32, u32, wgpu::TextureFormat),
    baked: BakedSkyCube,
    panorama_cap: u32,
    panorama_profiler_generation: u64,
    panorama_environment_tick: Option<std::time::Instant>,
    /// Last time the sky/sun inputs changed while the cached panorama was active.
    panorama_scene_changed: Option<std::time::Instant>,
    /// Cloud-affecting settings the cached capture was frozen with.
    panorama_cloud_key: Option<(u8, u8, f32, i32, bool, u8, f32, f32)>,
    frame_host_vp: glam::Mat4,
}
impl AtmosphereRenderer {
    pub(in crate::renderer) fn force_relight_environment_update(&mut self) {
        self.panorama_environment_tick = None;
    }

    /// Set before `prepare`: whether authored JKA sky polygons are drawn this frame.
    pub(in crate::renderer) fn set_vanilla_sky_surfaces(&mut self, visible: bool) {
        self.vanilla_sky_surfaces = visible;
    }
    pub(in crate::renderer) fn can_display_sky(&self) -> bool {
        self.config.aerial
    }

    fn build(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        config: AtmosphereConfig,
        settings: crate::blue_water_environment::Settings,
    ) -> Self {
        // Before any sky or cloud object exists: the vendor crates record modules and layouts for it.
        super::blue_water_slang::install();
        let key = config.target;
        let quality = settings.quality();
        let cache = crate::pipeline_cache::get();
        let placeholders = ::blue_water_render::PlaceholderPipelines::new(device, cache.as_ref());
        let mut sky = Sky::new_deferred(
            device,
            queue,
            quality,
            SkyTargets {
                color: wgpu::TextureFormat::Rgba16Float,
                depth: None,
            },
            &placeholders,
        );
        // The scene/aerial bindings share the cloud shadow interface even in a
        // clear sky. Deferred construction leaves its expensive pipelines and
        // noise fills unbuilt until clouds are requested.
        let mut clouds = ::blue_water_clouds::CloudLayer::new_deferred(
            device,
            queue,
            &sky,
            settings.cloud_quality(),
            ::blue_water_clouds::Targets {
                color: wgpu::TextureFormat::Rgba16Float,
                depth: None,
            },
            &placeholders,
        );
        clouds.set_enabled(config.clouds);
        if config.clouds {
            sky.attach_clouds(device, clouds.hooks());
        }
        let aerial = ::blue_water_render::AerialVolume::new(device);
        let air_composite = super::blue_water_air::AirComposite::new(device, key, &aerial);
        let mut aerial_pass = ::blue_water_clouds::aerial::AerialPerspective::new(
            device,
            &sky,
            clouds.shadow(),
            ::blue_water_render::MakePipelines::Deferred(&placeholders),
        );
        let mut weather = ::blue_water_clouds::weather::Weather::new_deferred(
            device,
            sky.bind_group_layout(),
            quality,
            ::blue_water_clouds::Targets {
                color: wgpu::TextureFormat::Rgba16Float,
                depth: Some(crate::renderer::depth_format()),
            },
            &placeholders,
        );
        let mut weather_post = ::blue_water_clouds::post::PostProcess::new_deferred(
            device,
            sky.bind_group_layout(),
            wgpu::TextureFormat::Rgba16Float,
            &placeholders,
        );
        let mut registry = ::blue_water_render::PipelineRegistry::default();
        let mut context = ::blue_water_render::RenderContext::new(device, &mut registry);
        context.cache = cache.as_ref();
        ::blue_water_sky::shaders::register(&mut context).expect("native sky shaders");
        ::blue_water_clouds::shaders::register(&mut context).expect("native cloud shaders");
        let sky_ids = sky.register_pipelines(&mut context).expect("native sky pipelines");
        context.add_shader(::blue_water_render::ShaderFile {
            path: "dinurdo/blue_water_sky_cube.wgsl",
            source: include_str!("blue_water_sky_cube.wgsl"),
        }).expect("baked Blue Water shader");
        let sky_layout = sky.bind_group_layout().clone();
        // Rg11b10Ufloat is a 32-bit, RGB-only HDR render target. WGPU gates
        // render-attachment usage behind an optional device feature; retain
        // Rgba16Float when that feature was not enabled (including test GPUs).
        let baked_format = baked_sky_color_format(device);
        let baked_cube_id = context.add_pipeline(
            "baked Blue Water sky cubemap", "dinurdo/blue_water_sky_cube.wgsl",
            Vec::new(), Box::new(move |build| {
                let layout = build.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("baked Blue Water cube layout"),
                    bind_group_layouts: &[None, Some(&sky_layout)], immediate_size: 0,
                });
                let desc = wgpu::RenderPipelineDescriptor {
                    label: Some("baked Blue Water cubemap"), layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: build.module, entry_point: Some("cube_vertex"),
                        compilation_options: Default::default(), buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: build.module, entry_point: Some("cube_fragment"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: baked_format,
                            blend: None, write_mask: wgpu::ColorWrites::RED
                                | wgpu::ColorWrites::GREEN | wgpu::ColorWrites::BLUE,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                    depth_stencil: None, multisample: Default::default(),
                    multiview_mask: None, cache: build.cache,
                };
                // Slang stages; the composed WGSL descriptor is only the loader's fallback.
                let slang = super::blue_water_slang::host_cube();
                ::blue_water_render::Pipeline::Render(crate::renderer::models::native::render(build.device,
                    crate::renderer::models::native::Recipe {
                        tidewater: false, vertex: &slang, fragment: &slang,
                        groups: &[&[], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]],
                    }, &desc))
            }),
        ).expect("baked Blue Water cubemap pipeline");
        let mut baked_skies = (0..6).map(|_| Sky::new_deferred(
            device,
            queue,
            quality,
            SkyTargets { color: wgpu::TextureFormat::Rgba16Float, depth: None },
            &placeholders,
        )).collect::<Vec<_>>();
        let cloud_ids = config.clouds.then(|| clouds.register_pipelines(&mut context, &sky).expect("native cloud pipelines"));
        let weather_ids = config.weather.then(|| weather.register_pipelines(&mut context).expect("native weather pipelines"));
        let post_ids = config.weather.then(|| weather_post.register_pipelines(&mut context).expect("native weather post"));
        let aerial_ids = config.aerial.then(|| aerial_pass.register_pipelines(&mut context).expect("native aerial pipelines"));
        drop(context);
        sky.adopt_pipelines(&registry, &sky_ids);
        for baked_sky in &mut baked_skies {
            baked_sky.adopt_pipelines(&registry, &sky_ids);
        }
        if let Some(ids) = cloud_ids { clouds.adopt_pipelines(&registry, &ids); }
        if let Some(ids) = weather_ids { weather.adopt_pipelines(&registry, &ids); }
        if let Some(ids) = post_ids { weather_post.adopt_pipelines(&registry, &ids); }
        if let Some(ids) = aerial_ids { aerial_pass.adopt_pipelines(&registry, &ids); }
        let weather_reactive = config.weather.then(||
            ::blue_water_clouds::reactive::WeatherReactive::new(device, weather.draw_layouts()));
        let scene = super::blue_water_scene::Scene::new(device, key, &sky, &clouds);
        let baked = BakedSkyCube::new(device, key, registry.render(baked_cube_id).clone(), &sky, baked_skies, config.picmip, baked_format);
        Self {
            config,
            sky,
            cached_relight_environment_key: None,
            clouds,
            weather,
            weather_reactive,
            weather_post,
            exposure: super::blue_water_exposure::NativeExposure::new(device),
            scene,
            settings,
            last_time: 0.0,
            last_raw_time: 0.0,
            time_paused: 0.0,
            frozen_time: None,
            aerial,
            air_composite,
            aerial_pass,
            frame_camera: None,
            map_height: 0.0,
            air_sun: [0.0; 4],
            last_view: None,
            last_scene: None,
            aerial_reuse: None,
            probe: None,
            sea_heights: None,
            preview_strike: None,
            show_atmosphere: true,
            vanilla_sky_surfaces: false,
            time_live: false,
            clouds_active: false,
            key,
            baked,
            panorama_cap: 8192,
            panorama_profiler_generation: 0,
            panorama_environment_tick: None,
            panorama_scene_changed: None,
            panorama_cloud_key: None,
            frame_host_vp: glam::Mat4::IDENTITY,
        }
    }
    pub fn write_portal_camera(&self, queue: &wgpu::Queue, matrix: glam::Mat4) {
        self.baked.write_portal_camera(queue, matrix, [self.key.0, self.key.1]);
    }
    /// Only the original premultiplied cloud panorama, never the Blue Water clear sky.
    pub fn bind_clouds_only<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, portal: bool) -> bool {
        if !self.baked.active || !self.baked.panorama_clouds_only || !self.clouds.panorama_enabled() { return false; }
        self.clouds.panorama_display().is_some_and(|(_, group)| self.baked.bind_panorama(pass, group, portal))
    }
    pub fn bind_portal<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) -> bool {
        if !self.baked.active { return false; }
        if self.clouds.panorama_enabled() {
            if let Some((_, group)) = self.clouds.panorama_display() {
                if self.baked.bind_panorama(pass, group, true) { return true; }
            }
        }
        self.baked.bind_portal(pass, &self.sky);
        true
    }
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        mut profiler: Option<&mut GpuProfiler>,
        diagnostic_skip_aerial: bool,
        key: (u32, u32, u32, wgpu::TextureFormat),
        camera: &Camera,
        jitter: [f32; 2],
        time: f32,
        toward_sun: [f32; 3],
        sea_plane: f32,
        show_atmosphere: bool,
        clouds_enabled: bool,
        coverage: f32,
        wind: [f32; 2],
        settings: crate::blue_water_environment::Settings,
        cloud_render_scale: f32,
        sun_intensity: f32,
        frame_dt: f32,
        sheltered: bool,
    ) {
        // Resize/quality/features use the same worker path as first use. A
        // half-rebuilt atmosphere must never reach frame recording.
        debug_assert_eq!(self.key, key);
        let sun = math::Vec3::from_array(toward_sun).normalize_or_zero();
        let sun_length = toward_sun.iter().map(|v| v * v).sum::<f32>().sqrt();
        self.air_sun = if sun_length > 1e-6 {
            [toward_sun[0] / sun_length, toward_sun[1] / sun_length, toward_sun[2] / sun_length, 1.0]
        } else { [0.0; 4] };
        let elevation = f64::from(sun.y.clamp(-1.0, 1.0).asin().to_degrees());
        let azimuth = f64::from(sun.x.atan2(sun.z).to_degrees());
        self.show_atmosphere = show_atmosphere;
        self.clouds_active = clouds_enabled;
        let settings = settings.sanitize();
        let rebase_changed = self.settings.cloud_altitude_rebase != settings.cloud_altitude_rebase;
        let (time, frame_dt) = if settings.cloud_freeze {
            (*self.frozen_time.get_or_insert(if self.last_time == 0.0 { time } else { self.last_time }), 0.0)
        } else {
            self.frozen_time = None;
            (time, frame_dt)
        };
        // The cloud drift follows absolute host time, so a long frame gap (alt-tab, a stall) would jump the
        // clouds ahead. Pause the sky clock across such a gap instead: the clouds resume where they left off.
        let time = {
            if self.last_raw_time > 0.0 && time - self.last_raw_time > 0.75 { self.time_paused += time - self.last_raw_time; }
            self.last_raw_time = time;
            time - self.time_paused
        };
        debug_assert_eq!(self.config.quality, settings.quality);
        debug_assert_eq!(self.config.cloud_quality, settings.cloud_quality);
        // The cache depends on the clouds, not the sky display: the Blue Water sky draws it with the
        // clear-sky faces, the authored JKA sky gets the clouds only (premultiplied over its stages).
        // While the sky time changes the clouds march live too (upstream draws both live); the
        // frozen panorama is rebuilt once the time holds.
        let panorama_mode = settings.cloud_impostors && clouds_enabled && !self.time_live
            && (show_atmosphere || self.vanilla_sky_surfaces) && settings.cloud_debug == 0 && settings.cloud_composite;
        if self.clouds.panorama_enabled() != panorama_mode || self.settings.cloud_panorama_rays != settings.cloud_panorama_rays || self.settings.cloud_panorama_size != settings.cloud_panorama_size {
            self.panorama_cap = settings.cloud_panorama_rays;
            self.panorama_environment_tick = None;
            self.baked.panorama_pipeline = None;
        }
        if self.settings.night_sky != settings.night_sky {
            self.panorama_environment_tick = None;
        }
        self.settings = settings;
        self.clouds.set_render_scale(cloud_render_scale);
        self.clouds.set_panorama(panorama_mode);
        self.clouds.set_tuning(::blue_water_clouds::layer::CloudTuning {
            debug: settings.cloud_debug,
            shadow_mode: settings.cloud_shadow_mode,
            // 0 fits the Beer cascades to the clouds' native 30 km, not the map's far plane
            // (distancecull): a short far left the cascade square's edge as a V across the deck.
            shadow_far: if settings.cloud_shadow_far > 0.0 { settings.cloud_shadow_far }
                else { ::blue_water_render::camera::DEFAULT_FAR },
            far_step_scale: settings.cloud_far_step_scale,
            sun_steps: settings.cloud_sun_steps,
        });
        let scene = settings.scene(
            elevation,
            azimuth,
            sun_intensity,
            coverage,
            wind,
            clouds_enabled,
        );
        if self.last_scene != Some(scene) || rebase_changed {
            self.sky.apply(&scene);
            self.clouds.apply(queue, &mut self.sky, &scene);
            if settings.cloud_altitude_rebase {
                // A/B only: rebase *resolved* layers, including automatic high cloud, rain shafts and fog.
                // Keep sky haze / weather particles unchanged to isolate the cloud-placement hypothesis.
                self.clouds.set_layers(rebased_cloud_layers(&scene, self.clouds.tier().rain_shafts,
                    (-settings.altitude).max(0.0)));
            }
            self.weather.apply(&scene);
            self.last_scene = Some(scene);
        }
        if self.clouds.enabled() != clouds_enabled {
            self.clouds.set_enabled(clouds_enabled);
        }
        self.clouds.set_time_stands(frame_dt <= 0.0);
        // A negative cloud base lowers the whole sky reference (its ground plane
        // and the cloud deck with it) below the sea plane by that many metres,
        // so clouds can stand at the level of a map that lies under the sea plane.
        let reference_drop = (-settings.altitude).max(0.0);
        self.map_height = sea_plane - reference_drop * crate::ocean::OCEAN_UNITS_PER_METER;
        let mut settings = settings;
        settings.altitude = settings.altitude.max(0.0);
        self.clouds.set_still(frame_dt <= 0.0);
        if self.sky.set_weather_haze(::blue_water_sky::haze::Haze::new(
            settings.visibility as f64,
            settings.altitude as f64,
        )) {
            self.clouds.air_changed();
        }
        self.sky.set_night_sky_brightness(settings.night_sky);
        self.sky.set_disc_scales(settings.sun_size, settings.moon_size);
        // The water and every other reader of the sky's light take Moon intensity, as Relighting does.
        self.sky.set_moonlight(Some(f64::from(settings.effective_moon_intensity()
            / crate::blue_water_environment::Settings::FULL_MOON_WORLD_INTENSITY)));
        self.sky.seek(f64::from(time));
        let position = (camera.position - glam::Vec3::Y * sea_plane)
            / crate::ocean::OCEAN_UNITS_PER_METER
            + glam::Vec3::Y * reference_drop;
        let view = if camera.has_photo_tile() { camera.view_at(position) } else { glam::camera::rh::view::look_to_mat4(position, camera.forward(), glam::Vec3::Y) };
        let fov = camera.fov_y_for_viewport(key.0, key.1);
        let projection = glam::Mat4::from_translation(glam::Vec3::new(
            2.0 * jitter[0] / key.0.max(1) as f32,
            -2.0 * jitter[1] / key.1.max(1) as f32,
            0.0,
        )) * camera.projection_for_viewport(key.0, key.1,
            camera.near_distance() / crate::ocean::OCEAN_UNITS_PER_METER,
            camera.far_distance() / crate::ocean::OCEAN_UNITS_PER_METER);
        let sky_view = SkyView {
            position: math::Vec3::from_array(position.to_array()),
            camera_to_world: math::Mat4::from_cols_array_2d(&view.inverse().to_cols_array_2d()),
            projection: math::Mat4::from_cols_array_2d(&projection.to_cols_array_2d()),
            viewport: [key.0, key.1],
        };

        // Cloud temporal reconstruction owns its subpixel pattern, so its view is unjittered.
        let cloud_projection = math::Mat4::from_cols_array_2d(
            &camera.projection_for_viewport(key.0, key.1,
                camera.near_distance() / crate::ocean::OCEAN_UNITS_PER_METER,
                camera.far_distance() / crate::ocean::OCEAN_UNITS_PER_METER)
            .to_cols_array_2d(),
        );
        let cloud_view = ::blue_water_clouds::CloudView {
            position: sky_view.position,
            view: sky_view.camera_to_world.inverse(),
            projection: cloud_projection,
            near: camera.near_distance() / crate::ocean::OCEAN_UNITS_PER_METER,
            far: camera.far_distance() / crate::ocean::OCEAN_UNITS_PER_METER,
            viewport: sky_view.viewport,
        };
        let forward = math::Vec3::from_array(camera.forward().to_array());
        let cut = self.last_view.is_none_or(|(position, direction, focal)| {
            position.distance(cloud_view.position) > 30.0
                || direction.dot(forward) < 0.94
                || (fov / focal - 1.0).abs() > 0.2
        });
        self.last_view = Some((cloud_view.position, forward, fov));
        let dt = if self.last_time == 0.0 {
            0.0
        } else {
            frame_dt.max(0.0).min(0.25) as f64
        };
        self.last_time = time;
        self.weather.set_fall_speed(settings.rain_speed);
        if settings.strike_preview && settings.weather_backend == 1 {
            let target = *self.preview_strike.get_or_insert_with(|| {
                let forward = math::Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
                cloud_view.position + forward * 2600.0
            });
            self.weather.force_strike(queue, target, 0.006,
                ::blue_water_clouds::lightning::StrikeKind::Ground, 7);
        } else if self.preview_strike.take().is_some() {
            self.weather.clear_strike();
        }
        // Weather geometry uses the jittered host projection, matching scene depth.
        let weather_view = ::blue_water_clouds::CloudView {
            projection: sky_view.projection,
            ..cloud_view
        };
        self.weather.update(
            &mut ::blue_water_render::UploadSink::Queue(queue),
            &weather_view,
            dt,
            cut,
            sheltered,
        );
        let flash = self.weather.light();
        self.sky
            .set_lightning(flash.position, flash.intensity, flash.flash, flash.bolt);
        if let Some(profiler) = profiler.as_deref_mut() { profiler.write_encoder_timestamp(encoder, GpuPass::BlueWaterAtmoTables, false); }
        self.sky.update_tables(queue, encoder, &sky_view, 0.0);
        if let Some(profiler) = profiler.as_deref_mut() { profiler.write_encoder_timestamp(encoder, GpuPass::BlueWaterAtmoTables, true); }
        self.weather_post
            .update(&cloud_view, self.weather.haze(), flash);
        if clouds_enabled {
            self.clouds.encode_noise_fill(encoder);
            self.clouds.prepare(
                device,
                &mut ::blue_water_render::UploadSink::Queue(queue),
                &cloud_view,
                &self.sky,
                cut,
            );
            if let Some(group) = self.clouds.take_field_group() {
                self.sky.set_cloud_bind_group(group);
            }
        } else {
            self.clouds.write_shadow_interface(
                &mut ::blue_water_render::UploadSink::Queue(queue), &self.sky, &cloud_view);
        }
        if let Some(profiler) = profiler.as_deref_mut() { profiler.write_encoder_timestamp(encoder, GpuPass::BlueWaterEnvironment, false); }
        if !panorama_mode || self.panorama_environment_tick.is_none_or(|t| t.elapsed().as_millis() >= 16) {
            self.sky.update_environment(queue, encoder);
            self.panorama_environment_tick = Some(std::time::Instant::now());
        }
        if let Some(profiler) = profiler.as_deref_mut() { profiler.write_encoder_timestamp(encoder, GpuPass::BlueWaterEnvironment, true); }
        if clouds_enabled {
            if let Some(p) = profiler.as_deref_mut() { p.write_encoder_timestamp(encoder, GpuPass::BlueWaterCloudShadows, false); }
            self.clouds.encode_shadows(encoder);
            if let Some(p) = profiler.as_deref_mut() { p.write_encoder_timestamp(encoder, GpuPass::BlueWaterCloudShadows, true); }
        }
        if panorama_mode {
            let size = settings.cloud_panorama_size.min(device.limits().max_texture_dimension_2d);
            // Only the settled animated refresh is constrained by the low GPU budget.
            // The first/settings-triggered full build adapts independently to render cadence.
            if let Some(p) = profiler.as_deref() {
                let generation = p.latest_generation();
                if self.clouds.panorama_serving() && settings.cloud_panorama_rays != 0 && p.enabled() && generation != self.panorama_profiler_generation {
                    self.panorama_profiler_generation = generation;
                    if let Some(ms) = p.latest_timing().and_then(|t| t.milliseconds[GpuPass::BlueWaterCloudCapture.index()]).filter(|ms| *ms > 0.02) {
                        let ratio = (0.15 / ms).clamp(0.5, 1.15);
                        self.panorama_cap = ((self.panorama_cap as f64 * ratio) as u32 / 64 * 64).clamp(64, settings.cloud_panorama_rays);
                    }
                }
                if !p.enabled() { self.panorama_cap = settings.cloud_panorama_rays; }
            }
            let tune = ::blue_water_clouds::layer::PanoramaTune { wind_scale: settings.cloud_panorama_wind, height: settings.cloud_panorama_height };
            // A changed sun/sky invalidates both the clear-sky faces and the frozen capture inputs.
            // Rebake the clear sky at once (live slider), drop the stale capture, and restart the
            // clouds once the inputs have been stable for a moment.
            let sky_key = BakedSkyCube::bake_key(self.last_scene, settings);
            if sky_key.is_some() && self.baked.last_key.is_some() && sky_key != self.baked.last_key {
                self.clouds.panorama_cancel();
                self.baked.update(queue, encoder, self.last_scene, settings);
                self.panorama_scene_changed = Some(std::time::Instant::now());
            }
            // Cloud settings outside the sky scene (quality, step scale, sun steps) also change the capture.
            let cloud_key = Some((settings.quality, settings.cloud_quality, settings.cloud_far_step_scale, settings.cloud_sun_steps, settings.cloud_altitude_rebase, settings.cloud_shadow_mode, settings.cloud_shadow_far, settings.cloud_panorama_height));
            if self.panorama_cloud_key.is_some() && self.panorama_cloud_key != cloud_key {
                self.clouds.panorama_cancel();
                self.panorama_scene_changed = Some(std::time::Instant::now());
            }
            self.panorama_cloud_key = cloud_key;
            let settling = self.panorama_scene_changed.is_some_and(|t| t.elapsed().as_millis() < 60);
            let start = !settling && self.clouds.panorama_needs_start(size, settings.cloud_panorama_rays, tune);
            // The existing dedicated clear-sky face instances also supply frozen atmosphere
            // tables/uniforms to the cloud marcher. Do not mutate them during a capture.
            if start { self.baked.update(queue, encoder, self.last_scene, settings); }
            if self.baked.last_key.is_some() {
                if let Some(p) = profiler.as_deref_mut() { p.write_encoder_timestamp(encoder, GpuPass::BlueWaterCloudCapture, false); }
                self.clouds.encode_panorama(device, queue, encoder, &self.baked.bake_skies[2], size,
                    self.panorama_cap.min(settings.cloud_panorama_rays), key.3 != wgpu::TextureFormat::Rgba16Float, start, tune);
                if let Some(p) = profiler.as_deref_mut() { p.write_encoder_timestamp(encoder, GpuPass::BlueWaterCloudCapture, true); }
                if let Some((layout, _)) = self.clouds.panorama_display() {
                    self.baked.ensure_panorama_pipeline(device, key, layout, !show_atmosphere);
                }
            }
        }
        let vp = sky_view.projection * cloud_view.view;
        let camera_uniforms = ::blue_water_render::CameraUniforms {
            view: cloud_view.view.to_cols_array(),
            projection: sky_view.projection.to_cols_array(),
            view_projection: vp.to_cols_array(),
            inverse_view: sky_view.camera_to_world.to_cols_array(),
            inverse_projection: sky_view.projection.inverse().to_cols_array(),
            inverse_view_projection: vp.inverse().to_cols_array(),
            position: sky_view.position.to_array(),
            time,
            viewport: [
                key.0 as f32,
                key.1 as f32,
                1.0 / key.0.max(1) as f32,
                1.0 / key.1.max(1) as f32,
            ],
            near: cloud_view.near,
            far: cloud_view.far,
            tan_half_fov_y: (fov * 0.5).tan(),
            aspect: key.0 as f32 / key.1.max(1) as f32,
            dt: frame_dt,
            frame: 0,
            curvature: 0.0,
            padding: 0,
        };
        // Do not retain a hidden-room/old-weather volume for the next outdoor
        // camera. Cloud march and native lightning remain fully per-frame.
        let can_cache_aerial = show_atmosphere && !diagnostic_skip_aerial && (!clouds_enabled || self.clouds.panorama_serving())
            && settings.weather_backend != 1;
        let aerial_key = AerialReuseKey {
            scene,
            settings: self.settings,
            position: sky_view.position.to_array(),
            camera_to_world: sky_view.camera_to_world.to_cols_array(),
            projection: sky_view.projection.to_cols_array(),
        };
        let reuse_aerial = can_cache_aerial && self.aerial_reuse.is_some_and(|(last, last_time)| {
            last == aerial_key && aerial_reuse_time_valid(last_time, time)
        });
        // The sky dome also reads the camera-space aerial volume's *dome*
        // slice. Skipping the compute pass without clearing that slice leaves
        // the last frame's horizon stuck on screen while the camera rotates.
        // A disabled upstream aerial dispatch writes clear air and copies it to
        // the dome's buffer. Do that once on toggle-off, then skip GPU work.
        let aerial_enabled = show_atmosphere && !diagnostic_skip_aerial;
        if self.aerial_pass.enabled != aerial_enabled || (aerial_enabled && !reuse_aerial) {
            self.aerial_pass.enabled = aerial_enabled;
            if let Some(profiler) = profiler.as_deref_mut() { profiler.write_encoder_timestamp(encoder, GpuPass::BlueWaterAerialBuild, false); }
            self.aerial_pass.encode(
                device,
                &mut ::blue_water_render::UploadSink::Queue(queue),
                encoder,
                &camera_uniforms,
                &self.aerial,
                &self.sky,
                self.clouds.shadow(),
                [
                    self.clouds.uniforms().heights[0],
                    self.clouds.uniforms().heights[1],
                ],
                None,
            );
            if let Some(profiler) = profiler.as_deref_mut() { profiler.write_encoder_timestamp(encoder, GpuPass::BlueWaterAerialBuild, true); }
        }
        self.aerial_reuse = can_cache_aerial.then_some((aerial_key, time));
        self.frame_camera = Some(camera_uniforms);
        self.frame_host_vp = camera.view_projection_jittered(key.0, key.1, jitter);

    }
    /// The probe is encoded after the ocean's current camera/boundary writes and before this march.
    pub fn render_image(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        probe: Option<&wgpu::TextureView>,
    ) {
        let next_probe = probe.cloned();
        if self.probe != next_probe {
            self.clouds.set_underwater_probe(next_probe.clone());
            self.probe = next_probe;
        }
        if self.clouds.panorama_enabled() && self.baked.panorama_pipeline.is_some()
            && self.baked.panorama_clouds_only == !self.show_atmosphere && self.clouds.panorama_display().is_some() {
            self.baked.active = true;
            self.baked.live = false;
            self.baked.write_camera(queue, self.frame_host_vp, [self.key.0, self.key.1]);
            return;
        }
        // Slider held or r_skyTimeScale playing: draw the dome live, bake nothing. The first
        // frame after the time holds re-bakes (its key changed) and the cube takes over.
        self.baked.live = self.show_atmosphere && self.time_live && self.last_scene.is_some();
        if self.baked.live {
            self.baked.ensure_live_pipeline(device);
            self.baked.active = true;
            self.baked.write_camera(queue, self.frame_host_vp, [self.key.0, self.key.1]);
            return;
        }
        if self.show_atmosphere && self.baked.update(queue, encoder, self.last_scene, self.settings)
        {
            self.baked.write_camera(queue, self.frame_host_vp, [self.key.0, self.key.1]);
            return;
        }
        self.baked.active = false;

    }
    pub fn apply_scene(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        resolve: Option<&wgpu::TextureView>,
        depth: &wgpu::TextureView,
        shadows: bool,
        // Sky-portal depth and 1 / portal scale (r_cloudPortalDepth): merged into
        // the copy the cloud march reads, after lighting so portal terrain is not
        // lit as if it were world geometry.
        portal: Option<(&wgpu::TextureView, f32)>,
        moon_light: Option<([f32; 3], f32)>,
        moon_csm: Option<(&wgpu::TextureView, &wgpu::Sampler, &wgpu::Buffer)>,
        world_mask: (&wgpu::TextureView, &wgpu::TextureView, bool, Option<&wgpu::TextureView>),
        // Shared live model lighting in Baked and Realtime. This does not
        // require a fullscreen color/depth copy in Baked.
        model_sky: Option<(&wgpu::Buffer, u64, f32, bool)>,
        // r_skyWorldGainMode calibration shared by the fullscreen pass and models.
        gain: [f32; 4],
        // The relight environment when another sky owns it (Ponlai); else this sky's.
        lighting: Option<&blue_water_sky::EnvironmentMap>,
        _profiler: Option<&mut GpuProfiler>,
    ) -> bool {
        let lighting = lighting.unwrap_or(self.sky.environment());
        let flash = if self.settings.weather_backend == 1 {
            self.weather.light().flash
        } else {
            0.0
        };
        let world_strength = self.settings.world_lighting;
        let models_lit = if let Some((buffer, offset, strength, isolation)) = model_sky {
            self.scene.model_sky_light(queue, encoder, lighting, strength, isolation, moon_light, (buffer, offset), gain);
            true
        } else { false };
        let native_clouds = self.clouds_active && !self.clouds.panorama_serving();
        let scene_lighting = self.frame_camera.is_some()
            && (world_strength > 0.0 || (self.clouds_active && shadows) || flash > 0.0);
        // The 1x path retains the original scene-color capture. With MSAA,
        // the lighting pass blends gain into the actual samples, so the
        // nearest-sample color copy must not replace their coverage.
        if scene_lighting && self.scene.copy.key.2 == 1 {
            self.scene.copy.capture(device, encoder, color, depth);
        } else if scene_lighting || native_clouds {
            self.scene.copy.capture_depth(device, encoder, color, depth);
        }
        if let Some(camera) = &self.frame_camera {
            // Models already consume the shared sky gain in their shaders.
            if scene_lighting {
                self.scene.light(
                    device,
                    queue,
                    encoder,
                    camera,
                    lighting,
                    &self.clouds,
                    color,
                    resolve,
                    world_strength,
                    shadows && self.clouds_active,
                    flash,
                    moon_light,
                    moon_csm,
                    world_mask,
                    models_lit,
                    gain,
                );
            }
        }
        if native_clouds {
            if let (Some(camera), Some((portal_depth, inverse_scale))) = (&self.frame_camera, portal) {
                self.scene
                    .merge_portal_depth(device, queue, encoder, camera, portal_depth, inverse_scale);
            }
            self.clouds.encode_march(
                device,
                encoder,
                &self.sky,
                Some((&self.scene.copy.depth, self.scene.depth_key)),
            );
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("native clouds against opaque depth"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.scene.overlay,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                crate::renderer::tile_probe_scissor_surface(&mut pass);
                self.clouds.draw_composite(&mut pass);
            }
            if self.settings.cloud_composite {
                self.scene
                    .blit(device, encoder, &self.scene.overlay, color, resolve, true);
            }
        }
        models_lit
    }
    /// Lightning's current flash (a multiple of the sky's light), 0 without native weather.
    /// Render-space height of the cloud frame's y = 0 (sea plane minus the reference drop).
    pub(in crate::renderer) fn map_height(&self) -> f32 {
        self.map_height
    }
    pub fn flash(&self) -> f32 {
        if self.settings.weather_backend == 1 { self.weather.light().flash } else { 0.0 }
    }
    pub fn set_server_time_ms(&mut self, time: Option<i64>, anchor: [f32; 2]) {
        // The preview deliberately retains the original diagnostic path.
        let origin = math::Vec3::new(
            anchor[0] / crate::ocean::OCEAN_UNITS_PER_METER,
            0.0,
            anchor[1] / crate::ocean::OCEAN_UNITS_PER_METER,
        );
        self.weather.set_server_time_ms(if self.settings.strike_preview { None } else { time }, origin);
    }

    pub fn take_thunder(&mut self) -> Vec<::blue_water_clouds::lightning::Thunder> {
        std::mem::take(&mut self.weather.thunder)
    }
    pub fn adapt_exposure(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder,
        scene: &wgpu::TextureView, state: &wgpu::Buffer, settings: &wgpu::Buffer) {
        self.exposure.encode(device, encoder, self.sky.environment(), scene, state, settings);
    }
    pub fn draw_weather(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        resolve: Option<&wgpu::TextureView>,
        depth: &wgpu::TextureView,
        motion: Option<&wgpu::TextureView>,
    ) {
        if self.settings.weather_backend != 1 {
            return;
        }
        self.scene.copy.capture(device, encoder, color, depth);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("original Blue Water rain splashes and lightning"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.scene.copy.color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.scene.copy.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            crate::renderer::tile_probe_scissor_surface(&mut pass);
            self.weather.draw(&mut pass, self.sky.bind_group());
        }
        if let Some(motion) = motion {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("native weather temporal rejection"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {view:motion,depth_slice:None,resolve_target:None,
                    ops:wgpu::Operations {load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}})],
                depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment {view:&self.scene.copy.depth,
                    depth_ops:Some(wgpu::Operations {load:wgpu::LoadOp::Load,store:wgpu::StoreOp::Store}),stencil_ops:None}),
                ..Default::default()
            });
            crate::renderer::tile_probe_scissor_surface(&mut pass);
            self.weather.draw_reactive(&mut pass, self.sky.bind_group(),
                &self.weather_reactive.as_ref().expect("prepared native weather").0);
        }
        if self.weather_post.encode(
            device,
            queue,
            encoder,
            self.sky.bind_group(),
            &self.scene.copy.color,
            &self.scene.copy.depth,
            &self.scene.overlay,
        ) {
            self.scene
                .blit(device, encoder, &self.scene.overlay, color, resolve, false);
        } else {
            self.scene.blit(
                device,
                encoder,
                &self.scene.copy.color,
                color,
                resolve,
                false,
            );
        }
    }
    pub fn weather_eye(&self) -> Option<[f32; 3]> {
        self.frame_camera.as_ref().map(|camera| camera.position)
    }
    pub fn set_sea_heights(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, heights: Option<wgpu::TextureView>) {
        if self.sea_heights != heights {
            self.weather.set_sea_heights(device, heights.as_ref().map(|view|
                (view, blue_water_gpu::rain_heights::SPAN)));
            self.weather.upload_splash_surface(queue);
            self.sea_heights = heights;
        }
    }
    pub fn apply_opaque_air(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        color: &wgpu::TextureView,
        resolve: Option<&wgpu::TextureView>,
        depth: &wgpu::TextureView,
        roof: &(wgpu::TextureView, [f32; 4]),
    ) {
        if self.show_atmosphere {
            if let Some(camera) = &self.frame_camera {
                self.air_composite
                    .draw(device, queue, encoder, camera, color, resolve, depth, &self.aerial, roof, self.map_height, self.air_sun);
            }
        }
    }
    pub fn bind<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) -> bool {
        if !self.baked.active { return false; }
        if self.clouds.panorama_enabled() {
            if let Some((_, group)) = self.clouds.panorama_display() {
                if self.baked.bind_panorama(pass, group, false) { return true; }
            }
        }
        self.baked.bind(pass, &self.sky);
        true
    }
}

// The cached visible sky is separate from Blue Water's *lighting* environment
// map, which is too low-resolution and prefiltered to preserve celestial detail.
// As in JKA's independent outerbox face images, the unimportant downward face
// can have a different resolution. Five r_picmip-scaled array layers + one
// fixed 2x2 texture preserve the independent -Y allocation.
// No alpha is needed: the baked radiance is HDR RGB, sampled as .rgb.
fn baked_sky_color_format(device: &wgpu::Device) -> wgpu::TextureFormat {
    if device.features().contains(wgpu::Features::RG11B10UFLOAT_RENDERABLE) {
        wgpu::TextureFormat::Rg11b10Ufloat
    } else {
        wgpu::TextureFormat::Rgba16Float
    }
}

const BAKED_SKY_FACE_BASE_SIZE: u32 = 2048;
const BAKED_SKY_DOWN_SIZE: u32 = 2;

// Same dimension-halving policy as map textures: r_picmip=0 preserves 2K,
// r_picmip=1 yields 1K, etc. Keep 2x2 as the minimum useful sky face.
pub(in crate::renderer) fn baked_sky_face_size(picmip: u32) -> u32 {
    (BAKED_SKY_FACE_BASE_SIZE >> picmip.min(16)).max(BAKED_SKY_DOWN_SIZE)
}

fn baked_face_sky_view(face: u32, size: u32) -> SkyView {
    let forward = match face {
        0 => math::Vec3::X,
        1 => math::Vec3::NEG_X,
        2 => math::Vec3::Y,
        3 => math::Vec3::NEG_Y,
        4 => math::Vec3::Z,
        _ => math::Vec3::NEG_Z,
    };
    // Blue Water reads forward from local -Z (SkyView::forward), not +Z.
    // A reversed basis clamps pixel_along to 0.2 on the ENTIRE captured face,
    // shrinking catalogue stars to 0.2^1.5 of their intended texel footprint.
    // Use its own camera constructor so stars, sun and moon get the fixed
    // 90-degree face's angular sampling, including the off-axis correction.
    // cube_direction supplies the texel directions; camera roll is immaterial.
    // Sea level is a stable reference, independent of the player's position.
    SkyView::looking_at(math::Vec3::ZERO, forward, 90.0, [size.max(1); 2])
}

#[derive(Clone, Copy, PartialEq)]
struct SkyBakeKey {
    scene: SkyScene,
    visibility: f32,
    night_sky: f32,
    sun_size: f32,
    moon_size: f32,
    moon_intensity: f32,
    moon_intensity_custom: bool,
}

struct BakedSkyCube {
    // Five picmip-scaled faces in a D2 array, plus a genuine 2x2 -Y face.
    // The display shader reconstructs cube face UVs from the viewing direction.
    _texture: wgpu::Texture,
    faces: [wgpu::TextureView; 5],
    _down_texture: wgpu::Texture,
    down_face: wgpu::TextureView,
    face_array: wgpu::TextureView,
    face_size: u32,
    picmip: u32,
    bake_pipeline: wgpu::RenderPipeline,
    display_pipeline: wgpu::RenderPipeline,
    /// The same BSP sky draw evaluating the dome per pixel (`SKY_LIVE`), as upstream's live dome.
    live_pipeline: Option<wgpu::RenderPipeline>,
    pipeline_layout: wgpu::PipelineLayout,
    key: (u32, u32, u32, wgpu::TextureFormat),
    /// This frame draws `live_pipeline`: the sky time is changing, so nothing is baked.
    live: bool,
    display_layout: wgpu::BindGroupLayout,
    panorama_pipeline: Option<wgpu::RenderPipeline>,
    /// `panorama_pipeline` draws clouds only (authored JKA sky) rather than the cached sky + clouds.
    panorama_clouds_only: bool,
    screen_camera: wgpu::Buffer,
    portal_camera: wgpu::Buffer,
    screen_group: wgpu::BindGroup,
    portal_group: wgpu::BindGroup,
    last_key: Option<SkyBakeKey>,
    active: bool,
    bake_skies: Vec<Sky>,
}
impl BakedSkyCube {
    fn new(device: &wgpu::Device, key: (u32, u32, u32, wgpu::TextureFormat),
           bake_pipeline: wgpu::RenderPipeline, sky: &Sky, bake_skies: Vec<Sky>, picmip: u32,
           baked_format: wgpu::TextureFormat) -> Self {
        let face_size = baked_sky_face_size(picmip);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Blue Water clear-sky baked five-face array"),
            size: wgpu::Extent3d {
                width: face_size,
                height: face_size,
                depth_or_array_layers: 5,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: baked_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let faces = std::array::from_fn(|face| texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Blue Water baked high-res sky face"),
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: face as u32,
            array_layer_count: Some(1),
            ..Default::default()
        }));
        let face_array = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Blue Water baked high-res sky array sampler"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            base_array_layer: 0,
            array_layer_count: Some(5),
            ..Default::default()
        });
        let down_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Blue Water clear-sky down face 2x2"),
            size: wgpu::Extent3d {
                width: BAKED_SKY_DOWN_SIZE,
                height: BAKED_SKY_DOWN_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: baked_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let down_face = down_texture.create_view(&Default::default());
        rverbose!(1, "[BLUE WATER SKY BAKE] cached face format: {baked_format:?} (r_picmip {picmip})");
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Blue Water sky cube linear filter"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        // Each camera is two mat4s plus a vec4 viewport (144 bytes).
        let camera_buffer = |label| device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label), size: 144,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let screen_camera = camera_buffer("Blue Water baked sky camera");
        let portal_camera = camera_buffer("Blue Water baked sky portal camera");
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Blue Water baked sky display layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false, min_binding_size: None,
                    }, count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    }, count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    }, count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let make_group = |camera: &wgpu::Buffer, label| device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label), layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: camera.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&face_array) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&down_face) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let screen_group = make_group(&screen_camera, "Blue Water baked sky display");
        let portal_group = make_group(&portal_camera, "Blue Water baked portal display");
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Blue Water baked sky BSP pipeline layout"),
            bind_group_layouts: &[Some(&layout), Some(sky.bind_group_layout())], immediate_size: 0,
        });
        let display_pipeline = Self::sky_pipeline(device, &pipeline_layout, key, false);
        Self {
            _texture: texture, faces, _down_texture: down_texture, down_face, face_array,
            face_size, picmip,
            bake_pipeline, display_pipeline, live_pipeline: None, pipeline_layout, key, live: false, display_layout: layout, panorama_pipeline: None, panorama_clouds_only: false, screen_camera, portal_camera,
            screen_group, portal_group, last_key: None, active: false, bake_skies,
        }
    }
    /// The BSP sky draw: the baked faces, or (`live`) the dome per pixel. Same layout and states.
    fn sky_pipeline(device: &wgpu::Device, pipeline_layout: &wgpu::PipelineLayout,
                    key: (u32, u32, u32, wgpu::TextureFormat), live: bool) -> wgpu::RenderPipeline {
        let mut defs = vec![("SKY_SDR", ::blue_water_sky::host_shader_defs::sdr_scene(key.3))];
        if live { defs.push(("SKY_LIVE", ::blue_water_sky::host_shader_defs::flag())); }
        let shader = ::blue_water_sky::shaders::shader_module_with(
            device, include_str!("blue_water_sky_cached.wgsl"),
            "jka/blue_water_sky_cached.wgsl", &[], &defs,
        );
        let cache = crate::pipeline_cache::get();
        let desc = wgpu::RenderPipelineDescriptor {
            label: Some(if live { "Blue Water live BSP sky" } else { "Blue Water baked cubemap BSP sky" }),
            layout: Some(pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader, entry_point: Some("sky_mask"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<GpuVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0, shader_location: 0,
                    }],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader, entry_point: Some("sky_color"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: key.3,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::renderer::depth_format(), depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(), bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: key.2, ..Default::default() },
            multiview_mask: None, cache: cache.as_ref(),
        };
        // Slang stages, as the panorama; the WGSL descriptor above is only the loader's fallback.
        let slang = super::blue_water_slang::host_sky(live, key.3 != wgpu::TextureFormat::Rgba16Float);
        crate::renderer::models::native::render(device, crate::renderer::models::native::Recipe {
            tidewater: false, vertex: &slang, fragment: &slang,
            groups: &[&[0, 1, 2, 3], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]],
        }, &desc)
    }
    /// Built on first live use, not at load: most sessions never change the sky time.
    fn ensure_live_pipeline(&mut self, device: &wgpu::Device) {
        if self.live_pipeline.is_none() {
            self.live_pipeline = Some(Self::sky_pipeline(device, &self.pipeline_layout, self.key, true));
        }
    }
    fn ensure_panorama_pipeline(&mut self, device: &wgpu::Device, key: (u32,u32,u32,wgpu::TextureFormat), clouds: &wgpu::BindGroupLayout, clouds_only: bool) {
        if self.panorama_pipeline.is_some() && self.panorama_clouds_only == clouds_only { return; }
        self.panorama_clouds_only = clouds_only;
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Blue Water panorama BSP layout"), bind_group_layouts: &[Some(&self.display_layout), Some(clouds)], immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("Blue Water panorama fallback"),
            source: wgpu::ShaderSource::Wgsl(include_str!("blue_water_sky_panorama.wgsl").into()) });
        let pipeline_cache = crate::pipeline_cache::get();
        let desc = wgpu::RenderPipelineDescriptor {
            label: Some("Blue Water panorama BSP sky"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader, entry_point: Some("sky_mask"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<GpuVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0, shader_location: 0,
                    }],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader, entry_point: Some(if clouds_only { "sky_clouds" } else { "sky_color" }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: key.3,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::renderer::depth_format(), depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(), bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: key.2, ..Default::default() },
            multiview_mask: None, cache: pipeline_cache.as_ref(),
        };
        let slang = include_str!(concat!(env!("OUT_DIR"), "/djk_slang/sky_weather/blue_water_sky_panorama.slang"));
        self.panorama_pipeline = Some(crate::renderer::models::native::render(device,
            crate::renderer::models::native::Recipe { tidewater: false, vertex: slang, fragment: slang, groups: &[&[0,1,2,3], &[0,1,2,3]] }, &desc));
    }
    fn bind_panorama<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, group: &'a wgpu::BindGroup, portal: bool) -> bool {
        let Some(pipeline) = &self.panorama_pipeline else { return false; };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, if portal { &self.portal_group } else { &self.screen_group }, &[]);
        pass.set_bind_group(1, group, &[]);
        true
    }
    fn write_camera_buffer(queue: &wgpu::Queue, buffer: &wgpu::Buffer,
                           vp: glam::Mat4, size: [u32; 2]) {
        let mut uniforms = [0.0f32; 36];
        uniforms[..16].copy_from_slice(&vp.to_cols_array());
        uniforms[16..32].copy_from_slice(&vp.inverse().to_cols_array());
        uniforms[32] = size[0].max(1) as f32;
        uniforms[33] = size[1].max(1) as f32;
        queue.write_buffer(buffer, 0, bytemuck::cast_slice(&uniforms));
    }
    fn write_camera(&self, queue: &wgpu::Queue, vp: glam::Mat4, size: [u32; 2]) {
        Self::write_camera_buffer(queue, &self.screen_camera, vp, size);
    }
    fn write_portal_camera(&self, queue: &wgpu::Queue, vp: glam::Mat4, size: [u32; 2]) {
        Self::write_camera_buffer(queue, &self.portal_camera, vp, size);
    }
    /// Only the sky configuration participates in cache invalidation.
    /// Camera position, orientation, FOV and player movement must never
    /// regenerate the six world-space sky faces.
    fn bake_key(scene: Option<SkyScene>, settings: crate::blue_water_environment::Settings) -> Option<SkyBakeKey> {
        Some(SkyBakeKey {
            scene: scene?,
            visibility: settings.visibility,
            night_sky: settings.night_sky,
            sun_size: settings.sun_size,
            moon_size: settings.moon_size,
            moon_intensity: settings.effective_moon_intensity(),
            moon_intensity_custom: settings.moon_intensity_custom,
        })
    }
    fn update(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder,
              scene: Option<SkyScene>, settings: crate::blue_water_environment::Settings) -> bool {
        let Some(scene) = scene else { self.active = false; return false; };
        let Some(key) = Self::bake_key(Some(scene), settings) else { return false; };
        // Active selects this frame's draw path, not texture validity. Indoor
        // sky suppression and live-mode comparisons must retain the capture.
        // Only the first use or changed sky inputs require another bake.
        if self.last_key != Some(key) {
            for bake_sky in &mut self.bake_skies {
                bake_sky.apply(&scene);
                bake_sky.set_weather_haze(::blue_water_sky::haze::Haze::new(
                    settings.visibility as f64,
                    settings.altitude.max(0.0) as f64,
                ));
                bake_sky.set_night_sky_brightness(settings.night_sky);
                bake_sky.set_disc_scales(settings.sun_size, settings.moon_size);
                bake_sky.set_moonlight(Some(f64::from(settings.effective_moon_intensity()
                    / crate::blue_water_environment::Settings::FULL_MOON_WORLD_INTENSITY)));
                // Freeze twinkle at a reproducible phase. Celestial positions
                // come from scene, which remains part of the invalidation key.
                bake_sky.seek(0.0);
            }
            // Bake each face from its own dedicated headless sky instance.
            // This keeps all six sky-table updates and bound resources separate
            // from the live player view and from each other.
            for face_index in 0..6 {
                let size = if face_index == 3 { BAKED_SKY_DOWN_SIZE } else { self.face_size };
                let face_view = baked_face_sky_view(face_index as u32, size);
                let bake_sky = &mut self.bake_skies[face_index];
                bake_sky.update_tables(queue, encoder, &face_view, 0.0);
                // The array skips cube face 3 (-Y): layers are +X,-X,+Y,+Z,-Z.
                let view = if face_index == 3 {
                    &self.down_face
                } else {
                    &self.faces[if face_index < 3 { face_index } else { face_index - 1 }]
                };
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Blue Water bake sky cube face"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view, depth_slice: None, resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(&self.bake_pipeline);
                pass.set_bind_group(1, bake_sky.bind_group(), &[]);
                pass.draw(0..3, face_index as u32..face_index as u32 + 1);
            }
            self.last_key = Some(key);
            rverbose!(1, "[BLUE WATER SKY BAKE] refreshed 5 x {}x{} + down {}x{} (r_picmip {}; first capture or sky inputs changed)",
                self.face_size, self.face_size, BAKED_SKY_DOWN_SIZE, BAKED_SKY_DOWN_SIZE, self.picmip);
        }
        self.active = true;
        true
    }
    fn bind<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, sky: &'a Sky) {
        pass.set_bind_group(1, sky.bind_group(), &[]);
        pass.set_pipeline(self.live_pipeline.as_ref().filter(|_| self.live).unwrap_or(&self.display_pipeline));
        pass.set_bind_group(0, &self.screen_group, &[]);
    }
    fn bind_portal<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, sky: &'a Sky) {
        pass.set_bind_group(1, sky.bind_group(), &[]);
        pass.set_pipeline(self.live_pipeline.as_ref().filter(|_| self.live).unwrap_or(&self.display_pipeline));
        pass.set_bind_group(0, &self.portal_group, &[]);
    }
}

/// Translate final vendor layers, rather than rebasing authored inputs and leaving implicit layers behind.
fn rebased_cloud_layers(scene: &SkyScene, rain_shafts: bool, reference_drop: f32) -> ::blue_water_clouds::layers::Layers {
    let mut layers = ::blue_water_clouds::weathers::layers(scene, rain_shafts);
    for layer in &mut layers.0 {
        layer.altitude += reference_drop;
    }
    layers
}

#[cfg(test)]
mod native_tests {
    use super::*;
    #[test]
    fn cached_sky_cameras_keep_catalogue_stars_at_face_resolution() {
        let axes = [math::Vec3::X, math::Vec3::NEG_X, math::Vec3::Y,
                    math::Vec3::NEG_Y, math::Vec3::Z, math::Vec3::NEG_Z];
        for (face, direction) in axes.into_iter().enumerate() {
            for size in [2048, 1024, 512, 2] {
                let view = baked_face_sky_view(face as u32, size);
                // Exercise Blue Water's -Z forward convention and view_scale,
                // which drive celestial::pixel_along and the catalogue PSF.
                let forward = view.camera_to_world.transform_vector3(math::Vec3::NEG_Z).normalize();
                let facing = direction.dot(forward).max(0.2);
                let (pixel, gain) = ::blue_water_sky::state::view_scale(
                    1.0 / f64::from(view.projection.y_axis.y), f64::from(size));
                let center_pixel = pixel * f64::from(facing.powf(1.5));
                assert!((center_pixel - 2.0 / f64::from(size)).abs() < 1e-7,
                        "face {face}: stars must span the capture texels, not the off-axis minimum");
                assert_eq!(gain, 1.0, "a face must not inherit player zoom gain");
                assert_eq!(view.position, math::Vec3::ZERO);
            }
        }
    }

    #[test]
    fn cached_sky_face_dimensions_obey_picmip() {
        for (picmip, expected) in [(0, 2048), (1, 1024), (2, 512),
                                   (3, 256), (4, 128), (10, 2), (16, 2)] {
            assert_eq!(baked_sky_face_size(picmip), expected);
        }
    }

    #[test]
    fn aerial_reuse_window_expires_and_rejects_rewinds() {
        assert!(aerial_reuse_time_valid(5.0, 5.0));
        assert!(aerial_reuse_time_valid(5.0, 5.01));
        assert!(!aerial_reuse_time_valid(5.0, 5.02));
        assert!(!aerial_reuse_time_valid(5.0, 4.9));
        assert!(!aerial_reuse_time_valid(f32::NAN, 5.0));
    }

    #[test]
    fn cloud_altitude_experiment_preserves_world_heights_for_all_generated_layers() {
        for altitude in [200.0f32, 0.0, -200.0, -1000.0] {
            for high_genus in [0, 1, 2, 3] {
                for fog in [0.0, 1.0] {
                    let settings = crate::blue_water_environment::Settings {
                        altitude, high_genus, weather_backend: 1, rain: 1.0, fog,
                        ..Default::default()
                    };
                    let scene = settings.scene(40.0, 0.0, 255.0, 0.5, [0.0; 2], true);
                    let drop = (-altitude).max(0.0);
                    let authored = ::blue_water_clouds::weathers::layers(&scene, true);
                    let native = rebased_cloud_layers(&scene, true, drop);
                    for (original, converted) in authored.0.iter().zip(native.0.iter()) {
                        assert!((converted.altitude - drop - original.altitude).abs() < 0.001);
                        assert_eq!(converted.height, original.height);
                        assert_eq!(converted.coverage, original.coverage);
                    }
                    if high_genus != 0 {
                        assert_eq!(native.0[2].altitude - drop, settings.high_altitude);
                    }
                    if fog == 0.0 {
                        assert!((native.0[0].altitude - drop - altitude).abs() < 0.001);
                        assert!((native.0[3].altitude + native.0[3].height - native.0[0].altitude).abs() < 0.001);
                    }
                }
            }
        }
    }

    #[test]
    fn native_atmosphere_depth_msaa_weather_and_history() {
        futures_lite::future::block_on(async {
            let instance = wgpu::Instance::default();
            let adapter = instance
                .request_adapter(&Default::default())
                .await
                .expect("GPU adapter");
            let (device, queue) = adapter
                .request_device(&wgpu::DeviceDescriptor {
                    required_limits: adapter.limits(),
                    ..Default::default()
                })
                .await
                .expect("GPU device");
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            for samples in [1, 4] {
              for (clouds, weather, aerial, format) in [
                  (false, false, true, wgpu::TextureFormat::Rgba16Float),
                  (false, false, true, wgpu::TextureFormat::Bgra8UnormSrgb),
                  (true, false, false, wgpu::TextureFormat::Rgba16Float),
                  (true, false, false, wgpu::TextureFormat::Bgra8UnormSrgb),
                  (true, false, true, wgpu::TextureFormat::Bgra8UnormSrgb),
                  (true, true, true, wgpu::TextureFormat::Rgba16Float),
              ] {
                // Odd dimensions catch aspect and rounded-up cloud/depth coordinates.
                let key = (65, 33, samples, format);
                let texture = |format, samples| {
                    device
                        .create_texture(&wgpu::TextureDescriptor {
                            label: Some("native scene fixture"),
                            size: wgpu::Extent3d {
                                width: key.0,
                                height: key.1,
                                depth_or_array_layers: 1,
                            },
                            mip_level_count: 1,
                            sample_count: samples,
                            dimension: wgpu::TextureDimension::D2,
                            format,
                            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                                | wgpu::TextureUsages::TEXTURE_BINDING,
                            view_formats: &[],
                        })
                        .create_view(&Default::default())
                };
                let color = texture(key.3, samples);
                let depth = texture(wgpu::TextureFormat::Depth32Float, samples);
                let motion = texture(wgpu::TextureFormat::Rg16Float, 1);
                let roof = (device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("native air no-roof fixture"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1, sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba32Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
                }).create_view(&Default::default()), [0.0; 4]);
                let resolved = texture(key.3, 1);
                let resolve = (samples > 1).then_some(&resolved);
                let camera = Camera::new([0., 800., 0.], 0.);
                let settings = crate::blue_water_environment::Settings {
                    quality: 0,
                    cloud_quality: 0,
                    // Exercise the live volumetric composite, not panorama capture.
                    cloud_impostors: false,
                    weather_backend: u8::from(weather),
                    rain: 1.,
                    rain_speed: 2.,
                    world_lighting: 1.0,
                    ..Default::default()
                };
                let config = AtmosphereConfig { target: key, quality: settings.quality, cloud_quality: settings.cloud_quality,
                    clouds, weather, aerial, picmip: 0 };
                let mut atmosphere = AtmosphereRenderer::build(&device, &queue, config, settings);
                assert_eq!(atmosphere.weather_reactive.is_some(), weather);
                for frame in 0..8 {
                    let scale = [1.0, 0.75, 0.5, 0.25][frame / 2];
                    let mut encoder = device.create_command_encoder(&Default::default());
                    if frame == 1 && weather {
                        // Exercise the shaped bolt draw beyond JKA's map far
                        // plane, in addition to the ordinary cloud flash path.
                        let target = camera.position / crate::ocean::OCEAN_UNITS_PER_METER
                            + camera.forward() * 2600.0;
                        atmosphere.weather.force_strike(
                            &queue,
                            math::Vec3::from_array(target.to_array()),
                            0.006,
                            ::blue_water_clouds::lightning::StrikeKind::Ground,
                            7,
                        );
                    }
                    atmosphere.prepare(
                        &device,
                        &queue,
                        &mut encoder,
                        None,
                        false,
                        key,
                        &camera,
                        [0.; 2],
                        1. + frame as f32 / 60.,
                        [0.3, 0.8, 0.2],
                        0.,
                        aerial,
                        clouds,
                        0.5,
                        [100., 45.],
                        settings,
                        scale,
                        255.,
                        1. / 60.,
                        false,
                    );
                    if clouds {
                        let expected = [key.0, key.1].map(|v| (v as f32 * scale).ceil());
                        assert_eq!(&atmosphere.clouds.uniforms().screen[..2], &expected);
                        assert_eq!(&atmosphere.clouds.uniforms().viewport[..2], &[key.0 as f32, key.1 as f32]);
                        assert_eq!(atmosphere.clouds.uniforms().frame[3], (frame % 2) as f32,
                            "resizing drops cloud history once; unchanged sizes keep it");
                    }
                    if frame % 2 == 1 && clouds {
                        assert_eq!(
                            atmosphere.clouds.uniforms().frame[3],
                            1.,
                            "cloud history survives unchanged enable state"
                        );
                        assert!(
                            !atmosphere.clouds.marched_whole(),
                            "live frames use the quarter-resolution reconstruction"
                        );
                    }
                    atmosphere.render_image(&device, &queue, &mut encoder, None);
                    {
                        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &color,
                                depth_slice: None,
                                resolve_target: resolve,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color {
                                        r: 0.3,
                                        g: 0.4,
                                        b: 0.5,
                                        a: 1.,
                                    }),
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            depth_stencil_attachment: Some(
                                wgpu::RenderPassDepthStencilAttachment {
                                    view: &depth,
                                    depth_ops: Some(wgpu::Operations {
                                        load: wgpu::LoadOp::Clear(0.25),
                                        store: wgpu::StoreOp::Store,
                                    }),
                                    stencil_ops: None,
                                },
                            ),
                            ..Default::default()
                        });
                    }
                    atmosphere.apply_scene(
                        &device,
                        &queue,
                        &mut encoder,
                        &color,
                        resolve,
                        &depth,
                        true,
                        None,
                        None,
                        None,
                        (&roof.0, &motion, false, None),
                        None,
                        [0.0; 4],
                        None,
                        None,
                    );
                    atmosphere.apply_opaque_air(
                        &device,
                        &queue,
                        &mut encoder,
                        &color,
                        resolve,
                        &depth,
                        &roof,
                    );
                    atmosphere.draw_weather(&device, &queue, &mut encoder, &color, resolve, &depth, Some(&motion));
                    queue.submit(Some(encoder.finish()));
                    device
                        .poll(wgpu::PollType::Wait {
                            submission_index: None,
                            timeout: None,
                        })
                        .unwrap();
                }
                if clouds {
                    for debug in 0..=5 {
                        let settings = crate::blue_water_environment::Settings {
                            cloud_debug: debug, cloud_freeze: true, cloud_shadow_mode: debug % 2,
                            cloud_shadow_far: 60_000.0, cloud_far_step_scale: 2.0, cloud_sun_steps: 0,
                            cloud_composite: debug != 1, cloud_altitude_rebase: true, altitude: -200.0,
                            ..settings
                        };
                        let mut encoder = device.create_command_encoder(&Default::default());
                        atmosphere.prepare(&device, &queue, &mut encoder, None, false,
                            key, &camera, [0.0; 2],
                            100.0 + f32::from(debug), [0.3, 0.8, 0.2], 0.0, aerial, true, 0.5,
                            [100.0, 45.0], settings, 0.5, 255.0, 1.0 / 60.0, false);
                        let uniforms = atmosphere.clouds.uniforms();
                        assert_eq!(uniforms.experiments, [f32::from(debug), f32::from(debug % 2), 2.0, 1.0]);
                        assert_eq!(uniforms.planes[1], camera.far_distance() / crate::ocean::OCEAN_UNITS_PER_METER);
                        assert_eq!(uniforms.planes[2], 60_000.0);
                        assert_eq!(uniforms.frame[3], 0.0, "each new diagnostic drops its history");
                        assert_eq!(atmosphere.clouds.layers().0[0].altitude, 0.0);
                        assert_eq!(Some(atmosphere.last_time), atmosphere.frozen_time);
                        atmosphere.render_image(&device, &queue, &mut encoder, None);
                        atmosphere.apply_scene(&device, &queue, &mut encoder, &color, resolve, &depth, true, None, None, None, (&roof.0, &motion, false, None), None, [0.0; 4], None, None);
                        queue.submit(Some(encoder.finish()));
                        device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
                    }
                }
              }
            }
            let error = scope.pop().await;
            assert!(error.is_none(), "native environment GPU validation: {error:?}");
        });
    }
}

#[cfg(test)]
mod native_sky_visibility_tests {
    use super::{AtmosphereConfig, native_sky_surface_visible};

    #[test]
    fn hiding_and_restoring_sky_reuses_lighting_resources() {
        let visible = AtmosphereConfig {
            target: (2560, 1440, 1, wgpu::TextureFormat::Bgra8UnormSrgb),
            quality: 2, cloud_quality: 4, clouds: false, weather: false,
            aerial: true, picmip: 3,
        };
        let hidden = AtmosphereConfig { aerial: false, ..visible };
        assert!(visible.supports(hidden), "vanilla/fastsky must retain the completed environment");
        assert!(visible.supports(visible), "restoring the dome must not rebuild lighting");
        assert!(hidden.same_lighting_resources(visible), "keep lighting during visible-sky preparation");
        assert!(!hidden.supports(visible), "a lighting-only resource still needs display pipelines");
        for incompatible in [
            AtmosphereConfig { target: (1280, 720, 1, visible.target.3), ..hidden },
            AtmosphereConfig { target: (2560, 1440, 4, visible.target.3), ..hidden },
            AtmosphereConfig { quality: 1, ..hidden },
            AtmosphereConfig { clouds: true, ..hidden },
            AtmosphereConfig { weather: true, ..hidden },
            AtmosphereConfig { picmip: 0, ..hidden },
        ] {
            assert!(!visible.supports(incompatible));
            assert!(!visible.same_lighting_resources(incompatible));
        }
    }

    #[test]
    fn flat_world_and_fastsky_never_display_the_physical_dome() {
        assert!(native_sky_surface_visible(1, 0, false));
        assert!(!native_sky_surface_visible(1, 0, true));
        assert!(!native_sky_surface_visible(1, 1, false));
        assert!(!native_sky_surface_visible(1, 1, true));
        assert!(!native_sky_surface_visible(0, 0, false));
    }
}
