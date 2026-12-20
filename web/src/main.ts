import init, { CadEngine } from "./wasm/piston_cad_core.js";
import wasmUrl from "./wasm/piston_cad_core_bg.wasm?url";
import {
  AUTO_SYNC_DEBOUNCE_MS,
  MesherSync,
  readAutoSyncPreference,
  writeAutoSyncPreference,
} from "./mesher-sync";
import { Viewport, type ClipAxis, type ShadeMode, type ViewName } from "./viewport";

type Lang = "en" | "ja";

interface ParamDef {
  key: string;
  label: string;
  labelJa: string;
  min: number;
  max: number;
  step: number;
  special?: boolean;
}

interface BuildPayload {
  ok: boolean;
  error?: { message: string; line: number; column: number };
  build_ms: number;
  properties?: {
    volume_mm3: number;
    volume_cm3: number;
    mass_g: number;
    mass_kg: number;
    center_of_mass: number[];
    inertia_xx: number;
    inertia_yy: number;
    inertia_zz: number;
    triangles: number;
    vertices: number;
    watertight: boolean;
  };
}

const PARAMS: ParamDef[] = [
  { key: "bore", label: "Bore", labelJa: "ボア", min: 60, max: 110, step: 0.1 },
  { key: "piston_od", label: "Piston OD", labelJa: "ピストン外径", min: 59, max: 109, step: 0.05 },
  { key: "skirt_height", label: "Skirt height", labelJa: "スカート高さ", min: 30, max: 80, step: 0.5 },
  { key: "compression_height", label: "Compression height", labelJa: "コンプレッションハイト", min: 18, max: 50, step: 0.1 },
  { key: "crown_thickness", label: "Crown thickness", labelJa: "冠厚", min: 4, max: 18, step: 0.1 },
  { key: "pin_bore", label: "Wrist-pin bore", labelJa: "ピストンピン穴", min: 12, max: 30, step: 0.1 },
  { key: "ring_count", label: "Ring grooves", labelJa: "リング溝数", min: 0, max: 4, step: 1 },
  { key: "ring_width", label: "Ring width", labelJa: "リング幅", min: 0.8, max: 2.5, step: 0.05 },
  { key: "ring_depth", label: "Ring depth", labelJa: "リング深さ", min: 2, max: 5, step: 0.05 },
  { key: "oil_ring_width", label: "Oil ring width", labelJa: "オイルリング幅", min: 1.5, max: 4, step: 0.05 },
  { key: "oil_ring_depth", label: "Oil ring depth", labelJa: "オイルリング深さ", min: 2, max: 5, step: 0.05 },
  { key: "skirt_wall", label: "Skirt wall", labelJa: "スカート肉厚", min: 2.5, max: 8, step: 0.1 },
  { key: "boss_diameter", label: "Boss diameter", labelJa: "ピンボス径", min: 24, max: 48, step: 0.5 },
  { key: "slipper_cutout", label: "Slipper cutout", labelJa: "スリッパー切欠き", min: 0, max: 28, step: 0.5 },
  { key: "bowl_depth", label: "Bowl / dish depth", labelJa: "ボウル深さ", min: 0, max: 16, step: 0.1 },
  { key: "valve_relief_depth", label: "Valve relief depth", labelJa: "バルブリセス深さ", min: 0, max: 5, step: 0.1 },
  { key: "$fn", label: "$fn resolution", labelJa: "$fn 分割数", min: 24, max: 96, step: 4, special: true },
];

const MATERIALS = [
  { id: "alsi", name: "AlSi piston alloy", nameJa: "AlSi ピストン合金", density: 2700 },
  { id: "al2618", name: "2618-T6 aluminum", nameJa: "2618-T6 アルミ", density: 2760 },
  { id: "steel", name: "Steel", nameJa: "鋼", density: 7850 },
  { id: "ti", name: "Titanium", nameJa: "チタン", density: 4500 },
];

