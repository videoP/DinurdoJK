// The authored reef fish, in the order of `renderer/marine_fish/species.rs`; the index picks the model and goes over the
// wire, so do not reorder. Weights and length curves are estimates that give each fish its natural size.
// habitat: shallow, reef, pier, open water, deep. Bites only use shallow, open water and deep (`lure_habitat`).
use super::Species;
pub(super) const SPECIES: &[Species] = &[
    Species { name: "Scribbled angelfish", kg: [0.13, 0.62], lw: [0.03, 2.95], habitat: [0.3, 1.0, 0.0, 0.6, 0.2], fight: 0.2, stamina: 3.5, time: 1, rarity: 0.5 },
    Species { name: "Majestic angelfish", kg: [0.15, 0.68], lw: [0.03, 2.95], habitat: [0.5, 1.0, 0.0, 0.6, 0.1], fight: 0.2, stamina: 3.5, time: 1, rarity: 0.6 },
    Species { name: "Blueface angelfish", kg: [0.27, 1.4], lw: [0.03, 2.95], habitat: [0.3, 1.0, 0.0, 0.7, 0.3], fight: 0.25, stamina: 4.0, time: 1, rarity: 0.5 },
    Species { name: "Goldflake angelfish", kg: [0.09, 0.5], lw: [0.03, 2.95], habitat: [0.1, 1.0, 0.0, 0.5, 0.4], fight: 0.2, stamina: 3.0, time: 1, rarity: 0.6 },
    Species { name: "Flagfin angelfish", kg: [0.09, 0.45], lw: [0.03, 2.95], habitat: [0.3, 1.0, 0.0, 0.6, 0.2], fight: 0.2, stamina: 3.0, time: 1, rarity: 0.6 },
    Species { name: "Blueline angelfish", kg: [0.15, 0.68], lw: [0.03, 2.95], habitat: [0.6, 1.0, 0.0, 0.5, 0.0], fight: 0.2, stamina: 3.5, time: 1, rarity: 0.6 },
    Species { name: "Queensland angelfish", kg: [0.09, 0.5], lw: [0.03, 2.95], habitat: [0.3, 1.0, 0.0, 0.6, 0.2], fight: 0.2, stamina: 3.0, time: 1, rarity: 0.5 },
    Species { name: "Clarion angelfish", kg: [0.07, 0.35], lw: [0.03, 2.95], habitat: [0.6, 1.0, 0.0, 0.4, 0.0], fight: 0.15, stamina: 2.5, time: 1, rarity: 0.5 },
    Species { name: "Multibarred angelfish", kg: [0.05, 0.24], lw: [0.03, 2.95], habitat: [0.1, 1.0, 0.0, 0.4, 0.4], fight: 0.15, stamina: 2.5, time: 1, rarity: 0.8 },
    Species { name: "Queen angelfish", kg: [0.55, 2.3], lw: [0.03, 2.95], habitat: [0.4, 1.0, 0.0, 0.6, 0.2], fight: 0.3, stamina: 5.0, time: 1, rarity: 0.3 },
    Species { name: "Moorish idol", kg: [0.14, 0.66], lw: [0.02, 2.95], habitat: [0.8, 1.0, 0.3, 0.6, 0.2], fight: 0.2, stamina: 3.5, time: 1, rarity: 0.7 },
    Species { name: "Black durgon", kg: [0.22, 1.1], lw: [0.024, 2.95], habitat: [0.6, 0.8, 0.3, 1.0, 0.5], fight: 0.5, stamina: 7.0, time: 0, rarity: 0.9 },
    Species { name: "Orange-spotted filefish", kg: [0.01, 0.04], lw: [0.018, 3.0], habitat: [0.8, 1.0, 0.0, 0.3, 0.0], fight: 0.05, stamina: 1.5, time: 1, rarity: 0.4 },
    Species { name: "Klunzinger's wrasse", kg: [0.02, 0.11], lw: [0.012, 3.0], habitat: [1.0, 1.0, 0.4, 0.4, 0.0], fight: 0.1, stamina: 2.0, time: 1, rarity: 0.8 },
    Species { name: "Redcoat", kg: [0.07, 0.35], lw: [0.016, 3.0], habitat: [0.7, 1.0, 0.6, 0.7, 0.4], fight: 0.2, stamina: 3.0, time: 3, rarity: 1.0 },
    Species { name: "Queen parrotfish", kg: [0.5, 2.2], lw: [0.0151, 3.06], habitat: [0.6, 1.0, 0.0, 0.5, 0.0], fight: 0.3, stamina: 5.0, time: 1, rarity: 0.6 },
    Species { name: "Hawaiian bigeye", kg: [0.11, 0.54], lw: [0.018, 2.95], habitat: [0.4, 0.8, 0.4, 0.8, 0.8], fight: 0.25, stamina: 3.5, time: 3, rarity: 1.0 },
    Species { name: "Scrawled filefish", kg: [0.55, 4.4], lw: [0.006, 3.0], habitat: [0.3, 0.8, 0.0, 0.7, 0.5], fight: 0.35, stamina: 7.0, time: 1, rarity: 0.5 },
    Species { name: "Fire goby", kg: [0.002, 0.009], lw: [0.009, 3.0], habitat: [0.2, 1.0, 0.0, 0.3, 0.2], fight: 0.02, stamina: 1.0, time: 1, rarity: 0.8 },
    Species { name: "Banggai cardinalfish", kg: [0.003, 0.015], lw: [0.02, 3.0], habitat: [0.8, 0.8, 0.8, 0.3, 0.0], fight: 0.02, stamina: 1.0, time: 2, rarity: 0.5 },
    Species { name: "Yellow boxfish", kg: [0.09, 0.66], lw: [0.03, 2.75], habitat: [0.6, 1.0, 0.0, 0.4, 0.1], fight: 0.15, stamina: 3.0, time: 1, rarity: 0.4 },
    Species { name: "Mandarinfish", kg: [0.002, 0.007], lw: [0.014, 3.0], habitat: [0.4, 1.0, 0.0, 0.2, 0.0], fight: 0.02, stamina: 1.0, time: 2, rarity: 0.6 },
    Species { name: "Napoleon wrasse", kg: [4.0, 45.0], lw: [0.0123, 3.115], habitat: [0.12, 0.8, 0.0, 0.7, 1.0], fight: 0.9, stamina: 24.0, time: 1, rarity: 0.3 },
    Species { name: "Ocean sunfish", kg: [25.0, 90.0], lw: [0.0454, 3.05], habitat: [0.0, 0.0, 0.0, 1.0, 0.8], fight: 0.6, stamina: 20.0, time: 0, rarity: 0.12 },
];
