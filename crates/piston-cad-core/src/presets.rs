pub struct Preset {
    pub id: &'static str,
    pub title: &'static str,
    pub title_ja: &'static str,
    pub script: &'static str,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "mbd-86",
        title: "mbd-rust 86 mm piston",
        title_ja: "mbd-rust 86 mm ピストン",
        script: MBD_86,
    },
    Preset {
        id: "racing-slipper",
        title: "Racing slipper piston",
        title_ja: "レーシング・スリッパピストン",
        script: RACING,
    },
    Preset {
        id: "diesel-bowl",
        title: "Diesel bowl piston",
        title_ja: "ディーゼル・ボウルピストン",
        script: DIESEL,
    },
    Preset {
        id: "csg-demo",
        title: "OpenSCAD CSG demo",
        title_ja: "OpenSCAD CSG デモ",
        script: CSG_DEMO,
    },
];

pub fn preset_script(id: &str) -> Option<&'static str> {
    PRESETS.iter().find(|p| p.id == id).map(|p| p.script)
}

const MBD_86: &str = r#"// mbd-rust single-cylinder 86 mm engine piston
// Units: millimetres. Pin axis is +X, crown is +Z.
$fn = 64;

bore = 86;
piston_od = 85.9;
skirt_height = 55;
compression_height = 32;
crown_thickness = 7.5;
pin_bore = 20;
ring_count = 3;
ring_width = 1.2;
ring_depth = 3.5;
oil_ring_width = 2.8;
oil_ring_depth = 3.6;
top_land = 6.0;
ring_land = 3.0;
skirt_wall = 5.0;
boss_diameter = 36;
slipper_cutout = 15;
bowl_depth = 1.2;
bowl_radius = 28;
valve_relief_depth = 1.6;
valve_relief_radius = 13.5;
crown_chamfer = 0.6;

piston(
  bore = bore,
  piston_od = piston_od,
  skirt_height = skirt_height,
  compression_height = compression_height,
  crown_thickness = crown_thickness,
  pin_bore = pin_bore,
  ring_count = ring_count,
  ring_width = ring_width,
  ring_depth = ring_depth,
  oil_ring_width = oil_ring_width,
  oil_ring_depth = oil_ring_depth,
  top_land = top_land,
  ring_land = ring_land,
  skirt_wall = skirt_wall,
  boss_diameter = boss_diameter,
  slipper_cutout = slipper_cutout,
  bowl_depth = bowl_depth,
  bowl_radius = bowl_radius,
  valve_relief_depth = valve_relief_depth,
  valve_relief_radius = valve_relief_radius,
  crown_chamfer = crown_chamfer
);
"#;

const RACING: &str = r#"// Lightweight racing slipper piston
$fn = 64;

bore = 86;
piston_od = 85.85;
skirt_height = 46;
compression_height = 28.5;
crown_thickness = 6.2;
pin_bore = 19;
ring_count = 3;
ring_width = 1.0;
ring_depth = 3.2;
oil_ring_width = 2.0;
oil_ring_depth = 3.4;
top_land = 5.0;
ring_land = 2.6;
skirt_wall = 4.4;
boss_diameter = 32;
slipper_cutout = 22;
bowl_depth = 0.6;
bowl_radius = 26;
valve_relief_depth = 2.4;
valve_relief_radius = 15;
crown_chamfer = 0.5;

piston(
  bore = bore,
  piston_od = piston_od,
  skirt_height = skirt_height,
  compression_height = compression_height,
  crown_thickness = crown_thickness,
  pin_bore = pin_bore,
  ring_count = ring_count,
  ring_width = ring_width,
  ring_depth = ring_depth,
  oil_ring_width = oil_ring_width,
  oil_ring_depth = oil_ring_depth,
  top_land = top_land,
  ring_land = ring_land,
  skirt_wall = skirt_wall,
  boss_diameter = boss_diameter,
  slipper_cutout = slipper_cutout,
  bowl_depth = bowl_depth,
  bowl_radius = bowl_radius,
  valve_relief_depth = valve_relief_depth,
  valve_relief_radius = valve_relief_radius,
  crown_chamfer = crown_chamfer
);
"#;

const DIESEL: &str = r#"// Diesel bowl piston: thicker crown and combustion bowl
$fn = 64;

bore = 86;
piston_od = 85.8;
skirt_height = 62;
compression_height = 38;
crown_thickness = 12.5;
pin_bore = 22;
ring_count = 3;
ring_width = 1.5;
ring_depth = 3.8;
oil_ring_width = 3.0;
oil_ring_depth = 4.0;
top_land = 8.0;
ring_land = 3.4;
skirt_wall = 5.0;
boss_diameter = 40;
slipper_cutout = 10;
bowl_depth = 11.5;
bowl_radius = 24;
valve_relief_depth = 0;
valve_relief_radius = 12;
crown_chamfer = 0.8;

piston(
  bore = bore,
  piston_od = piston_od,
  skirt_height = skirt_height,
  compression_height = compression_height,
  crown_thickness = crown_thickness,
  pin_bore = pin_bore,
  ring_count = ring_count,
  ring_width = ring_width,
  ring_depth = ring_depth,
  oil_ring_width = oil_ring_width,
  oil_ring_depth = oil_ring_depth,
  top_land = top_land,
  ring_land = ring_land,
  skirt_wall = skirt_wall,
  boss_diameter = boss_diameter,
  slipper_cutout = slipper_cutout,
  bowl_depth = bowl_depth,
  bowl_radius = bowl_radius,
  valve_relief_depth = valve_relief_depth,
  valve_relief_radius = valve_relief_radius,
  crown_chamfer = crown_chamfer
);
"#;

const CSG_DEMO: &str = r#"// General OpenSCAD-style CSG: flange with a bolt circle
$fn = 48;

outer_r = 32;
inner_r = 10;
thickness = 8;
bolt_r = 3.2;
bolt_pcd = 24;
bolt_count = 6;

difference() {
  union() {
    cylinder(h = thickness, r = outer_r);
    translate([0, 0, thickness])
      cylinder(h = 10, r = inner_r + 4);
  }
  translate([0, 0, -1])
    cylinder(h = thickness + 14, r = inner_r);
  for (i = [0:bolt_count - 1]) {
    rotate([0, 0, i * 360 / bolt_count])
      translate([bolt_pcd, 0, -1])
        cylinder(h = thickness + 2, r = bolt_r);
  }
}
"#;
