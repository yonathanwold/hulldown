/* tslint:disable */
/* eslint-disable */

/**
 * Collects the slices of a scene and finds the ships in them.
 */
export class Finder {
    free(): void;
    [Symbol.dispose](): void;
    add(slice: number, pixels: Uint16Array | number[]): void;
    /**
     * The pass as a film around a place: gray values for eight looks, one after another.
     */
    film(east: number, north: number, size: number): Uint8Array;
    /**
     * Finds the ships once every slice is there.
     */
    judge(): string;
    constructor(description: Uint8Array | number[]);
}

/**
 * Turns a recording from a satellite into a scene, a few pulses at a time.
 */
export class Importer {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Chooses the patch of ground to keep.
     */
    aim(latitude: number, longitude: number, size: number, spacing: number): void;
    /**
     * The finished scene. `ships` is a table of broadcasts, or empty.
     */
    finish(name: string, ships: string): Uint8Array;
    info(): string;
    constructor(description: string, vectors: Uint8Array | number[]);
    /**
     * Takes in some whole pulses.
     */
    push(bytes: Uint8Array | number[]): void;
}

export class Load {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    echoes(): Float32Array;
    lines(): number;
    pulses(): number;
    reads(): Float32Array;
    /**
     * Eight numbers each, because the card likes them in groups of four.
     */
    shapes(): Float32Array;
}

export class Scene {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * What the shaders need to know to form slices of this scene, as JSON.
     */
    card(): string;
    /**
     * How far off a slice from the graphics card is, as a share of its brightness. Looks at two
     * patches, one in a corner and one in the middle.
     */
    check(block: number, bytes: Uint8Array | number[], pixels: Uint16Array | number[]): number;
    /**
     * The echoes themselves as gray values, one row for each pulse, thinned out to fit.
     */
    echoes(block: number, bytes: Uint8Array | number[], columns: number, rows: number): Uint8Array;
    /**
     * Forms one block. Gives two 16-bit numbers for each pixel, and for the rough look only one
     * pixel for every four each way.
     */
    form(block: number, bytes: Uint8Array | number[]): Uint16Array;
    info(): string;
    /**
     * Everything the graphics card needs for one slice.
     */
    load(block: number, bytes: Uint8Array | number[]): Load;
    constructor(description: Uint8Array | number[]);
    /**
     * How much of each slice from `from` up to `to` goes into a picture, and which group of
     * waves it belongs to: two numbers for each.
     */
    shares(from: number, to: number): Float32Array;
}

/**
 * Bytes at the start of a recording that say where everything else is.
 */
export function head(): number;

/**
 * Where a recording's description, pulses and echoes are: a start and an end for each.
 */
export function layout(head: Uint8Array | number[]): Float64Array;

/**
 * Bytes of a scene's description, from its first few.
 */
export function length(start: Uint8Array | number[]): number;

/**
 * Bytes at the start of a scene that say how long its description is.
 */
export function start(): number;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_finder_free: (a: number, b: number) => void;
    readonly __wbg_importer_free: (a: number, b: number) => void;
    readonly __wbg_load_free: (a: number, b: number) => void;
    readonly __wbg_scene_free: (a: number, b: number) => void;
    readonly finder_add: (a: number, b: number, c: number, d: number) => void;
    readonly finder_film: (a: number, b: number, c: number, d: number) => [number, number];
    readonly finder_judge: (a: number) => [number, number, number, number];
    readonly finder_new: (a: number, b: number) => [number, number, number];
    readonly head: () => number;
    readonly importer_aim: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly importer_finish: (a: number, b: number, c: number, d: number, e: number) => [number, number, number, number];
    readonly importer_info: (a: number) => [number, number];
    readonly importer_new: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly importer_push: (a: number, b: number, c: number) => void;
    readonly layout: (a: number, b: number) => [number, number, number, number];
    readonly length: (a: number, b: number) => [number, number, number];
    readonly load_echoes: (a: number) => [number, number];
    readonly load_lines: (a: number) => number;
    readonly load_pulses: (a: number) => number;
    readonly load_reads: (a: number) => [number, number];
    readonly load_shapes: (a: number) => [number, number];
    readonly scene_card: (a: number) => [number, number];
    readonly scene_check: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number];
    readonly scene_echoes: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
    readonly scene_form: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly scene_info: (a: number) => [number, number];
    readonly scene_load: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly scene_new: (a: number, b: number) => [number, number, number];
    readonly scene_shares: (a: number, b: number, c: number) => [number, number];
    readonly start: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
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
