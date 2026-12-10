//! Periodic Delaunay source mesh, UV index and source-cache validation.
//!
//! Port of Big-Onche/Tesseract-Sauerbraten
//! 2840c2bb35e992056b2c925011ec9089e4084575 src_sauerract/renderer/hmm.cpp:
//! heightfield, edge, ownscircumcenter, findcandidate, triangulator,
//! generatesource, sourcemesh (setsample, builduvindex), queryuvindex,
//! clippingcandidates and validhmmcache, plus engine/texture.cpp
//! halvetexture/shifttexture/scaletexture for one byte per pixel.
//!
//! The HMM triangulation is derived from hmm by Michael Fogleman:
//! https://github.com/fogleman/hmm
//!
//! Copyright (C) 2019 Michael Fogleman
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.

use std::sync::atomic::{AtomicBool, Ordering};
use super::algorithm::HmmAlgorithm;

#[path = "source/breaklines.rs"]
mod breaklines;
#[path = "source/profile.rs"]
mod profile;
#[path = "source/structural.rs"]
mod structural;

pub(crate) type Uv = [f32; 2];
type Point = [i32; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StopReason {
    Error = 0,
    TriangleBudget = 1,
    Exact = 2,
    InvalidInput = 3,
    Breaklines = 4,
    Profile = 5,
    FeatureAligned = 6,
    RegularizedShapes = 7,
    PrimitivePrior = 8,
    StructuralAdaptive = 9,
}

impl StopReason {
    /// Upstream `stopname`.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Error => "error threshold",
            Self::TriangleBudget => "triangle budget",
            Self::Exact => "exact representation",
            Self::InvalidInput => "invalid input",
            Self::Breaklines => "straight bevel constraints",
            Self::Profile => "fitted straight strips",
            Self::FeatureAligned => "feature-aligned",
            Self::RegularizedShapes => "regularized shapes",
            Self::PrimitivePrior => "primitive prior",
            Self::StructuralAdaptive => "filtered upstream fallback",
        }
    }

    pub(super) fn from_word(word: u32) -> Option<Self> {
        match word {
            0 => Some(Self::Error),
            1 => Some(Self::TriangleBudget),
            2 => Some(Self::Exact),
            4 => Some(Self::Breaklines),
            5 => Some(Self::Profile),
            6 => Some(Self::FeatureAligned),
            7 => Some(Self::RegularizedShapes),
            8 => Some(Self::PrimitivePrior),
            9 => Some(Self::StructuralAdaptive),
            _ => None,
        }
    }

    fn fractional(self) -> bool {
        matches!(self, Self::FeatureAligned | Self::RegularizedShapes | Self::PrimitivePrior)
    }

    pub(super) fn valid_for(self, algorithm: HmmAlgorithm) -> bool {
        match self {
            Self::Error | Self::TriangleBudget | Self::Exact => true,
            Self::InvalidInput => false,
            Self::Breaklines | Self::Profile => algorithm == HmmAlgorithm::Breaklines,
            Self::FeatureAligned | Self::StructuralAdaptive => algorithm.structural(),
            Self::RegularizedShapes => algorithm == HmmAlgorithm::RegularizedShapes,
            Self::PrimitivePrior => algorithm == HmmAlgorithm::PrimitivePrior,
        }
    }
}

pub(crate) fn generate_for_algorithm(
    field: &Heightfield, algorithm: HmmAlgorithm, max_error: f32, max_triangles: i32,
) -> (StopReason, SourceMesh) {
    let experiment = match algorithm {
        HmmAlgorithm::Breaklines => generate_features(field, max_error, max_triangles),
        mode if mode.structural() => structural::generate(field, mode, max_error, max_triangles),
        _ => None,
    };
    experiment.unwrap_or_else(|| generate_source(field, max_error, max_triangles, None))
}

pub(super) fn valid_cached_mesh(geometry: &mut SourceMesh, width: i32, height: i32, stopped: StopReason) -> bool {
    if stopped.fractional() {
        structural::Tile::new(width, height).validate(geometry)
    } else {
        valid_cache(geometry, width, height, matches!(stopped, StopReason::Breaklines | StopReason::Profile))
    }
}

pub(super) fn generate_features(
    field: &Heightfield, max_error: f32, max_triangles: i32,
) -> Option<(StopReason, SourceMesh)> {
    if let Some(mesh) = profile::generate(field, max_error, max_triangles) {
        return Some((StopReason::Profile, mesh));
    }
    breaklines::generate_breaklines(field, max_error, max_triangles)
        .map(|mesh| (StopReason::Breaklines, mesh))
}

/// Upstream `heightfield::wrap` (C remainder, then shifted into the period).
pub(crate) fn wrap(coordinate: i32, period: i32) -> i32 {
    let remainder = coordinate % period;
    if remainder < 0 { remainder + period } else { remainder }
}

fn point_less(a: Point, b: Point) -> bool {
    a[0] < b[0] || (a[0] == b[0] && a[1] < b[1])
}

fn point_min(a: Point, b: Point) -> Point {
    // std::min returns the first argument unless the second is less.
    if point_less(b, a) { b } else { a }
}

pub(crate) struct Heightfield {
    pub width: i32,
    pub height: i32,
    pub values: Vec<f32>,
}