const TEXT = {
  en: {
    title: "Piston CAD",
    sub: "Parametric CSG · Rust/WASM",
    preset: "Preset",
    rebuild: "Rebuild",
    reset: "Reset view",
    params: "Parameters",
    code: "Code",
    material: "Material",
    auto: "Auto-rebuild",
    clip: "Section",
    ready: "Ready",
    notePiston: "Sliders rewrite the matching assignments in the script and rebuild the solid.",
    noteCsg: "This preset is a freeform CSG script. Edit it in the Code pane.",
    props: "Properties",
    volume: "Volume",
    mass: "Mass",
    com: "CoM",
    tris: "Triangles",
    time: "Build",
    tight: "Watertight",
    yes: "yes",
    no: "no",
    sendMesher: "Send to Mesher",
    autoSync: "Auto-sync",
    mesherLink: "Mesher ↗",
    synced: "Synced to Mesher",
    syncUnavailable: "Mesher sync unavailable",
  },
  ja: {
    title: "ピストン CAD",
    sub: "パラメトリック CSG · Rust/WASM",
    preset: "プリセット",
    rebuild: "再構築",
    reset: "視点リセット",
    params: "パラメータ",
    code: "コード",
    material: "材料",
    auto: "自動再構築",
    clip: "断面",
    ready: "準備完了",
    notePiston: "スライダーはスクリプトの代入を更新し、ソリッドを再構築します。",
    noteCsg: "このプリセットは自由な CSG スクリプトです。コード欄で編集できます。",
    props: "特性",
    volume: "体積",
    mass: "質量",
    com: "重心",
    tris: "三角形",
    time: "構築",
    tight: "水密",
    yes: "はい",
    no: "いいえ",
    sendMesher: "メッシャーへ送信",
    autoSync: "自動同期",
    mesherLink: "メッシャー ↗",
    synced: "メッシャーへ同期済み",
    syncUnavailable: "メッシャー同期を利用できません",
  },
};

const sourceEl = document.querySelector<HTMLTextAreaElement>("#source")!;
const gutterEl = document.querySelector<HTMLElement>("#gutter")!;
const errorEl = document.querySelector<HTMLElement>("#error-box")!;
const statusEl = document.querySelector<HTMLElement>("#editor-status")!;
const hudEl = document.querySelector<HTMLElement>("#hud")!;
const paramList = document.querySelector<HTMLElement>("#param-list")!;
const presetEl = document.querySelector<HTMLSelectElement>("#preset")!;
const materialEl = document.querySelector<HTMLSelectElement>("#material")!;
const autoEl = document.querySelector<HTMLInputElement>("#auto-rebuild")!;
const autoSyncEl = document.querySelector<HTMLInputElement>("#auto-sync")!;
const syncStatusEl = document.querySelector<HTMLElement>("#sync-status")!;
const clipSlider = document.querySelector<HTMLInputElement>("#clip-slider")!;

let lang: Lang = "en";
let engine: CadEngine;
let viewport: Viewport;
let mesherSync: MesherSync;
let lastBuild: BuildPayload | null = null;
let rebuildTimer = 0;
let autoSyncTimer = 0;
let lastSync: { ok: boolean; timestamp?: number } | null = null;
let clipAxis: ClipAxis = "off";
let currentPreset = "mbd-86";

function t() {
  return TEXT[lang];
}

function applyLang(): void {
  const s = t();
  document.querySelector("#app-title")!.textContent = s.title;
  document.querySelector("#app-sub")!.textContent = s.sub;
  document.querySelector("#lbl-preset")!.textContent = s.preset;
  document.querySelector("#btn-rebuild")!.textContent = s.rebuild;
  document.querySelector("#btn-reset")!.textContent = s.reset;
  document.querySelector("#tab-params")!.textContent = s.params;
  document.querySelector("#tab-code")!.textContent = s.code;
  document.querySelector("#lbl-material")!.textContent = s.material;
  document.querySelector("#lbl-auto")!.textContent = s.auto;
  document.querySelector("#lbl-clip")!.textContent = s.clip;
  document.querySelector("#btn-send-mesher")!.textContent = s.sendMesher;
  document.querySelector("#lbl-auto-sync")!.textContent = s.autoSync;
  document.querySelector("#link-mesher")!.textContent = s.mesherLink;
  document.querySelector("#btn-lang")!.textContent = lang === "en" ? "日本語" : "English";
  renderParams();
  renderMaterials();
  renderPresets();
  updateNote();
  if (lastBuild) renderHud(lastBuild);
  if (lastSync) showSyncStatus(lastSync.ok, lastSync.timestamp);
}

