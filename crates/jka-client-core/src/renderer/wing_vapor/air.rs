//! The day's moist air, what condenses in it, and a wing's lift. Ported from aeronautic
//! (github.com/Romainlg29/aeronautic), MIT, (c) 2026 Romain Le Gall, release-licenses/aeronautic-MIT.txt:
//! MoistAir, MoistCondensation, Aerodynamics, KspBaseline. JKA's maps are all at sea level.
use std::f64::consts::PI;

pub const GAMMA: f64 = 1.4;
const GAS: f64 = 287.05;
const CP: f64 = 1004.6;
const LATENT_HEAT: f64 = 2.501e6;
const G0: f64 = 9.80665;

pub struct Air { pub temperature: f64, pub pressure: f64, pub density: f64, pub sound: f64, pub humidity: f64, mixing: f64 }

fn saturation(temperature: f64) -> f64 { let c = temperature - 273.15; 610.94 * (17.625 * c / (c + 243.04)).exp() }
fn mixing(vapour: f64, pressure: f64) -> f64 { 0.622 * vapour / (pressure - vapour).max(1.0) }

impl Air {
    /// KspBaseline.Humidity and OffsetK over the standard sea level.
    pub fn day() -> Self {
        let (temperature, pressure, humidity) = (288.15 + 5.0, 101_325.0, 0.9);
        let vapour = (humidity * saturation(temperature)).min(pressure * 0.5);
        Self { temperature, pressure, humidity, density: (pressure - 0.378 * vapour) / (GAS * temperature),
            sound: (GAMMA * GAS * temperature).sqrt(), mixing: mixing(vapour, pressure) }
    }

    /// Liquid water (kg/m^3) in a parcel expanded to a share of the pressure on the moist adiabat.
    fn condensate(&self, ratio: f64, moister: f64) -> f64 {
        let ratio = ratio.clamp(1e-3, 1.0);
        let pressure = self.pressure * ratio;
        let dry = self.temperature * ratio.powf(GAS / CP);
        let water = self.mixing * moister.max(0.0);
        let saturated = |t: f64| mixing(saturation(t), pressure);
        if water <= saturated(dry) { return 0.0; }
        let (mut low, mut high) = (dry, self.temperature.max(dry + 1e-3));
        for _ in 0..40 {
            let middle = (low + high) / 2.0;
            if CP * (middle - dry) - LATENT_HEAT * (water - saturated(middle)) > 0.0 { high = middle } else { low = middle }
        }
        let t = (low + high) / 2.0;
        (water - saturated(t)).max(0.0) * pressure / (GAS * t)
    }

    fn moistest(&self) -> f64 { (1.0 + SPREAD).min(0.995 / self.humidity.max(1e-3)).max(1.0) }

    /// The pressure deficit at which the moistest air just condenses.
    pub fn condensing_deficit(&self) -> f64 {
        let moist = self.moistest();
        let (mut low, mut high) = (MIN_RATIO, 1.0);
        if self.condensate(low, moist) <= 0.0 { return 1.0; }
        for _ in 0..32 {
            let middle = (low + high) / 2.0;
            if self.condensate(middle, moist) > 0.0 { low = middle } else { high = middle }
        }
        1.0 - low
    }
}
const MIN_RATIO: f64 = 0.3;
const SPREAD: f64 = 0.06;

/// The airframe as the field reads it: x aft, y up, z out along a wing, metres.
#[derive(Clone, Debug)]
pub struct Airframe {
    pub span: f64, pub root_chord: f64, pub tip_chord: f64, pub sweep: f64,
    pub nose: f64, pub length: f64, pub radius: f64,
    pub mass: f64, pub sharpness: f64,
}

#[derive(Clone, Copy)]
pub struct Flight { pub mach: f64, pub potential: f64, pub load: f64 }

impl Airframe {
    pub fn area(&self) -> f64 { self.span * (self.root_chord + self.tip_chord) / 2.0 }
    fn aspect(&self) -> f64 { self.span * self.span / self.area().max(1e-6) }