impl Heightfield {
    /// Upstream `imagefield` for an already extracted single-channel image.
    pub(crate) fn from_samples(samples: &[u8], width: i32, height: i32) -> Self {
        Self { width, height, values: samples.iter().map(|&value| f32::from(value) / 255.0).collect() }
    }

    fn wrap_point(&self, p: Point) -> Point {
        [wrap(p[0], self.width), wrap(p[1], self.height)]
    }

    fn offset(&self, p: Point) -> usize {
        let [x, y] = self.wrap_point(p);
        y as usize * self.width as usize + x as usize
    }

    fn at(&self, p: Point) -> f32 {
        self.values[self.offset(p)]
    }
}

fn edge(a: Point, b: Point, c: Point) -> i64 {
    i64::from(b[0] - c[0]) * i64::from(a[1] - c[1]) - i64::from(b[1] - c[1]) * i64::from(a[0] - c[0])
}

fn owns_circumcenter(a: Point, b: Point, c: Point, width: i32, height: i32) -> bool {
    // Assign whole faces by circumcenter. A face can extend into any adjoining repeat.
    let (bx, by) = (i64::from(b[0] - a[0]), i64::from(b[1] - a[1]));
    let (cx, cy) = (i64::from(c[0] - a[0]), i64::from(c[1] - a[1]));
    let (blen, clen) = (bx * bx + by * by, cx * cx + cy * cy);
    let denominator = 2 * (by * cx - bx * cy);
    let x = i64::from(a[0]) * denominator + by * clen - cy * blen;
    let y = i64::from(a[1]) * denominator + cx * blen - bx * clen;
    x >= 0 && x < i64::from(width) * denominator && y >= 0 && y < i64::from(height) * denominator
}

fn find_candidate(field: &Heightfield, p0: Point, p1: Point, p2: Point) -> (Point, f32) {
    let lo = [p0[0].min(p1[0]).min(p2[0]), p0[1].min(p1[1]).min(p2[1])];
    let hi = [p0[0].max(p1[0]).max(p2[0]), p0[1].max(p1[1]).max(p2[1])];
    let (mut w00, mut w01, mut w02) = (edge(p1, p2, lo), edge(p2, p0, lo), edge(p0, p1, lo));
    let (a01, b01) = (i64::from(p1[1] - p0[1]), i64::from(p0[0] - p1[0]));
    let (a12, b12) = (i64::from(p2[1] - p1[1]), i64::from(p1[0] - p2[0]));
    let (a20, b20) = (i64::from(p0[1] - p2[1]), i64::from(p2[0] - p0[0]));
    let area = edge(p0, p1, p2);
    if area == 0 {
        return ([0, 0], 0.0);
    }
    let z0 = field.at(p0);
    let z1 = (field.at(p1) - z0) / area as f32;
    let z2 = (field.at(p2) - z0) / area as f32;
    let mut max_error = 0.0_f32;
    let mut best: Point = [0, 0];
    for y in lo[1]..=hi[1] {
        let row = wrap(y, field.height) as usize * field.width as usize;
        // C++ integer division truncates toward zero, as Rust's does.
        let mut dx = 0_i64;
        if w00 < 0 && a12 > 0 { dx = dx.max(-w00 / a12); }
        if w01 < 0 && a20 > 0 { dx = dx.max(-w01 / a20); }
        if w02 < 0 && a01 > 0 { dx = dx.max(-w02 / a01); }
        let (mut w0, mut w1, mut w2) = (w00 + a12 * dx, w01 + a20 * dx, w02 + a01 * dx);
        let mut col = wrap(lo[0] + dx as i32, field.width) as usize;
        let mut inside = false;
        let mut x = lo[0] + dx as i32;
        while x <= hi[0] {
            if w0 >= 0 && w1 >= 0 && w2 >= 0 {
                inside = true;
                let error = (z0 + z1 * w1 as f32 + z2 * w2 as f32 - field.values[row + col]).abs();
                if error > max_error && w0 != area && w1 != area && w2 != area {
                    max_error = error;
                    best = [x, y];
                }
            } else if inside {
                break;
            }
            w0 += a12;
            w1 += a20;
            w2 += a01;
            col += 1;
            if col == field.width as usize { col = 0; }
            x += 1;
        }
        w00 += b12;
        w01 += b20;
        w02 += b01;
    }
    if best == p0 || best == p1 || best == p2 {
        max_error = 0.0;
    }
    (best, max_error)
}

struct Triangulator<'a> {
    field: &'a Heightfield,
    points: Vec<Point>,
    candidates: Vec<Point>,
    triangles: Vec<i32>,
    halfedges: Vec<i32>,
    queue_indexes: Vec<i32>,
    queue: Vec<i32>,
    pending: Vec<i32>,
    errors: Vec<f32>,
    occupied: Vec<bool>,
    hints: [i32; 9],
}

impl<'a> Triangulator<'a> {
    fn new(field: &'a Heightfield) -> Self {
        Self {
            field,
            points: Vec::new(),
            candidates: Vec::new(),
            triangles: Vec::new(),
            halfedges: Vec::new(),
            queue_indexes: Vec::new(),
            queue: Vec::new(),
            pending: Vec::new(),
            errors: Vec::new(),
            occupied: vec![false; field.values.len()],
            hints: [0; 9],
        }
    }

