# Piston CAD

OpenSCAD-style parametric CAD for internal-combustion engine pistons and general CSG scripts.

The geometry kernel is Rust, compiled to WebAssembly. The browser UI evaluates an OpenSCAD-inspired script, builds a watertight solid, and reports mass properties for MBD/CAE handoff.

When this app and [rust-piston-mesher](https://github.com/shvyac/rust-piston-mesher) are served from the same origin, **Send to Mesher** and **Auto-sync** write the current watertight STL into IndexedDB `cae-suite-sync-v1` / `handoff` / `cad-to-mesher` and notify Mesher on BroadcastChannel `cae-suite-sync-v1`.

## System Architecture

![Rust CAE/MBD Whole-System Architecture](docs/figures/whole_system_architecture.svg)

This repository is part of a four-repository Rust CAE/MBD suite:

1. **[rust-piston-cad](https://github.com/shvyac/rust-piston-cad)** (this repository) — Stage 1 — 3D parametric CAD
2. [rust-piston-mesher](https://github.com/shvyac/rust-piston-mesher) — Stage 2 — 3D hexahedral / tetrahedral mesher
3. [mbd-rust](https://github.com/shvyac/mbd-rust) — Stage 3 — 3D FE Craig–Bampton reduction and MBD solver
4. [rust-piston-post](https://github.com/shvyac/rust-piston-post) — Stage 4 — 3D CAE/MBD post-processor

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