function renderPresets(): void {
  const catalog = JSON.parse(CadEngine.preset_catalog()) as Array<{
    id: string;
    title: string;
    title_ja: string;
  }>;
  const selected = presetEl.value || currentPreset;
  presetEl.innerHTML = "";
  for (const item of catalog) {
    const opt = document.createElement("option");
    opt.value = item.id;
    opt.textContent = lang === "ja" ? item.title_ja : item.title;
    presetEl.appendChild(opt);
  }
  presetEl.value = selected;
}

function renderMaterials(): void {
  const selected = materialEl.value || "alsi";
  materialEl.innerHTML = "";
  for (const m of MATERIALS) {
    const opt = document.createElement("option");
    opt.value = m.id;
    opt.textContent = `${lang === "ja" ? m.nameJa : m.name} · ${m.density} kg/m³`;
    materialEl.appendChild(opt);
  }
  materialEl.value = selected;
}

function currentMaterial() {
  return MATERIALS.find((m) => m.id === materialEl.value) ?? MATERIALS[0];
}

function readAssignment(src: string, key: string): number | null {
  const escaped = key.replace("$", "\\$");
  const re = new RegExp(`(?:^|\\n)\\s*${escaped}\\s*=\\s*([^;]+);`);
  const m = src.match(re);
  if (!m) return null;
  const n = Number(m[1].trim());
  return Number.isFinite(n) ? n : null;
}

function writeAssignment(src: string, key: string, value: number): string {
  const escaped = key.replace("$", "\\$");
  const re = new RegExp(`(^|\\n)(\\s*${escaped}\\s*=\\s*)([^;]+)(;)`);
  if (re.test(src)) {
    return src.replace(re, `$1$2${formatNum(value)}$4`);
  }
  return src;
}

function formatNum(value: number): string {
  return Number.isInteger(value) ? String(value) : String(Number(value.toFixed(3)));
}

function renderParams(): void {
  paramList.innerHTML = "";
  const src = sourceEl.value;
  const visible = PARAMS.filter((p) => readAssignment(src, p.key) != null);
  for (const p of visible) {
    const value = readAssignment(src, p.key);
    const row = document.createElement("div");
    row.className = "param";
    const label = document.createElement("label");
    label.textContent = lang === "ja" ? p.labelJa : p.label;
    const num = document.createElement("input");
    num.type = "number";
    num.min = String(p.min);
    num.max = String(p.max);
    num.step = String(p.step);
    num.value = value == null ? "" : String(value);
    num.disabled = value == null;
    const range = document.createElement("input");
    range.type = "range";
    range.min = String(p.min);
    range.max = String(p.max);
    range.step = String(p.step);
    range.value = value == null ? String(p.min) : String(value);
    range.disabled = value == null;
    const apply = (raw: string) => {
      const n = Number(raw);
      if (!Number.isFinite(n)) return;
      num.value = String(n);
      range.value = String(n);
      if (p.key === "bore") {
        const oldBore = readAssignment(sourceEl.value, "bore");
        const oldOd = readAssignment(sourceEl.value, "piston_od");
        const clearance =
          oldBore != null && oldOd != null ? Math.max(0.05, oldBore - oldOd) : 0.1;
        sourceEl.value = writeAssignment(sourceEl.value, "bore", n);
        sourceEl.value = writeAssignment(sourceEl.value, "piston_od", n - clearance);
      } else {
        sourceEl.value = writeAssignment(sourceEl.value, p.key, n);
      }
      syncGutter();
      scheduleRebuild();
    };
    range.addEventListener("input", () => apply(range.value));
    num.addEventListener("change", () => apply(num.value));
    row.append(label, num, range);
    paramList.appendChild(row);
  }
}

function updateNote(): void {
  const note = document.querySelector("#param-note")!;
  const hasPistonParams = readAssignment(sourceEl.value, "piston_od") != null;
  note.textContent = hasPistonParams ? t().notePiston : t().noteCsg;
}

