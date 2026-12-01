use super::{Chain, BRIDGE_REUSE_RANGE, ROUTE_POINTS};
use crate::{
    geometry::Vec3,
    profile::{add, dot, length, normalize, scale, sub, AcousticWorld},
};

const MAX_ROUTES: usize = 8;
const SAME_ARRIVAL_COS: f64 = 0.94;
const SHORTCUT_CHECKS: usize = 6;
const CORNER_STEPS: [f64; 3] = [0.5, 0.125, 0.03125];

#[derive(Clone, Copy)]
pub(super) struct Route {
    pub points: Chain,
    pub distance: f64,
    pub arrival: Vec3,
    found_at: Vec3,
    refined: bool,
}

impl Route {
    pub fn new(points: Chain, distance: f64, listener: Vec3) -> Self {
        let arrival = normalize(sub(points.0[points.1 - 1], listener));
        Self {
            points,
            distance,
            arrival,
            found_at: listener,
            refined: false,
        }
    }

    fn reconnect(
        mut self,
        world: &mut impl AcousticWorld,
        listener: Vec3,
        limit: f64,
    ) -> Option<Self> {
        let last = self.points.0[self.points.1 - 1];
        let last_leg = length(sub(last, listener));
        if length(sub(self.found_at, listener)) > BRIDGE_REUSE_RANGE || last_leg < 0.01 {
            return None;
        }
        self.distance = chain_length(&self.points, listener);
        self.arrival = scale(sub(last, listener), 1. / last_leg);
        (self.distance <= limit && world.cast(last, listener).is_none()).then_some(self)
    }

    fn refine(mut self, world: &mut impl AcousticWorld, listener: Vec3) -> Self {
        if self.refined {
            return self;
        }
        let mut points = [[0.; 3]; ROUTE_POINTS + 1];
        let listener_index = self.points.1;
        points[..listener_index].copy_from_slice(&self.points.0[..listener_index]);
        points[listener_index] = listener;
        // Original indices stay stable so a blocked shortcut is tried only once.
        let mut active = (1_u32 << (listener_index + 1)) - 1;
        let mut blocked = [0_u32; ROUTE_POINTS + 1];
        blocked[0] |= 1 << listener_index; // The solver already checked the direct route.
        for _ in 0..SHORTCUT_CHECKS {
            let mut best = None;
            let mut saving = 0.01;
            for from in 0..listener_index {
                if active & (1 << from) == 0 {
                    continue;
                }
                let mut previous = from;
                let mut distance = 0.;
                for to in from + 1..=listener_index {
                    if active & (1 << to) == 0 {
                        continue;
                    }
                    distance += length(sub(points[to], points[previous]));
                    if previous != from && blocked[from] & (1 << to) == 0 {
                        let extra = distance - length(sub(points[to], points[from]));
                        if extra > saving {
                            saving = extra;
                            best = Some((from, to));
                        }
                    }
                    previous = to;
                }
            }
            let Some((from, to)) = best else { break };
            if world.cast(points[from], points[to]).is_none() {
                let between = ((1_u32 << to) - 1) & !((1_u32 << (from + 1)) - 1);
                active &= !between;
            } else {
                blocked[from] |= 1 << to;
            }
        }

        self.points.1 = 0;
        for (index, point) in points[..listener_index].iter().enumerate() {
            if active & (1 << index) != 0 {
                super::chain_push(&mut self.points, *point);
            }
        }
        refine_corner(world, &mut self.points, listener);
        self.distance = chain_length(&self.points, listener);
        self.arrival = normalize(sub(self.points.0[self.points.1 - 1], listener));
        self.refined = true;
        self
    }
}

fn chain_length(points: &Chain, listener: Vec3) -> f64 {
    let points = &points.0[..points.1];
    points
        .windows(2)
        .map(|pair| length(sub(pair[1], pair[0])))
        .sum::<f64>()
        + length(sub(listener, points[points.len() - 1]))
}

/// Spend the local search on the largest remaining bend.
fn refine_corner(world: &mut impl AcousticWorld, chain: &mut Chain, listener: Vec3) {
    let points = &mut chain.0[..chain.1];
    let mut best = None;
    let mut detour = 0.01;
    for index in 1..points.len() {
        let before = points[index - 1];
        let after = points.get(index + 1).copied().unwrap_or(listener);
        let extra = length(sub(points[index], before)) + length(sub(points[index], after))
            - length(sub(after, before));
        if extra > detour {
            detour = extra;
            best = Some((index, before, after));
        }
    }
    let Some((index, before, after)) = best else {
        return;
    };
    let axis = normalize(sub(after, before));
    let mut distance = length(sub(points[index], before)) + length(sub(points[index], after));
    for step in CORNER_STEPS {
        let corner = points[index];
        let offset = sub(corner, before);
        let toward = normalize(sub(scale(axis, dot(offset, axis)), offset));
        let candidate = add(corner, scale(toward, step));
        let incoming = length(sub(candidate, before));
        let outgoing = length(sub(candidate, after));
        let candidate_distance = incoming + outgoing;
        if incoming >= 0.01
            && outgoing >= 0.01
            && candidate_distance < distance
            && world.cast(before, candidate).is_none()
            && world.cast(candidate, after).is_none()
        {
            points[index] = candidate;
            distance = candidate_distance;
        }
    }
}

#[derive(Default)]
pub(super) struct Choices {
    routes: Vec<Route>,
}

impl Choices {
    pub fn offer(&mut self, route: Route) {
        if route.arrival == [0.; 3] {
            return;
        }
        let same = self
            .routes
            .iter_mut()
            .find(|other| dot(route.arrival, other.arrival) >= SAME_ARRIVAL_COS);
        if let Some(other) = same {
            if route.distance < other.distance {
                *other = route;
            }
        } else if self.routes.len() < MAX_ROUTES {
            self.routes.push(route);
        } else if let Some(longest) = self
            .routes
            .iter_mut()
            .max_by(|a, b| a.distance.total_cmp(&b.distance))
        {
            if route.distance < longest.distance {
                *longest = route;
            }
        }
    }

    pub fn reconnected(&self, world: &mut impl AcousticWorld, listener: Vec3, limit: f64) -> Self {
        let mut candidates = Self::default();
        for route in self
            .routes
            .iter()
            .filter_map(|route| route.reconnect(world, listener, limit))
        {
            candidates.offer(route);
        }
        candidates
    }

    pub fn refine(self, world: &mut impl AcousticWorld, listener: Vec3) -> Self {
        let mut chosen = Self::default();
        for route in self.routes {
            chosen.offer(route.refine(world, listener));
        }
        chosen
    }

    pub fn routes(&self) -> &[Route] {
        &self.routes
    }
}
