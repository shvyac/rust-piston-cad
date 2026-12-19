# Piston CAD

OpenSCAD-style parametric CAD for internal-combustion engine pistons and general CSG scripts.

The geometry kernel is Rust, compiled to WebAssembly. The browser UI evaluates an OpenSCAD-inspired script, builds a watertight solid, and reports mass properties for MBD/CAE handoff.

## Layout

- `crates/piston-cad-core` — DSL, Manifold CSG, piston builder, mass properties, STL/OBJ/JSON exporters
- `web` — Three.js viewport and parameter/code editor

## Develop

```bash
npm install
npm run build:wasm
npm run dev
```

Native checks:

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## Script notes

Trigonometric functions follow OpenSCAD and take degrees. `$fn` sets circular resolution. `piston(...)` builds the parametric piston; `union`, `difference`, `intersection`, primitives, and transforms cover general CSG.
