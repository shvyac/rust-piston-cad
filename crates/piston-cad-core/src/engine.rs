use crate::dsl::evaluate_source;
use crate::error::CadError;
use crate::export::{export_mbd_json, export_obj, export_stl_binary};
use crate::mesh::{compute_normals, TriMesh};
use crate::piston::PistonParams;
use crate::presets::preset_script;
use crate::properties::{compute_properties, MassProperties};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct BuildError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct BuildResult {
    pub ok: bool,
    pub error: Option<BuildError>,
    pub build_ms: f64,
    pub properties: Option<MassProperties>,
    pub preset: String,
    pub crown_z: f64,
    pub pin_z: f64,
}

pub struct Engine {
    mesh: TriMesh,
    normals: Vec<f32>,
    properties: Option<MassProperties>,
    params: serde_json::Value,
    piston: Option<PistonParams>,
    preset: String,
    material: String,
    density: f64,
    last_source: String,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Self {
        Self {
            mesh: TriMesh::default(),
            normals: Vec::new(),
            properties: None,
            params: serde_json::Value::Null,
            piston: None,
            preset: "mbd-86".into(),
            material: "AlSi piston alloy".into(),
            density: 2700.0,
            last_source: String::new(),
        }
    }

    pub fn evaluate(&mut self, source: &str, density_kg_m3: f64, material: &str) -> BuildResult {
        let t0 = now_ms();
        self.density = if density_kg_m3 > 0.0 {
            density_kg_m3
        } else {
            2700.0
        };
        self.material = material.to_string();
        self.last_source = source.to_string();

        match evaluate_source(source) {
            Ok(output) => {
                let mesh = output.solid.to_mesh();
                let props = compute_properties(&mesh, self.density);
                self.normals = compute_normals(&mesh);
                self.mesh = mesh;
                self.properties = Some(props.clone());
                self.params = output.params;
                self.piston = output.piston;
                self.preset = output.preset_hint;
                BuildResult {
                    ok: true,
                    error: None,
                    build_ms: now_ms() - t0,
                    properties: Some(props),
                    preset: self.preset.clone(),
                    crown_z: self.crown_z(),
                    pin_z: self.pin_z(),
                }
            }
            Err(err) => BuildResult {
                ok: false,
                error: Some(BuildError {
                    message: err.message,
                    line: err.line,
                    column: err.column,
                }),
                build_ms: now_ms() - t0,
                properties: self.properties.clone(),
                preset: self.preset.clone(),
                crown_z: self.crown_z(),
                pin_z: self.pin_z(),
            },
        }
    }

    pub fn mesh(&self) -> &TriMesh {
        &self.mesh
    }

    pub fn normals(&self) -> &[f32] {
        &self.normals
    }

    pub fn positions_f32(&self) -> Vec<f32> {
        self.mesh.positions.iter().map(|v| *v as f32).collect()
    }

    pub fn stl(&self) -> Vec<u8> {
        export_stl_binary(&self.mesh, &self.preset)
    }

    pub fn obj(&self) -> String {
        export_obj(&self.mesh, &self.preset)
    }

    pub fn mbd_json(&self) -> String {
        let props = self
            .properties
            .clone()
            .unwrap_or_else(|| compute_properties(&self.mesh, self.density));
        export_mbd_json(
            &self.preset,
            &self.material,
            self.density,
            self.params.clone(),
            &props,
            self.crown_z(),
            self.pin_z(),
        )
    }

    pub fn crown_z(&self) -> f64 {
        self.piston
            .as_ref()
            .map(|p| p.skirt_height)
            .or_else(|| self.properties.as_ref().map(|p| p.bounding_box.max[2]))
            .unwrap_or(0.0)
    }

    pub fn pin_z(&self) -> f64 {
        self.piston
            .as_ref()
            .map(|p| p.pin_center_z())
            .unwrap_or(0.0)
    }
}

pub fn load_preset(id: &str) -> Result<&'static str, CadError> {
    preset_script(id).ok_or_else(|| CadError::at(format!("unknown preset '{id}'")))
}

fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::Date::now()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64() * 1000.0)
            .unwrap_or(0.0)
    }
}
