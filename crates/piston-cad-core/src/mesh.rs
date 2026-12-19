#[derive(Clone, Debug, Default)]
pub struct TriMesh {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
}

impl TriMesh {
    pub fn vertex_count(&self) -> usize {
        self.positions.len() / 3
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn vertex(&self, i: u32) -> [f64; 3] {
        let o = i as usize * 3;
        [self.positions[o], self.positions[o + 1], self.positions[o + 2]]
    }

    pub fn is_watertight(&self) -> bool {
        manifold_report(self).watertight
    }
}

#[derive(Clone, Debug)]
pub struct ManifoldReport {
    pub watertight: bool,
    pub boundary_edges: usize,
    pub nonmanifold_edges: usize,
}

pub fn manifold_report(mesh: &TriMesh) -> ManifoldReport {
    use std::collections::HashMap;
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    let mut directed: HashMap<(u32, u32), i32> = HashMap::new();
    for tri in mesh.indices.as_chunks::<3>().0 {
        let vs = [tri[0], tri[1], tri[2]];
        for k in 0..3 {
            let a = vs[k];
            let b = vs[(k + 1) % 3];
            if a == b {
                return ManifoldReport {
                    watertight: false,
                    boundary_edges: 1,
                    nonmanifold_edges: 0,
                };
            }
            *directed.entry((a, b)).or_insert(0) += 1;
            let key = if a < b { (a, b) } else { (b, a) };
            *edges.entry(key).or_insert(0) += 1;
        }
    }
    let mut boundary = 0;
    let mut nonmanifold = 0;
    for count in edges.values() {
        if *count == 1 {
            boundary += 1;
        } else if *count != 2 {
            nonmanifold += 1;
        }
    }
    // Each directed edge of a closed orientable mesh appears once.
    let bad_orientation = directed.values().any(|c| *c != 1);
    ManifoldReport {
        watertight: boundary == 0 && nonmanifold == 0 && !bad_orientation && !mesh.indices.is_empty(),
        boundary_edges: boundary,
        nonmanifold_edges: nonmanifold,
    }
}

pub fn compute_normals(mesh: &TriMesh) -> Vec<f32> {
    let vcount = mesh.vertex_count();
    let mut normals = vec![0.0f64; vcount * 3];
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
        let nx = uy * vz - uz * vy;
        let ny = uz * vx - ux * vz;
        let nz = ux * vy - uy * vx;
        for &idx in tri {
            let o = idx as usize * 3;
            normals[o] += nx;
            normals[o + 1] += ny;
            normals[o + 2] += nz;
        }
    }
    let mut out = Vec::with_capacity(vcount * 3);
    for i in 0..vcount {
        let o = i * 3;
        let nx = normals[o];
        let ny = normals[o + 1];
        let nz = normals[o + 2];
        let len = (nx * nx + ny * ny + nz * nz).sqrt();
        if len > 1e-18 {
            out.push((nx / len) as f32);
            out.push((ny / len) as f32);
            out.push((nz / len) as f32);
        } else {
            out.push(0.0);
            out.push(0.0);
            out.push(1.0);
        }
    }
    out
}
