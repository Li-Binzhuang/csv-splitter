// Table appearance presets: a preset is a name plus the exact classes it puts on
// the grid, so "how many classes should be on the table" is always answerable.

export interface StylePreset {
  id: string;
  label: string;
  hint: string;
  /** Classes this preset adds to `<table class="grid">`; never empty for a real preset. */
  classes: string[];
}

/** Every class a preset may use; clearing removes exactly these. */
export const PRESET_CLASSES = ["p-stripes", "p-grid", "p-header", "p-hover"] as const;

export const STYLE_PRESETS: StylePreset[] = [
  { id: "default", label: "默认", hint: "只保留工作台自己的样式", classes: [] },
  { id: "stripes", label: "斑马纹", hint: "隔行浅底，长表格更好跟行", classes: ["p-stripes"] },
  { id: "grid", label: "全网格", hint: "每个单元格都画分隔线", classes: ["p-grid"] },
  {
    id: "report",
    label: "报告风",
    hint: "表头强调 + 斑马纹 + 全网格",
    classes: ["p-header", "p-stripes", "p-grid"],
  },
  {
    id: "focus",
    label: "专注行",
    hint: "斑马纹 + 悬停高亮",
    classes: ["p-stripes", "p-hover"],
  },
];

export const STYLE_PRESET_KEY = "csvx.stylepreset.v1";

export function presetById(id: string): StylePreset {
  return STYLE_PRESETS.find((preset) => preset.id === id) ?? STYLE_PRESETS[0];
}

export function presetLabel(id: string): string {
  return presetById(id).label;
}

/** The classes the grid must carry for a preset: exactly what it declares. */
export function appliedClasses(id: string): string[] {
  return [...presetById(id).classes];
}

/** `<table class="grid …">` for a preset id, stripping stale preset classes first. */
export function gridClassName(id: string, base = "grid"): string {
  const kept = base
    .split(/\s+/)
    .filter((name) => name !== "" && !(PRESET_CLASSES as readonly string[]).includes(name));
  return [...kept, ...appliedClasses(id)].join(" ");
}

/** Summary for the dialog header: "报告风 · 3 个样式". */
export function presetSummary(id: string): string {
  const preset = presetById(id);
  return preset.classes.length === 0
    ? `${preset.label} · 无额外样式`
    : `${preset.label} · ${preset.classes.length} 个样式`;
}

export type PresetStore = Record<string, string>;

export function presetFor(store: PresetStore, path: string): string {
  const id = store[path] ?? "default";
  return presetById(id).id;
}

export function withPreset(store: PresetStore, path: string, id: string): PresetStore {
  const next = { ...store };
  const safe = presetById(id).id;
  if (safe === "default") delete next[path];
  else next[path] = safe;
  return next;
}

export function parsePresetStore(raw: string | null): PresetStore {
  if (!raw) return {};
  try {
    const value: unknown = JSON.parse(raw);
    if (!value || typeof value !== "object" || Array.isArray(value)) return {};
    const store: PresetStore = {};
    for (const [path, id] of Object.entries(value as Record<string, unknown>)) {
      if (typeof id !== "string") continue;
      const safe = presetById(id).id;
      if (safe !== "default") store[path] = safe;
    }
    return store;
  } catch {
    return {};
  }
}

export function loadPresetStore(): PresetStore {
  try {
    return parsePresetStore(globalThis.localStorage?.getItem(STYLE_PRESET_KEY) ?? null);
  } catch {
    return {};
  }
}

export function savePresetStore(store: PresetStore): void {
  try {
    globalThis.localStorage?.setItem(STYLE_PRESET_KEY, JSON.stringify(store));
  } catch {
    // Blocked storage must not break the grid.
  }
}