    fn queue_less(&self, i: usize, j: usize) -> bool {
        -self.errors[self.queue[i] as usize] < -self.errors[self.queue[j] as usize]
    }

    fn queue_swap(&mut self, i: usize, j: usize) {
        let (a, b) = (self.queue[i], self.queue[j]);
        self.queue[i] = b;
        self.queue[j] = a;
        self.queue_indexes[a as usize] = j as i32;
        self.queue_indexes[b as usize] = i as i32;
    }

    fn queue_up(&mut self, mut j: usize) {
        // (j - 1) / 2 truncates to zero for j == 0, which ends the loop upstream.
        while j > 0 {
            let i = (j - 1) / 2;
            if !self.queue_less(j, i) { break; }
            self.queue_swap(i, j);
            j = i;
        }
    }

    fn queue_down(&mut self, mut i: usize, count: usize) -> bool {
        let start = i;
        loop {
            let left = 2 * i + 1;
            if left >= count { break; }
            let right = left + 1;
            let child = if right < count && self.queue_less(right, left) { right } else { left };
            if !self.queue_less(child, i) { break; }
            self.queue_swap(i, child);
            i = child;
        }
        i > start
    }

    fn queue_push(&mut self, triangle: i32) {
        self.queue_indexes[triangle as usize] = self.queue.len() as i32;
        self.queue.push(triangle);
        self.queue_up(self.queue.len() - 1);
    }

    fn queue_pop_back(&mut self) -> i32 {
        let triangle = self.queue.pop().expect("queue is not empty");
        self.queue_indexes[triangle as usize] = -1;
        triangle
    }

    fn queue_remove(&mut self, triangle: i32) {
        let index = self.queue_indexes[triangle as usize];
        if index < 0 {
            if let Some(found) = self.pending.iter().position(|&pending| pending == triangle) {
                self.pending.swap_remove(found);
            }
            return;
        }
        let index = index as usize;
        let last = self.queue.len() - 1;
        if index != last {
            self.queue_swap(index, last);
            if !self.queue_down(index, last) {
                self.queue_up(index);
            }
        }
        self.queue_pop_back();
    }

    fn add_point(&mut self, p: Point) -> i32 {
        self.points.push(p);
        self.points.len() as i32 - 1
    }

    #[allow(clippy::too_many_arguments)]
    fn add_triangle(&mut self, a: i32, b: i32, c: i32, ab: i32, bc: i32, ca: i32, target: i32) -> i32 {
        let target = if target < 0 {
            let target = self.triangles.len() as i32;
            self.triangles.extend([a, b, c]);
            self.halfedges.extend([ab, bc, ca]);
            self.candidates.push([0, 0]);
            self.errors.push(0.0);
            self.queue_indexes.push(-1);
            target
        } else {
            let t = target as usize;
            self.triangles[t..t + 3].copy_from_slice(&[a, b, c]);
            self.halfedges[t..t + 3].copy_from_slice(&[ab, bc, ca]);
            target
        };
        if ab >= 0 { self.halfedges[ab as usize] = target; }
        if bc >= 0 { self.halfedges[bc as usize] = target + 1; }
        if ca >= 0 { self.halfedges[ca as usize] = target + 2; }
        self.pending.push(target / 3);
        target
    }

    fn legalize(&mut self, a: i32) {
        let b = self.halfedges[a as usize];
        if b < 0 { return; }
        let (a0, b0) = (a - a % 3, b - b % 3);
        let (al, ar) = (a0 + (a + 1) % 3, a0 + (a + 2) % 3);
        let (bl, br) = (b0 + (b + 2) % 3, b0 + (b + 1) % 3);
        let p0 = self.triangles[ar as usize];
        let pr = self.triangles[a as usize];
        let pl = self.triangles[al as usize];
        let p1 = self.triangles[bl as usize];
        let (pa, pb, pc, pp) = (
            self.points[p0 as usize],
            self.points[pr as usize],
            self.points[pl as usize],
            self.points[p1 as usize],
        );
        let (dx, dy) = (i64::from(pa[0] - pp[0]), i64::from(pa[1] - pp[1]));
        let (ex, ey) = (i64::from(pb[0] - pp[0]), i64::from(pb[1] - pp[1]));
        let (fx, fy) = (i64::from(pc[0] - pp[0]), i64::from(pc[1] - pp[1]));
        let (ap, bp, cp) = (dx * dx + dy * dy, ex * ex + ey * ey, fx * fx + fy * fy);
        let incircle = dx * (ey * cp - bp * fy) - dy * (ex * cp - bp * fx) + ap * (ex * fy - ey * fx);
        // Cocircular copies must choose the same diagonal regardless of insertion order.
        if incircle > 0 || (incircle == 0 && !point_less(point_min(pa, pp), point_min(pb, pc))) {
            return;
        }
        let (hal, har) = (self.halfedges[al as usize], self.halfedges[ar as usize]);
        let (hbl, hbr) = (self.halfedges[bl as usize], self.halfedges[br as usize]);
        self.queue_remove(a / 3);
        self.queue_remove(b / 3);
        let t0 = self.add_triangle(p0, p1, pl, -1, hbl, hal, a0);
        let t1 = self.add_triangle(p1, p0, pr, t0, har, hbr, b0);
        self.legalize(t0 + 1);
        self.legalize(t1 + 2);
    }

