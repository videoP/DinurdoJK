//! CPU checks of the river port. The GPU oracle suite was retired with the WGSL river shaders.

#[test]
fn river_initialization_matches_serialized_niagara_graph() {
    use jka_water::river::control::{Controls as StepControls, Frame, Grid};
    let data: serde_json::Value = serde_json::from_str(include_str!(
        "../../jka-water/src/river/control-reference.json"
    ))
    .unwrap();
    for row in data["vectors"].as_array().unwrap() {
        let dx = row["dx"].as_f64().unwrap() as f32;
        let grid = Grid::max_axis([dx * 16.0, dx * 8.0], 16).unwrap();
        let frame = Frame::new(
            grid,
            StepControls {
                substeps: row["substeps"].as_u64().unwrap() as u32,
                speed: row["speed"].as_f64().unwrap() as f32,
                ..StepControls::default()
            },
            0.016,
        )
        .unwrap();
        let p = frame.parameters();
        for (key, value) in [
            ("Emitter.SimDt", p.dt),
            ("Emitter.dx", p.dx),
            ("Emitter.DtOverDx", p.dt_over_dx()),
            ("Emitter.MaxDepth", p.max_depth),
            ("Emitter.MaxVelocity", p.max_velocity),
        ] {
            let expected = row["outputs"][key].as_f64().unwrap() as f32;
            assert!(
                (value - expected).abs() <= expected.abs() * 2e-6,
                "{key}: {value} != serialized-graph {expected}"
            );
        }
    }
}
