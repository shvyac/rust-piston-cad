use crate::mesh::{manifold_report, TriMesh};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct BoundingBox {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub size: [f64; 3],
}

#[derive(Clone, Debug, Serialize)]
pub struct MassProperties {
    pub volume_mm3: f64,
    pub volume_cm3: f64,
    pub mass_g: f64,
    pub mass_kg: f64,
    pub density_kg_m3: f64,
    pub center_of_mass: [f64; 3],
    pub inertia_xx: f64,
    pub inertia_yy: f64,
    pub inertia_zz: f64,
    pub inertia_xy: f64,
    pub inertia_xz: f64,
    pub inertia_yz: f64,
    pub bounding_box: BoundingBox,
    pub triangles: usize,
    pub vertices: usize,
    pub watertight: bool,
    pub boundary_edges: usize,
    pub nonmanifold_edges: usize,
}

pub fn compute_properties(mesh: &TriMesh, density_kg_m3: f64) -> MassProperties {
    let report = manifold_report(mesh);
    let bbox = bounding_box(mesh);
    if mesh.triangle_count() == 0 {
        return MassProperties {
            volume_mm3: 0.0,
            volume_cm3: 0.0,
            mass_g: 0.0,
            mass_kg: 0.0,
            density_kg_m3,
            center_of_mass: [0.0; 3],
            inertia_xx: 0.0,
            inertia_yy: 0.0,
            inertia_zz: 0.0,
            inertia_xy: 0.0,
            inertia_xz: 0.0,
            inertia_yz: 0.0,
            bounding_box: bbox,
            triangles: 0,
            vertices: 0,
            watertight: false,
            boundary_edges: report.boundary_edges,
            nonmanifold_edges: report.nonmanifold_edges,
        };
    }

    let mut vol6 = 0.0;
    let mut cx = 0.0;
    let mut cy = 0.0;
    let mut cz = 0.0;
    let mut int_x2 = 0.0;
    let mut int_y2 = 0.0;
    let mut int_z2 = 0.0;
    let mut int_xy = 0.0;
    let mut int_xz = 0.0;
    let mut int_yz = 0.0;

    for tri in mesh.indices.as_chunks::<3>().0 {
        let a = mesh.vertex(tri[0]);
        let b = mesh.vertex(tri[1]);
        let c = mesh.vertex(tri[2]);
        let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
        vol6 += det;
        cx += (a[0] + b[0] + c[0]) * det;
        cy += (a[1] + b[1] + c[1]) * det;
        cz += (a[2] + b[2] + c[2]) * det;

        int_x2 += det
            * (a[0] * a[0] + b[0] * b[0] + c[0] * c[0] + a[0] * b[0] + a[0] * c[0] + b[0] * c[0]);
        int_y2 += det
            * (a[1] * a[1] + b[1] * b[1] + c[1] * c[1] + a[1] * b[1] + a[1] * c[1] + b[1] * c[1]);
        int_z2 += det
            * (a[2] * a[2] + b[2] * b[2] + c[2] * c[2] + a[2] * b[2] + a[2] * c[2] + b[2] * c[2]);
        int_xy += det
            * (2.0 * a[0] * a[1]
                + 2.0 * b[0] * b[1]
                + 2.0 * c[0] * c[1]
                + a[0] * b[1]
                + b[0] * a[1]
                + a[0] * c[1]
                + c[0] * a[1]
                + b[0] * c[1]
                + c[0] * b[1]);
        int_xz += det
            * (2.0 * a[0] * a[2]
                + 2.0 * b[0] * b[2]
                + 2.0 * c[0] * c[2]
                + a[0] * b[2]
                + b[0] * a[2]
                + a[0] * c[2]
                + c[0] * a[2]
                + b[0] * c[2]
                + c[0] * b[2]);
        int_yz += det
            * (2.0 * a[1] * a[2]
                + 2.0 * b[1] * b[2]
                + 2.0 * c[1] * c[2]
                + a[1] * b[2]
                + b[1] * a[2]
                + a[1] * c[2]
                + c[1] * a[2]
                + b[1] * c[2]
                + c[1] * b[2]);
    }

    let volume = vol6 / 6.0;
    let sign = if volume < 0.0 { -1.0 } else { 1.0 };
    let volume_abs = volume.abs();
    let (com, ixx, iyy, izz, ixy, ixz, iyz) = if volume_abs < 1e-12 {
        ([0.0; 3], 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
    } else {
        let com = [cx / (24.0 * volume), cy / (24.0 * volume), cz / (24.0 * volume)];
        // Integrals above used signed det; divide by the matching factorial and apply orientation.
        let x2 = sign * int_x2 / 60.0;
        let y2 = sign * int_y2 / 60.0;
        let z2 = sign * int_z2 / 60.0;
        let xy = sign * int_xy / 120.0;
        let xz = sign * int_xz / 120.0;
        let yz = sign * int_yz / 120.0;
        let ixx_o = y2 + z2;
        let iyy_o = x2 + z2;
        let izz_o = x2 + y2;
        let ixy_o = -xy;
        let ixz_o = -xz;
        let iyz_o = -yz;
        // Shift unit-density inertia from origin to CoM.
        let ixx = ixx_o - volume_abs * (com[1] * com[1] + com[2] * com[2]);
        let iyy = iyy_o - volume_abs * (com[0] * com[0] + com[2] * com[2]);
        let izz = izz_o - volume_abs * (com[0] * com[0] + com[1] * com[1]);
        let ixy = ixy_o + volume_abs * com[0] * com[1];
        let ixz = ixz_o + volume_abs * com[0] * com[2];
        let iyz = iyz_o + volume_abs * com[1] * com[2];
        (com, ixx, iyy, izz, ixy, ixz, iyz)
    };

    // density kg/m^3 * mm^3 -> grams: * 1e-6
    let mass_g = volume_abs * density_kg_m3 * 1e-6;
    // inertia: mm^5 * (g/mm^3) = g·mm^2. density g/mm^3 = kg/m^3 * 1e-6
    let dens_g_mm3 = density_kg_m3 * 1e-6;
    MassProperties {
        volume_mm3: volume_abs,
        volume_cm3: volume_abs / 1000.0,
        mass_g,
        mass_kg: mass_g / 1000.0,
        density_kg_m3,
        center_of_mass: com,
        inertia_xx: ixx * dens_g_mm3,
        inertia_yy: iyy * dens_g_mm3,
        inertia_zz: izz * dens_g_mm3,
        inertia_xy: ixy * dens_g_mm3,
        inertia_xz: ixz * dens_g_mm3,
        inertia_yz: iyz * dens_g_mm3,
        bounding_box: bbox,
        triangles: mesh.triangle_count(),
        vertices: mesh.vertex_count(),
        watertight: report.watertight,
        boundary_edges: report.boundary_edges,
        nonmanifold_edges: report.nonmanifold_edges,
    }
}

fn bounding_box(mesh: &TriMesh) -> BoundingBox {
    if mesh.positions.is_empty() {
        return BoundingBox {
            min: [0.0; 3],
            max: [0.0; 3],
            size: [0.0; 3],
        };
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for p in mesh.positions.as_chunks::<3>().0 {
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    BoundingBox {
        size: [max[0] - min[0], max[1] - min[1], max[2] - min[2]],
        min,
        max,
    }
}
