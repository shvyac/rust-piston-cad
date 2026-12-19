use piston_cad_core::engine::Engine;
use piston_cad_core::piston::{build_piston, PistonParams};
use piston_cad_core::presets::preset_script;
use piston_cad_core::properties::compute_properties;

fn eval(src: &str) -> Engine {
    let mut engine = Engine::new();
    let result = engine.evaluate(src, 2700.0, "AlSi piston alloy");
    assert!(
        result.ok,
        "eval failed: {:?}",
        result.error
    );
    engine
}

#[test]
fn dsl_arithmetic_trig_and_assignment() {
    let engine = eval(
        r#"
        // cube whose side is 10
        a = 4 + 6;
        b = sin(90) * a;
        cube([b, a, 2], center = false);
        "#,
    );
    let props = compute_properties(engine.mesh(), 2700.0);
    assert!((props.volume_mm3 - 200.0).abs() < 1e-6);
    assert!(props.watertight);
}

#[test]
fn dsl_let_for_if_and_comments() {
    let engine = eval(
        r#"
        /* bolt circle of four posts */
        $fn = 16;
        n = 4;
        if (n > 0) {
          union() {
            for (i = [0:n-1]) {
              let (ang = i * 90)
                rotate([0, 0, ang])
                  translate([12, 0, 0])
                    cylinder(h = 6, r = 2);
            }
          }
        }
        "#,
    );
    let props = compute_properties(engine.mesh(), 2700.0);
    assert!(props.volume_mm3 > 200.0);
    assert!(props.triangles > 20);
    assert!(props.watertight);
}

#[test]
fn csg_difference_cube_minus_cylinder() {
    let engine = eval(
        r#"
        $fn = 32;
        difference() {
          cube([20, 20, 20], center = true);
          cylinder(h = 30, r = 4, center = true);
        }
        "#,
    );
    let props = compute_properties(engine.mesh(), 2700.0);
    let expected = 20.0 * 20.0 * 20.0 - std::f64::consts::PI * 16.0 * 20.0;
    assert!(
        (props.volume_mm3 - expected).abs() / expected < 0.03,
        "volume {} expected ~{}",
        props.volume_mm3,
        expected
    );
    assert!(props.watertight);
}

#[test]
fn csg_union_and_intersection() {
    let unioned = eval(
        r#"
        union() {
          cube([10, 10, 10]);
          translate([10, 0, 0]) cube([10, 10, 10]);
        }
        "#,
    );
    let up = compute_properties(unioned.mesh(), 2700.0);
    assert!((up.volume_mm3 - 2000.0).abs() < 1.0);

    let hit = eval(
        r#"
        intersection() {
          cube([10, 10, 10]);
          translate([5, 0, 0]) cube([10, 10, 10]);
        }
        "#,
    );
    let ip = compute_properties(hit.mesh(), 2700.0);
    assert!((ip.volume_mm3 - 500.0).abs() < 1.0);
}

#[test]
fn transforms_translate_rotate_scale_mirror() {
    let engine = eval(
        r#"
        mirror([1, 0, 0])
          translate([5, 0, 0])
            scale([1, 1, 2])
              cube([4, 4, 4]);
        "#,
    );
    let props = compute_properties(engine.mesh(), 1000.0);
    assert!((props.volume_mm3 - 128.0).abs() < 1e-4);
    assert!(props.bounding_box.max[0] < 0.0);
}

#[test]
fn syntax_error_reports_line_and_column() {
    let mut engine = Engine::new();
    let result = engine.evaluate("cube([10, 10, 10]\n", 2700.0, "alu");
    assert!(!result.ok);
    let err = result.error.expect("error");
    assert!(err.line >= 1);
    assert!(err.column >= 1);
    assert!(!err.message.is_empty());
}

#[test]
fn default_piston_is_watertight_and_in_mass_range() {
    let solid = build_piston(&PistonParams::mbd_86()).expect("piston");
    let mesh = solid.to_mesh();
    let props = compute_properties(&mesh, 2700.0);
    assert!(props.watertight, "boundary {} nonmanifold {}", props.boundary_edges, props.nonmanifold_edges);
    assert!(
        props.mass_g > 300.0 && props.mass_g < 400.0,
        "default piston mass {} g outside 300-400 g",
        props.mass_g
    );
    assert!(props.center_of_mass[2] > 10.0 && props.center_of_mass[2] < 45.0);
    assert!(props.inertia_xx > 0.0 && props.inertia_yy > 0.0 && props.inertia_zz > 0.0);
    assert_eq!(props.triangles, mesh.triangle_count());
}

#[test]
fn preset_scripts_evaluate() {
    for id in ["mbd-86", "racing-slipper", "diesel-bowl", "csg-demo"] {
        let src = preset_script(id).expect(id);
        let engine = eval(src);
        let props = compute_properties(engine.mesh(), 2700.0);
        assert!(props.watertight, "{id} not watertight");
        assert!(props.volume_mm3 > 100.0, "{id} volume {}", props.volume_mm3);
    }
}

#[test]
fn stl_and_obj_and_json_export() {
    let mut engine = Engine::new();
    let src = preset_script("mbd-86").unwrap();
    let result = engine.evaluate(src, 2700.0, "AlSi piston alloy");
    assert!(result.ok);
    let stl = engine.stl();
    assert!(stl.len() > 84);
    let tri_count = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
    assert_eq!(tri_count, engine.mesh().triangle_count());
    assert_eq!(stl.len(), 84 + tri_count * 50);

    let obj = engine.obj();
    assert!(obj.contains("\nv "));
    assert!(obj.contains("\nf "));

    let json = engine.mbd_json();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["format"], "piston-cad-mbd-v1");
    assert!(value["mass_properties"]["mass_g"].as_f64().unwrap() > 0.0);
    assert!(value["references"]["wrist_pin_center"].is_array());
    assert!(value["mass_properties"]["inertia_xx"].as_f64().unwrap() > 0.0);
}

#[test]
fn cube_mass_matches_density() {
    let engine = eval("cube([10, 10, 10]);");
    let props = compute_properties(engine.mesh(), 2700.0);
    // 1000 mm^3 = 1 cm^3; 2700 kg/m^3 -> 2.7 g
    assert!((props.mass_g - 2.7).abs() < 1e-6);
    assert!((props.center_of_mass[0] - 5.0).abs() < 1e-6);
}

#[test]
fn revolve_lathe_builds_solid() {
    let engine = eval(
        r#"
        $fn = 32;
        lathe(points = [[0, 0], [10, 0], [10, 8], [6, 12], [0, 12]]);
        "#,
    );
    let props = compute_properties(engine.mesh(), 2700.0);
    assert!(props.volume_mm3 > 1000.0);
    assert!(props.watertight);
}
