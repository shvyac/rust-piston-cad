use crate::mesh::TriMesh;
use crate::properties::MassProperties;
use serde::Serialize;

pub fn export_stl_binary(mesh: &TriMesh, name: &str) -> Vec<u8> {
    let tri_count = mesh.triangle_count() as u32;
    let mut out = Vec::with_capacity(84 + mesh.triangle_count() * 50);
    let mut header = [0u8; 80];
    let label = format!("piston-cad {name}");
    let bytes = label.as_bytes();
    let n = bytes.len().min(80);
    header[..n].copy_from_slice(&bytes[..n]);
    out.extend_from_slice(&header);
    out.extend_from_slice(&tri_count.to_le_bytes());
    for tri in mesh.indices.as_chunks::<3>().0 {
        let a = mesh.vertex(tri[0]);
        let b = mesh.vertex(tri[1]);
        let c = mesh.vertex(tri[2]);
        let ux = b[0] - a[0];
        let uy = b[1] - a[1];
        let uz = b[2] - a[2];
        let vx = c[0] - a[0];
        let vy = c[1] - a[1];
        let vz = c[2] - a[2];
        let mut nx = uy * vz - uz * vy;
        let mut ny = uz * vx - ux * vz;
        let mut nz = ux * vy - uy * vx;
        let len = (nx * nx + ny * ny + nz * nz).sqrt();
        if len > 1e-18 {
            nx /= len;
            ny /= len;
            nz /= len;
        }
        for v in [nx, ny, nz, a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]] {
            out.extend_from_slice(&(v as f32).to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

pub fn export_obj(mesh: &TriMesh, name: &str) -> String {
    let mut out = String::new();
    out.push_str(&format!("# piston-cad {name}\n"));
    out.push_str("o piston\n");
    for p in mesh.positions.as_chunks::<3>().0 {
        out.push_str(&format!("v {:.6} {:.6} {:.6}\n", p[0], p[1], p[2]));
    }
    for tri in mesh.indices.as_chunks::<3>().0 {
        out.push_str(&format!("f {} {} {}\n", tri[0] + 1, tri[1] + 1, tri[2] + 1));
    }
    out
}

#[derive(Serialize)]
pub struct MbdSummary<'a> {
    pub format: &'static str,
    pub units: MbdUnits,
    pub preset: &'a str,
    pub material: MaterialInfo,
    pub parameters: serde_json::Value,
    pub mass_properties: &'a MassProperties,
    pub references: ReferenceFrames,
}

#[derive(Serialize)]
pub struct MbdUnits {
    pub length: &'static str,
    pub mass: &'static str,
    pub inertia: &'static str,
}

#[derive(Serialize)]
pub struct MaterialInfo {
    pub name: String,
    pub density_kg_m3: f64,
}

#[derive(Serialize)]
pub struct ReferenceFrames {
    pub crown_center: [f64; 3],
    pub wrist_pin_center: [f64; 3],
    pub wrist_pin_axis: [f64; 3],
    pub skirt_bottom_center: [f64; 3],
}

pub fn export_mbd_json(
    preset: &str,
    material_name: &str,
    density_kg_m3: f64,
    parameters: serde_json::Value,
    props: &MassProperties,
    crown_z: f64,
    pin_z: f64,
) -> String {
    let summary = MbdSummary {
        format: "piston-cad-mbd-v1",
        units: MbdUnits {
            length: "mm",
            mass: "g",
            inertia: "g*mm^2",
        },
        preset,
        material: MaterialInfo {
            name: material_name.to_string(),
            density_kg_m3,
        },
        parameters,
        mass_properties: props,
        references: ReferenceFrames {
            crown_center: [0.0, 0.0, crown_z],
            wrist_pin_center: [0.0, 0.0, pin_z],
            wrist_pin_axis: [1.0, 0.0, 0.0],
            skirt_bottom_center: [0.0, 0.0, 0.0],
        },
    };
    serde_json::to_string_pretty(&summary).unwrap_or_else(|_| "{}".to_string())
}
