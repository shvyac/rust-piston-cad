use crate::engine::Engine;
use crate::presets::PRESETS;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct CadEngine {
    inner: Engine,
}

#[wasm_bindgen]
impl CadEngine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> CadEngine {
        #[cfg(target_arch = "wasm32")]
        console_error_panic_hook::set_once();
        CadEngine {
            inner: Engine::new(),
        }
    }

    pub fn evaluate(&mut self, source: &str, density_kg_m3: f64, material: &str) -> String {
        let result = self.inner.evaluate(source, density_kg_m3, material);
        serde_json::to_string(&result).unwrap_or_else(|_| {
            "{\"ok\":false,\"error\":{\"message\":\"serialize failed\",\"line\":1,\"column\":1}}"
                .into()
        })
    }

    pub fn positions(&self) -> Vec<f32> {
        self.inner.positions_f32()
    }

    pub fn indices(&self) -> Vec<u32> {
        self.inner.mesh().indices.clone()
    }

    pub fn normals(&self) -> Vec<f32> {
        self.inner.normals().to_vec()
    }

    pub fn export_stl(&self) -> Vec<u8> {
        self.inner.stl()
    }

    pub fn export_obj(&self) -> String {
        self.inner.obj()
    }

    pub fn export_mbd_json(&self) -> String {
        self.inner.mbd_json()
    }

    pub fn preset_script(id: &str) -> String {
        crate::presets::preset_script(id)
            .unwrap_or("")
            .to_string()
    }

    pub fn preset_catalog() -> String {
        let items: Vec<serde_json::Value> = PRESETS
            .iter()
            .map(|p| {
                serde_json::json!({
                    "id": p.id,
                    "title": p.title,
                    "title_ja": p.title_ja,
                })
            })
            .collect();
        serde_json::to_string(&items).unwrap_or_else(|_| "[]".into())
    }
}

impl Default for CadEngine {
    fn default() -> Self {
        Self::new()
    }
}
