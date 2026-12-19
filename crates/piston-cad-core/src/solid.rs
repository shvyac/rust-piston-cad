use crate::error::{CadError, CadResult};
use crate::mesh::TriMesh;
use manifold_rust::linalg::{Vec2, Vec3};
use manifold_rust::manifold::Manifold;
use manifold_rust::types::{Error, Polygons};

#[derive(Clone)]
pub struct Solid {
    pub manifold: Manifold,
}

impl Solid {
    pub fn empty() -> Self {
        Self {
            manifold: Manifold::empty(),
        }
    }

    pub fn from_manifold(manifold: Manifold) -> CadResult<Self> {
        if manifold.status() != Error::NoError {
            return Err(CadError::at(format!(
                "geometry kernel error: {}",
                manifold.status()
            )));
        }
        Ok(Self { manifold })
    }

    pub fn cube(size: [f64; 3], center: bool) -> CadResult<Self> {
        if size.iter().any(|v| *v <= 0.0) {
            return Err(CadError::at("cube size must be positive"));
        }
        Self::from_manifold(Manifold::cube(Vec3::new(size[0], size[1], size[2]), center))
    }

    pub fn cylinder(h: f64, r1: f64, r2: f64, center: bool, segments: i32) -> CadResult<Self> {
        if h <= 0.0 || r1 < 0.0 || r2 < 0.0 || (r1 == 0.0 && r2 == 0.0) {
            return Err(CadError::at("cylinder dimensions are invalid"));
        }
        let segs = segments.max(3);
        Self::from_manifold(Manifold::cylinder_centered(h, r1, r2, segs, center))
    }

    pub fn sphere(r: f64, segments: i32) -> CadResult<Self> {
        if r <= 0.0 {
            return Err(CadError::at("sphere radius must be positive"));
        }
        Self::from_manifold(Manifold::sphere(r, segments.max(4)))
    }

    pub fn revolve(profile: &[[f64; 2]], segments: i32) -> CadResult<Self> {
        if profile.len() < 3 {
            return Err(CadError::at("revolve profile needs at least 3 points"));
        }
        let mut poly = Vec::with_capacity(profile.len());
        for p in profile {
            if p[0] < -1e-9 {
                return Err(CadError::at("revolve profile radius must be >= 0"));
            }
            poly.push(Vec2::new(p[0].max(0.0), p[1]));
        }
        let polygons: Polygons = vec![poly];
        Self::from_manifold(Manifold::revolve(&polygons, segments.max(3), 360.0))
    }

    pub fn translate(&self, v: [f64; 3]) -> CadResult<Self> {
        Self::from_manifold(self.manifold.translate(Vec3::new(v[0], v[1], v[2])))
    }

    pub fn rotate_euler(&self, deg: [f64; 3]) -> CadResult<Self> {
        Self::from_manifold(self.manifold.rotate(deg[0], deg[1], deg[2]))
    }

    pub fn rotate_axis(&self, angle_deg: f64, axis: [f64; 3]) -> CadResult<Self> {
        let len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        if len < 1e-15 {
            return Err(CadError::at("rotate axis must be non-zero"));
        }
        let ax = axis[0] / len;
        let ay = axis[1] / len;
        let az = axis[2] / len;
        // Rodrigues via manifold Euler is awkward; apply warp-free matrix through rotate composition.
        // Convert axis-angle to a sequence that manifold can apply: use its transform by building
        // the rotation with three.js-style basis. We implement axis-angle with warp on vertices
        // only if needed; prefer exact affine transform through rotate() when axis-aligned.
        if ay.abs() < 1e-12 && az.abs() < 1e-12 {
            return self.rotate_euler([angle_deg * ax.signum(), 0.0, 0.0]);
        }
        if ax.abs() < 1e-12 && az.abs() < 1e-12 {
            return self.rotate_euler([0.0, angle_deg * ay.signum(), 0.0]);
        }
        if ax.abs() < 1e-12 && ay.abs() < 1e-12 {
            return self.rotate_euler([0.0, 0.0, angle_deg * az.signum()]);
        }
        let rad = angle_deg.to_radians();
        let (s, c) = rad.sin_cos();
        let t = 1.0 - c;
        let m00 = t * ax * ax + c;
        let m01 = t * ax * ay - s * az;
        let m02 = t * ax * az + s * ay;
        let m10 = t * ax * ay + s * az;
        let m11 = t * ay * ay + c;
        let m12 = t * ay * az - s * ax;
        let m20 = t * ax * az - s * ay;
        let m21 = t * ay * az + s * ax;
        let m22 = t * az * az + c;
        let warped = self.manifold.warp(|v| {
            let x = v.x;
            let y = v.y;
            let z = v.z;
            v.x = m00 * x + m01 * y + m02 * z;
            v.y = m10 * x + m11 * y + m12 * z;
            v.z = m20 * x + m21 * y + m22 * z;
        });
        Self::from_manifold(warped)
    }

