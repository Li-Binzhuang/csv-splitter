// Chart colour themes. Purely visual: the points still come from /chart.

export interface ChartTheme {
  id: string;
  label: string;
  colors: string[];
}

export const CHART_THEMES: ChartTheme[] = [
  { id: "default", label: "经典蓝", colors: ["#2f6fed", "#1a9c6b", "#d9842f", "#ad4bd6", "#d14848", "#6b7a8f"] },
  { id: "sunset", label: "落日橙", colors: ["#e8590c", "#f08c00", "#c2255c", "#7048e8", "#0b7285", "#495057"] },
  { id: "forest", label: "森林绿", colors: ["#2b8a3e", "#5c940d", "#087f5b", "#0b7285", "#364fc7", "#495057"] },
  { id: "mono", label: "单色灰", colors: ["#212529", "#495057", "#868e96", "#adb5bd", "#ced4da", "#dee2e6"] },
];

export function themeById(id: string | undefined): ChartTheme {
  return CHART_THEMES.find((theme) => theme.id === id) ?? CHART_THEMES[0];
}

export function themeColors(id: string | undefined): string[] {
  return themeById(id).colors;
}

export function themeLabel(id: string | undefined): string {
  return themeById(id).label;
}