    fn flush(&mut self) {
        let mut i = 0;
        while i < self.pending.len() {
            let triangle = self.pending[i];
            i += 1;
            let base = triangle as usize * 3;
            let (a, b, c) = (self.triangles[base], self.triangles[base + 1], self.triangles[base + 2]);
            if a.min(b).min(c) < 4
                || !owns_circumcenter(
                    self.points[a as usize],
                    self.points[b as usize],
                    self.points[c as usize],
                    self.field.width,
                    self.field.height,
                )
            {
                continue;
            }
            let (location, error) =
                find_candidate(self.field, self.points[a as usize], self.points[b as usize], self.points[c as usize]);
            self.candidates[triangle as usize] = location;
            self.errors[triangle as usize] = error;
            self.queue_push(triangle);
        }
        self.pending.clear();
    }

    fn collinear(a: Point, b: Point, c: Point) -> bool {
        i64::from(b[1] - a[1]) * i64::from(c[0] - b[0]) == i64::from(c[1] - b[1]) * i64::from(b[0] - a[0])
    }

    fn contains_point(&self, triangle: i32, p: Point) -> bool {
        let base = triangle as usize * 3;
        let corner = |k: usize| self.points[self.triangles[base + k] as usize];
        edge(corner(1), corner(2), p) >= 0 && edge(corner(2), corner(0), p) >= 0 && edge(corner(0), corner(1), p) >= 0
    }

    fn find_triangle(&self, p: Point, mut hint: i32) -> i32 {
        let count = self.triangles.len() / 3;
        for _ in 0..count {
            let base = hint as usize * 3;
            let mut next = -1;
            for k in 0..3 {
                let a = self.points[self.triangles[base + k] as usize];
                let b = self.points[self.triangles[base + (k + 1) % 3] as usize];
                if edge(a, b, p) < 0 {
                    next = self.halfedges[base + k];
                    break;
                }
            }
            if next < 0 { break; }
            hint = next / 3;
        }
        if self.contains_point(hint, p) {
            return hint;
        }
        (0..count as i32).find(|&triangle| self.contains_point(triangle, p)).unwrap_or(-1)
    }

    fn split(&mut self, triangle: i32, p: Point) {
        self.queue_remove(triangle);
        let (e0, e1, e2) = (triangle * 3, triangle * 3 + 1, triangle * 3 + 2);
        let (p0, p1, p2) = (self.triangles[e0 as usize], self.triangles[e1 as usize], self.triangles[e2 as usize]);
        let pn = self.add_point(p);
        let point = |index: i32| self.points[index as usize];
        let edge_index = if Self::collinear(point(p0), point(p1), p) {
            e0
        } else if Self::collinear(point(p1), point(p2), p) {
            e1
        } else if Self::collinear(point(p2), point(p0), p) {
            e2
        } else {
            -1
        };
        if edge_index >= 0 {
            let a0 = edge_index - edge_index % 3;
            let (al, ar) = (a0 + (edge_index + 1) % 3, a0 + (edge_index + 2) % 3);
            let opposite = self.triangles[ar as usize];
            let right = self.triangles[edge_index as usize];
            let left = self.triangles[al as usize];
            let (hal, har) = (self.halfedges[al as usize], self.halfedges[ar as usize]);
            let adjacent = self.halfedges[edge_index as usize];
            if adjacent < 0 {
                let t0 = self.add_triangle(pn, opposite, right, -1, har, -1, a0);
                let t1 = self.add_triangle(opposite, pn, left, t0, -1, hal, -1);
                self.legalize(t0 + 1);
                self.legalize(t1 + 2);
            } else {
                let b0 = adjacent - adjacent % 3;
                let (bl, br) = (b0 + (adjacent + 2) % 3, b0 + (adjacent + 1) % 3);
                let other = self.triangles[bl as usize];
                let (hbl, hbr) = (self.halfedges[bl as usize], self.halfedges[br as usize]);
                self.queue_remove(adjacent / 3);
                let t0 = self.add_triangle(opposite, right, pn, har, -1, -1, a0);
                let t1 = self.add_triangle(right, other, pn, hbr, -1, t0 + 1, b0);
                let t2 = self.add_triangle(other, left, pn, hbl, -1, t1 + 1, -1);
                let t3 = self.add_triangle(left, opposite, pn, hal, t0 + 2, t2 + 1, -1);
                self.legalize(t0);
                self.legalize(t1);
                self.legalize(t2);
                self.legalize(t3);
            }
        } else {
            let (h0, h1, h2) = (self.halfedges[e0 as usize], self.halfedges[e1 as usize], self.halfedges[e2 as usize]);
            let t0 = self.add_triangle(p0, p1, pn, h0, -1, -1, e0);
            let t1 = self.add_triangle(p1, p2, pn, h1, -1, t0 + 1, -1);
            let t2 = self.add_triangle(p2, p0, pn, h2, t0 + 2, t1 + 1, -1);
            self.legalize(t0);
            self.legalize(t1);
            self.legalize(t2);
        }
    }