function syncGutter(): void {
  const lines = sourceEl.value.split("\n").length;
  gutterEl.textContent = Array.from({ length: lines }, (_, i) => String(i + 1)).join("\n");
}

function showError(err?: { message: string; line: number; column: number }): void {
  if (!err) {
    errorEl.classList.add("hidden");
    errorEl.textContent = "";
    return;
  }
  errorEl.classList.remove("hidden");
  errorEl.textContent = `${err.line}:${err.column}  ${err.message}`;
}

function renderHud(build: BuildPayload): void {
  const s = t();
  const p = build.properties;
  if (!build.ok || !p) {
    hudEl.innerHTML = `<h3>${s.props}</h3><div><span>${build.error?.message ?? "—"}</span></div>`;
    return;
  }
  const com = p.center_of_mass.map((v) => v.toFixed(2)).join(", ");
  hudEl.innerHTML = `
    <h3>${s.props}</h3>
    <div><span>${s.volume}</span><strong>${p.volume_cm3.toFixed(2)} cm³</strong></div>
    <div><span>${s.mass}</span><strong>${p.mass_g.toFixed(1)} g</strong></div>
    <div><span>${s.com}</span><strong>[${com}]</strong></div>
    <div><span>Ixx</span><strong>${p.inertia_xx.toFixed(0)}</strong></div>
    <div><span>Iyy</span><strong>${p.inertia_yy.toFixed(0)}</strong></div>
    <div><span>Izz</span><strong>${p.inertia_zz.toFixed(0)}</strong></div>
    <div><span>${s.tris}</span><strong>${p.triangles}</strong></div>
    <div><span>${s.tight}</span><strong>${p.watertight ? s.yes : s.no}</strong></div>
    <div><span>${s.time}</span><strong>${build.build_ms.toFixed(1)} ms</strong></div>
  `;
}

function rebuild(): void {
  const mat = currentMaterial();
  const raw = engine.evaluate(sourceEl.value, mat.density, mat.name);
  const build = JSON.parse(raw) as BuildPayload;
  lastBuild = build;
  if (!build.ok) {
    showError(build.error);
    statusEl.textContent = build.error ? `${build.error.line}:${build.error.column}` : "Error";
    statusEl.style.color = "#e07a6a";
    renderHud(build);
    return;
  }
  showError();
  statusEl.style.color = "";
  statusEl.textContent = `${build.build_ms.toFixed(1)} ms`;
  viewport.setMesh(engine.positions(), engine.indices(), engine.normals());
  renderHud(build);
  renderParams();
  scheduleAutoSync();
}

function formatClock(ts: number): string {
  const d = new Date(ts);
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  const ss = String(d.getSeconds()).padStart(2, "0");
  return `${hh}:${mm}:${ss}`;
}

function showSyncStatus(ok: boolean, timestamp?: number): void {
  lastSync = { ok, timestamp };
  if (ok && timestamp != null) {
    syncStatusEl.textContent = `${t().synced} (${formatClock(timestamp)})`;
    syncStatusEl.style.color = "";
    return;
  }
  syncStatusEl.textContent = t().syncUnavailable;
  syncStatusEl.style.color = "#e07a6a";
}

function currentStlBytes(): Uint8Array | null {
  if (!lastBuild?.ok) return null;
  try {
    const stl = engine.export_stl();
    return stl.byteLength > 0 ? stl : null;
  } catch {
    return null;
  }
}

async function sendToMesher(): Promise<void> {
  window.clearTimeout(autoSyncTimer);
  const record = await mesherSync.pushLatest();
  showSyncStatus(record != null, record?.timestamp);
}

function scheduleAutoSync(): void {
  if (!autoSyncEl.checked) return;
  window.clearTimeout(autoSyncTimer);
  autoSyncTimer = window.setTimeout(() => {
    void sendToMesher();
  }, AUTO_SYNC_DEBOUNCE_MS);
}

function scheduleRebuild(): void {
  if (!autoEl.checked) return;
  window.clearTimeout(rebuildTimer);
  rebuildTimer = window.setTimeout(() => rebuild(), 180);
}