    pub fn sweep_at(&self, fraction: f64) -> f64 {
        let taper = self.tip_chord / self.root_chord.max(1e-6);
        (self.sweep.tan() - 4.0 * fraction * (1.0 - taper) / (self.aspect() * (1.0 + taper))).atan()
    }

    fn lift_slope(&self, mach: f64) -> f64 {
        let ar = self.aspect();
        let m = mach.clamp(0.0, 0.9);
        let beta2 = 1.0 - m * m;
        let half = self.sweep_at(0.5).tan();
        2.0 * PI * ar / (2.0 + (ar * ar * beta2 / (0.95 * 0.95) * (1.0 + half * half / beta2) + 4.0).sqrt())
    }

    /// Where the leading-edge vortices burst, 1 at the trailing edge.
    fn breakdown(&self, alpha: f64) -> f64 {
        let trailing = (1.3 * (self.sweep.to_degrees() - 47.0)).max(3.0);
        ((trailing + 15.0).to_radians() - alpha).max(0.0).min(15f64.to_radians()) / 15f64.to_radians()
    }

    pub fn fly(&self, speed: f64, alpha: f64, air: &Air) -> Flight {
        let mach = speed / air.sound;
        let kp = self.lift_slope(mach);
        let kv = (kp - kp * kp / (PI * self.aspect())).max(0.0) / self.sweep.cos().max(0.05) * self.sharpness.clamp(0.0, 1.0);
        let (sin, cos) = alpha.sin_cos();
        let breakdown = self.breakdown(alpha.abs());
        let potential = kp * sin * cos * cos;
        let vortex = kv * sin * sin.abs() * cos * (0.4 + 0.6 * breakdown);
        let lift = 0.5 * air.density * speed * speed * self.area() * (potential + vortex);
        Flight { mach, potential, load: lift / (self.mass.max(1.0) * G0) }
    }

    /// The angle of attack that pulls a load; past the stall, the stall's (KspBaseline.AngleForLoad).
    fn angle_for(&self, load: f64, speed: f64, air: &Air) -> f64 {
        let wanted = load.abs();
        if wanted < 1e-6 { return 0.0; }
        let (mut top, mut best) = (0.0, 0.0);
        for degrees in 1..=50 {
            let alpha = f64::from(degrees).to_radians();
            let load = self.fly(speed, alpha, air).load;
            if load > best { (top, best) = (alpha, load); }
        }
        if wanted >= best { return load.signum() * top; }
        let (mut low, mut high) = (0.0, top);
        for _ in 0..30 {
            let middle = (low + high) / 2.0;
            if self.fly(speed, middle, air).load < wanted { low = middle } else { high = middle }
        }
        load.signum() * (low + high) / 2.0
    }

    /// KspBaseline.Flight: every craft is read at one speed and wing loading.
    pub fn field_angle(&self, load: f64, air: &Air) -> f64 {
        let read = load.signum() * (load.abs() - 2.2).max(0.0) * 1.4;
        self.angle_for(read * 265.0 * self.area() / self.mass.max(1.0), FIELD_SPEED, air)
    }
}
pub const FIELD_SPEED: f64 = 160.0;

pub fn beta(mach: f64) -> f64 { (1.0 - mach * mach).abs().sqrt().max(0.15) }
pub fn karman_tsien(incompressible: f64, mach: f64) -> f64 {
    let b = beta(mach);
    incompressible / (b + mach * mach / (1.0 + b) * (incompressible / 2.0)).max(b * 0.5)
}
pub fn critical_pressure(mach: f64) -> f64 {
    let m2 = (mach * mach).max(1e-6);
    2.0 / (GAMMA * m2) * (((2.0 + (GAMMA - 1.0) * m2) / (GAMMA + 1.0)).powf(GAMMA / (GAMMA - 1.0)) - 1.0)
}

pub fn step(from: f64, to: f64, x: f64) -> f64 { let t = ((x - from) / (to - from)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