    fn insert_periodic(&mut self, p: Point) -> bool {
        let index = self.field.offset(p);
        if self.occupied[index] { return false; }
        self.occupied[index] = true;
        let mut copy = 0;
        for y in -1..=1 {
            for x in -1..=1 {
                let site = [p[0] + x * self.field.width, p[1] + y * self.field.height];
                let triangle = self.find_triangle(site, self.hints[copy]);
                if triangle < 0 { return false; }
                self.split(triangle, site);
                self.hints[copy] = triangle;
                copy += 1;
            }
        }
        self.flush();
        !self.queue.is_empty()
    }

    fn run(&mut self, max_error: f32, max_triangles: i32, canceled: Option<&AtomicBool>) -> StopReason {
        if max_triangles < 2 { return StopReason::InvalidInput; }
        // Triangulate neighboring copies together so repeat lines impose no edges on the mesh.
        let (w, h) = (self.field.width, self.field.height);
        let p0 = self.add_point([-w - 1, -h - 1]);
        let p1 = self.add_point([2 * w, -h - 1]);
        let p2 = self.add_point([-w - 1, 2 * h]);
        let p3 = self.add_point([2 * w, 2 * h]);
        let t0 = self.add_triangle(p3, p0, p2, -1, -1, -1, -1);
        self.add_triangle(p0, p3, p1, t0, -1, -1, -1);
        if !self.insert_periodic([w / 2, h / 2]) { return StopReason::InvalidInput; }
        loop {
            if canceled.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
                return StopReason::InvalidInput;
            }
            let error = self.errors[self.queue[0] as usize];
            if error <= max_error {
                return if error == 0.0 { StopReason::Exact } else { StopReason::Error };
            }
            // Each new site adds two faces per period.
            if self.queue.len() + 2 > max_triangles as usize { return StopReason::TriangleBudget; }
            let candidate = self.field.wrap_point(self.candidates[self.queue[0] as usize]);
            if !self.insert_periodic(candidate) { return StopReason::InvalidInput; }
        }
    }

    fn remaining_error(&self) -> f32 {
        self.errors[self.queue[0] as usize]
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct SourceVertex {
    pub uv: Uv,
    pub height: f32,
    pub phase: Uv,
    pub repeat: Uv,
}

impl SourceVertex {
    fn set_sample(&mut self, p: Point, width: i32, height: i32) {
        let (x, y) = (wrap(p[0], width), wrap(p[1], height));
        self.phase = [(x as f32 + 0.5) / width as f32, (y as f32 + 0.5) / height as f32];
        self.repeat = [((p[0] - x) / width) as f32, ((p[1] - y) / height) as f32];
        self.uv = [self.repeat[0] + self.phase[0], self.repeat[1] + self.phase[1]];
    }
}

#[derive(Clone, Copy)]
pub(crate) struct UvNode {
    pub lo: Uv,
    pub hi: Uv,
    pub first: u32,
    pub count: u32,
    pub right: u32,
}

#[derive(Default)]
pub(crate) struct SourceMesh {
    pub vertices: Vec<SourceVertex>,
    pub indices: Vec<u32>,
    pub uvnodes: Vec<UvNode>,
    pub uvtriangles: Vec<u32>,
    pub min_height: f32,
    pub max_height: f32,
    pub remaining_error: f32,
}

impl SourceMesh {
    pub(crate) fn memory_usage(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.vertices.capacity() * std::mem::size_of::<SourceVertex>()
            + (self.indices.capacity() + self.uvtriangles.capacity()) * 4
            + self.uvnodes.capacity() * std::mem::size_of::<UvNode>()
    }

    pub(crate) fn build_uv_index(&mut self) {
        self.uvnodes.clear();
        let count = self.indices.len() / 3;
        self.uvtriangles = (0..count as u32).collect();
        if count == 0 { return; }
        let boxes = (0..count)
            .map(|i| {
                let mut lo = self.vertices[self.indices[i * 3] as usize].uv;
                let mut hi = lo;
                for k in 0..2 {
                    let uv = self.vertices[self.indices[i * 3 + k + 1] as usize].uv;
                    lo = [lo[0].min(uv[0]), lo[1].min(uv[1])];
                    hi = [hi[0].max(uv[0]), hi[1].max(uv[1])];
                }
                (lo, hi)
            })
            .collect::<Vec<_>>();
        self.build_node(&boxes, 0, count as u32);
    }

    fn build_node(&mut self, boxes: &[(Uv, Uv)], first: u32, count: u32) -> u32 {
        let (mut lo, mut hi) = ([f32::MAX; 2], [-f32::MAX; 2]);
        for &triangle in &self.uvtriangles[first as usize..(first + count) as usize] {
            let (blo, bhi) = boxes[triangle as usize];
            lo = [lo[0].min(blo[0]), lo[1].min(blo[1])];
            hi = [hi[0].max(bhi[0]), hi[1].max(bhi[1])];
        }
        let index = self.uvnodes.len() as u32;
        self.uvnodes.push(UvNode { lo, hi, first, count, right: 0 });
        if count > 12 {
            let axis = if hi[0] - lo[0] >= hi[1] - lo[1] { 0 } else { 1 };
            let left = count / 2;
            let key = |triangle: &u32| {
                let (blo, bhi) = boxes[*triangle as usize];
                blo[axis] + bhi[axis]
            };
            // Leaf membership differs from libstdc++ nth_element only among
            // equal keys; queries are filtered per triangle and sorted, so the
            // candidate set and every clipped polygon are unchanged.
            self.uvtriangles[first as usize..(first + count) as usize]
                .select_nth_unstable_by(left as usize, |a, b| key(a).total_cmp(&key(b)));
            self.build_node(boxes, first, left);
            let right = self.build_node(boxes, first + left, count - left);
            self.uvnodes[index as usize].right = right;
        }
        index
    }

    pub(crate) fn bounds(&self) -> &UvNode {
        &self.uvnodes[0]
    }
}

/// Upstream `uvarea`, evaluated in double precision.
pub(crate) fn uvarea(a: Uv, b: Uv, c: Uv) -> f64 {
    (f64::from(b[0]) - f64::from(a[0])) * (f64::from(c[1]) - f64::from(a[1]))
        - (f64::from(b[1]) - f64::from(a[1])) * (f64::from(c[0]) - f64::from(a[0]))
}

fn query_uv_index(geometry: &SourceMesh, index: u32, uv: &[Uv; 3], winding: f64, triangles: &mut Vec<u32>) {
    let node = geometry.uvnodes[index as usize];
    let (lo, hi) = (node.lo, node.hi);
    let mut contained = true;
    for k in 0..3 {
        let (a, b) = (uv[k], uv[(k + 1) % 3]);
        let positive_x = -f64::from(b[1] - a[1]) * winding >= 0.0;
        let positive_y = f64::from(b[0] - a[0]) * winding >= 0.0;
        let furthest = [if positive_x { hi[0] } else { lo[0] }, if positive_y { hi[1] } else { lo[1] }];
        if uvarea(a, b, furthest) * winding < 0.0 { return; }
        let closest = [if positive_x { lo[0] } else { hi[0] }, if positive_y { lo[1] } else { hi[1] }];
        contained &= uvarea(a, b, closest) * winding > 0.0;
    }
    if contained {
        // Store the containment flag in the low bit so sorting preserves source triangle order.
        triangles.extend(geometry.uvtriangles[node.first as usize..(node.first + node.count) as usize]
            .iter()
            .map(|&triangle| (triangle << 1) | 1));
        return;
    }
    if node.right == 0 {
        for &triangle in &geometry.uvtriangles[node.first as usize..(node.first + node.count) as usize] {
            let points: [Uv; 3] =
                std::array::from_fn(|k| geometry.vertices[geometry.indices[triangle as usize * 3 + k] as usize].uv);
            let mut flags = 0_u32;
            for k in 0..3 {
                let (a, b) = (uv[k], uv[(k + 1) % 3]);
                let (mut inside, mut strict) = (0, 0);
                for point in points {
                    let side = uvarea(a, b, point) * winding;
                    inside += u32::from(side >= 0.0);
                    strict += u32::from(side > 0.0);
                }
                if inside == 0 { break; }
                flags |= 1 << k;
                if strict == 3 { flags |= 1 << (k + 3); }
            }
            if flags & 7 == 7 {
                triangles.push((triangle << 1) | u32::from(flags == 63));
            }
        }
        return;
    }
    query_uv_index(geometry, index + 1, uv, winding, triangles);
    query_uv_index(geometry, node.right, uv, winding, triangles);
}

/// Upstream `clippingcandidates`, including its 32-entry thread-local cache of
/// sorted query results for repeated tile configurations.
pub(crate) fn clipping_candidates(
    geometry: &SourceMesh,
    source_id: u64,
    uv: &[Uv; 3],
    winding: f64,
    out: &mut Vec<u32>,
) {
    struct Configuration {
        source: u64,
        uv: [Uv; 3],
        triangles: Vec<u32>,
    }
    thread_local! {
        static CACHE: std::cell::RefCell<Vec<Configuration>> = std::cell::RefCell::new(
            (0..32).map(|_| Configuration { source: u64::MAX, uv: [[0.0; 2]; 3], triangles: Vec::new() }).collect());
    }
    let mut hash = super::FNV_OFFSET;
    for corner in uv {
        hash = super::hash_word(super::hash_word(hash, corner[0].to_bits()), corner[1].to_bits());
    }
    let slot = (hash % 32) as usize;
    out.clear();
    let hit = CACHE.with(|cache| {
        let cache = cache.borrow();
        let saved = &cache[slot];
        (saved.source == source_id && saved.uv == *uv).then(|| out.extend_from_slice(&saved.triangles))
    });
    if hit.is_some() { return; }
    if geometry.uvnodes.is_empty() {
        out.extend((0..(geometry.indices.len() / 3) as u32).map(|triangle| triangle << 1));
        return;
    }
    query_uv_index(geometry, 0, uv, winding, out);
    out.sort_unstable();
    if out.len() <= 4096 {
        CACHE.with(|cache| {
            let saved = &mut cache.borrow_mut()[slot];
            saved.source = source_id;
            saved.uv = *uv;
            saved.triangles.clear();
            saved.triangles.extend_from_slice(out);
        });
    }
}

/// Upstream `generatesource`. The source is an indexed periodic mesh with
/// phase/repeat per vertex; heights stay in the authored 0..1 range.
pub(crate) fn generate_source(
    field: &Heightfield,
    max_error: f32,
    max_triangles: i32,
    canceled: Option<&AtomicBool>,
) -> (StopReason, SourceMesh) {
    let mut output = SourceMesh::default();
    let mut builder = Triangulator::new(field);
    let result = builder.run(max_error, max_triangles, canceled);
    if result == StopReason::InvalidInput { return (result, output); }
    output.remaining_error = builder.remaining_error().min(1.0);
    let mut mapped = vec![u32::MAX; builder.points.len()];
    output.indices.reserve(builder.queue.len() * 3);
    for &triangle in &builder.queue {
        let base = triangle as usize * 3;
        output.indices.extend(builder.triangles[base..base + 3].iter().map(|&index| index as u32));
    }
    output.min_height = 1.0;
    output.max_height = 0.0;
    for index in &mut output.indices {
        let vertex_index = &mut mapped[*index as usize];
        if *vertex_index == u32::MAX {
            let p = builder.points[*index as usize];
            *vertex_index = output.vertices.len() as u32;
            let mut vertex = SourceVertex::default();
            vertex.set_sample(p, field.width, field.height);
            vertex.height = field.at(p);
            output.min_height = output.min_height.min(vertex.height);
            output.max_height = output.max_height.max(vertex.height);
            output.vertices.push(vertex);
        }
        *index = *vertex_index;
    }
    (result, output)
}

/// Upstream `validhmmcache`: every edge, including those between repeats, has
/// exactly one partner, faces cover two periods of signed area and samples are
/// consistent. Recomputes phase/repeat and the height bounds.
pub(crate) fn valid_cache(geometry: &mut SourceMesh, width: i32, height: i32, bounded_tile: bool) -> bool {
    if geometry.vertices.is_empty() { return false; }
    let mut points = Vec::with_capacity(geometry.vertices.len());
    let mut heights = std::collections::BTreeMap::<(i32, i32), f32>::new();
    geometry.min_height = geometry.vertices[0].height;
    geometry.max_height = geometry.vertices[0].height;
    for vertex in &mut geometry.vertices {
        let uv = vertex.uv;
        if !uv[0].is_finite() || !uv[1].is_finite() || uv[0] <= -1.0 || uv[0] >= 2.0 || uv[1] <= -1.0 || uv[1] >= 2.0 {
            return false;
        }
        let p = [(uv[0] * width as f32).floor() as i32, (uv[1] * height as f32).floor() as i32];
        if bounded_tile && (!(0..=width).contains(&p[0]) || !(0..=height).contains(&p[1])) {
            return false;
        }
        vertex.set_sample(p, width, height);
        let (dx, dy) = (uv[0] - vertex.uv[0], uv[1] - vertex.uv[1]);
        if dx * dx + dy * dy > 1e-12 { return false; }
        let wrapped = (wrap(p[0], width), wrap(p[1], height));
        if *heights.entry(wrapped).or_insert(vertex.height) != vertex.height { return false; }
        geometry.min_height = geometry.min_height.min(vertex.height);
        geometry.max_height = geometry.max_height.max(vertex.height);
        points.push(p);
    }
    valid_topology(&geometry.indices, &points, width, height, bounded_tile, heights.len())
}

fn valid_topology(indices: &[u32], points: &[Point], width: i32, height: i32, bounded_tile: bool, sites: usize) -> bool {
    if sites == 0 || sites * 6 != indices.len() { return false; }
    // Canonicalize the endpoints together so every edge has a partner, including edges between repeats.
    let mut edges = Vec::with_capacity(indices.len());
    let mut total_area = 0_i64;
    for triangle in indices.chunks_exact(3) {
        let [a, b, c] = [triangle[0] as usize, triangle[1] as usize, triangle[2] as usize];
        if a >= points.len() || b >= points.len() || c >= points.len() { return false; }
        let (p, q, r) = (points[a], points[b], points[c]);
        let area = edge(p, q, r);
        if area <= 0 || (!bounded_tile && !owns_circumcenter(p, q, r, width, height)) { return false; }
        let Some(area) = total_area.checked_add(area) else { return false; };
        total_area = area;
        let corners = [p, q, r];
        for k in 0..3 {
            let (from, to) = (corners[k], corners[(k + 1) % 3]);
            let forward = point_less(from, to);
            let (lo, hi) = if forward { (from, to) } else { (to, from) };
            edges.push((wrap(lo[0], width), wrap(lo[1], height), hi[0] - lo[0], hi[1] - lo[1], forward));
        }
    }
    if total_area != 2 * i64::from(width) * i64::from(height) { return false; }
    edges.sort_unstable();
    for pair in edges.chunks(2) {
        let [first, second] = pair else { return false; };
        if first.4 { return false; }
        let mut opposite = *first;
        opposite.4 = true;
        if opposite != *second { return false; }
    }
    true
}

fn halve(src: &[u8], sw: usize, sh: usize, stride: usize) -> Vec<u8> {
    let mut dst = Vec::with_capacity((sw / 2) * (sh / 2));
    let mut y = 0;
    while y < sh {
        let row = y * stride;
        let mut x = 0;
        while x < sw {
            let at = row + x;
            dst.push(((u32::from(src[at]) + u32::from(src[at + 1]) + u32::from(src[at + stride]) + u32::from(src[at + stride + 1])) >> 2) as u8);
            x += 2;
        }
        y += 2;
    }
    dst
}

fn shift(src: &[u8], sw: u32, sh: u32, stride: usize, dw: u32, dh: u32) -> Vec<u8> {
    let (wfrac, hfrac) = (sw / dw, sh / dh);
    let (mut wshift, mut hshift) = (0, 0);
    while dw << wshift < sw { wshift += 1; }
    while dh << hshift < sh { hshift += 1; }
    let tshift = wshift + hshift;
    let mut dst = Vec::with_capacity((dw * dh) as usize);
    let mut y = 0;
    while y < sh {
        let mut x = 0;
        while x < sw {
            let mut total = 0_u32;
            for row in y..y + hfrac {
                for column in x..x + wfrac {
                    total += u32::from(src[row as usize * stride + column as usize]);
                }
            }
            dst.push((total >> tshift) as u8);
            x += wfrac;
        }
        y += hfrac;
    }
    dst
}

fn scale(src: &[u8], sw: u32, sh: u32, stride: usize, dw: u32, dh: u32) -> Vec<u8> {
    // engine/texture.cpp scaletexture<1>, with its unsigned wrap-around arithmetic.
    let wfrac = (sw << 12) / dw;
    let hfrac = (sh << 12) / dh;
    let (darea, sarea) = (dw * dh, sw * sh);
    let mut over = 0_i32;
    while (darea >> over) > sarea { over += 1; }
    let mut under = 0_i32;
    while (darea << under) < sarea { under += 1; }
    let cscale = under.clamp(over - 12, 12) as u32;
    let ascale = (12 + under - over).clamp(0, 24) as u32;
    let dscale = ascale + 12 - cscale;
    let area = ((u64::from(darea) << ascale) / u64::from(sarea)) as u32;
    let (dw, dh) = (dw * wfrac, dh * hfrac);
    let mut dst = Vec::new();
    let at = |offset: usize| u32::from(src[offset]);
    let mut y = 0_u32;
    while y < dh {
        let yn = y + hfrac - 1;
        let yi = y >> 12;
        let h = (yn >> 12) - yi;
        let ylow = ((yn | ((-(h as i32)) >> 24) as u32) & 0xFFF).wrapping_add(1).wrapping_sub(y & 0xFFF);
        let yhigh = (yn & 0xFFF) + 1;
        let ysrc = yi as usize * stride;
        let mut x = 0_u32;
        while x < dw {
            let xn = x + wfrac - 1;
            let xi = x >> 12;
            let w = (xn >> 12) - xi;
            let xlow = ((w + 0xFFF) & 0x1000).wrapping_sub(x & 0xFFF);
            let xhigh = (xn & 0xFFF) + 1;
            let mut xsrc = ysrc + xi as usize;
            let mut xend = xsrc + w as usize;
            let row_sum = |xsrc: usize, xend: usize| (xsrc + 1..xend).map(at).fold(0_u32, u32::wrapping_add);
            let edges = |xsrc: usize, xend: usize| at(xsrc).wrapping_mul(xlow).wrapping_add(at(xend).wrapping_mul(xhigh));
            let mut t = ylow.wrapping_mul(row_sum(xsrc, xend).wrapping_add(edges(xsrc, xend) >> 12)) >> cscale;
            if h != 0 {
                xsrc += stride;
                xend += stride;
                let mut hcur = h;
                loop {
                    hcur -= 1;
                    if hcur == 0 { break; }
                    let c = row_sum(xsrc, xend);
                    t = t.wrapping_add(((c << 12).wrapping_add(edges(xsrc, xend))) >> cscale);
                    xsrc += stride;
                    xend += stride;
                }
                let c = row_sum(xsrc, xend);
                t = t.wrapping_add(yhigh.wrapping_mul(c.wrapping_add(edges(xsrc, xend) >> 12)) >> cscale);
            }
            dst.push((t.wrapping_mul(area) >> dscale) as u8);
            x += wfrac;
        }
        y += hfrac;
    }
    dst
}

/// engine/texture.cpp `scaletexture` dispatch for one byte per pixel.
pub(crate) fn scale_image(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let stride = sw as usize;
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 { return Vec::new(); }
    if sw == dw * 2 && sh == dh * 2 {
        halve(src, sw as usize, sh as usize, stride)
    } else if sw < dw || sh < dh || !sw.is_power_of_two() || !sh.is_power_of_two() || !dw.is_power_of_two() || !dh.is_power_of_two() {
        scale(src, sw, sh, stride, dw, dh)
    } else {
        shift(src, sw, sh, stride, dw, dh)
    }
}

/// Upstream `prepareheightmap`: scale to r_hmmMaxTexSize, preserving aspect ratio.
pub(crate) fn prepare_heightmap(samples: Vec<u8>, width: u32, height: u32, max_size: u32) -> (Vec<u8>, u32, u32) {
    let extent = width.max(height);
    if extent <= max_size { return (samples, width, height); }
    let scaled = |dimension: u32| ((u64::from(dimension) * u64::from(max_size) + u64::from(extent / 2)) / u64::from(extent)).max(1) as u32;
    let (w, h) = (scaled(width), scaled(height));
    (scale_image(&samples, width, height, w, h), w, h)
}