function download(filename: string, data: BlobPart, type: string): void {
  const blob = new Blob([data], { type });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

function bindUi(): void {
  document.querySelector("#tab-params")!.addEventListener("click", () => {
    document.querySelector("#tab-params")!.classList.add("active");
    document.querySelector("#tab-code")!.classList.remove("active");
    document.querySelector("#pane-params")!.classList.remove("hidden");
    document.querySelector("#pane-code")!.classList.add("hidden");
  });
  document.querySelector("#tab-code")!.addEventListener("click", () => {
    document.querySelector("#tab-code")!.classList.add("active");
    document.querySelector("#tab-params")!.classList.remove("active");
    document.querySelector("#pane-code")!.classList.remove("hidden");
    document.querySelector("#pane-params")!.classList.add("hidden");
  });
  document.querySelector("#btn-rebuild")!.addEventListener("click", () => rebuild());
  document.querySelector("#btn-reset")!.addEventListener("click", () => viewport.resetView());
  document.querySelector("#btn-lang")!.addEventListener("click", () => {
    lang = lang === "en" ? "ja" : "en";
    applyLang();
  });
  document.querySelector("#btn-stl")!.addEventListener("click", () => {
    const stl = engine.export_stl();
    const copy = new Uint8Array(stl.byteLength);
    copy.set(stl);
    download("piston.stl", copy, "model/stl");
  });
  document.querySelector("#btn-obj")!.addEventListener("click", () => {
    download("piston.obj", engine.export_obj(), "text/plain");
  });
  document.querySelector("#btn-json")!.addEventListener("click", () => {
    download("piston-mbd.json", engine.export_mbd_json(), "application/json");
  });
  document.querySelector("#btn-send-mesher")!.addEventListener("click", () => {
    void sendToMesher();
  });
  autoSyncEl.addEventListener("change", () => {
    writeAutoSyncPreference(autoSyncEl.checked);
    if (autoSyncEl.checked) scheduleAutoSync();
    else window.clearTimeout(autoSyncTimer);
  });
  presetEl.addEventListener("change", () => {
    currentPreset = presetEl.value;
    sourceEl.value = CadEngine.preset_script(currentPreset);
    syncGutter();
    updateNote();
    rebuild();
    viewport.resetView();
  });
  materialEl.addEventListener("change", () => rebuild());
  sourceEl.addEventListener("input", () => {
    syncGutter();
    scheduleRebuild();
  });
  sourceEl.addEventListener("scroll", () => {
    gutterEl.scrollTop = sourceEl.scrollTop;
  });
  sourceEl.addEventListener("keydown", (ev) => {
    if ((ev.ctrlKey || ev.metaKey) && ev.key === "Enter") {
      ev.preventDefault();
      rebuild();
    }
  });

  document.querySelectorAll<HTMLButtonElement>("#view-presets button").forEach((btn) => {
    btn.addEventListener("click", () => viewport.setView(btn.dataset.view as ViewName));
  });
  document.querySelectorAll<HTMLButtonElement>("#shade-modes button").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll("#shade-modes button").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      viewport.setShade(btn.dataset.shade as ShadeMode);
    });
  });
  document.querySelectorAll<HTMLButtonElement>("#clip-axes button").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll("#clip-axes button").forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      clipAxis = btn.dataset.axis as ClipAxis;
      viewport.setClip(clipAxis, Number(clipSlider.value) / 1000);
    });
  });
  clipSlider.addEventListener("input", () => {
    viewport.setClip(clipAxis, Number(clipSlider.value) / 1000);
  });
}

async function boot(): Promise<void> {
  await init({ module_or_path: wasmUrl });
  engine = new CadEngine();
  viewport = new Viewport(document.querySelector("#viewport")!);
  mesherSync = new MesherSync(currentStlBytes);
  await mesherSync.start();
  currentPreset = "mbd-86";
  sourceEl.value = CadEngine.preset_script(currentPreset);
  autoSyncEl.checked = readAutoSyncPreference();
  syncGutter();
  bindUi();
  applyLang();
  rebuild();
  viewport.resetView();
}

boot().catch((err) => {
  statusEl.textContent = String(err);
  console.error(err);
});
