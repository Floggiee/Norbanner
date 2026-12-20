import type { Palette } from "./config";

export const baseRoles = ["surface", "primary", "secondary", "tertiary", "error"] as const;

const rgb = (colour: string) => [1, 3, 5].map(i => parseInt(colour.slice(i, i + 2), 16) / 255);
const level = (channels: number[]) => (Math.min(...channels) + Math.max(...channels)) / 2;
export const lightness = (colour: string) => Math.round(level(rgb(colour)) * 100);

/** Change HSL lightness without rotating the chosen hue. */
export function shade(colour: string, percent: number, saturation = 1): string {
  const channels = rgb(colour);
  const old = level(channels);
  const next = Math.max(0, Math.min(1, percent / 100));
  const scale = old === 0 || old === 1 ? 0
    : saturation * Math.min(next, 1 - next) / Math.min(old, 1 - old);
  return "#" + channels.map(c => Math.round(255 * (next + (c - old) * scale))
    .toString(16).padStart(2, "0")).join("");
}

function luminance(colour: string) {
  const [r, g, b] = rgb(colour).map(c => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function ink(background: string, muted = false) {
  const y = luminance(background);
  const light = 1.05 / (y + 0.05) > (y + 0.05) / 0.05;
  const tint = shade(background, light ? (muted ? 80 : 96) : (muted ? 25 : 8), 0.3);
  const text = luminance(tint);
  const ratio = (Math.max(y, text) + 0.05) / (Math.min(y, text) + 0.05);
  return ratio >= 4.5 ? tint : light ? "#ffffff" : "#000000";
}

/** Write ordinary role overrides so Advanced can refine the result directly. */
export function relatedColours(base: Palette, role: string, colour: string): Palette {
  const result: Palette = { [role]: colour };
  if (role === "surface") {
    const dark = luminance(colour) < 0.18;
    const origin = lightness(base.surface);
    const target = lightness(colour);
    // Retain the preset's spacing between layers, reversing elevation if
    // the new background crosses from dark to light or vice versa.
    const flip = dark !== (luminance(base.surface) < 0.18);
    for (const key of Object.keys(base)) {
      if (key.startsWith("surfaceContainer")) {
        const offset = lightness(base[key]) - origin;
        result[key] = shade(colour, target + (flip ? -offset : offset));
      }
    }
    result.surfaceDim = shade(colour, target - (dark ? 2 : 10));
    result.surfaceBright = shade(colour, target + (dark ? 16 : 2));
    result.onSurface = ink(colour);
    result.onSurfaceVariant = ink(colour, true);
    result.outline = shade(colour, dark ? 62 : 46, 0.4);
    result.outlineVariant = shade(colour, dark ? 32 : 78, 0.4);
    result.inverseSurface = shade(colour, dark ? 90 : 18);
    result.inverseOnSurface = ink(result.inverseSurface);
  } else {
    const name = role[0].toUpperCase() + role.slice(1);
    const container = shade(colour, lightness(base[role + "Container"]), 0.7);
    result["on" + name] = ink(colour);
    result[role + "Container"] = container;
    result["on" + name + "Container"] = ink(container);
    if (role === "primary") result.inversePrimary = shade(colour, lightness(base.inversePrimary));
  }
  // An empty patch value restores the original, including any previous fine tuning.
  if (colour === base[role]) {
    for (const key of Object.keys(result)) result[key] = "";
  }
  return result;
}
