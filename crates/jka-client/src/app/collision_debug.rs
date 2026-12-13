//! Session-only collision brush/leaf snapshot. Never do BSP I/O, polygon
//! clipping or per-mouse-report work on the game/input thread.
use super::App;
use crate::{renderer::RenderCommand, scene};
use jka_assets::bsp::DebugVolumeMesh;
use std::sync::mpsc::{self, Receiver, TryRecvError};

type ResultMesh = Result<(DebugVolumeMesh, String), String>;

#[derive(Default)]
pub(super) struct State {
    pub(super) mode: u8,
    requested: Option<(u64, String)>,
    pending: Option<Receiver<ResultMesh>>,
}

impl State {
    pub(super) fn invalidate(&mut self) {
        self.requested = None;
        // Old workers cannot publish to the next map/request.
        self.pending = None;
    }
}

impl App {
    pub(in crate::app) fn set_collision_debug_mode(&mut self, mode: u8) {
        self.collision_debug.mode = mode;
        self.collision_debug.invalidate();
        self.render_command(RenderCommand::SetCollisionDebugMesh { map_hash: 0, xray: false, mesh: None });
        if mode != 0 && !self.world_visibility_debug_allowed() {
            self.push_console_line("collision debug is available only offline or on a cheats-enabled server");
        }
    }

    pub(super) fn tick_collision_debug(&mut self) {
        let mode = self.collision_debug.mode;
        if mode == 0 { return; }
        let key = if self.loading.is_none() && !self.front_end && self.world_visibility_debug_allowed() {
            self.prepared_map_cache.as_ref().and_then(|cache| {
                (cache.map.map_hash != 0 && cache.label == self.initial_source.label())
                    .then(|| (cache.map.map_hash, cache.label.clone()))
            })
        } else { None };
        let Some(key) = key else {
            if self.collision_debug.requested.is_some() {
                self.collision_debug.invalidate();
                self.render_command(RenderCommand::SetCollisionDebugMesh { map_hash: 0, xray: false, mesh: None });
            }
            return;
        };
        if self.collision_debug.requested.as_ref() != Some(&key) {
            self.collision_debug.invalidate();
            self.render_command(RenderCommand::SetCollisionDebugMesh { map_hash: 0, xray: false, mesh: None });
            let (hash, _) = key.clone();
            self.collision_debug.requested = Some(key);
            let root = self.base.clone();
            let game = self.game.clone();
            let source = self.initial_source.clone();
            let allow = self.video.allow_asset_overrides;
            let eye = scene::jka_position(self.camera.position.to_array());
            let (tx, rx) = mpsc::channel();
            match std::thread::Builder::new().name("collision-debug".into()).spawn(move || {
                let result = scene::prepare_collision_debug(&root, game.as_deref(), &source, allow, hash, mode, eye);
                let _ = tx.send(result);
            }) {
                Ok(_) => {
                    self.collision_debug.pending = Some(rx);
                    self.push_console_line(format!("Collision debug: preparing mode {mode} at ({:.1} {:.1} {:.1})", eye[0], eye[1], eye[2]));
                }
                Err(error) => self.push_console_line(format!("Collision debug worker: {error}")),
            }
            return;
        }
        let Some(pending) = self.collision_debug.pending.as_ref() else { return };
        let result = match pending.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("collision debug worker stopped".into()),
        };
        self.collision_debug.pending = None;
        match result {
            Ok((mesh, info)) => {
                let hash = self.collision_debug.requested.as_ref().unwrap().0;
                self.push_console_line(format!("Collision debug: {info}; {} outline segments", mesh.line_indices.len() / 2));
                self.render_command(RenderCommand::SetCollisionDebugMesh { map_hash: hash, xray: mode != 1, mesh: Some(mesh) });
            }
            Err(error) => self.push_console_line(format!("Collision debug: {error}")),
        }
    }
}
