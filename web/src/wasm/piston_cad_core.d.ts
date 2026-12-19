/* tslint:disable */
/* eslint-disable */

export class CadEngine {
    free(): void;
    [Symbol.dispose](): void;
    evaluate(source: string, density_kg_m3: number, material: string): string;
    export_mbd_json(): string;
    export_obj(): string;
    export_stl(): Uint8Array;
    indices(): Uint32Array;
    constructor();
    normals(): Float32Array;
    positions(): Float32Array;
    static preset_catalog(): string;
    static preset_script(id: string): string;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_cadengine_free: (a: number, b: number) => void;
    readonly cadengine_evaluate: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly cadengine_export_mbd_json: (a: number) => [number, number];
    readonly cadengine_export_obj: (a: number) => [number, number];
    readonly cadengine_export_stl: (a: number) => [number, number];
    readonly cadengine_indices: (a: number) => [number, number];
    readonly cadengine_new: () => number;
    readonly cadengine_normals: (a: number) => [number, number];
    readonly cadengine_positions: (a: number) => [number, number];
    readonly cadengine_preset_catalog: () => [number, number];
    readonly cadengine_preset_script: (a: number, b: number) => [number, number];
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