    pub fn scale(&self, v: [f64; 3]) -> CadResult<Self> {
        if v.contains(&0.0) {
            return Err(CadError::at("scale factors must be non-zero"));
        }
        Self::from_manifold(self.manifold.scale(Vec3::new(v[0], v[1], v[2])))
    }

    pub fn mirror(&self, n: [f64; 3]) -> CadResult<Self> {
        if n[0] == 0.0 && n[1] == 0.0 && n[2] == 0.0 {
            return Err(CadError::at("mirror normal must be non-zero"));
        }
        Self::from_manifold(self.manifold.mirror(Vec3::new(n[0], n[1], n[2])))
    }

    pub fn union(&self, other: &Self) -> CadResult<Self> {
        if self.manifold.is_empty() {
            return Ok(other.clone());
        }
        if other.manifold.is_empty() {
            return Ok(self.clone());
        }
        Self::from_manifold(self.manifold.union(&other.manifold))
    }

    pub fn difference(&self, other: &Self) -> CadResult<Self> {
        if self.manifold.is_empty() {
            return Ok(self.clone());
        }
        if other.manifold.is_empty() {
            return Ok(self.clone());
        }
        Self::from_manifold(self.manifold.difference(&other.manifold))
    }

    pub fn intersection(&self, other: &Self) -> CadResult<Self> {
        if self.manifold.is_empty() || other.manifold.is_empty() {
            return Ok(Self::empty());
        }
        Self::from_manifold(self.manifold.intersection(&other.manifold))
    }

    pub fn union_all(solids: &[Self]) -> CadResult<Self> {
        let mut acc = Self::empty();
        for s in solids {
            acc = acc.union(s)?;
        }
        Ok(acc)
    }

    pub fn difference_all(solids: &[Self]) -> CadResult<Self> {
        if solids.is_empty() {
            return Ok(Self::empty());
        }
        let mut acc = solids[0].clone();
        for s in &solids[1..] {
            acc = acc.difference(s)?;
        }
        Ok(acc)
    }

    pub fn intersection_all(solids: &[Self]) -> CadResult<Self> {
        if solids.is_empty() {
            return Ok(Self::empty());
        }
        let mut acc = solids[0].clone();
        for s in &solids[1..] {
            acc = acc.intersection(s)?;
        }
        Ok(acc)
    }

    pub fn to_mesh(&self) -> TriMesh {
        if self.manifold.is_empty() {
            return TriMesh::default();
        }
        let gl = self.manifold.get_mesh_gl64(-1);
        let stride = gl.num_prop as usize;
        let nvert = gl.num_vert();
        let mut positions = Vec::with_capacity(nvert * 3);
        for i in 0..nvert {
            let o = i * stride;
            positions.push(gl.vert_properties[o]);
            positions.push(gl.vert_properties[o + 1]);
            positions.push(gl.vert_properties[o + 2]);
        }
        let indices = gl.tri_verts.iter().map(|i| *i as u32).collect();
        TriMesh { positions, indices }
    }

    pub fn kernel_volume(&self) -> f64 {
        if self.manifold.is_empty() {
            0.0
        } else {
            self.manifold.volume()
        }
    }
}

pub fn fragments(fn_override: f64, radius: f64, fa: f64, fs: f64) -> i32 {
    if fn_override > 0.0 {
        return (fn_override.round() as i32).max(3);
    }
    let r = radius.abs().max(1e-9);
    let n_fa = if fa > 0.0 { 360.0 / fa } else { 30.0 };
    let n_fs = if fs > 0.0 {
        (2.0 * std::f64::consts::PI * r) / fs
    } else {
        30.0
    };
    let n = n_fa.min(n_fs).ceil() as i32;
    n.max(5)
}
