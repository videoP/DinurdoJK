// habitat: shallow, reef, pier, open water, deep. Bites only use shallow, open water and deep (`lure_habitat`).
use super::Species;

/// What a fish lives on, which decides the tackle it takes (`RodKind::rig`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Food {
    /// Plankton and insects carried by the water.
    Drift,
    /// Algae, sponges, coral and what lives on them.
    Graze,
    /// Other fish. The giant plankton eaters count as hunters too: nothing else would ever hook one.
    Hunt,
    /// Shells, worms and carrion from the seabed.
    Bottom,
}
pub(super) const FOODS: [Food; 4] = [Food::Drift, Food::Graze, Food::Hunt, Food::Bottom];
impl Food {
    pub(super) fn eater(self) -> &'static str {
        match self { Self::Drift => "drift feeder", Self::Graze => "reef grazer", Self::Hunt => "hunter", Self::Bottom => "bottom feeder" }
    }
}

// Fishing IDs follow the model order.
pub(super) const SPECIES: &[Species] = &[
    Species { name: "Scribbled angelfish", food: Food::Graze, kg: [0.13, 0.62], lw: [0.03, 2.95], habitat: [0.3, 1.0, 0.0, 0.6, 0.2], fight: 0.2, stamina: 3.5, time: 1, rarity: 0.5 },
    Species { name: "Majestic angelfish", food: Food::Graze, kg: [0.15, 0.68], lw: [0.03, 2.95], habitat: [0.5, 1.0, 0.0, 0.6, 0.1], fight: 0.2, stamina: 3.5, time: 1, rarity: 0.6 },
    Species { name: "Blueface angelfish", food: Food::Graze, kg: [0.27, 1.4], lw: [0.03, 2.95], habitat: [0.3, 1.0, 0.0, 0.7, 0.3], fight: 0.25, stamina: 4.0, time: 1, rarity: 0.5 },
    Species { name: "Goldflake angelfish", food: Food::Graze, kg: [0.09, 0.5], lw: [0.03, 2.95], habitat: [0.1, 1.0, 0.0, 0.5, 0.4], fight: 0.2, stamina: 3.0, time: 1, rarity: 0.6 },
    Species { name: "Flagfin angelfish", food: Food::Graze, kg: [0.09, 0.45], lw: [0.03, 2.95], habitat: [0.3, 1.0, 0.0, 0.6, 0.2], fight: 0.2, stamina: 3.0, time: 1, rarity: 0.6 },
    Species { name: "Blueline angelfish", food: Food::Graze, kg: [0.15, 0.68], lw: [0.03, 2.95], habitat: [0.6, 1.0, 0.0, 0.5, 0.0], fight: 0.2, stamina: 3.5, time: 1, rarity: 0.6 },
    Species { name: "Queensland angelfish", food: Food::Graze, kg: [0.09, 0.5], lw: [0.03, 2.95], habitat: [0.3, 1.0, 0.0, 0.6, 0.2], fight: 0.2, stamina: 3.0, time: 1, rarity: 0.5 },
    Species { name: "Clarion angelfish", food: Food::Graze, kg: [0.07, 0.35], lw: [0.03, 2.95], habitat: [0.6, 1.0, 0.0, 0.4, 0.0], fight: 0.15, stamina: 2.5, time: 1, rarity: 0.5 },
    Species { name: "Multibarred angelfish", food: Food::Graze, kg: [0.05, 0.24], lw: [0.03, 2.95], habitat: [0.1, 1.0, 0.0, 0.4, 0.4], fight: 0.15, stamina: 2.5, time: 1, rarity: 0.8 },
    Species { name: "Queen angelfish", food: Food::Graze, kg: [0.55, 2.3], lw: [0.03, 2.95], habitat: [0.4, 1.0, 0.0, 0.6, 0.2], fight: 0.3, stamina: 5.0, time: 1, rarity: 0.3 },
    Species { name: "Moorish idol", food: Food::Graze, kg: [0.14, 0.66], lw: [0.02, 2.95], habitat: [0.8, 1.0, 0.3, 0.6, 0.2], fight: 0.2, stamina: 3.5, time: 1, rarity: 0.7 },
    Species { name: "Black durgon", food: Food::Drift, kg: [0.22, 1.1], lw: [0.024, 2.95], habitat: [0.6, 0.8, 0.3, 1.0, 0.5], fight: 0.5, stamina: 7.0, time: 0, rarity: 0.9 },
    Species { name: "Orange-spotted filefish", food: Food::Graze, kg: [0.01, 0.04], lw: [0.018, 3.0], habitat: [0.8, 1.0, 0.0, 0.3, 0.0], fight: 0.05, stamina: 1.5, time: 1, rarity: 0.4 },
    Species { name: "Klunzinger's wrasse", food: Food::Graze, kg: [0.02, 0.11], lw: [0.012, 3.0], habitat: [1.0, 1.0, 0.4, 0.4, 0.0], fight: 0.1, stamina: 2.0, time: 1, rarity: 0.8 },
    Species { name: "Redcoat", food: Food::Bottom, kg: [0.07, 0.35], lw: [0.016, 3.0], habitat: [0.7, 1.0, 0.6, 0.7, 0.4], fight: 0.2, stamina: 3.0, time: 3, rarity: 1.0 },
    Species { name: "Queen parrotfish", food: Food::Graze, kg: [0.5, 2.2], lw: [0.0151, 3.06], habitat: [0.6, 1.0, 0.0, 0.5, 0.0], fight: 0.3, stamina: 5.0, time: 1, rarity: 0.6 },
    Species { name: "Hawaiian bigeye", food: Food::Drift, kg: [0.11, 0.54], lw: [0.018, 2.95], habitat: [0.4, 0.8, 0.4, 0.8, 0.8], fight: 0.25, stamina: 3.5, time: 3, rarity: 1.0 },
    Species { name: "Scrawled filefish", food: Food::Graze, kg: [0.55, 4.4], lw: [0.006, 3.0], habitat: [0.3, 0.8, 0.0, 0.7, 0.5], fight: 0.35, stamina: 7.0, time: 1, rarity: 0.5 },
    Species { name: "Fire goby", food: Food::Drift, kg: [0.002, 0.009], lw: [0.009, 3.0], habitat: [0.2, 1.0, 0.0, 0.3, 0.2], fight: 0.02, stamina: 1.0, time: 1, rarity: 0.8 },
    Species { name: "Banggai cardinalfish", food: Food::Drift, kg: [0.003, 0.015], lw: [0.02, 3.0], habitat: [0.8, 0.8, 0.8, 0.3, 0.0], fight: 0.02, stamina: 1.0, time: 2, rarity: 0.5 },
    Species { name: "Yellow boxfish", food: Food::Graze, kg: [0.09, 0.66], lw: [0.03, 2.75], habitat: [0.6, 1.0, 0.0, 0.4, 0.1], fight: 0.15, stamina: 3.0, time: 1, rarity: 0.4 },
    Species { name: "Mandarinfish", food: Food::Bottom, kg: [0.002, 0.007], lw: [0.014, 3.0], habitat: [0.4, 1.0, 0.0, 0.2, 0.0], fight: 0.02, stamina: 1.0, time: 2, rarity: 0.6 },
    Species { name: "Napoleon wrasse", food: Food::Hunt, kg: [4.0, 45.0], lw: [0.0123, 3.115], habitat: [0.12, 0.8, 0.0, 0.7, 1.0], fight: 0.9, stamina: 24.0, time: 1, rarity: 0.3 },
    Species { name: "Ocean sunfish", food: Food::Hunt, kg: [25.0, 90.0], lw: [0.0454, 3.05], habitat: [0.0, 0.0, 0.0, 1.0, 0.8], fight: 0.6, stamina: 20.0, time: 0, rarity: 0.12 },
    Species { name: "Black spot cleaner wrasse", food: Food::Graze, kg: [0.005, 0.04], lw: [0.014577, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.188629, stamina: 2.6, time: 0, rarity: 0.65 },
    Species { name: "Boga", food: Food::Drift, kg: [0.04, 0.36], lw: [0.013333, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.247647, stamina: 3.8, time: 0, rarity: 0.65 },
    Species { name: "Brown marbled grouper", food: Food::Hunt, kg: [1.6, 24.0], lw: [0.018032, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.888153, stamina: 16.696938, time: 0, rarity: 0.18 },
    Species { name: "Clown fish", food: Food::Drift, kg: [0.004, 0.035], lw: [0.020255, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.187568, stamina: 2.561249, time: 0, rarity: 0.65 },
    Species { name: "Ocellated eagle ray", food: Food::Bottom, kg: [7.0, 58.0], lw: [0.002642, 3.0], habitat: [0.03, 0.2, 0.0, 1.0, 0.7], fight: 0.95, stamina: 24.847319, time: 0, rarity: 0.035 },
    Species { name: "Ribbontail stingray", food: Food::Bottom, kg: [0.45, 3.0], lw: [0.005859, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.484985, stamina: 7.196152, time: 0, rarity: 0.65 },
    Species { name: "Zebra shark", food: Food::Bottom, kg: [6.0, 49.0], lw: [0.005291, 3.0], habitat: [0.03, 0.2, 0.0, 1.0, 0.7], fight: 0.95, stamina: 23.0, time: 0, rarity: 0.035 },
    Species { name: "Atlantic footballfish", food: Food::Hunt, kg: [0.45, 5.0], lw: [0.030053, 3.0], habitat: [0.0, 0.1, 0.0, 0.2, 1.0], fight: 0.574187, stamina: 8.708204, time: 0, rarity: 0.4 },
    Species { name: "Barreleye fish", food: Food::Drift, kg: [0.025, 0.1], lw: [0.024414, 3.0], habitat: [0.0, 0.1, 0.0, 0.2, 1.0], fight: 0.200968, stamina: 2.948683, time: 0, rarity: 0.4 },
    Species { name: "Black-axil chromis", food: Food::Drift, kg: [0.002, 0.02], lw: [0.015026, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.184357, stamina: 2.424264, time: 0, rarity: 0.65 },
    Species { name: "Blackwedged butterflyfish", food: Food::Graze, kg: [0.03, 0.23], lw: [0.024835, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.225543, stamina: 3.438749, time: 0, rarity: 0.65 },
    Species { name: "Chilean devil ray", food: Food::Hunt, kg: [10.0, 80.0], lw: [0.002441, 3.0], habitat: [0.03, 0.2, 0.0, 1.0, 0.7], fight: 0.95, stamina: 26.0, time: 0, rarity: 0.035 },
    Species { name: "Clown triggerfish", food: Food::Bottom, kg: [0.2, 2.7], lw: [0.024414, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.467833, stamina: 6.929503, time: 0, rarity: 0.65 },
    Species { name: "Great barracuda", food: Food::Hunt, kg: [1.2, 26.0], lw: [0.006982, 3.0], habitat: [0.03, 0.2, 0.0, 1.0, 0.7], fight: 0.905084, stamina: 17.297059, time: 0, rarity: 0.18 },
    Species { name: "Hagfish", food: Food::Bottom, kg: [0.04, 1.0], lw: [0.00237, 3.0], habitat: [0.0, 0.1, 0.0, 0.2, 1.0], fight: 0.332492, stamina: 5.0, time: 0, rarity: 0.4 },
    Species { name: "John dory", food: Food::Hunt, kg: [0.36, 5.4], lw: [0.022658, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.588386, stamina: 8.97137, time: 0, rarity: 0.65 },
    Species { name: "Lanternfish", food: Food::Drift, kg: [0.005, 0.1], lw: [0.009391, 3.0], habitat: [0.0, 0.1, 0.0, 0.2, 1.0], fight: 0.200968, stamina: 2.948683, time: 2, rarity: 0.65 },
    Species { name: "Mailed butterflyfish", food: Food::Graze, kg: [0.02, 0.19], lw: [0.027701, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.21827, stamina: 3.30767, time: 0, rarity: 0.65 },
    Species { name: "Orange roughy", food: Food::Hunt, kg: [0.5, 3.8], lw: [0.02284, 3.0], habitat: [0.0, 0.1, 0.0, 0.2, 1.0], fight: 0.525096, stamina: 7.848077, time: 0, rarity: 0.4 },
    Species { name: "Pilotfish", food: Food::Hunt, kg: [0.1, 2.0], lw: [0.009259, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.421695, stamina: 6.242641, time: 0, rarity: 0.65 },
    Species { name: "Quoys parrotfish", food: Food::Graze, kg: [0.15, 1.1], lw: [0.020047, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.343226, stamina: 5.146427, time: 0, rarity: 0.65 },
    Species { name: "Remora", food: Food::Hunt, kg: [0.09, 3.8], lw: [0.007422, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.525096, stamina: 7.848077, time: 0, rarity: 0.65 },
    Species { name: "Royal angelfish", food: Food::Graze, kg: [0.05, 0.5], lw: [0.028448, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.269202, stamina: 4.12132, time: 0, rarity: 0.65 },
    Species { name: "Scalloped hammerhead shark", food: Food::Hunt, kg: [5.0, 78.0], lw: [0.004992, 3.0], habitat: [0.03, 0.2, 0.0, 1.0, 0.7], fight: 0.95, stamina: 26.0, time: 0, rarity: 0.035 },
    Species { name: "Silver chimaera", food: Food::Bottom, kg: [0.4, 5.8], lw: [0.004358, 3.0], habitat: [0.0, 0.1, 0.0, 0.2, 1.0], fight: 0.601723, stamina: 9.224957, time: 0, rarity: 0.18 },
    Species { name: "Sleeper shark", food: Food::Bottom, kg: [8.0, 85.0], lw: [0.006149, 3.0], habitat: [0.0, 0.1, 0.0, 0.2, 1.0], fight: 0.95, stamina: 26.0, time: 0, rarity: 0.035 },
    Species { name: "Soldierfish", food: Food::Drift, kg: [0.03, 0.49], lw: [0.018148, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.267731, stamina: 4.1, time: 0, rarity: 0.65 },
    Species { name: "Splendid alfonsino", food: Food::Hunt, kg: [0.36, 3.9], lw: [0.023441, 3.0], habitat: [0.0, 0.1, 0.0, 0.2, 1.0], fight: 0.529632, stamina: 7.924525, time: 0, rarity: 0.4 },
    Species { name: "Splitfin flashlightfish", food: Food::Drift, kg: [0.006, 0.18], lw: [0.01152, 3.0], habitat: [0.0, 0.1, 0.0, 0.2, 1.0], fight: 0.216413, stamina: 3.272792, time: 2, rarity: 0.65 },
    Species { name: "Spotted sardinella", food: Food::Drift, kg: [0.02, 0.2], lw: [0.011379, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.220111, stamina: 3.341641, time: 0, rarity: 0.65 },
    Species { name: "Swell shark", food: Food::Hunt, kg: [1.0, 6.0], lw: [0.006, 3.0], habitat: [0.0, 0.1, 0.0, 0.2, 1.0], fight: 0.6081, stamina: 9.348469, time: 0, rarity: 0.4 },
    Species { name: "Titan triggerfish", food: Food::Bottom, kg: [0.5, 6.4], lw: [0.018659, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.620326, stamina: 9.589466, time: 0, rarity: 0.65 },
    Species { name: "Tricolor parrotfish", food: Food::Graze, kg: [0.2, 3.6], lw: [0.016667, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.515732, stamina: 7.6921, time: 0, rarity: 0.65 },
    Species { name: "Whale shark (juvenile)", food: Food::Hunt, kg: [8.0, 95.0], lw: [0.007808, 3.0], habitat: [0.03, 0.2, 0.0, 1.0, 0.7], fight: 0.95, stamina: 26.0, time: 0, rarity: 0.035 },
    Species { name: "White spotted pufferfish", food: Food::Bottom, kg: [0.09, 1.7], lw: [0.018656, 3.0], habitat: [0.5, 1.0, 0.15, 0.45, 0.08], fight: 0.398515, stamina: 5.911521, time: 0, rarity: 0.65 },
    Species { name: "Whitetip reef shark", food: Food::Hunt, kg: [4.0, 30.0], lw: [0.005598, 3.0], habitat: [0.03, 0.2, 0.0, 1.0, 0.7], fight: 0.935477, stamina: 18.431677, time: 0, rarity: 0.18 },
];
