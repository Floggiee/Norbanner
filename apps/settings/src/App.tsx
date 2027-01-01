import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  checkUpdate, claudeStatusCommand, defaultConfig, forgetWallpaperPreview, getAutostart, getBarPins, getGamePause, getLauncherPins, pinStatus, installUpdate, isGameSafe, keepMoment, loadConfig, loadWallpaperPreview, listFonts, logoPreview, merge,
  editDesktop, openReleaseNotes, openRepository, pickLogo, saveConfig, schemePreview, setAutostart, setGamePause,
  BAR_ICON_STEPS, BAR_MONITOR_MODES, DESKTOP_ICON_SIZES, HOVER_EFFECTS, LYRICS_ANIMATIONS, LYRICS_SOURCES, VARIANTS, type AppFolderStyle, type BarMonitorMode, type PinDesktop, type BarStyle, type Config, type DesktopIconSize, type DesktopsPlacement, type GnomeDockCorners, type GnomeDockShape, type HoverEffect, type LauncherStyle, type LogoFit, type LyricsAnimation, type LyricsSource, type Palette, type Patch, type ScreenCorner, type UpdateInfo,
} from "./config";
import { BarPins, reorderGroup, usePins } from "./BarPins";
import { BarMonitorList, FullscreenFallbackList } from "./BarMonitors";
import { IconThemeControls } from "./IconThemeControls";
import { Card, ListEditor, OrderedList, Row, Segmented, Select, Slider, Stepper, SubRow, Toggle, VisualChoices } from "./controls";
import { LANGUAGE_OPTIONS, resolveLanguage, textsFor, type Texts } from "./i18n";
import { UpdateBanner } from "./UpdateBanner";
import { WallpaperGallery } from "./WallpaperGallery";
import { ShareSettings } from "./ShareSettings";
import { AnimatedWallpaper, MusicalWallpaper, ScreenWallpapers, WallpaperFolderCard } from "./WallpaperSettings";
import { CommandShortcuts } from "./CommandShortcuts";
import { showShortcut } from "./shortcuts";
import { ColourEditor, ColourPicker } from "./ColourEditor";
import { DesktopThemes } from "./DesktopThemes";
import { FONTS_CHANGED, GoogleFonts } from "./GoogleFonts";
import { Plugins } from "./Plugins";
import { WeatherPlace } from "./WeatherPlace";
import norbannerLogo from "./assets/norbanner-logo.png";

export type Section = "wallpaper" | "share" | "style" | "look" | "desktop" | "bar" | "panels" | "sound" | "shortcuts" | "performance" | "plugins" | "general" | "about";
/** What the bar reads on the bare desktop when `bar.defaultTitle` is blank. */
const DEFAULT_BAR_TITLE = "Norbanner";

const SECTIONS: readonly Section[] = ["wallpaper", "share", "style", "look", "desktop", "bar", "panels", "sound", "shortcuts", "performance", "plugins", "general", "about"];

type GlyphName = "search" | "moon" | "sun" | "bolt" | "sparkles" | "speed" | "balance" | "eye";

function Glyph({ name, size = 18 }: { name: GlyphName; size?: number }) {
  const paths: Record<GlyphName, ReactNode> = {
    search: <><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></>,
    moon: <path d="M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5Z" />,
    sun: <><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></>,
    bolt: <path d="M13 2 4 14h7l-1 8 9-12h-7l1-8Z" />,
    sparkles: <><path d="m12 3 1.6 4.4L18 9l-4.4 1.6L12 15l-1.6-4.4L6 9l4.4-1.6L12 3Z" /><path d="m19 15 .8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8L19 15Z" /></>,
    speed: <><path d="M4 17a8 8 0 1 1 16 0" /><path d="m12 13 4-4" /><circle cx="12" cy="13" r="1.5" /></>,
    balance: <><path d="M12 3v18" /><path d="M5 7h14" /><path d="m5 7-3 6h6L5 7Zm14 0-3 6h6l-3-6Z" /></>,
    eye: <><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12Z" /><circle cx="12" cy="12" r="3" /></>,
  };
  return <svg className="glyph" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{paths[name]}</svg>;
}

/** A font family picker (every font installed) with a preview of the one
 * chosen. */
/** A little screen with the bar at the bottom, in one of its looks. */
function BarStylePreview({ style, centered = false, dockShape = "island", dockCorners = "rounded" }: {
  style: BarStyle; centered?: boolean; dockShape?: GnomeDockShape; dockCorners?: GnomeDockCorners;
}) {
  // The apps start at the end of the bar unless they are centred.
  const at = centered ? 18 : 3;
  const pane = (x: number, w: number, y = 26, h = 7) => (
    <rect key={x} x={x} y={y} width={w} height={h} rx={2} fill="currentColor"
      fillOpacity={style === "glass" ? 0.2 : 0.9} stroke="currentColor"
      strokeWidth={style === "glass" ? 0.8 : 0} />
  );
  const apps = [5, 10, 15].map((dx) => at + dx).map((x) => (
    <circle key={x} cx={x} cy={style === "dock" ? 30.5 : 29.5} r={1.4} className="bar-style-app"
      fill={style === "glass" ? "currentColor" : undefined} />
  ));
  const gnomeRadius = dockCorners === "pill" ? 3.5 : 2;
  return (
    <svg viewBox="0 0 56 36" width="56" height="36">
      <rect x="0.5" y="0.5" width="55" height="35" rx="4" fill="none" stroke="currentColor" strokeOpacity="0.35" />
      {style === "frame" ? (
        <path fillRule="evenodd" fill="currentColor" fillOpacity="0.9"
          d="M4 .5h48a3.5 3.5 0 0 1 3.5 3.5v28a3.5 3.5 0 0 1-3.5 3.5H4A3.5 3.5 0 0 1 .5 32V4A3.5 3.5 0 0 1 4 .5ZM6 3a3 3 0 0 0-3 3v17a3 3 0 0 0 3 3h44a3 3 0 0 0 3-3V6a3 3 0 0 0-3-3Z" />
      ) : null}
      {style === "islands" ? [pane(at, 6), pane(at + 7, 6), pane(at + 14, 6), pane(42, 11)] : null}
      {style === "glass" ? [pane(at, 20), pane(42, 11), apps] : null}
      {style === "float" ? [pane(3, 50), apps] : null}
      {style === "dock" ? [
        <path key="dock" d={`M${at} 35.5V29a3 3 0 0 1 3-3h14a3 3 0 0 1 3 3v6.5Z`} fill="currentColor" fillOpacity="0.9" />,
        pane(42, 11), apps,
      ] : null}
      {style === "gnome" ? [
        <rect key="top" x="0.5" y="0.5" width="55" height="5.5" fill="currentColor" fillOpacity="0.88" />,
        <rect key="clock" x="23" y="2.2" width="10" height="2.2" rx="1.1" className="bar-style-app" />,
        dockShape === "notch"
          ? <path key="gdock" d={`M17 35.5V${29 + gnomeRadius}a${gnomeRadius} ${gnomeRadius} 0 0 1 ${gnomeRadius}-${gnomeRadius}h${22 - gnomeRadius * 2}a${gnomeRadius} ${gnomeRadius} 0 0 1 ${gnomeRadius} ${gnomeRadius}v${6.5 - gnomeRadius}Z`} fill="currentColor" fillOpacity="0.9" />
          : <rect key="gdock" x="17" y="26.5" width="22" height="7" rx={gnomeRadius} fill="currentColor" fillOpacity="0.9" />,
        [22, 28, 34].map((x) => (
          <circle key={x} cx={x} cy={dockShape === "notch" ? 32.3 : 30} r={1.4} className="bar-style-app" />
        )),
      ] : null}
    </svg>
  );
}

const square = (x: number, y: number, size: number, opacity = 0.9) => (
  <rect key={`${x}-${y}`} x={x} y={y} width={size} height={size} rx={size * 0.3} fill="currentColor" fillOpacity={opacity} />
);
const line = (x: number, y: number, width: number, opacity = 0.5) => (
  <rect key={`l${x}-${y}`} x={x} y={y} width={width} height={1.8} rx={0.9} fill="currentColor" fillOpacity={opacity} />
);
const pane = (x: number, y: number, width: number, height: number, opacity = 0.25) => (
  <rect key={`p${x}-${y}`} x={x} y={y} width={width} height={height} rx={2} fill="currentColor" fillOpacity={opacity} />
);

/** Each launcher layout as a little drawing of it. */
function LauncherStylePreview({ style }: { style: LauncherStyle }) {
  const narrow = style === "compact";
  return (
    <svg viewBox="0 0 56 36" width="56" height="36">
      <rect x={narrow ? 16.5 : 4.5} y="0.5" width={narrow ? 23 : 47} height="35" rx="4"
        fill="none" stroke="currentColor" strokeOpacity="0.5" />
      {style === "classic" ? [
        pane(8, 4, 40, 4, 0.5),
        [0, 1, 2, 3, 4, 5].map((n) => square(8 + n * 7, 11, 4.6)),
        [0, 1, 2, 3].map((n) => pane(8 + n * 10.3, 18.5, 9, 6)),
        [0, 1, 2, 3].map((n) => pane(8 + n * 10.3, 26, 9, 6)),
      ] : null}
      {style === "sidebar" ? [
        pane(7, 3.5, 13, 29),
        [0, 1, 2, 3, 4].map((n) => line(9.5, 7 + n * 5, 8, n === 0 ? 0.95 : 0.5)),
        pane(23, 3.5, 25, 4, 0.5),
        [0, 1, 2].flatMap((row) => [0, 1, 2, 3].map((n) => square(23 + n * 6.7, 11 + row * 7.5, 4.8))),
      ] : null}
      {style === "grid" ? [
        pane(8, 4, 11, 4, 0.95),
        [0, 1, 2, 3].map((n) => pane(21 + n * 6.5, 4, 5, 4, 0.4)),
        [0, 1].flatMap((row) => [0, 1, 2, 3].map((n) => square(8 + n * 10.5, 11.5 + row * 11, 8.5, 0.75))),
      ] : null}
      {style === "compact" ? [
        [0, 1, 2].map((n) => square(20 + n * 6, 4.5, 4.4)),
        [0, 1, 2, 3].flatMap((n) => [square(20, 13 + n * 5.4, 3.4), line(25.5, 13.8 + n * 5.4, 10)]),
      ] : null}
    </svg>
  );
}

/** Each look of an open app folder, the same way. */
function FolderStylePreview({ style }: { style: AppFolderStyle }) {
  const four = [0, 1, 2, 3].map((n) => [n % 2, Math.floor(n / 2)] as const);
  return (
    <svg viewBox="0 0 56 36" width="56" height="36">
      <rect x="10.5" y="0.5" width="35" height="35" rx="5" fill="none" stroke="currentColor" strokeOpacity="0.5" />
      {style === "colour" ? four.map(([x, y]) => [
        <rect key={`${x}${y}`} x={16 + x * 13.5} y={4 + y * 15.5} width="10" height="10" rx="3" fillOpacity="0.55"
          fill={["#4f9dff", "#ff7a59", "#3ecf8e", "#c58bff"][x + y * 2]} stroke="currentColor" strokeWidth="0.6" />,
        line(17 + x * 13.5, 15.6 + y * 15.5, 8),
      ]) : null}
      {style === "cards" ? [0, 1, 2].map((n) => [
        pane(14, 4.5 + n * 9.6, 28, 8, 0.28), square(16, 6.2 + n * 9.6, 4.6), line(23, 7.6 + n * 9.6, 14, 0.8),
      ]) : null}
      {style === "icons" ? [0, 1, 2].flatMap((row) => [0, 1, 2].map((n) => square(15 + n * 9.5, 5 + row * 9.5, 7))) : null}
      {style === "classic" ? four.map(([x, y]) => [
        pane(16 + x * 13.5, 4 + y * 15.5, 10, 10, 0.2), square(18.5 + x * 13.5, 6.5 + y * 15.5, 5), line(17 + x * 13.5, 15.6 + y * 15.5, 8),
      ]) : null}
    </svg>
  );
}

function FontRow({ t, kind, font, change }: {
  t: Texts; kind: "sans" | "mono"; font: Config["appearance"]["font"]; change: ChangeConfig;
}) {
  const label = kind === "sans" ? t.fontSans : t.fontMono;
  const value = font.family[kind];
  const key = kind === "sans" ? "sansStyle" : "monoStyle";
  const { minimumWeight, italic } = font[key] ?? { minimumWeight: 0, italic: false };
  const onChange = (name: string) => change({ appearance: { font: { family: { [kind]: name } } } });
  const [fonts, setFonts] = useState<string[]>([]);
  useEffect(() => {
    const load = () => listFonts().then(setFonts).catch(() => { /* The typed name still works. */ });
    void load();
    // A font installed from Google Fonts joins the list.
    window.addEventListener(FONTS_CHANGED, load);
    return () => window.removeEventListener(FONTS_CHANGED, load);
  }, []);
  // The configured font may not be installed: keep it visible as the choice.
  const options = fonts.includes(value) || !value ? fonts : [value, ...fonts];
  return <>
    <Row label={label} stacked>
      {fonts.length === 0
        ? <input className="text-input" value={value} aria-label={label}
          onChange={(event) => onChange(event.target.value)} />
        : <Select label={label} value={value}
          options={options.map((font) => ({ value: font, label: font }))}
          onChange={onChange} />}
      <span className="font-preview" style={{
        fontFamily: `"${value}", ${kind === "mono" ? "monospace" : "sans-serif"}`,
        fontWeight: minimumWeight || 400, fontStyle: italic ? "italic" : "normal",
      }} aria-hidden="true">
        Aa Bb Cc · 0123 · The quick brown fox
      </span>
    </Row>
    <Row label={t.fontMinWeight}>
      <Segmented label={`${label} · ${t.fontMinWeight}`} value={String(minimumWeight)}
        options={[{ value: "0", label: t.sizeStandard }, ...["500", "600", "700"].map((n) => ({ value: n, label: n }))]}
        onChange={(v) => change({ appearance: { font: { [key]: { minimumWeight: Number(v) } } } })} />
    </Row>
    <Row label={t.fontItalic}>
      <Toggle label={`${label} · ${t.fontItalic}`} checked={italic}
        onChange={(enabled) => change({ appearance: { font: { [key]: { italic: enabled } } } })} />
    </Row>
  </>;
}

type ChangeConfig = (patch: Patch<Config>) => void;

/** Text field for the bare-desktop title: keeps the draft while typing even
 * when the saved config trims it or falls back to "Norbanner", and tidies it
 * up again when focus leaves. */
function TitleInput({ label, value, onChange }: { label: string; value: string; onChange: (title: string) => void }) {
  const [draft, setDraft] = useState(value);
  const focused = useRef(false);
  useEffect(() => { if (!focused.current) setDraft(value); }, [value]);
  return <input className="text-input" value={draft} placeholder={DEFAULT_BAR_TITLE} maxLength={48}
    aria-label={label} spellCheck={false}
    onFocus={() => { focused.current = true; }}
    onChange={(event) => { const next = event.target.value; setDraft(next); onChange(next); }}
    onBlur={() => {
      focused.current = false;
      const trimmed = draft.trim();
      const next = trimmed === "" ? DEFAULT_BAR_TITLE : trimmed;
      setDraft(next);
      if (next !== value) onChange(next);
    }} />;
}

/** The switches people reach for most, one click from the top of the app. */
function QuickActions({ t, config, change }: { t: Texts; config: Config; change: ChangeConfig }) {
  const mode = config.theme.mode;
  const dark = mode === "dark";
  const neon = config.appearance.neonFrame ?? true;
  const transparent = config.appearance.transparency.enabled;
  const profile = config.appearance.performance ?? "balanced";
  const profileLabel = profile === "max" ? t.performanceMax : profile === "visual" ? t.performanceVisual : t.performanceBalanced;
  const modeLabel = mode === "system" ? t.modeSystem : dark ? t.modeDark : t.modeLight;
  const actions: { key: string; icon: GlyphName; label: string; detail: string; active: boolean; onClick: () => void }[] = [
    {
      key: "mode", icon: dark ? "moon" : "sun", label: t.mode, detail: modeLabel, active: dark,
      onClick: () => change({ theme: { mode: mode === "dark" ? "light" : "dark" } }),
    },
    {
      key: "neon", icon: "sparkles", label: t.neonFrame, detail: neon ? t.enabled : "", active: neon,
      onClick: () => change({ appearance: { neonFrame: !neon } }),
    },
    {
      key: "transparency", icon: "eye", label: t.transparency, detail: transparent ? t.enabled : "", active: transparent,
      onClick: () => change({ appearance: { transparency: { enabled: !transparent } } }),
    },
    {
      key: "performance", icon: "bolt", label: t.performance, detail: profileLabel, active: profile === "max",
      onClick: () => change({ appearance: { performance: profile === "max" ? "balanced" : "max" } }),
    },
  ];
  return <div className="quick-actions">
    {actions.map((action) => <button key={action.key} type="button" className="quick-action"
      data-active={action.active} aria-pressed={action.active} onClick={action.onClick}>
      <span className="quick-action-icon"><Glyph name={action.icon} size={19} /></span>
      <span className="quick-action-text">
        <strong>{action.label}</strong>
        {action.detail ? <small>{action.detail}</small> : null}
      </span>
      <span className="quick-action-dot" aria-hidden="true" />
    </button>)}
  </div>;
}

interface SearchEntry {
  section: Section;
  label: string;
  hint?: string;
  target?: string;
  keywords?: string;
}

const normalizeText = (value: string) =>
  value.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
/** Line icons for the navigation pane, drawn on a 24-unit grid. */
function NavIcon({ section }: { section: Section }) {
  const paths: Record<Section, ReactNode> = {
    style: <><circle cx="12" cy="12" r="8.5" /><circle cx="8.5" cy="10" r="1.3" /><circle cx="12" cy="7.5" r="1.3" /><circle cx="15.5" cy="10" r="1.3" /><path d="M12 20.5c-1.5 0-2-1.2-1.4-2.3.7-1.3-.1-2.7-1.6-2.7H7" /></>,
    desktop: <><rect x="3.5" y="4.5" width="17" height="12" rx="3" /><path d="M9 20h6M12 16.5V20M7 8.5h3M7 11.5h3" /></>,
    wallpaper: <><rect x="3.5" y="4.5" width="17" height="15" rx="3.5" /><circle cx="9" cy="10" r="1.6" /><path d="m4 17 5-4.5 4 3.5 2.5-2 4.5 3.5" /></>,
    share: <><path d="M8 4v12M4.5 7.5 8 4l3.5 3.5M16 20V8M12.5 16.5 16 20l3.5-3.5" /></>,
    shortcuts: <><rect x="3" y="6" width="18" height="12" rx="3" /><path d="M7 10h.01M10.5 10h.01M14 10h.01M17 10h.01M8.5 14h7" /></>,
    sound: <><path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z" /><path d="M15.5 9a4.2 4.2 0 0 1 0 6M18 6.5a7.8 7.8 0 0 1 0 11" /></>,
    bar: <><rect x="3.5" y="3.5" width="17" height="17" rx="4" /><path d="M8.5 3.5v17" /><circle cx="6" cy="7.5" r=".6" /><circle cx="6" cy="10.5" r=".6" /></>,
    panels: <><rect x="3.5" y="3.5" width="17" height="17" rx="4" /><path d="M8 3.5v4.5a2 2 0 0 0 2 2h4a2 2 0 0 0 2-2V3.5M9 20.5V17a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2v3.5" /></>,
    look: <><path d="M4 7h10M18 7h2M4 17h4M12 17h8" /><circle cx="16" cy="7" r="2" /><circle cx="10" cy="17" r="2" /></>,
    performance: <><path d="M4 17a8 8 0 1 1 16 0" /><path d="m12 13 4-4" /><circle cx="12" cy="13" r="1.5" /></>,
    plugins: <><path d="M9 4.5v4M15 4.5v4M6.5 8.5h11v3.5a5.5 5.5 0 0 1-11 0z" /><path d="M12 17.5v3" /></>,
    general: <><circle cx="12" cy="12" r="3" /><path d="M12 3.5v2.5M12 18v2.5M3.5 12H6M18 12h2.5M6 6l1.8 1.8M16.2 16.2 18 18M6 18l1.8-1.8M16.2 7.8 18 6" /></>,
    about: <><circle cx="12" cy="12" r="8.5" /><path d="M12 11v5.5" /><circle cx="12" cy="8" r=".8" /></>,
  };
  return <svg className="nav-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{paths[section]}</svg>;
}

function sectionLabel(t: Texts, section: Section): string {
  return {
    style: t.navStyle, look: t.navLook, desktop: t.desktop, wallpaper: t.navWallpaper, share: t.navShare, shortcuts: t.navShortcuts, bar: t.navBar, panels: t.navPanels,
    sound: t.navSound, performance: t.performance,
    plugins: t.navPlugins, general: t.navGeneral, about: t.navAbout,
  }[section];
}

/** Maps the shell's Material roles onto the window's CSS variables. */
function paletteStyle(palette: Palette | null): CSSProperties {
  if (!palette) return {};
  const vars: Record<string, string> = {};
  for (const [role, colour] of Object.entries(palette)) {
    vars[`--m3-${role.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`] = colour;
  }
  return vars as CSSProperties;
}

/** Whether the scheme is a light one, judged by its surface colour, so the
    window's native parts (scrollbar, dropdowns) and the logo follow it. */
function isLightPalette(palette: Palette | null): boolean {
  const hex = palette?.surface?.replace("#", "");
  if (!hex || hex.length !== 6) return false;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.5;
}

function hoverLabel(t: Texts, value: HoverEffect): string {
  return { lift: t.hoverLift, glow: t.hoverGlow, tile: t.hoverTile, none: t.hoverNone }[value];
}

function lyricsAnimationLabel(t: Texts, value: LyricsAnimation): string {
  return { beautiful: t.lyricsBeautiful, sweep: t.lyricsSweep, word: t.lyricsWord, line: t.lyricsLine, fade: t.lyricsFade }[value];
}

function lyricsSourceLabel(t: Texts, value: LyricsSource): string {
  return {
    auto: t.lyricsSourceAuto, lrclib: "LRCLIB", unison: "Unison", betterLyrics: "Better Lyrics",
    netease: "NetEase", kugou: "Kugou", qq: "QQ Music",
  }[value];
}

/** The choices, with one written by hand in `shell.json` too. */
const withCurrent = (options: readonly string[], current: string) =>
  options.includes(current) ? options : [current, ...options];

const SUPER_CHORDS = [
  "alt+space",
  "alt+shift+space",
  "alt+apps",
  "alt+f13",
  "alt+f24",
  "alt+shift+f13",
  "alt+shift+f24",
] as const;

export function App() {
  const [config, setConfigState] = useState<Config | null>(null);
  const [palette, setPalette] = useState<Palette | null>(null);
  const [autostart, setAutostartState] = useState<boolean | undefined>(undefined);
  const { pins: barPins, error: barPinsError } = usePins(!!config, config?.bar.pins, getBarPins);
  const { pins: launcherPins, error: launcherPinsError } = usePins(!!config, config?.launcher.pins, getLauncherPins);
  const [pinDesktops, setPinDesktops] = useState<PinDesktop[]>([]);
  const groupedPins = config?.bar.workspaces.showWindows && config.bar.workspaces.appDisplay === "pills";
  const [section, setSection] = useState<Section>("wallpaper");
  const [error, setError] = useState<string | null>(null);
  const [wallpaper, setWallpaper] = useState<string | null>(null);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [updateHidden, setUpdateHidden] = useState(false);
  const [checking, setChecking] = useState<"idle" | "checking" | "current" | "failed">("idle");
  const [installing, setInstalling] = useState(false);
  const [installFailed, setInstallFailed] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);
  const [version, setVersion] = useState("");
  const [gameSafe, setGameSafe] = useState(false);
  const [gamePaused, setGamePaused] = useState(false);
  /** How many setups came from a file: the gallery looks again after each. */
  const [setups, setSetups] = useState(0);
  const [customLogo, setCustomLogo] = useState<string | null>(null);
  const [claudeCommand, setClaudeCommand] = useState("");
  /** The neon frame's own colour, kept while it follows the song. */
  const lastNeon = useRef("#00e5ff");
  const pending = useRef<Patch<Config>>({});
  const timer = useRef<number | undefined>(undefined);
  const saveQueue = useRef<Promise<void>>(Promise.resolve());
  const [search, setSearch] = useState("");
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchIndex, setSearchIndex] = useState(0);
  const [jump, setJump] = useState<{ section: Section; target?: string } | null>(null);
  const searchInput = useRef<HTMLInputElement>(null);
  const searchWrap = useRef<HTMLDivElement>(null);

  const t = useMemo(
    () => textsFor(resolveLanguage(config?.general.language ?? "system", navigator.language)),
    [config?.general.language],
  );

  useEffect(() => {
    loadConfig().then(setConfigState).catch((e) => setError(String(e)));
    getAutostart().then(setAutostartState).catch(() => setAutostartState(false));
    loadWallpaperPreview().then(setWallpaper);
    getVersion().then(setVersion).catch(() => {});
    isGameSafe().then((safe) => {
      setGameSafe(safe);
      if (safe) getGamePause().then(setGamePaused).catch(() => {});
    }).catch(() => {});
    claudeStatusCommand().then(setClaudeCommand).catch((e) => setError(String(e)));
  }, []);

  // A taskbar context menu needn't take focus from Settings. Check only
  // while a pin editor is visible, and reload only on file changes.
  useEffect(() => {
    if (section !== "bar" && section !== "panels") return;
    let active = true;
    let busy = false;
    let stamp: string | undefined;
    const refresh = async () => {
      if (busy || document.hidden) return;
      busy = true;
      try {
        const queue = saveQueue.current;
        await queue;
        const status = await pinStatus();
        if (!active) return;
        setPinDesktops((old) => JSON.stringify(old) === JSON.stringify(status.desktops) ? old : status.desktops);
        const next = JSON.stringify(status.stamp);
        if (stamp === next) return;
        const saved = await loadConfig();
        // An optimistic edit or a newer save wins over this read.
        if (!active || queue !== saveQueue.current || Object.keys(pending.current).length) return;
        stamp = next;
        setConfigState((current) => current && ({
          ...current,
          bar: { ...current.bar, pins: saved.bar.pins, pinDesktops: saved.bar.pinDesktops },
          launcher: { ...current.launcher, pins: saved.launcher.pins },
        }));
      } catch {
        // Keep the last good list and retry after a transient read failure.
      } finally {
        busy = false;
      }
    };
    void refresh();
    const interval = window.setInterval(refresh, 1500);
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      active = false;
      window.clearInterval(interval);
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [section]);

  // Back in Settings after changing the wallpaper elsewhere: show the new one
  // and the colours made from it.
  useEffect(() => {
    let stop: (() => void) | undefined;
    getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (!focused) return;
      forgetWallpaperPreview();
      loadWallpaperPreview().then(setWallpaper);
    }).then((unlisten) => { stop = unlisten; }).catch(() => {});
    return () => stop?.();
  }, []);

  const maximized = useMaximized();

  // The window's own material is dark or light by Windows' mode: it follows
  // the shell's instead.
  const lightScheme = isLightPalette(palette);
  useEffect(() => {
    if (palette) getCurrentWindow().setTheme(lightScheme ? "light" : "dark").catch(() => {});
  }, [palette, lightScheme]);

  // A preview of the logo the bar shows, when it is the user's own image.
  const logoPath = config?.bar.logo ?? "";
  const logoFit = config?.bar.logoFit ?? "cover";
  const logoRounding = Math.round((config?.bar.logoRounding ?? 0) * 200);
  useEffect(() => {
    let alive = true;
    if (!logoPath) { setCustomLogo(null); return; }
    logoPreview(logoPath, logoFit === "cover").then((uri) => { if (alive) setCustomLogo(uri); }).catch(() => { if (alive) setCustomLogo(null); });
    return () => { alive = false; };
  }, [logoPath, logoFit]);

  // The window wears the colours the shell will use.
  const theme = config?.theme;
  const liveWallpaper = config?.desktop.liveWallpaper ?? "";
  useEffect(() => {
    if (!theme) return;
    let alive = true;
    schemePreview(theme, liveWallpaper).then((p) => { if (alive) setPalette(p); }).catch(() => {});
    return () => { alive = false; };
  }, [theme?.source, theme?.sourceColor, theme?.customSecondary, theme?.customTertiary, theme?.customSurface, theme?.customText, theme?.mode, theme?.variant, wallpaper, liveWallpaper]);

  const checkForUpdate = useCallback(() => {
    setChecking("checking");
    checkUpdate()
      .then((info) => { setUpdate(info); setChecking(info ? "idle" : "current"); })
      .catch(() => setChecking("failed"));
  }, []);

  useEffect(() => {
    if (config?.general.checkUpdates) checkForUpdate();
    // Only once, when the configuration first arrives.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [config === null]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listen<{ downloaded: number; total: number | null }>("update-progress", (event) => {
      const { downloaded, total } = event.payload;
      setProgress(total ? downloaded / total : null);
    }).then((stop) => { unlisten = stop; }).catch(() => {});
    return () => unlisten?.();
  }, []);

  // Ctrl+K opens the settings search from anywhere.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setSearchOpen(true);
        requestAnimationFrame(() => searchInput.current?.focus());
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // A click outside the search closes its results.
  useEffect(() => {
    if (!searchOpen) return;
    const onDown = (event: MouseEvent) => {
      if (searchWrap.current && !searchWrap.current.contains(event.target as Node)) {
        setSearchOpen(false);
        setSearch("");
      }
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [searchOpen]);

  // Scroll to the setting a search result points at, once its page is up.
  useEffect(() => {
    if (!jump) return;
    const handle = window.setTimeout(() => {
      if (jump.target) {
        const target = document.getElementById(jump.target);
        if (target) {
          target.scrollIntoView({ behavior: "smooth", block: "center" });
          target.classList.add("search-target");
          window.setTimeout(() => target.classList.remove("search-target"), 1800);
        }
      }
      setJump(null);
    }, 60);
    return () => window.clearTimeout(handle);
  }, [jump, section]);

  /** Saves the changes that wait, and is done once they are on disk. */
  const settle = useCallback(() => {
    window.clearTimeout(timer.current);
    const send = pending.current;
    pending.current = {};
    if (Object.keys(send).length > 0) {
      saveQueue.current = saveQueue.current.then(async () => {
        try {
          // A shell pin or unpin can land during the reorder debounce.
          if (send.bar?.pins || send.launcher?.pins) {
            const latest = await loadConfig();
            if (send.bar?.pins && latest.bar.pins)
              send.bar.pins = reorderGroup(latest.bar.pins, send.bar.pins);
            if (send.launcher?.pins && latest.launcher.pins)
              send.launcher.pins = reorderGroup(latest.launcher.pins, send.launcher.pins);
          }
          const saved = await saveConfig(send);
          setConfigState(merge(saved, pending.current));
          setError(null);
        } catch (e) {
          setError(t.saveError.replace("{error}", String(e)));
        }
      });
    }
    return saveQueue.current;
  }, [t]);

  /** Applies a change at once and saves it shortly after (sliders send bursts). */
  const change = useCallback((patch: Patch<Config>) => {
    setConfigState((current) => current && merge(current, patch));
    pending.current = merge(pending.current as Config, patch) as Patch<Config>;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => void settle(), 140);
  }, [settle]);

  /** Another setup came from a file: everything shown here is its own. */
  const setupLoaded = useCallback((loaded: Config) => {
    setConfigState(loaded);
    setSetups((n) => n + 1);
    forgetWallpaperPreview();
    loadWallpaperPreview().then(setWallpaper);
  }, []);

  /** Before a desktop theme: a moment to go back to. One that cannot be kept does not stop it. */
  const rememberDesktop = useCallback(async (name: string) => {
    await settle();
    await keepMoment(name).catch(() => {});
  }, [settle]);

  const jumpTo = useCallback((next: Section, target?: string) => {
    setSearchOpen(false);
    setSearch("");
    setSearchIndex(0);
    setJump({ section: next, target });
    setSection(next);
  }, []);

  const reset = useCallback(() => {
    window.clearTimeout(timer.current);
    pending.current = {};
    saveQueue.current = saveQueue.current.then(async () => {
      try {
        const defaults = await defaultConfig();
        // A patch merges: shortcuts go only if each is emptied.
        const { launcher } = await loadConfig();
        const shortcuts = Object.fromEntries(Object.keys(launcher.shortcuts ?? {}).map((id) => [id, ""]));
        const saved = await saveConfig({ ...defaults, launcher: { ...defaults.launcher, shortcuts } } as Patch<Config>);
        setConfigState(saved);
        setError(null);
      } catch (e) {
        setError(String(e));
      }
    });
  }, []);

  if (!config) {
    return <div className="app loading">{error ?? "…"}</div>;
  }

  const entryNames = t.entryNames as Record<string, string>;
  const statusNames = t.statusNames as Record<string, string>;
  const hotkeyLabel = (value: string) =>
    value === "super" ? t.hotkeySuper
    : value === "custom_super" ? t.hotkeyCustomSuper
    : value === "none" ? t.hotkeyNone
    : showShortcut(value);

  // Everything the search can jump to. Keywords carry both English and
  // Spanish names so a query still finds the setting in either language.
  const searchEntries: SearchEntry[] = [
    { section: "style", label: t.quickActions, target: "quick-actions", keywords: "quick actions accesos rapidos atajos" },
    { section: "style", label: t.colourSource, hint: t.colourSourceHint, target: "theme-colour", keywords: "theme colour color palette tema color principal" },
    { section: "style", label: t.mode, target: "theme-colour", keywords: "dark light system oscuro claro sistema" },
    { section: "style", label: t.liquidGlass, hint: t.liquidGlassHint, target: "liquid-glass", keywords: "liquid glass cristal liquido vidrio transparente apple ios" },
    { section: "style", label: t.glassFrame, target: "liquid-glass", keywords: "glass frame edge border clear borde marco fondo barra transparente borroso" },
    { section: "style", label: t.frameTransparency, target: "liquid-glass", keywords: "bar frame background transparency opacity fondo barra marco transparencia opacidad" },
    { section: "style", label: t.variant, target: "theme-colour", keywords: "variant variante esquema scheme" },
    { section: "wallpaper", label: t.wallpaperGalleryTitle, target: "wallpaper", keywords: "wallpaper background fondo pantalla imagen" },
    { section: "style", label: t.transparency, hint: t.transparencyHint, target: "transparency", keywords: "transparency blur glass transparencia cristal" },
    { section: "style", label: t.transparencyBase, target: "transparency", keywords: "transparency base opacidad opacity" },
    { section: "style", label: t.transparencyLayers, target: "transparency", keywords: "transparency layers capas opacity" },
    { section: "style", label: t.resetThemeColour, target: "theme-colour", keywords: "reset colour color restablecer tema" },
    { section: "bar", label: t.barPersistent, hint: t.barPersistentHint, target: "bar-position", keywords: "bar persistent siempre visible" },
    { section: "bar", label: t.barSide, target: "bar-position", keywords: "bar side position izquierda derecha arriba abajo" },
    { section: "bar", label: t.barStyle, hint: t.barStyleHint, target: "bar-position", keywords: "bar style estilo islands islas glass cristal float flotante dock frame marco sin borde transparente" },
    { section: "bar", label: t.barThickness, target: "bar-position", keywords: "bar thickness width left bar thicker grosor ancho barra" },
    { section: "bar", label: t.drawerIconSize, target: "bar-position", keywords: "tray hidden icons folder drawer size" },
    { section: "bar", label: t.barCentered, target: "bar-position", keywords: "bar centered centrada" },
    { section: "bar", label: t.logoSize, target: "bar-logo", keywords: "custom launcher image size" },
    { section: "bar", label: t.logoRounding, target: "bar-logo", keywords: "custom launcher image round circle radius" },
    { section: "bar", label: t.showAddFolder, hint: t.showAddFolderHint, target: "bar-workspaces", keywords: "plus + folder folders add taskbar launcher command" },
    { section: "bar", label: t.showAddDesktop, target: "bar-workspaces", keywords: "plus desktop add switcher" },
    { section: "bar", label: t.horizontalDesktopPill, target: "bar-workspaces", keywords: "gnome desktop workspace horizontal indicator" },
    { section: "bar", label: t.activeWindowOverflow, target: "bar-elements", keywords: "active window name overflow truncate ellipsis hide" },
    { section: "bar", label: t.barSize, target: "bar-position", keywords: "bar size tamano barra" },
    { section: "bar", label: t.hoverDelay, hint: t.hoverDelayHint, target: "bar-position", keywords: "hover delay preview audio volume slider timer windows" },
    { section: "bar", label: t.barIconSize, hint: t.barIconSizeHint, target: "bar-position", keywords: "bar icon size taskbar app icon size tamaño iconos barra pequeño mediano grande small large" },
    { section: "bar", label: t.barMonitors, hint: t.barMonitorsHint, target: "bar-position", keywords: "bar monitors monitor pantalla screen principal primary selected elegir" },
    { section: "bar", label: t.fullscreenFallback, hint: t.fullscreenFallbackHint, target: "bar-position", keywords: "fullscreen fallback monitor screen game safe osd panel" },
    { section: "bar", label: t.barDefaultTitle, hint: t.barDefaultTitleHint, target: "bar-elements", keywords: "bar name nombre titulo título title default defecto ventana window escritorio activa" },
    { section: "bar", label: t.barLogo, target: "bar-logo", keywords: "logo icon imagen avatar redondeado circulo rounded circle" },
    { section: "bar", label: t.barEntries, target: "bar-elements", keywords: "bar items elementos iconos" },
    { section: "bar", label: t.workspaceButtons, target: "bar-workspaces", keywords: "move windows virtual desktop workspace buttons" },
    { section: "bar", label: t.workspaces, target: "bar-workspaces", keywords: "workspaces escritorios spaces" },
    { section: "bar", label: t.barDesktops, hint: t.barDesktopsHint, target: "bar-workspaces", keywords: "gnome virtual desktop switcher escritorios virtuales" },
    { section: "bar", label: t.windowsSwitchAnimation, target: "bar-workspaces", keywords: "workspace desktop animation slide" },
    { section: "panels", label: t.notificationCenter, hint: t.notificationCenterHint, target: "notifications", keywords: "toast alerts banners win+n do not disturb" },
    { section: "bar", label: t.pinnedApps, hint: groupedPins ? t.pinWorkspaceHint : t.pinnedAppsHint, target: "bar-pinned-apps", keywords: "pinned apps order taskbar pins workspace desktop" },
    { section: "bar", label: t.barIconTheme, target: "bar-icon-theme", keywords: "monochrome taskbar apps color strength custom icon tonal tint color blend stellaria" },
    { section: "bar", label: t.workspaceAppDisplay, target: "bar-workspaces", keywords: "taskbar apps desktop workspaces all current group pills caelestia" },
    { section: "bar", label: t.roundAppIcons, target: "bar-workspaces", keywords: "taskbar round circular icons pill rounded background backdrop" },
    { section: "bar", label: t.separateWorkspacePins, target: "bar-workspaces", keywords: "taskbar workspace pills pinned apps separator divider" },
    { section: "bar", label: t.dimInactiveApps, hint: t.dimInactiveAppsHint, target: "bar-workspaces", keywords: "taskbar dim fade grey inactive unopened other desktop" },
    { section: "bar", label: t.openAppIndicator, hint: t.openAppIndicatorHint, target: "bar-workspaces", keywords: "taskbar open app dot marker indicator running" },
    { section: "bar", label: t.themeActiveIndicator, target: "bar-workspaces", keywords: "taskbar active app bar marker theme accent color monochrome" },
    { section: "bar", label: t.openIndicatorStyle, hint: t.openIndicatorStyleHint, target: "bar-workspaces", keywords: "taskbar open app dots corner edge indicator style position" },
    { section: "bar", label: t.themeOpenIndicators, target: "bar-workspaces", keywords: "taskbar open app dots theme accent color monochrome" },
    { section: "bar", label: t.openIndicatorScope, target: "bar-workspaces", keywords: "taskbar open app dot marker current all desktop workspace" },
    { section: "bar", label: t.clock, target: "bar-clock", keywords: "clock reloj hora time" },
    { section: "bar", label: t.hoverPanels, hint: t.hoverPanelsHint, target: "bar-status", keywords: "hover click tray wifi audio battery bluetooth keyboard notifications" },
    { section: "bar", label: t.statusIcons, target: "bar-status", keywords: "status icons estado iconos wifi bluetooth bateria" },
    { section: "bar", label: t.keyboardLanguage, hint: t.keyboardLanguageHint, target: "bar-status", keywords: "keyboard language layout teclado idioma distribucion español ingles win espacio space" },
    { section: "bar", label: t.scroll, target: "bar-scroll", keywords: "scroll rueda barra" },
    { section: "bar", label: t.clockIcon, target: "bar-clock", keywords: "clock icon reloj icono" },
    { section: "bar", label: t.clockDate, target: "bar-clock", keywords: "clock date fecha reloj" },
    { section: "bar", label: t.clockSeconds, target: "bar-clock", keywords: "clock seconds segundos reloj" },
    { section: "bar", label: t.workspacesApps, target: "bar-workspaces", keywords: "workspaces apps iconos espacios" },
    { section: "bar", label: t.workspacesPerMonitor, target: "bar-workspaces", keywords: "monitor monitors pantalla screen apps" },
    { section: "bar", label: t.workspacesShowWindows, target: "bar-workspaces", keywords: "workspaces windows ventanas espacios" },
    { section: "bar", label: t.scrollWorkspaces, target: "bar-scroll", keywords: "scroll workspaces rueda espacios" },
    { section: "bar", label: t.scrollVolume, target: "bar-scroll", keywords: "scroll volume rueda volumen" },
    { section: "bar", label: t.scrollBrightness, target: "bar-scroll", keywords: "scroll brightness rueda brillo" },
    { section: "desktop", label: t.desktop, hint: t.desktopHint, target: "desktop", keywords: "desktop escritorio widgets iconos wallpaper" },
    { section: "desktop", label: t.desktopThemes, target: "desktop-themes", keywords: "desktop themes temas escritorio" },
    { section: "panels", label: t.dashboard, hint: t.dashboardHint, target: "dashboard", keywords: "dashboard panel reloj calendario" },
    { section: "panels", label: t.weatherCity, hint: t.weatherCityHint, target: "weather", keywords: "weather city location place clima tiempo ciudad ubicacion lugar" },
    { section: "panels", label: t.dashboardSize, target: "dashboard", keywords: "dashboard size tamano panel" },
    { section: "panels", label: t.fullWidthTabs, target: "dashboard", keywords: "notch dashboard tabs icons material you full width" },
    { section: "panels", label: t.showOnHover, target: "dashboard", keywords: "show on hover mostrar al pasar" },
    { section: "panels", label: t.lyricsAnimation, target: "music", keywords: "lyrics animation animacion letras" },
    { section: "panels", label: t.lyricsSource, target: "music", keywords: "lyrics server source servidor letras netease kugou qq lrclib" },
    { section: "panels", label: t.mediaStyle, target: "music", keywords: "media style estilo multimedia" },
    { section: "panels", label: t.lyricsIsland, hint: t.lyricsIslandHint, target: "music", keywords: "lyrics letras island isla" },
    { section: "panels", label: t.lyricsDesktopOnly, target: "music", keywords: "lyrics island desktop only apps fullscreen" },
    { section: "panels", label: t.lyricsHidePaused, target: "music", keywords: "lyrics island hide pause seconds delay" },
    { section: "panels", label: t.launcher, hint: t.launcherHint, target: "launcher", keywords: "launcher lanzador apps aplicaciones" },
    { section: "panels", label: t.launcherSize, target: "launcher", keywords: "launcher spotlight typebar launcher size" },
    { section: "panels", label: t.launcherItemSize, target: "launcher", keywords: "launcher spotlight typebar launcher item size" },
    { section: "panels", label: t.customItemScale, target: "launcher", keywords: "launcher spotlight typebar custom item scale" },
    { section: "panels", label: t.launcherColumns, target: "launcher", keywords: "launcher spotlight typebar launcher columns" },
    { section: "panels", label: t.columnsPinnedOnly, target: "launcher", keywords: "launcher spotlight typebar columns pinned only" },
    { section: "panels", label: t.dashboardWidth, target: "launcher", keywords: "launcher spotlight typebar dashboard width" },
    { section: "panels", label: t.showEmoji, target: "launcher", keywords: "launcher spotlight typebar show emoji" },
    { section: "panels", label: t.showReturnToWindows, target: "launcher", keywords: "launcher spotlight typebar show return to windows" },
    { section: "panels", label: t.showCommands, target: "launcher", keywords: "launcher spotlight typebar show commands" },
    { section: "panels", label: t.showProfile, target: "launcher", keywords: "launcher spotlight typebar show profile" },
    { section: "panels", label: t.launcherDesign, hint: t.launcherDesignHint, target: "launcher", keywords: "launcher layout typebar spotlight stellaria starred favorites design" },
    { section: "panels", label: t.launcherStyle, target: "launcher", keywords: "launcher style layout sidebar grid compact lanzador cajon estilo diseño cuadricula compacto" },
    { section: "bar", label: t.appFolderStyle, hint: t.appFolderStyleHint, target: "bar-folders", keywords: "app folder style bar carpeta carpetas apps estilo color tarjetas" },
    { section: "panels", label: t.showGreeting, target: "launcher", keywords: "launcher spotlight greeting message date" },
    { section: "panels", label: t.showAppCategory, target: "launcher", keywords: "launcher spotlight category subtitle second line application" },
    { section: "panels", label: t.maxShown, target: "launcher", keywords: "max shown maximo apps lanzador" },
    { section: "panels", label: t.launcherCategories, hint: t.launcherCategoriesHint, target: "launcher", keywords: "launcher automatic categories folders pinned apps az" },
    { section: "panels", label: t.highlightDashboard, target: "launcher", keywords: "launcher dashboard button primary accent background" },
    { section: "panels", label: t.highlightProfile, target: "launcher", keywords: "launcher profile account button primary accent background" },
    { section: "panels", label: t.highlightCommands, target: "launcher", keywords: "launcher commands > terminal button primary accent background" },
    { section: "panels", label: t.launcherPins, hint: t.launcherPinsHint, target: "launcher-pinned-apps", keywords: "launcher start pinned apps reorder" },
    { section: "panels", label: t.launcherIconTheme, target: "launcher-icon-theme", keywords: "monochrome launcher start color strength custom icon tonal tint color blend stellaria" },
    { section: "wallpaper", label: t.galleryStyle, target: "wallpaper-gallery", keywords: "gallery style estilo galeria" },
    { section: "panels", label: t.calculator, target: "launcher", keywords: "calculator calculadora" },
    { section: "wallpaper", label: t.galleryAnimation, target: "wallpaper-gallery", keywords: "gallery wallpaper animation galeria animacion" },
    { section: "sound", label: t.osd, hint: t.osdHint, target: "osd", keywords: "osd volume brightness volumen brillo" },
    { section: "sound", label: t.hideDelay, target: "osd", keywords: "hide delay ocultar retraso" },
    { section: "sound", label: t.brightness, target: "osd", keywords: "brightness brillo" },
    { section: "sound", label: t.mixer, hint: t.mixerHint, target: "osd", keywords: "mixer mezclador volumen apps" },
    { section: "sound", label: t.osdPosition, hint: t.osdPositionHint, target: "osd", keywords: "position posición borde edge arriba abajo top bottom" },
    { section: "sound", label: t.osdOverlayFullscreen, hint: t.osdOverlayFullscreenHint, target: "osd", keywords: "osd overlay fullscreen game safe audio volume slider" },
    { section: "panels", label: t.session, hint: t.sessionHint, target: "session", keywords: "session sesion power apagar control centre centro wifi bluetooth temporizador timer bloquear" },
    { section: "panels", label: t.confirmPower, hint: t.confirmPowerHint, target: "session", keywords: "confirm confirmation confirmar confirmacion apagar reiniciar shutdown restart reboot power encendido" },
    { section: "desktop", label: t.editDesktop, target: "desktop", keywords: "edit desktop editar escritorio" },
    { section: "desktop", label: t.iconSize, target: "desktop", keywords: "desktop icon size tamaño iconos escritorio" },
    { section: "desktop", label: t.folderStyle, target: "desktop", keywords: "themed glass folders carpetas tema cristal vidrio transparentes" },
    { section: "desktop", label: t.desktopIcons, target: "desktop", keywords: "desktop icons iconos escritorio ocultar hide show" },
    { section: "desktop", label: t.desktopSampleScreen, target: "desktop", keywords: "sample screen colours colores pantalla" },
    { section: "desktop", label: t.hoverEffect, target: "desktop", keywords: "hover effect efecto pasar raton" },
    { section: "desktop", label: t.claudeQuota, hint: t.claudeQuotaHint, target: "claude-quota", keywords: "claude code limits quota status line limites cuota plan" },
    { section: "look", label: t.border, target: "border", keywords: "border frame marco borde ventana" },
    { section: "look", label: t.borderShadow, target: "border", keywords: "border frame drop shadow size strength opacity sombra" },
    { section: "look", label: t.borderThickness, target: "border", keywords: "border thickness grosor marco" },
    { section: "look", label: t.borderRounding, target: "border", keywords: "border rounding redondeo marco" },
    { section: "look", label: t.borderSmoothing, target: "border", keywords: "border smoothing suavizado marco" },
    { section: "look", label: t.borderHighlight, hint: t.borderHighlightHint, target: "border", keywords: "border highlight outline color colour rim borde resaltado color" },
    { section: "look", label: t.hoverNotches, hint: t.hoverNotchesHint, target: "border", keywords: "hover notches notch tab hint top right muesca pestana borde" },
    { section: "style", label: t.scale, target: "scale", keywords: "scale escala rounding spacing padding" },
    { section: "style", label: t.scaleRounding, target: "scale", keywords: "scale rounding escala redondeo" },
    { section: "style", label: t.scaleSpacing, target: "scale", keywords: "scale spacing escala espacio" },
    { section: "style", label: t.scalePadding, target: "scale", keywords: "scale padding escala relleno" },
    { section: "style", label: t.scaleFont, target: "scale", keywords: "font size text tamano fuente" },
    { section: "look", label: t.neonFrame, hint: t.neonFrameHint, target: "neon", keywords: "neon neon frame marco neon" },
    { section: "look", label: t.neonColour, hint: t.neonColourHint, target: "neon", keywords: "neon colour color static fixed fijo estatico" },
    { section: "look", label: t.neonSpeed, hint: t.neonSpeedHint, target: "neon", keywords: "neon speed rhythm ritmo onda wave" },
    { section: "look", label: t.neonWidth, hint: t.neonWidthHint, target: "neon", keywords: "neon width ancho grosor tube" },
    { section: "look", label: t.neonHeight, hint: t.neonHeightHint, target: "neon", keywords: "neon height altura reach glow brillo" },
    { section: "look", label: t.neonExpand, hint: t.neonExpandHint, target: "neon", keywords: "neon expand expansion expandir beat ritmo" },
    { section: "look", label: t.neonIntensity, hint: t.neonIntensityHint, target: "neon", keywords: "neon intensity intensidad brightness brillo" },
    { section: "style", label: t.fonts, target: "fonts", keywords: "fonts fuentes tipografia tipografía" },
    { section: "style", label: t.fontSans, target: "fonts", keywords: "font text fuente texto" },
    { section: "style", label: t.fontMono, target: "fonts", keywords: "font mono monospace fuente monoespaciada" },
    { section: "style", label: t.fontMinWeight, target: "fonts", keywords: "font weight bold semibold medium thickness" },
    { section: "style", label: t.fontItalic, target: "fonts", keywords: "font italic slant oblique" },
    { section: "performance", label: t.performance, hint: t.performanceIntro, target: "performance-profile", keywords: "performance rendimiento speed velocidad" },
    { section: "performance", label: t.performanceMax, target: "performance-profile", keywords: "maximum max maximo rendimiento" },
    { section: "performance", label: t.performanceBalanced, target: "performance-profile", keywords: "balanced equilibrado" },
    { section: "performance", label: t.performanceVisual, target: "performance-profile", keywords: "visual visual" },
    { section: "look", label: t.weatherAnimations, target: "animations", keywords: "weather icon animations" },
    { section: "look", label: t.animations, target: "animations", keywords: "animations animaciones animacion" },
    { section: "look", label: t.startupAnimation, target: "animations", keywords: "startup inicio animacion" },
    { section: "look", label: t.shutdownAnimation, target: "animations", keywords: "shutdown apagado animacion" },
    { section: "performance", label: t.performanceDisableEffects, target: "performance-quick", keywords: "heavy effects pesados desactivar" },
    { section: "plugins", label: t.pluginsAdd, hint: t.pluginsHint, target: "plugins-add", keywords: "plugins github repository repositorio aplicacion extension" },
    { section: "plugins", label: t.pluginsMine, target: "plugins-list", keywords: "plugins installed instalados autostart inicio" },
    { section: "plugins", label: t.pluginsCompatible, hint: t.pluginsCompatibleHint, target: "plugins-compatible", keywords: "plugins compatible mascot mascota tiburon shark frames marcos avatar winraptor catalogo catalogue" },
    { section: "plugins", label: t.pluginsWhat, hint: t.pluginsWhatHint, target: "plugins-what", keywords: "plugins readme crear make guide guia" },
    { section: "general", label: t.language, target: "general", keywords: "language idioma idiomas" },
    { section: "general", label: t.autostart, target: "general", keywords: "autostart inicio windows" },
    { section: "bar", label: t.replaceTaskbar, target: "bar-position", keywords: "taskbar barra tareas windows" },
    { section: "bar", label: t.taskbarOff, hint: t.taskbarOffHint, target: "bar-position", keywords: "taskbar off disable hide barra tareas windows desactivar quitar ocultar doble" },
    { section: "bar", label: t.hideStart, hint: t.hideStartHint, target: "bar-position", keywords: "start menu windows key ctrl esc menu inicio tecla desactivar activar" },
    { section: "bar", label: t.reserveSpace, target: "bar-position", keywords: "reserve reserve space area trabajo" },
    { section: "sound", label: t.audio, target: "audio", keywords: "audio sound sonido volumen brillo" },
    { section: "sound", label: t.maxVolume, target: "audio", keywords: "volume volumen max" },
    { section: "sound", label: t.audioStep, target: "audio", keywords: "audio step paso volumen" },
    { section: "sound", label: t.brightnessStep, target: "audio", keywords: "brightness step paso brillo" },
    { section: "wallpaper", label: t.wallpaperDir, hint: t.wallpaperDirHint, target: "wallpaper-dir", keywords: "wallpaper folder carpeta fondos" },
    { section: "share", label: t.setup, hint: t.setupHint, target: "share-export", keywords: "save export backup file computer guardar exportar copia respaldo archivo computadora configuracion" },
    { section: "share", label: t.setupTheme, hint: t.setupThemeHint, target: "share-export", keywords: "theme look share export tema aspecto compartir exportar crear" },
    { section: "share", label: t.setupImport, hint: t.setupImportHint, target: "share-import", keywords: "load import restore theme setup cargar importar restaurar tema configuracion" },
    { section: "share", label: t.history, hint: t.historyHint, target: "share-history", keywords: "history undo restore point back historial deshacer restaurar punto volver cambios" },
    { section: "share", label: t.setupScreen, hint: t.setupScreenHint, target: "share-export", keywords: "screen monitor template export pantalla plantilla exportar" },
    { section: "share", label: t.templates, hint: t.templatesHint, target: "share-templates", keywords: "templates gallery community download plantillas galeria descargar" },
    { section: "wallpaper", label: t.screenWallpapers, hint: t.screenWallpapersHint, target: "wallpaper-screens", keywords: "monitor second screen wallpaper segundo monitor pantalla fondo distinto" },
    { section: "desktop", label: t.desktopSpread, hint: t.desktopSpreadHint, target: "desktop", keywords: "spread screens monitors overflow repartir pantallas monitores" },
    { section: "wallpaper", label: t.wallpaperAnimated, hint: t.wallpaperAnimatedHint, target: "wallpaper-animated", keywords: "live animated video gif mp4 animado vivo fondo" },
    { section: "wallpaper", label: t.wallpaperMusic, hint: t.wallpaperMusicHint, target: "wallpaper-music", keywords: "music lyrics words song beat musica musical letra palabra cancion golpes fondo" },
    { section: "shortcuts", label: t.launcher, target: "shortcut-main", keywords: "hotkey shortcut atajo tecla windows super launcher lanzador" },
    { section: "shortcuts", label: t.session, target: "shortcut-main", keywords: "hotkey shortcut atajo sesion session" },
    { section: "shortcuts", label: t.winNumbers, target: "shortcut-main", keywords: "linux win windows number numero 1 2 3 4 desktop escritorio workspace app ventana atajo shortcut" },
    { section: "shortcuts", label: t.workspaceNumbersModifier, hint: t.workspaceNumbersModifierHint, target: "shortcut-main", keywords: "workspace desktop number modifier ctrl win alt 1 2 3 4 game safe" },
    { section: "shortcuts", label: t.superKey, hint: t.superKeyHint, target: "shortcut-super", keywords: "super key chord alt space f13 f24 double tap grace period number workspace app tecla super" },
    { section: "shortcuts", label: t.superDoubleTap, hint: t.superDoubleTapHint, target: "shortcut-super", keywords: "double tap super dashboard commands launcher doble toque" },
    { section: "shortcuts", label: t.superDeferLauncher, hint: t.superDeferLauncherHint, target: "shortcut-super", keywords: "wait defer delay launcher double tap chord flash super" },
    { section: "shortcuts", label: t.superNumbers, target: "shortcut-super", keywords: "super number linux desktop workspace app 1 2 3 4" },
    { section: "shortcuts", label: t.superLeaderMs, hint: t.superLeaderMsHint, target: "shortcut-super", keywords: "super leader tap press timeout ms game safe" },
    ...Object.entries(t.commandNames as Record<string, string>).map(([id, label]) => ({
      section: "shortcuts" as Section, label, target: "shortcut-commands", keywords: `shortcut hotkey command atajo tecla comando ${id}`,
    })),
    { section: "general", label: t.updates, target: "updates", keywords: "updates update actualizaciones actualizar" },
    { section: "general", label: t.checkUpdates, target: "updates", keywords: "check updates buscar actualizaciones" },
    { section: "general", label: t.autoUpdate, target: "updates", keywords: "auto update actualizar automatico" },
    { section: "general", label: t.reset, target: "reset", keywords: "reset restore restablecer restaurar" },
    { section: "about", label: t.navAbout, target: "about", keywords: "about version github repository" },
    { section: "general", label: t.checkNow, target: "updates", keywords: "check now buscar actualizacion" },
    { section: "about", label: t.repository, target: "about", keywords: "github repository repositorio" },
    ...Object.entries(t.entryNames as Record<string, string>).map(([id, label]) => ({
      section: "bar" as Section, label, target: "bar-elements", keywords: `bar item ${id}`,
    })),
    ...Object.entries(t.statusNames as Record<string, string>).map(([id, label]) => ({
      section: "bar" as Section, label, target: "bar-status", keywords: `status ${id}`,
    })),
  ];
  const query = normalizeText(search.trim());
  const tokens = query.split(/\s+/).filter(Boolean);
  const matchScore = (entry: SearchEntry) => {
    const label = normalizeText(entry.label);
    if (label === query) return 4;
    if (label.startsWith(query)) return 3;
    if (label.includes(query)) return 2;
    return 1;
  };
  const searchResults = tokens.length === 0 ? [] : searchEntries
    .filter((entry) => {
      if (gameSafe && (
        entry.label === t.desktopSampleScreen
        || entry.label === t.showEmoji
        || entry.label === t.winNumbers
      )) return false;
      if (!gameSafe && (
        entry.label === t.workspaceNumbersModifier
        || entry.label === t.superLeaderMs
        || entry.label === t.fullscreenFallback
        || entry.label === t.osdOverlayFullscreen
      )) return false;
      return true;
    })
    .filter((entry) => tokens.every((token) => normalizeText(
      [entry.label, entry.hint ?? "", entry.keywords ?? "", sectionLabel(t, entry.section)].join(" "),
    ).includes(token)))
    .sort((a, b) => matchScore(b) - matchScore(a))
    .slice(0, 14);

  const claudeStatusLine = claudeCommand && `"statusLine": ${JSON.stringify({ type: "command", command: claudeCommand, padding: 0 })}`;

  const commandNames = t.commandNames as Record<string, string>;
  const superEnabled = !!config.launcher.superKeyEnabled;
  const superChord = (config.launcher.superKey ?? "alt+space").trim().toLowerCase();
  const launcherHotkey = config.launcher.hotkey || "none";
  const dashboardHotkey = config.launcher.shortcuts?.dashboard || "none";
  const workspacesHotkey = config.launcher.shortcuts?.workspaces || "none";
  const mainShortcutOptions = (current: string, allowBareSuper: boolean, others: string[]) => {
    const used = new Set(others.filter((v) => v && v !== "none"));
    const list: string[] = [];
    const add = (value: string) => {
      if (!list.includes(value)) list.push(value);
    };
    if (superEnabled && (!used.has("custom_super") || current === "custom_super")) {
      add("custom_super");
    }
    if (allowBareSuper && !gameSafe) add("super");
    for (const chord of ["alt+space", "ctrl+space", ...SUPER_CHORDS]) {
      if (superEnabled && chord === superChord) continue;
      if (used.has(chord) && chord !== current) continue;
      add(chord);
    }
    add("none");
    return withCurrent(list, current).map((value) => ({ value, label: hotkeyLabel(value) }));
  };

  const pages: Record<Section, ReactNode> = {
    wallpaper: <>
      <div className="hero">
        <div className="hero-wallpaper" style={wallpaper ? { backgroundImage: `url(${wallpaper})` } : undefined}>
          <div className="hero-frame" />
        </div>
        {palette ? <div className="swatches" aria-label={t.palette}>
          {["primary", "secondary", "tertiary", "primaryContainer", "secondaryContainer", "tertiaryContainer", "surfaceContainerHigh", "error"]
            .map((role) => <span key={role} className="swatch" title={role} style={{ background: palette[role] }} />)}
        </div> : null}
      </div>
      <div id="wallpaper">
        <WallpaperGallery key={setups} texts={t} animated={liveWallpaper !== ""}
          onApplied={(preview) => {
            setWallpaper(preview);
            // One wallpaper at a time: a picture takes the animated one off.
            if (liveWallpaper || config.desktop.musicWallpaper) change({ desktop: { liveWallpaper: "", musicWallpaper: false } });
          }}
          onAnimated={(path) => change({ desktop: { liveWallpaper: path, musicWallpaper: false } })} />
      </div>
      <ScreenWallpapers t={t} config={config} change={change} shared={wallpaper} />
      <AnimatedWallpaper t={t} config={config} change={change} />
      <MusicalWallpaper t={t} config={config} change={change} />
      <WallpaperFolderCard t={t} config={config} change={change} />
      <Card id="wallpaper-gallery" title={t.galleryStyle}>
        <Row label={t.galleryStyle}>
          <Segmented label={t.galleryStyle} value={config.launcher.galleryStyle}
            options={[
              { value: "cinematic", label: t.galleryCinematic },
              { value: "minimal", label: t.galleryMinimal },
              { value: "neon", label: t.galleryNeon },
            ]}
            onChange={(galleryStyle) => change({ launcher: { galleryStyle: galleryStyle as "cinematic" | "minimal" | "neon" } })} />
        </Row>
        <Row label={t.galleryAnimation}>
          <Toggle label={t.galleryAnimation} checked={config.launcher.galleryAnimation}
            onChange={(galleryAnimation) => change({ launcher: { galleryAnimation } })} />
        </Row>
      </Card>
    </>,
    style: <>
      <Card id="quick-actions" title={t.quickActions}>
        <QuickActions t={t} config={config} change={change} />
      </Card>
      <Card id="theme-colour" title={t.colourSource}>
        <Row label={t.colourSource} hint={t.colourSourceHint} stacked>
          <Segmented label={t.colourSource} value={config.theme.source}
            options={[
              { value: "wallpaper", label: t.sourceWallpaper },
              { value: "accent", label: t.sourceAccent },
              { value: "custom", label: t.sourceCustom },
            ]}
            onChange={(source) => change({ theme: { source } })} />
        </Row>
        <SubRow open={config.theme.source === "custom"} label={t.customColours} hint={t.customColoursHint} stacked>
          <ColourEditor t={t} theme={config.theme} palette={palette} change={change} />
        </SubRow>
        <Row label={t.resetThemeColour}>
          <button type="button" className="tonal-button"
            onClick={() => void defaultConfig().then((d) => change({
              theme: {
                source: d.theme.source, sourceColor: d.theme.sourceColor, variant: d.theme.variant,
                customSecondary: "", customTertiary: "", customSurface: "", customText: "",
              },
            }))}>{t.resetThemeColour}</button>
        </Row>
        <Row label={t.mode}>
          <Segmented label={t.mode} value={config.theme.mode}
            options={[
              { value: "dark", label: t.modeDark },
              { value: "light", label: t.modeLight },
              { value: "system", label: t.modeSystem },
            ]}
            onChange={(mode) => change({ theme: { mode } })} />
        </Row>
        <Row label={t.variant} stacked>
          <div className="chips" role="radiogroup" aria-label={t.variant}>
            {VARIANTS.map((variant, i) => (
              <button key={variant} type="button" role="radio" aria-checked={config.theme.variant === variant}
                className="chip" onClick={() => change({ theme: { variant } })}>
                {(t.variantNames as string[])[i] ?? variant}
              </button>
            ))}
          </div>
        </Row>
      </Card>
      <Card id="liquid-glass" title={t.liquidGlass}>
        <Row label={t.liquidGlass} hint={t.liquidGlassHint}>
          <Toggle label={t.liquidGlass} checked={config.theme.liquidGlass ?? false}
            onChange={(liquidGlass) => change({ theme: { liquidGlass } })} />
        </Row>
        <SubRow open={config.theme.liquidGlass ?? false} label={t.glassTint}>
          <Slider label={t.glassTint} unit="%" min={0} max={100} value={Math.round((config.theme.glassTint ?? 0.22) * 100)}
            onChange={(v) => change({ theme: { glassTint: v / 100 } })} />
        </SubRow>
        <SubRow open={config.theme.liquidGlass ?? false} label={t.glassFrame}>
          <Segmented<"soft" | "clear" | "pane"> label={t.glassFrame} value={config.theme.glassFrame ?? "soft"}
            options={[
              { value: "pane", label: t.glassFramePane },
              { value: "clear", label: t.glassFrameClear },
              { value: "soft", label: t.glassFrameSoft },
            ]}
            onChange={(glassFrame) => change({ theme: { glassFrame } })} />
        </SubRow>
        <SubRow open={config.theme.liquidGlass ?? false} label={t.frameTransparency}>
          <Slider label={t.frameTransparency} unit="%" min={0} max={100} value={Math.round((config.theme.frameTransparency ?? 1) * 100)}
            onChange={(v) => change({ theme: { frameTransparency: v / 100 } })} />
        </SubRow>
      </Card>
      <Card id="transparency" title={t.transparency}>
        <Row label={t.transparency} hint={t.transparencyHint}>
          <Toggle label={t.transparency} checked={config.appearance.transparency.enabled}
            onChange={(enabled) => change({ appearance: { transparency: { enabled } } })} />
        </Row>
        <SubRow open={config.appearance.transparency.enabled} label={t.transparencyBase}>
          <Slider label={t.transparencyBase} unit="%" min={20} max={100}
            value={Math.round(config.appearance.transparency.base * 100)}
            onChange={(v) => change({ appearance: { transparency: { base: v / 100 } } })} />
        </SubRow>
        <SubRow open={config.appearance.transparency.enabled} label={t.transparencyLayers}>
          <Slider label={t.transparencyLayers} unit="%" min={10} max={100}
            value={Math.round(config.appearance.transparency.layers * 100)}
            onChange={(v) => change({ appearance: { transparency: { layers: v / 100 } } })} />
        </SubRow>
      </Card>
      <Card id="film-grain" title={t.filmGrain}>
        <Row label={t.filmGrain} hint={t.filmGrainHint}>
          <Slider label={t.filmGrain} unit="%" min={0} max={100}
            value={Math.round((config.appearance.filmGrain ?? 0) * 100)}
            onChange={(v) => change({ appearance: { filmGrain: v / 100 } })} />
        </Row>
        <SubRow open={(config.appearance.filmGrain ?? 0) > 0} label={t.filmGrainSize}>
          <Slider label={t.filmGrainSize} min={10} max={30}
            format={(v) => `${(v / 10).toFixed(1)} px`}
            value={Math.round(Math.min(3, Math.max(1, config.appearance.filmGrainSize ?? 1.5)) * 10)}
            onChange={(v) => change({ appearance: { filmGrainSize: v / 10 } })} />
        </SubRow>
      </Card>
      <Card id="fonts" title={t.fonts}>
        <FontRow t={t} kind="sans" font={config.appearance.font} change={change} />
        <FontRow t={t} kind="mono" font={config.appearance.font} change={change} />
        <Row label={t.googleFonts} stacked>
          <GoogleFonts t={t} onUse={(sans) => change({ appearance: { font: { family: { sans } } } })} />
        </Row>
      </Card>
      <Card id="scale" title={t.scale}>
        {([
          ["rounding", t.scaleRounding],
          ["spacing", t.scaleSpacing],
          ["padding", t.scalePadding],
        ] as const).map(([key, label]) => (
          <Row key={key} label={label}>
            <Slider label={label} unit="%" min={50} max={200} value={Math.round(config.appearance[key].scale * 100)}
              onChange={(v) => change({ appearance: { [key]: { scale: v / 100 } } })} />
          </Row>
        ))}
        <Row label={t.scaleFont}>
          <Slider label={t.scaleFont} unit="%" min={75} max={175} value={Math.round(config.appearance.font.size.scale * 100)}
            onChange={(v) => change({ appearance: { font: { size: { scale: v / 100 } } } })} />
        </Row>
      </Card>
    </>,
    look: <>
      <Card id="border" title={t.border}>
        <Row label={t.borderThickness}>
          <Slider label={t.borderThickness} min={0} max={40} value={config.border.thickness}
            onChange={(thickness) => change({ border: { thickness } })} />
        </Row>
        <Row label={t.borderRounding}>
          <Slider label={t.borderRounding} min={0} max={60} value={config.border.rounding}
            onChange={(rounding) => change({ border: { rounding } })} />
        </Row>
        <Row label={t.borderShadow} stacked>
          <Segmented label={t.borderShadow} value={config.border.shadow ?? "medium"}
            options={[
              { value: "off", label: t.borderShadowOff },
              { value: "small", label: t.iconSizeSmall },
              { value: "medium", label: t.iconSizeMedium },
              { value: "large", label: t.iconSizeLarge },
              { value: "custom", label: t.iconSizeCustom },
            ]}
            onChange={(shadow) => change({ border: { shadow } })} />
        </Row>
        <SubRow open={config.border.shadow === "custom"} label={t.borderShadowSize}>
          <Slider label={t.borderShadowSize} unit="px" min={1} max={60} value={config.border.shadowSize ?? 14}
            onChange={(shadowSize) => change({ border: { shadowSize } })} />
        </SubRow>
        <SubRow open={config.border.shadow === "custom"} label={t.borderShadowStrength}>
          <Slider label={t.borderShadowStrength} unit="%" min={0} max={100} value={config.border.shadowStrength ?? 55}
            onChange={(shadowStrength) => change({ border: { shadowStrength } })} />
        </SubRow>
        <Row label={t.borderHighlight} hint={t.borderHighlightHint}>
          <Toggle label={t.borderHighlight} checked={config.border.highlight ?? true}
            onChange={(highlight) => change({ border: { highlight } })} />
        </Row>
        <Row label={t.hoverNotches} hint={t.hoverNotchesHint}>
          <Toggle label={t.hoverNotches} checked={config.border.hoverNotches ?? false}
            onChange={(hoverNotches) => change({ border: { hoverNotches } })} />
        </Row>
        <Row label={t.borderSmoothing} hint={t.borderSmoothingHint}>
          <Slider label={t.borderSmoothing} min={0} max={60} value={config.border.smoothing}
            onChange={(smoothing) => change({ border: { smoothing } })} />
        </Row>
      </Card>
      <Card id="neon" title={t.neonFrame}>
        <Row id="neon-toggle" label={t.enabled} hint={t.neonFrameHint}>
          <Toggle label={t.neonFrame} checked={config.appearance.neonFrame ?? true}
            onChange={(neonFrame) => change({ appearance: { neonFrame } })} />
        </Row>
        {(config.appearance.neonFrame ?? true) ? <>
          <Row id="neon-colour" label={t.neonColour} hint={t.neonColourHint}>
            <Segmented label={t.neonColour} value={config.appearance.neonColor ? "own" : "song"}
              options={[{ value: "song", label: t.neonColourSong }, { value: "own", label: t.neonColourOwn }]}
              onChange={(source) => {
                if (config.appearance.neonColor) lastNeon.current = config.appearance.neonColor;
                change({ appearance: { neonColor: source === "own" ? lastNeon.current : "" } });
              }} />
          </Row>
          {config.appearance.neonColor ? <div className="gradient-editor">
            <ColourPicker t={t} label={t.neonColour} value={config.appearance.neonColor.toLowerCase()}
              onChange={(neonColor) => change({ appearance: { neonColor } })} />
          </div> : null}
          <Row id="neon-speed" label={t.neonSpeed} hint={t.neonSpeedHint}>
            <Slider label={t.neonSpeed} min={25} max={400} value={Math.round((config.appearance.neonSpeed ?? 1) * 100)}
              format={(v) => `${(v / 100).toFixed(2)}×`}
              onChange={(v) => change({ appearance: { neonSpeed: v / 100 } })} />
          </Row>
          <Row id="neon-width" label={t.neonWidth} hint={t.neonWidthHint}>
            <Slider label={t.neonWidth} unit="%" min={25} max={400} value={Math.round((config.appearance.neonWidth ?? 1) * 100)}
              onChange={(v) => change({ appearance: { neonWidth: v / 100 } })} />
          </Row>
          <Row id="neon-height" label={t.neonHeight} hint={t.neonHeightHint}>
            <Slider label={t.neonHeight} unit="%" min={25} max={400} value={Math.round((config.appearance.neonHeight ?? 1) * 100)}
              onChange={(v) => change({ appearance: { neonHeight: v / 100 } })} />
          </Row>
          <Row id="neon-expand" label={t.neonExpand} hint={t.neonExpandHint}>
            <Slider label={t.neonExpand} unit="%" min={0} max={300} value={Math.round((config.appearance.neonExpand ?? 1) * 100)}
              onChange={(v) => change({ appearance: { neonExpand: v / 100 } })} />
          </Row>
          <Row id="neon-intensity" label={t.neonIntensity} hint={t.neonIntensityHint}>
            <Slider label={t.neonIntensity} unit="%" min={20} max={200} value={Math.round((config.appearance.neonIntensity ?? 1) * 100)}
              onChange={(v) => change({ appearance: { neonIntensity: v / 100 } })} />
          </Row>
        </> : null}
      </Card>
      <Card id="animations" title={t.animations} hint={t.animationsHint}>
        <Row label={t.weatherAnimations}>
          <Toggle label={t.weatherAnimations} checked={config.appearance.weatherAnimations}
            onChange={(weatherAnimations) => change({ appearance: { weatherAnimations } })} />
        </Row>
        <Row label={t.animations}>
          <Slider label={t.animations} min={0} max={300} value={Math.round(config.appearance.animScale * 100)}
            format={(v) => (v === 0 ? "—" : `${(v / 100).toFixed(1)}×`)}
            onChange={(v) => change({ appearance: { animScale: v / 100 } })} />
        </Row>
        <Row label={t.startupAnimation} hint={t.startupAnimationHint}>
          <Toggle label={t.startupAnimation} checked={config.appearance.startupAnimation ?? true}
            onChange={(startupAnimation) => change({ appearance: { startupAnimation } })} />
        </Row>
        <Row label={t.shutdownAnimation} hint={t.shutdownAnimationHint}>
          <Toggle label={t.shutdownAnimation} checked={config.appearance.shutdownAnimation ?? true}
            onChange={(shutdownAnimation) => change({ appearance: { shutdownAnimation } })} />
        </Row>
      </Card>
    </>,
    desktop: <>
      <Card id="desktop" title={t.desktop}>
        <Row label={t.enabled} hint={t.desktopHint}>
          <Toggle label={t.desktop} checked={config.desktop?.enabled ?? true}
            onChange={(enabled) => change({ desktop: { enabled } })} />
        </Row>
        <SubRow open={config.desktop?.enabled ?? true} label={t.desktopIcons}>
          <Toggle label={t.desktopIcons} checked={config.desktop?.icons ?? true}
            onChange={(icons) => change({ desktop: { icons } })} />
        </SubRow>
        <SubRow open={config.desktop?.enabled ?? true} label={t.desktopSpread} hint={t.desktopSpreadHint}>
          <Toggle label={t.desktopSpread} checked={config.desktop?.spread ?? true}
            onChange={(spread) => change({ desktop: { spread } })} />
        </SubRow>
        <SubRow open={config.desktop?.enabled ?? true} label={t.iconSize} hint={t.iconSizeHint}>
          <Select<DesktopIconSize> label={t.iconSize}
            value={config.desktop?.iconSize ?? "medium"}
            options={DESKTOP_ICON_SIZES.map((value) => ({
              value,
              label: value === "small" ? t.iconSizeSmall
                : value === "large" ? t.iconSizeLarge
                  : value === "custom" ? t.iconSizeCustom : t.iconSizeMedium,
            }))}
            onChange={(iconSize) => change({ desktop: { iconSize } })} />
        </SubRow>
        <SubRow open={(config.desktop?.enabled ?? true) && config.desktop?.iconSize === "custom"}
          label={t.iconSizeCustom}>
          <Slider label={t.iconSizeCustom} min={16} max={64}
            value={config.desktop?.customIconSize ?? 46}
            onChange={(customIconSize) => change({ desktop: { customIconSize } })} />
        </SubRow>
        <SubRow open={config.desktop?.enabled ?? true} label={t.editDesktop}>
          <button type="button" className="tonal-button" onClick={() => void editDesktop()}>{t.editDesktop}</button>
        </SubRow>
        <SubRow open={config.desktop?.enabled ?? true} label={t.folderStyle}>
          <Segmented<"glass" | "theme" | "windows"> label={t.folderStyle}
            value={!(config.desktop?.themedFolders ?? true) ? "windows" : config.desktop?.glassFolders ?? true ? "glass" : "theme"}
            options={[
              { value: "glass", label: t.folderGlass },
              { value: "theme", label: t.folderTheme },
              { value: "windows", label: t.folderWindows },
            ]}
            onChange={(style) => change({ desktop: { themedFolders: style !== "windows", glassFolders: style === "glass" } })} />
        </SubRow>
        <SubRow open={config.desktop?.enabled ?? true} label={t.desktopWallpaper}>
          <Toggle label={t.desktopWallpaper} checked={config.desktop?.wallpaper ?? true}
            onChange={(wallpaper) => change({ desktop: { wallpaper } })} />
        </SubRow>
        {!gameSafe ? (
          <SubRow open={config.desktop?.enabled ?? true} label={t.desktopSampleScreen}>
            <Toggle label={t.desktopSampleScreen} checked={config.desktop?.sampleScreen ?? true}
              onChange={(sampleScreen) => change({ desktop: { sampleScreen } })} />
          </SubRow>
        ) : null}
        <SubRow open={config.desktop?.enabled ?? true} label={t.hoverEffect}>
          <Select label={t.hoverEffect} value={config.desktop?.hoverEffect ?? "lift"}
            options={HOVER_EFFECTS.map((value) => ({ value, label: hoverLabel(t, value) }))}
            onChange={(hoverEffect) => change({ desktop: { hoverEffect } })} />
        </SubRow>
      </Card>
      {(config.desktop?.enabled ?? true) && (
        <Card id="desktop-themes" title={t.desktopThemes}>
          <Row label={t.desktopThemes} hint={t.desktopThemesHint} stacked>
            <DesktopThemes remember={rememberDesktop} t={t} config={config} change={change} />
          </Row>
        </Card>
      )}
      <Card id="claude-quota" title={t.claudeQuota}>
        <Row label={t.claudeQuota} hint={t.claudeQuotaHint} stacked>
          <div className="code-copy">
            <input className="text-input" readOnly value={claudeStatusLine} aria-label={t.claudeQuota} spellCheck={false} />
            <button type="button" className="tonal-button" disabled={!claudeCommand}
              onClick={() => { navigator.clipboard.writeText(claudeStatusLine).catch((e) => setError(String(e))); }}>
              {t.copy}
            </button>
          </div>
        </Row>
        <Row label={t.claudeQuotaChain} stacked>
          <div className="code-copy">
            <input className="text-input" readOnly value={claudeCommand && `${claudeCommand} --tee | `} aria-label={t.claudeQuotaChain} spellCheck={false} />
          </div>
        </Row>
      </Card>
    </>,
    bar: <>
      <Card id="bar-position">
        <Row label={t.barPersistent} hint={t.barPersistentHint}>
          <Toggle label={t.barPersistent} checked={config.bar.persistent}
            onChange={(persistent) => change({ bar: { persistent } })} />
        </Row>
        <SubRow open={!config.bar.persistent} label={t.showOnHover}>
          <Toggle label={t.showOnHover} checked={config.bar.showOnHover}
            onChange={(showOnHover) => change({ bar: { showOnHover } })} />
        </SubRow>
        {(config.bar.style ?? "frame") === "gnome" ? (
          <Row label={t.barSide} hint={t.barSideGnomeHint}>
            <span className="card-note">{t.barSideTop} + {t.barSideBottom}</span>
          </Row>
        ) : (
          <Row label={t.barSide}>
            <Segmented label={t.barSide} value={config.bar.side}
              options={[
                { value: "left", label: t.barSideLeft },
                { value: "right", label: t.barSideRight },
                { value: "top", label: t.barSideTop },
                { value: "bottom", label: t.barSideBottom },
              ]}
              onChange={(side) => change({ bar: { side } })} />
          </Row>
        )}
        <div className="bar-styles">
          <VisualChoices label={t.barStyle} value={config.bar.style ?? "frame"} columns={3}
            options={[
              { value: "frame", label: t.barStyleFrame, preview: <BarStylePreview style="frame" /> },
              { value: "islands", label: t.barStyleIslands, preview: <BarStylePreview style="islands" centered={config.bar.centered} /> },
              { value: "glass", label: t.barStyleGlass, preview: <BarStylePreview style="glass" centered={config.bar.centered} /> },
              { value: "float", label: t.barStyleFloat, preview: <BarStylePreview style="float" centered={config.bar.centered} /> },
              { value: "dock", label: t.barStyleDock, preview: <BarStylePreview style="dock" centered={config.bar.centered} /> },
              { value: "gnome", label: t.barStyleGnome, preview: <BarStylePreview style="gnome" dockShape={config.bar.gnomeDockShape} dockCorners={config.bar.gnomeDockCorners} /> },
            ]}
            onChange={(style) => change({ bar: { style } })} />
          <p className="card-note">{t.barStyleHint}</p>
        </div>
        <SubRow open={(config.bar.style ?? "frame") === "gnome"} label={t.gnomeTopBarThickness}>
          <Slider label={t.gnomeTopBarThickness} min={24} max={64} value={config.bar.gnomeTopBarThickness ?? 32}
            onChange={(gnomeTopBarThickness) => change({ bar: { gnomeTopBarThickness } })} />
        </SubRow>
        <SubRow open={(config.bar.style ?? "frame") === "gnome"} label={t.gnomeDockShape}>
          <Segmented<GnomeDockShape> label={t.gnomeDockShape} value={config.bar.gnomeDockShape ?? "island"}
            options={[
              { value: "island", label: t.gnomeDockIsland },
              { value: "notch", label: t.gnomeDockNotch },
            ]}
            onChange={(gnomeDockShape) => change({ bar: { gnomeDockShape } })} />
        </SubRow>
        <SubRow open={(config.bar.style ?? "frame") === "gnome"} label={t.gnomeDockCorners}>
          <Segmented<GnomeDockCorners> label={t.gnomeDockCorners} value={config.bar.gnomeDockCorners ?? "rounded"}
            options={[
              { value: "rounded", label: t.gnomeDockRounded },
              { value: "pill", label: t.gnomeDockPill },
            ]}
            onChange={(gnomeDockCorners) => change({ bar: { gnomeDockCorners } })} />
        </SubRow>
        <SubRow open={(config.bar.style ?? "frame") === "gnome" && (config.bar.gnomeDockShape ?? "island") === "island"}
          label={t.gnomeDockMargin} hint={t.gnomeDockMarginHint}>
          <Slider label={t.gnomeDockMargin} min={0} max={48} value={config.bar.gnomeDockMargin ?? 8}
            onChange={(gnomeDockMargin) => change({ bar: { gnomeDockMargin } })} />
        </SubRow>
        <SubRow open={(config.bar.style ?? "frame") === "gnome"} label={t.gnomeDockAutoHide} hint={t.gnomeDockAutoHideHint}>
          <Toggle label={t.gnomeDockAutoHide} checked={config.bar.gnomeDockAutoHide ?? false}
            onChange={(gnomeDockAutoHide) => change({ bar: { gnomeDockAutoHide } })} />
        </SubRow>
        <SubRow open={(config.bar.style ?? "frame") === "gnome" && config.general.reserveSpace && !(config.bar.gnomeDockAutoHide ?? false)}
          label={t.gnomeDockReserve} hint={t.gnomeDockReserveHint}>
          <Toggle label={t.gnomeDockReserve} checked={config.bar.gnomeDockReserve ?? true}
            onChange={(gnomeDockReserve) => change({ bar: { gnomeDockReserve } })} />
        </SubRow>
        <SubRow open={(config.bar.style ?? "frame") === "gnome"}
          label={t.gnomeBarHighlight} hint={t.gnomeBarHighlightHint}>
          <Toggle label={t.gnomeBarHighlight} checked={config.bar.gnomeBarHighlight ?? true}
            onChange={(gnomeBarHighlight) => change({ bar: { gnomeBarHighlight } })} />
        </SubRow>
        <SubRow open={(config.bar.style ?? "frame") === "gnome" && config.bar.entries.some((e) => e.id === "desktops" && e.enabled)}
          label={t.gnomeDesktopsPlacement}>
          <Segmented<DesktopsPlacement> label={t.gnomeDesktopsPlacement} value={config.bar.gnomeDesktopsPlacement ?? "topBar"}
            options={[
              { value: "topBar", label: t.gnomeDesktopsTopBar },
              { value: "dock", label: t.gnomeDesktopsDock },
            ]}
            onChange={(gnomeDesktopsPlacement) => change({ bar: { gnomeDesktopsPlacement } })} />
        </SubRow>
        <Row label={t.barThickness}>
          <Slider label={t.barThickness} min={32} max={96} value={config.bar.thickness ?? 44}
            onChange={(thickness) => change({ bar: { thickness } })} />
        </Row>
        <Row label={t.drawerIconSize}>
          <Slider label={t.drawerIconSize} unit="%" min={75} max={150}
            value={Math.round((config.bar.drawerIconScale ?? 1) * 100)}
            onChange={(size) => change({ bar: { drawerIconScale: size / 100 } })} />
        </Row>
        <Row label={t.barSize}>
          <Slider label={t.barSize} unit="%" min={70} max={150}
            value={Math.round((config.bar.scale ?? 1) * 100)}
            onChange={(v) => change({ bar: { scale: v / 100 } })} />
        </Row>
        <Row label={t.barCentered}
          hint={(config.bar.style ?? "frame") === "frame" ? t.barCenteredHint : t.barCenteredAppsHint}>
          <Toggle label={t.barCentered} checked={config.bar.centered ?? false}
            onChange={(centered) => change({ bar: { centered } })} />
        </Row>
        <Row label={t.barIconSize} hint={t.barIconSizeHint}>
          <Segmented<DesktopIconSize> label={t.barIconSize} value={config.bar.iconSize ?? "medium"}
            options={[
              { value: "small", label: t.iconSizeSmall },
              { value: "medium", label: t.iconSizeMedium },
              { value: "large", label: t.iconSizeLarge },
              { value: "custom", label: t.iconSizeCustom },
            ]}
            onChange={(iconSize) => {
              // Adjusting by hand starts from the size there was.
              const from = config.bar.iconSize ?? "medium";
              change({ bar: iconSize === "custom" && from !== "custom"
                ? { iconSize, customIconSize: BAR_ICON_STEPS[from] } : { iconSize } });
            }} />
        </Row>
        <SubRow open={config.bar.iconSize === "custom"} label={t.iconSizeCustom}>
          <Slider label={t.barIconSize} min={20} max={100} value={config.bar.customIconSize ?? 50} format={String}
            onChange={(customIconSize) => change({ bar: { customIconSize } })} />
        </SubRow>
        <Row label={t.hoverDelay} hint={t.hoverDelayHint} stacked>
          <Segmented<Config["bar"]["hoverDelay"]> label={t.hoverDelay} value={config.bar.hoverDelay ?? "normal"}
            options={[
              { value: "none", label: t.hoverNone },
              { value: "quick", label: "0.1 s" },
              { value: "normal", label: "0.4 s" },
              { value: "custom", label: t.iconSizeCustom },
            ]}
            onChange={(hoverDelay) => change({ bar: { hoverDelay } })} />
        </Row>
        <SubRow open={config.bar.hoverDelay === "custom"} label={t.iconSizeCustom}>
          <Slider label={t.hoverDelay} min={1} max={200} value={Math.round((config.bar.customHoverDelayMs ?? 400) / 10)}
            format={(v) => (v / 100).toFixed(2) + " s"}
            onChange={(v) => change({ bar: { customHoverDelayMs: v * 10 } })} />
        </SubRow>
        <div className="bar-styles" id="bar-folders">
          <VisualChoices<AppFolderStyle> label={t.appFolderStyle} value={config.bar.folderStyle ?? "colour"} columns={4}
            options={[
              { value: "colour", label: t.appFolderColour, preview: <FolderStylePreview style="colour" /> },
              { value: "cards", label: t.appFolderCards, preview: <FolderStylePreview style="cards" /> },
              { value: "icons", label: t.appFolderIcons, preview: <FolderStylePreview style="icons" /> },
              { value: "classic", label: t.styleClassic, preview: <FolderStylePreview style="classic" /> },
            ]}
            onChange={(folderStyle) => change({ bar: { folderStyle } })} />
          <p className="card-note">{t.appFolderStyleHint}</p>
        </div>
        <Row label={t.barMonitors} hint={t.barMonitorsHint}>
          <Select<BarMonitorMode> label={t.barMonitors} value={config.bar.monitors?.mode ?? "all"}
            options={BAR_MONITOR_MODES.map((mode) => ({
              value: mode,
              label: mode === "primary" ? t.barMonitorsPrimary
                : mode === "selected" ? t.barMonitorsSelected : t.barMonitorsAll,
            }))}
            onChange={(mode) => change({ bar: { monitors: { mode } } })} />
        </Row>
        <SubRow open={config.bar.monitors?.mode === "selected"} label={t.barMonitorsChoose}
          hint={t.barMonitorsChooseHint} stacked>
          <BarMonitorList t={t} config={config} change={change} />
        </SubRow>
        {gameSafe ? (
          <Row label={t.fullscreenFallback} hint={t.fullscreenFallbackHint} stacked>
            <FullscreenFallbackList t={t} config={config} change={change} />
          </Row>
        ) : null}
        <Row label={t.replaceTaskbar} hint={t.replaceTaskbarHint}>
          <Toggle label={t.replaceTaskbar} checked={config.general.replaceTaskbar}
            onChange={(replaceTaskbar) => change({ general: { replaceTaskbar } })} />
        </Row>
        <SubRow open={config.general.replaceTaskbar} label={t.taskbarOff} hint={t.taskbarOffHint}>
          <Toggle label={t.taskbarOff} checked={config.general.taskbarOff ?? false}
            onChange={(taskbarOff) => change({ general: { taskbarOff } })} />
        </SubRow>
        <SubRow open={config.general.replaceTaskbar && config.launcher.enabled} label={t.hideStart} hint={t.hideStartHint}>
          <Toggle label={t.hideStart} checked={config.general.hideStart ?? true}
            onChange={(hideStart) => change({ general: { hideStart } })} />
        </SubRow>
        <Row label={t.reserveSpace} hint={t.reserveSpaceHint}>
          <Toggle label={t.reserveSpace} checked={config.general.reserveSpace}
            onChange={(reserveSpace) => change({ general: { reserveSpace } })} />
        </Row>
      </Card>
      <Card id="bar-elements" title={t.barEntries}>
        <Row label={t.activeWindowOverflow} hint={t.activeWindowOverflowHint}>
          <Segmented label={t.activeWindowOverflow} value={config.bar.activeWindowOverflow ?? "truncate"}
            options={[
              { value: "reserve", label: t.keepTitle },
              { value: "truncate", label: t.shortenTitle },
              { value: "hide", label: t.hideTitle },
            ]}
            onChange={(activeWindowOverflow) => change({ bar: { activeWindowOverflow } })} />
        </Row>
        <Row label={t.barDefaultTitle} hint={t.barDefaultTitleHint}>
          <TitleInput label={t.barDefaultTitle} value={config.bar.defaultTitle ?? DEFAULT_BAR_TITLE}
            onChange={(defaultTitle) => change({ bar: { defaultTitle } })} />
        </Row>
        {config.bar.entries.some((e) => e.id === "workspaces") && config.bar.entries.some((e) => e.id === "activeWindow") ? (
          <Row label={t.swapAppsName} hint={t.swapAppsNameHint}>
            <button type="button" className="tonal-button" onClick={() => {
              const entries = [...config.bar.entries];
              const apps = entries.findIndex((e) => e.id === "workspaces");
              const name = entries.findIndex((e) => e.id === "activeWindow");
              [entries[apps], entries[name]] = [entries[name], entries[apps]];
              change({ bar: { entries } });
            }}>{t.swapAppsNameButton}</button>
          </Row>
        ) : null}
        <ListEditor items={config.bar.entries} names={entryNames} upLabel={t.moveUp} downLabel={t.moveDown}
          onChange={(entries) => change({ bar: { entries } })} />
      </Card>
      <Card id="bar-icon-theme" title={t.barIconTheme}>
        <IconThemeControls t={t} pins={barPins} label={t.barIconTheme} theme={config.bar.iconTheme}
          onChange={(iconTheme) => change({ bar: { iconTheme } })} />
      </Card>
      <Card id="bar-pinned-apps" title={t.pinnedApps} hint={groupedPins ? t.pinWorkspaceHint : t.pinnedAppsHint}>
        {barPins === null || (groupedPins && !pinDesktops.length) ? (
          <div className="list-item"><span className="list-name">
            {barPinsError ? t.pinnedAppsError : t.pinnedAppsLoading}
          </span></div>
        ) : barPins.length === 0 ? (
          <div className="list-item"><span className="list-name">{t.pinnedAppsEmpty}</span></div>
        ) : (
          <BarPins pins={barPins} desktops={pinDesktops} grouped={!!groupedPins}
            homes={config.bar.pinDesktops ?? {}} t={t} change={change} />
        )}
      </Card>
      <Card id="bar-status" title={t.statusIcons}>
        <Row label={t.hoverPanels} hint={t.hoverPanelsHint}>
          <Toggle label={t.hoverPanels} checked={config.bar.hoverPanels}
            onChange={(hoverPanels) => change({ bar: { hoverPanels } })} />
        </Row>
        <Row label={t.keyboardLanguage} hint={t.keyboardLanguageHint}>
          <Toggle label={t.keyboardLanguage}
            checked={config.bar.statusIcons.some((e) => e.id === "kbLayout" && e.enabled)}
            onChange={(enabled) => change({ bar: {
              statusIcons: config.bar.statusIcons.map((e) => e.id === "kbLayout" ? { ...e, enabled } : e),
            } })} />
        </Row>
        <ListEditor items={config.bar.statusIcons} names={statusNames} upLabel={t.moveUp} downLabel={t.moveDown}
          onChange={(statusIcons) => change({ bar: { statusIcons } })} />
      </Card>
      <Card id="bar-workspaces" title={t.workspaces}>
        <Row label={t.showAddFolder} hint={t.showAddFolderHint}>
          <Toggle label={t.showAddFolder} checked={config.bar.showAddFolder ?? true}
            onChange={(showAddFolder) => change({ bar: { showAddFolder } })} />
        </Row>
        <Row label={t.barDesktops} hint={t.barDesktopsHint}>
          <Toggle
            label={t.barDesktops}
            checked={config.bar.entries.some((e) => e.id === "desktops" && e.enabled)}
            onChange={(enabled) => {
              const has = config.bar.entries.some((e) => e.id === "desktops");
              const entries = has
                ? config.bar.entries.map((e) => (e.id === "desktops" ? { ...e, enabled } : e))
                : [...config.bar.entries, { id: "desktops", enabled }];
              change({ bar: { entries } });
            }}
          />
        </Row>
        <SubRow open={config.bar.entries.some((e) => e.id === "desktops" && e.enabled)
          || (config.bar.workspaces.showWindows && config.bar.workspaces.appDisplay === "pills"
            && config.bar.entries.some((e) => e.id === "workspaces" && e.enabled))} label={t.showAddDesktop}>
          <Toggle label={t.showAddDesktop} checked={config.bar.showAddDesktop ?? true}
            onChange={(showAddDesktop) => change({ bar: { showAddDesktop } })} />
        </SubRow>
        <SubRow open={["left", "right"].includes(config.bar.side) && config.bar.entries.some((e) => e.id === "desktops" && e.enabled)} label={t.horizontalDesktopPill}>
          <Toggle label={t.horizontalDesktopPill} checked={config.bar.horizontalDesktopPill ?? false}
            onChange={(horizontalDesktopPill) => change({ bar: { horizontalDesktopPill } })} />
        </SubRow>
        <Row label={t.workspaceSwitchAnimation} hint={t.workspaceSwitchAnimationHint}>
          <Toggle label={t.workspaceSwitchAnimation}
            checked={config.bar.workspaces.switchAnimation}
            onChange={(switchAnimation) => change({ bar: { workspaces: { switchAnimation } } })} />
        </Row>
        <Row label={t.windowsSwitchAnimation} hint={t.windowsSwitchAnimationHint}>
          <Toggle label={t.windowsSwitchAnimation}
            checked={config.bar.workspaces.windowsSwitchAnimation ?? true}
            onChange={(windowsSwitchAnimation) => change({ bar: { workspaces: { windowsSwitchAnimation } } })} />
        </Row>
        <Row label={t.workspacesShowWindows}>
          <Toggle label={t.workspacesShowWindows} checked={config.bar.workspaces.showWindows}
            onChange={(showWindows) => change({ bar: { workspaces: { showWindows } } })} />
        </Row>
        <SubRow open={config.bar.workspaces.showWindows} label={t.dimInactiveApps} hint={t.dimInactiveAppsHint}>
          <Toggle label={t.dimInactiveApps} checked={config.bar.workspaces.dimInactiveApps}
            onChange={(dimInactiveApps) => change({ bar: { workspaces: { dimInactiveApps } } })} />
        </SubRow>
        <SubRow open={config.bar.workspaces.showWindows} label={t.themeActiveIndicator}>
          <Toggle label={t.themeActiveIndicator} checked={config.bar.workspaces.themeActiveIndicator ?? true}
            onChange={(themeActiveIndicator) => change({ bar: { workspaces: { themeActiveIndicator } } })} />
        </SubRow>
        <SubRow open={config.bar.workspaces.showWindows} label={t.openAppIndicator} hint={t.openAppIndicatorHint}>
          <Toggle label={t.openAppIndicator} checked={config.bar.workspaces.showOpenIndicators}
            onChange={(showOpenIndicators) => change({ bar: { workspaces: { showOpenIndicators } } })} />
        </SubRow>
        <SubRow open={config.bar.workspaces.showWindows && config.bar.workspaces.showOpenIndicators}
          label={t.openIndicatorStyle} hint={t.openIndicatorStyleHint}>
          <Segmented
            label={t.openIndicatorStyle}
            value={config.bar.workspaces.openIndicatorStyle ?? "edge"}
            options={[
              { value: "corner", label: t.openIndicatorCorner },
              { value: "edge", label: t.openIndicatorEdge },
            ]}
            onChange={(openIndicatorStyle) => change({ bar: { workspaces: { openIndicatorStyle } } })}
          />
        </SubRow>
        <SubRow open={config.bar.workspaces.showWindows && config.bar.workspaces.showOpenIndicators}
          label={t.themeOpenIndicators}>
          <Toggle label={t.themeOpenIndicators} checked={config.bar.workspaces.themeOpenIndicators ?? true}
            onChange={(themeOpenIndicators) => change({ bar: { workspaces: { themeOpenIndicators } } })} />
        </SubRow>
        <SubRow open={config.bar.workspaces.showWindows && config.bar.workspaces.showOpenIndicators}
          label={t.openIndicatorScope} hint={t.openIndicatorScopeHint}>
          <Segmented
            label={t.openIndicatorScope}
            value={config.bar.workspaces.openIndicatorScope}
            options={[
              { value: "current", label: t.openIndicatorCurrent },
              { value: "all", label: t.openIndicatorAll },
            ]}
            onChange={(openIndicatorScope) => change({ bar: { workspaces: { openIndicatorScope } } })}
          />
        </SubRow>
        <SubRow open={config.bar.workspaces.showWindows} label={t.workspacesApps}>
          <Stepper label={t.workspacesApps} min={1} max={20} value={config.bar.workspaces.maxWindowIcons}
            onChange={(maxWindowIcons) => change({ bar: { workspaces: { maxWindowIcons } } })} />
        </SubRow>
        <SubRow open={config.bar.workspaces.showWindows} label={t.workspaceAppDisplay} stacked
          hint={config.bar.workspaces.appDisplay === "pills" ? t.workspacePillsHint : t.workspaceAppDisplayHint}>
          <Segmented
            label={t.workspaceAppDisplay}
            value={config.bar.workspaces.appDisplay}
            options={[
              { value: "grouped", label: t.workspaceGrouped },
              { value: "current", label: t.workspaceCurrent },
              { value: "all", label: t.workspaceAll },
              { value: "pills", label: t.workspacePills },
            ]}
            onChange={(appDisplay) => change({ bar: { workspaces: { appDisplay } } })}
          />
        </SubRow>
        <SubRow open={config.bar.workspaces.showWindows && config.bar.workspaces.appDisplay === "pills"} label={t.separateWorkspacePins}>
          <Toggle label={t.separateWorkspacePins} checked={config.bar.workspaces.separateWorkspacePins ?? false}
            onChange={(separateWorkspacePins) => change({ bar: { workspaces: { separateWorkspacePins } } })} />
        </SubRow>
        <SubRow open={config.bar.workspaces.showWindows} label={t.roundAppIcons}>
          <Toggle label={t.roundAppIcons} checked={config.bar.workspaces.roundAppIcons ?? false}
            onChange={(roundAppIcons) => change({ bar: { workspaces: { roundAppIcons } } })} />
        </SubRow>
        <SubRow open={config.bar.workspaces.showWindows} label={t.workspaceButtons}>
          <Toggle label={t.workspaceButtons} checked={config.bar.workspaces.showWorkspaceButtons}
            onChange={(showWorkspaceButtons) => change({ bar: { workspaces: { showWorkspaceButtons } } })} />
        </SubRow>
        <SubRow open={config.bar.workspaces.showWindows} label={t.workspacesPerMonitor}>
          <Toggle label={t.workspacesPerMonitor} checked={config.bar.workspaces.perMonitor}
            onChange={(perMonitor) => change({ bar: { workspaces: { perMonitor } } })} />
        </SubRow>
      </Card>
      <Card id="bar-clock" title={t.clock}>
        <Row label={t.clockIcon}>
          <Toggle label={t.clockIcon} checked={config.bar.clock.showIcon}
            onChange={(showIcon) => change({ bar: { clock: { showIcon } } })} />
        </Row>
        <Row label={t.clockDate}>
          <Toggle label={t.clockDate} checked={config.bar.clock.showDate}
            onChange={(showDate) => change({ bar: { clock: { showDate } } })} />
        </Row>
        <Row label={t.clockSeconds}>
          <Toggle label={t.clockSeconds} checked={config.bar.clock.showSeconds}
            onChange={(showSeconds) => change({ bar: { clock: { showSeconds } } })} />
        </Row>
        <Row label={t.clock12}>
          <Toggle label={t.clock12} checked={config.services.useTwelveHourClock}
            onChange={(useTwelveHourClock) => change({ services: { useTwelveHourClock } })} />
        </Row>
      </Card>
      <Card id="bar-logo" title={t.barLogo}>
        <div className="logo-picker">
          {config.bar.logo && customLogo ? (
            <div className="logo-preview custom-logo-preview"><img src={customLogo} alt=""
              style={{ width: Math.round((config.bar.logoSize ?? 0.82) * 100) + "%", borderRadius: `${logoRounding / 2}%`, objectFit: logoFit }} /></div>
          ) : <img className="logo-preview brand-logo" src={norbannerLogo} alt="" />}
          <div className="logo-text">
            <span className="row-label">{config.bar.logo ? t.logoCustom : t.logoDefault}</span>
            <span className={config.bar.logo ? "row-hint logo-path" : "row-hint"} title={config.bar.logo || undefined}>
              {config.bar.logo ? config.bar.logo.split(/[\\/]/).pop() : t.barLogoHint}
            </span>
          </div>
          <div className="logo-actions">
            {config.bar.logo ? (
              <button type="button" className="text-link" onClick={() => change({ bar: { logo: "" } })}>{t.logoReset}</button>
            ) : null}
            <button type="button" className="tonal-button"
              onClick={() => { pickLogo(t.logoImages).then((path) => { if (path) change({ bar: { logo: path } }); }).catch(() => {}); }}>
              {t.logoChoose}
            </button>
          </div>
        </div>
        {config.bar.logo ? (
          <>
            <Row label={t.logoSize}>
              <Slider label={t.logoSize} unit="%" min={40} max={100}
                value={Math.round((config.bar.logoSize ?? 0.82) * 100)}
                onChange={(size) => change({ bar: { logoSize: size / 100 } })} />
            </Row>
            <Row label={t.logoFit} hint={t.logoFitHint}>
              <Segmented<LogoFit> label={t.logoFit} value={logoFit}
                options={[{ value: "cover", label: t.logoFitCover }, { value: "contain", label: t.logoFitContain }]}
                onChange={(next) => change({ bar: { logoFit: next } })} />
            </Row>
            <Row label={t.logoShape}>
              <Segmented label={t.logoShape} value={String(logoRounding)}
                options={[
                  { value: "0", label: t.logoShapeSquare },
                  { value: "30", label: t.logoShapeRounded },
                  { value: "100", label: t.logoShapeCircle },
                ]}
                onChange={(next) => change({ bar: { logoRounding: Number(next) / 200 } })} />
            </Row>
            <Row label={t.logoRounding}>
              <Slider label={t.logoRounding} min={0} max={100} unit="%" value={logoRounding}
                onChange={(next) => change({ bar: { logoRounding: next / 200 } })} />
            </Row>
          </>
        ) : null}
      </Card>
      <Card id="bar-scroll" title={t.scroll}>
        <Row label={t.scrollWorkspaces}>
          <Toggle label={t.scrollWorkspaces} checked={config.bar.scrollActions.workspaces}
            onChange={(workspaces) => change({ bar: { scrollActions: { workspaces } } })} />
        </Row>
        <Row label={t.scrollVolume}>
          <Toggle label={t.scrollVolume} checked={config.bar.scrollActions.volume}
            onChange={(volume) => change({ bar: { scrollActions: { volume } } })} />
        </Row>
        <Row label={t.scrollBrightness}>
          <Toggle label={t.scrollBrightness} checked={config.bar.scrollActions.brightness}
            onChange={(brightness) => change({ bar: { scrollActions: { brightness } } })} />
        </Row>
      </Card>
    </>,
    panels: <>
      <Card id="session" title={t.session}>
        <Row label={t.enabled} hint={t.sessionHint}>
          <Toggle label={t.session} checked={config.session.enabled}
            onChange={(enabled) => change({ session: { enabled } })} />
        </Row>
        <Row label={t.confirmPower} hint={t.confirmPowerHint}>
          <Toggle label={t.confirmPower} checked={config.session.confirmPower ?? true}
            onChange={(confirmPower) => change({ session: { confirmPower } })} />
        </Row>
      </Card>
      <Card id="notifications" title={t.notificationCenter}>
        <Row label={t.notificationCenter} hint={t.notificationCenterHint}>
          <Toggle label={t.notificationCenter} checked={config.notifications?.enabled ?? false}
            onChange={(enabled) => change({ notifications: { enabled } })} />
        </Row>
        <SubRow open={config.notifications?.enabled ?? false} label={t.notificationPosition} stacked>
          <Segmented<ScreenCorner> label={t.notificationPosition}
            value={config.notifications?.position ?? "bottomRight"}
            options={[
              { value: "topLeft", label: t.cornerTopLeft },
              { value: "topRight", label: t.cornerTopRight },
              { value: "bottomLeft", label: t.cornerBottomLeft },
              { value: "bottomRight", label: t.cornerBottomRight },
            ]}
            onChange={(position) => change({ notifications: { position } })} />
        </SubRow>
        <Row label={t.workspaceNoticePosition} stacked>
          <Segmented<ScreenCorner> label={t.workspaceNoticePosition}
            value={config.notifications?.workspacePosition ?? "bottomRight"}
            options={[
              { value: "topLeft", label: t.cornerTopLeft },
              { value: "topRight", label: t.cornerTopRight },
              { value: "bottomLeft", label: t.cornerBottomLeft },
              { value: "bottomRight", label: t.cornerBottomRight },
            ]}
            onChange={(workspacePosition) => change({ notifications: { workspacePosition } })} />
        </Row>
      </Card>
      <Card id="dashboard" title={t.dashboard}>
        <Row label={t.enabled} hint={t.dashboardHint}>
          <Toggle label={t.dashboard} checked={config.dashboard.enabled}
            onChange={(enabled) => change({ dashboard: { enabled } })} />
        </Row>
        <SubRow open={config.dashboard.enabled} label={t.showOnHover}>
          <Toggle label={t.showOnHover} checked={config.dashboard.showOnHover}
            onChange={(showOnHover) => change({ dashboard: { showOnHover } })} />
        </SubRow>
        <SubRow open={config.dashboard.enabled} label={t.fullWidthTabs}>
          <Toggle label={t.fullWidthTabs} checked={config.dashboard.fullWidthTabs ?? false}
            onChange={(fullWidthTabs) => change({ dashboard: { fullWidthTabs } })} />
        </SubRow>
        <SubRow open={config.dashboard.enabled} label={t.dashboardSize}>
          <Slider label={t.dashboardSize} unit="%" min={70} max={150}
            value={Math.round((config.dashboard.scale ?? 1) * 100)}
            onChange={(v) => change({ dashboard: { scale: v / 100 } })} />
        </SubRow>
        <Row label={t.side}>
          <Segmented label={t.side} value={config.dashboard.side}
            options={[
              { value: "top", label: t.barSideTop },
              { value: "bottom", label: t.barSideBottom },
              { value: "left", label: t.barSideLeft },
              { value: "right", label: t.barSideRight },
            ]}
            onChange={(side) => change({ dashboard: { side } })} />
        </Row>
      </Card>
      <Card id="weather" title={t.weatherCard}>
        <WeatherPlace t={t} value={config.services.weatherLocation} language={resolveLanguage(config.general.language, navigator.language)}
          onChange={(weatherLocation) => change({ services: { weatherLocation } })} />
      </Card>
      <Card id="music" title={t.musicTitle}>
        <Row label={t.lyricsIsland} hint={t.lyricsIslandHint}>
          <Toggle label={t.lyricsIsland} checked={config.dashboard.lyrics ?? false}
            onChange={(lyrics) => change({ dashboard: { lyrics } })} />
        </Row>
        <SubRow open={config.dashboard.lyrics ?? false} label={t.lyricsDesktopOnly}>
          <Toggle label={t.lyricsDesktopOnly} checked={config.dashboard.lyricsDesktopOnly ?? false}
            onChange={(lyricsDesktopOnly) => change({ dashboard: { lyricsDesktopOnly } })} />
        </SubRow>
        <SubRow open={config.dashboard.lyrics ?? false} label={t.lyricsHidePaused}>
          <Toggle label={t.lyricsHidePaused} checked={config.dashboard.lyricsHidePaused ?? false}
            onChange={(lyricsHidePaused) => change({ dashboard: { lyricsHidePaused } })} />
        </SubRow>
        <SubRow open={!!config.dashboard.lyrics && !!config.dashboard.lyricsHidePaused} label={t.lyricsPauseSeconds}>
          <Slider label={t.lyricsPauseSeconds} unit="s" min={1} max={60} value={config.dashboard.lyricsPauseSeconds ?? 5}
            onChange={(lyricsPauseSeconds) => change({ dashboard: { lyricsPauseSeconds } })} />
        </SubRow>
        <SubRow open={config.dashboard.lyrics ?? false} label={t.lyricsAnimation}>
          <Select label={t.lyricsAnimation} value={config.dashboard.lyricsAnimation ?? "sweep"}
            options={LYRICS_ANIMATIONS.map((value) => ({ value, label: lyricsAnimationLabel(t, value) }))}
            onChange={(lyricsAnimation) => change({ dashboard: { lyricsAnimation } })} />
        </SubRow>
        <Row label={t.lyricsSource} hint={t.lyricsSourceHint}>
          <Select label={t.lyricsSource} value={config.dashboard.lyricsSource ?? "auto"}
            options={LYRICS_SOURCES.map((value) => ({ value, label: lyricsSourceLabel(t, value) }))}
            onChange={(lyricsSource) => change({ dashboard: { lyricsSource } })} />
        </Row>
        <Row label={t.mediaStyle}>
          <Select label={t.mediaStyle} value={config.dashboard.mediaStyle ?? "front"}
            options={[
              { value: "front", label: t.mediaFront },
              { value: "classic", label: t.mediaClassic },
            ]}
            onChange={(mediaStyle) => change({ dashboard: { mediaStyle: mediaStyle as "front" | "classic" } })} />
        </Row>
      </Card>
      <Card id="launcher" title={t.launcher}>
        <Row label={t.enabled} hint={t.launcherHint}>
          <Toggle label={t.launcher} checked={config.launcher.enabled}
            onChange={(enabled) => change({ launcher: { enabled } })} />
        </Row>
        <Row label={t.launcherDesign} hint={t.launcherDesignHint}>
          <Segmented
            label={t.launcherDesign}
            value={config.launcher.design}
            options={[
              { value: "windows", label: t.launcherDesignWindows },
              { value: "typebar", label: t.launcherDesignTypebar },
              { value: "spotlight", label: "Spotlight" },
            ]}
            onChange={(design) => change({ launcher: { design } })}
          />
        </Row>
        {config.launcher.design === "windows" ? (
          <div className="bar-styles">
            <VisualChoices<LauncherStyle> label={t.launcherStyle} value={config.launcher.style ?? "classic"} columns={4}
              options={[
                { value: "classic", label: t.styleClassic, preview: <LauncherStylePreview style="classic" /> },
                { value: "sidebar", label: t.launcherSidebar, preview: <LauncherStylePreview style="sidebar" /> },
                { value: "grid", label: t.launcherGrid, preview: <LauncherStylePreview style="grid" /> },
                { value: "compact", label: t.launcherCompact, preview: <LauncherStylePreview style="compact" /> },
              ]}
              onChange={(style) => change({ launcher: { style } })} />
          </div>
        ) : null}
        <Row label={t.launcherSize}>
          <Segmented label={t.launcherSize} value={config.launcher.menuSize ?? "standard"}
            options={[
              { value: "small", label: t.iconSizeSmall },
              { value: "standard", label: t.sizeStandard },
            ]}
            onChange={(menuSize) => change({ launcher: { menuSize } })} />
        </Row>
        <SubRow open={config.launcher.design !== "windows"} label={t.launcherItemSize}>
          <Segmented label={t.launcherItemSize} value={config.launcher.itemSize ?? "standard"}
            options={[
              { value: "small", label: t.iconSizeSmall },
              { value: "standard", label: t.sizeStandard },
              { value: "large", label: t.iconSizeLarge },
              { value: "custom", label: t.iconSizeCustom },
            ]}
            onChange={(itemSize) => change({ launcher: { itemSize } })} />
        </SubRow>
        <SubRow open={config.launcher.design !== "windows" && config.launcher.itemSize === "custom"} label={t.customItemScale}>
          <Slider label={t.customItemScale} min={60} max={180} unit="%" value={config.launcher.customItemScale ?? 100}
            onChange={(customItemScale) => change({ launcher: { customItemScale } })} />
        </SubRow>
        <SubRow open={config.launcher.design !== "windows"} label={t.launcherColumns}>
          <Stepper label={t.launcherColumns} min={1} max={3} value={config.launcher.columns ?? 1}
            onChange={(columns) => change({ launcher: { columns } })} />
        </SubRow>
        <SubRow open={config.launcher.design !== "windows" && (config.launcher.columns ?? 1) > 1} label={t.columnsPinnedOnly}>
          <Toggle label={t.columnsPinnedOnly} checked={config.launcher.columnsPinnedOnly ?? false}
            onChange={(columnsPinnedOnly) => change({ launcher: { columnsPinnedOnly } })} />
        </SubRow>
        <SubRow open={config.launcher.design === "spotlight"} label={t.dashboardWidth}>
          <Stepper label={t.dashboardWidth} min={1} max={3} value={config.launcher.dashboardWidth ?? 1}
            onChange={(dashboardWidth) => change({ launcher: { dashboardWidth } })} />
        </SubRow>
        {!gameSafe ? (
          <Row label={t.showEmoji}>
            <Toggle label={t.showEmoji} checked={config.launcher.showEmoji ?? true}
              onChange={(showEmoji) => change({ launcher: { showEmoji } })} />
          </Row>
        ) : null}
        <Row label={t.showReturnToWindows}>
          <Toggle label={t.showReturnToWindows} checked={config.launcher.showReturnToWindows ?? true}
            onChange={(showReturnToWindows) => change({ launcher: { showReturnToWindows } })} />
        </Row>
        <Row label={t.showCommands}>
          <Toggle label={t.showCommands} checked={config.launcher.showCommands ?? true}
            onChange={(showCommands) => change({ launcher: { showCommands } })} />
        </Row>
        <Row label={t.showProfile}>
          <Toggle label={t.showProfile} checked={config.launcher.showProfile ?? true}
            onChange={(showProfile) => change({ launcher: { showProfile } })} />
        </Row>
        <SubRow open={config.launcher.design === "spotlight"} label={t.showAppCategory}>
          <Toggle label={t.showAppCategory} checked={config.launcher.showAppCategory ?? true}
            onChange={(showAppCategory) => change({ launcher: { showAppCategory } })} />
        </SubRow>
        <SubRow open={config.launcher.design === "spotlight"} label={t.showGreeting}>
          <Toggle label={t.showGreeting} checked={config.launcher.showGreeting ?? true}
            onChange={(showGreeting) => change({ launcher: { showGreeting } })} />
        </SubRow>
        <SubRow open={config.launcher.design === "spotlight" && (config.launcher.showGreeting ?? true)} label={t.greeting}>
          <input className="text-input" aria-label={t.greeting} placeholder={t.autoGreeting}
            maxLength={64} value={config.launcher.greeting ?? ""}
            onChange={(event) => change({ launcher: { greeting: event.target.value } })} />
        </SubRow>
        <Row label={t.side}>
          <Segmented label={t.side} value={config.launcher.side}
            options={[
              { value: "bottom", label: t.barSideBottom },
              { value: "top", label: t.barSideTop },
              { value: "left", label: t.barSideLeft },
              { value: "right", label: t.barSideRight },
            ]}
            onChange={(side) => change({ launcher: { side } })} />
        </Row>
        <SubRow
          open={((config.bar.style ?? "frame") === "gnome" && (config.launcher.side === "bottom" || config.launcher.side === "top"))
            || ((config.bar.style ?? "frame") !== "frame" && config.launcher.side === config.bar.side)}
          label={t.launcherBarGap}
          hint={t.launcherBarGapHint}
        >
          <Slider label={t.launcherBarGap} min={0} max={48} value={config.launcher.barGap ?? 8}
            onChange={(barGap) => change({ launcher: { barGap } })} />
        </SubRow>
        <SubRow open={config.launcher.design === "typebar"} label={t.maxShown}>
          <Stepper label={t.maxShown} min={3} max={12} value={config.launcher.maxShown}
            onChange={(maxShown) => change({ launcher: { maxShown } })} />
        </SubRow>
        <Row label={t.calculator}>
          <Toggle label={t.calculator} checked={config.launcher.enableCalculator}
            onChange={(enableCalculator) => change({ launcher: { enableCalculator } })} />
        </Row>
        <Row label={t.launcherCategories} hint={t.launcherCategoriesHint}>
          <Toggle label={t.launcherCategories} checked={config.launcher.showCategories}
            onChange={(showCategories) => change({ launcher: { showCategories } })} />
        </Row>
        <Row label={t.highlightDashboard}>
          <Toggle label={t.highlightDashboard} checked={config.launcher.highlightDashboard ?? true}
            onChange={(highlightDashboard) => change({ launcher: { highlightDashboard } })} />
        </Row>
        <Row label={t.highlightProfile}>
          <Toggle label={t.highlightProfile} checked={config.launcher.highlightProfile ?? false}
            onChange={(highlightProfile) => change({ launcher: { highlightProfile } })} />
        </Row>
        <Row label={t.highlightCommands}>
          <Toggle label={t.highlightCommands} checked={config.launcher.highlightCommands ?? true}
            onChange={(highlightCommands) => change({ launcher: { highlightCommands } })} />
        </Row>
      </Card>
      <Card id="launcher-icon-theme" title={t.launcherIconTheme}>
        <IconThemeControls t={t} pins={launcherPins} label={t.launcherIconTheme} theme={config.launcher.iconTheme}
          onChange={(iconTheme) => change({ launcher: { iconTheme } })} />
      </Card>
      <Card id="launcher-pinned-apps" title={t.launcherPins} hint={t.launcherPinsHint}>
        {launcherPins === null ? (
          <div className="list-item"><span className="list-name">
            {launcherPinsError ? t.launcherPinsError : t.launcherPinsLoading}
          </span></div>
        ) : launcherPins.length === 0 ? (
          <div className="list-item"><span className="list-name">{t.launcherPinsEmpty}</span></div>
        ) : (
          <OrderedList
            items={launcherPins.map((pin) => pin.id)}
            names={Object.fromEntries(launcherPins.map((pin) => [pin.id, pin.name]))}
            upLabel={t.moveUp}
            downLabel={t.moveDown}
            onChange={(ids) => {
              change({ launcher: { pins: ids } });
            }}
          />
        )}
      </Card>
    </>,
    sound: <>
      <Card id="osd" title={t.osd}>
        <Row label={t.enabled} hint={t.osdHint}>
          <Toggle label={t.osd} checked={config.osd.enabled}
            onChange={(enabled) => change({ osd: { enabled } })} />
        </Row>
        <Row label={t.hideDelay}>
          <Stepper label={t.hideDelay} min={500} max={8000} step={500} value={config.osd.hideDelay}
            format={(v) => `${(v / 1000).toFixed(1)} s`} onChange={(hideDelay) => change({ osd: { hideDelay } })} />
        </Row>
        <Row label={t.brightness}>
          <Toggle label={t.brightness} checked={config.osd.enableBrightness}
            onChange={(enableBrightness) => change({ osd: { enableBrightness } })} />
        </Row>
        <Row label={t.mixer} hint={t.mixerHint}>
          <Toggle label={t.mixer} checked={config.osd.enableMixer ?? true}
            onChange={(enableMixer) => change({ osd: { enableMixer } })} />
        </Row>
        <Row label={t.osdPosition} hint={t.osdPositionHint}>
          <Segmented<"top" | "center" | "bottom"> label={t.osdPosition} value={config.osd.position ?? "center"}
            options={[
              { value: "top", label: t.osdTop },
              { value: "center", label: t.osdCenter },
              { value: "bottom", label: t.osdBottom },
            ]}
            onChange={(position) => change({ osd: { position } })} />
        </Row>
        {gameSafe ? (
          <Row label={t.osdOverlayFullscreen} hint={t.osdOverlayFullscreenHint}>
            <Toggle label={t.osdOverlayFullscreen} checked={config.osd.overlayFullscreen ?? true}
              onChange={(overlayFullscreen) => change({ osd: { overlayFullscreen } })} />
          </Row>
        ) : null}
      </Card>
      <Card id="audio" title={t.audio}>
        <Row label={t.maxVolume}>
          <Slider label={t.maxVolume} unit="%" min={10} max={100} value={Math.round(config.services.maxVolume * 100)}
            onChange={(v) => change({ services: { maxVolume: v / 100 } })} />
        </Row>
        <Row label={t.audioStep}>
          <Stepper label={t.audioStep} min={1} max={20} value={Math.round(config.services.audioIncrement * 100)}
            format={(v) => `${v} %`} onChange={(v) => change({ services: { audioIncrement: v / 100 } })} />
        </Row>
        <Row label={t.brightnessStep}>
          <Stepper label={t.brightnessStep} min={1} max={25} value={Math.round(config.services.brightnessIncrement * 100)}
            format={(v) => `${v} %`} onChange={(v) => change({ services: { brightnessIncrement: v / 100 } })} />
        </Row>
      </Card>
    </>,
    shortcuts: <>
      <Card id="shortcut-main" title={t.navShortcuts}>
        <Row label={t.launcher}>
          <Select label={t.launcher} value={launcherHotkey}
            options={mainShortcutOptions(launcherHotkey, true, [dashboardHotkey, workspacesHotkey])}
            onChange={(hotkey) => change({ launcher: { hotkey } })} />
        </Row>
        <Row label={commandNames.dashboard}>
          <Select label={commandNames.dashboard} value={dashboardHotkey}
            options={mainShortcutOptions(dashboardHotkey, false, [launcherHotkey, workspacesHotkey])}
            onChange={(hotkey) => change({ launcher: { shortcuts: { dashboard: hotkey === "none" ? "" : hotkey } } })} />
        </Row>
        <Row label={commandNames.workspaces}>
          <Select label={commandNames.workspaces} value={workspacesHotkey}
            options={mainShortcutOptions(workspacesHotkey, false, [launcherHotkey, dashboardHotkey])}
            onChange={(hotkey) => change({ launcher: { shortcuts: { workspaces: hotkey === "none" ? "" : hotkey } } })} />
        </Row>
        <Row label={t.session}>
          <Select label={t.session} value={config.session.hotkey}
            options={withCurrent(["ctrl+alt+end", "ctrl+alt+home", "none"], config.session.hotkey).map((value) => ({ value, label: hotkeyLabel(value) }))}
            onChange={(hotkey) => change({ session: { hotkey } })} />
        </Row>
        {gameSafe ? (
          <Row label={t.workspaceNumbersModifier} hint={t.workspaceNumbersModifierHint}>
            <Select label={t.workspaceNumbersModifier}
              value={config.launcher.workspaceNumbersModifier ?? "ctrl+win"}
              options={[
                { value: "ctrl+win", label: "Ctrl + Win" },
                { value: "ctrl+alt", label: "Ctrl + Alt" },
                { value: "alt", label: "Alt" },
                { value: "none", label: t.hotkeyNone },
              ]}
              onChange={(workspaceNumbersModifier) => change({
                launcher: { workspaceNumbersModifier: workspaceNumbersModifier as "ctrl+win" | "ctrl+alt" | "alt" | "none" },
              })} />
          </Row>
        ) : (
          <Row label={t.winNumbers} hint={config.launcher.winNumbers === "desktops" ? t.winNumbersDesktopsHint : t.winNumbersAppsHint}>
            <Segmented<"apps" | "desktops"> label={t.winNumbers} value={config.launcher.winNumbers ?? "apps"}
              options={[{ value: "apps", label: t.winNumbersApps }, { value: "desktops", label: t.winNumbersDesktops }]}
              onChange={(winNumbers) => change({ launcher: { winNumbers } })} />
          </Row>
        )}
      </Card>
      <Card id="shortcut-super" title={t.superKey} hint={t.superKeyHint}>
        <Row label={t.superKeyEnable} hint={t.superKeyEnableHint}>
          <Toggle label={t.superKeyEnable} checked={!!config.launcher.superKeyEnabled}
            onChange={(superKeyEnabled) => change({ launcher: { superKeyEnabled } })} />
        </Row>
        {config.launcher.superKeyEnabled ? <>
          <Row label={t.superKeyChord} hint={t.superKeyChordHint}>
            <Select label={t.superKeyChord} value={config.launcher.superKey ?? "alt+space"}
              options={withCurrent(SUPER_CHORDS, config.launcher.superKey ?? "alt+space").map((value) => ({
                value, label: showShortcut(value),
              }))}
              onChange={(superKey) => change({ launcher: { superKey } })} />
          </Row>
          <Row label={t.superDoubleTap} hint={t.superDoubleTapHint}>
            <Select label={t.superDoubleTap} value={config.launcher.superDoubleTap ?? "none"}
              options={[
                { value: "none", label: t.hotkeyNone },
                { value: "launcher", label: t.superDoubleTapLauncher },
                { value: "commands", label: t.superDoubleTapCommands },
                { value: "dashboard", label: t.superDoubleTapDashboard },
                { value: "workspaces", label: t.superDoubleTapWorkspaces },
              ]}
              onChange={(superDoubleTap) => change({ launcher: { superDoubleTap: superDoubleTap as "none" | "launcher" | "commands" | "dashboard" | "workspaces" } })} />
          </Row>
          {(config.launcher.superDoubleTap ?? "none") !== "none" ? (
            <Row label={t.superDoubleTapMs} hint={t.superDoubleTapMsHint}>
              <Stepper label={t.superDoubleTapMs} min={100} max={600} step={25}
                value={config.launcher.superDoubleTapMs ?? 250}
                format={(v) => `${v} ms`}
                onChange={(superDoubleTapMs) => change({ launcher: { superDoubleTapMs } })} />
            </Row>
          ) : null}
          {((config.launcher.superDoubleTap ?? "none") !== "none" || (gameSafe && !!config.launcher.superNumbersEnabled)) ? (
            <Row label={t.superDeferLauncher} hint={t.superDeferLauncherHint}>
              <Toggle label={t.superDeferLauncher} checked={!!config.launcher.superDeferLauncher}
                onChange={(superDeferLauncher) => change({ launcher: { superDeferLauncher } })} />
            </Row>
          ) : null}
          <Row label={t.superNumbers} hint={gameSafe ? t.superNumbersSafeHint : t.superNumbersHint}>
            <Toggle label={t.superNumbers} checked={!!config.launcher.superNumbersEnabled}
              onChange={(superNumbersEnabled) => change({ launcher: { superNumbersEnabled } })} />
          </Row>
          {config.launcher.superNumbersEnabled ? <>
            <Row label={t.superNumbersMode}
              hint={config.launcher.superNumbers === "desktops" ? t.superNumbersDesktopsHint : t.superNumbersAppsHint}>
              <Segmented<"apps" | "desktops"> label={t.superNumbersMode} value={config.launcher.superNumbers ?? "apps"}
                options={[{ value: "apps", label: t.winNumbersApps }, { value: "desktops", label: t.winNumbersDesktops }]}
                onChange={(superNumbers) => change({ launcher: { superNumbers } })} />
            </Row>
            {gameSafe ? (
              <Row label={t.superLeaderMs} hint={t.superLeaderMsHint}>
                <Stepper label={t.superLeaderMs} min={250} max={3000} step={50}
                  value={config.launcher.superLeaderMs ?? 800}
                  format={(v) => `${v} ms`}
                  onChange={(superLeaderMs) => change({ launcher: { superLeaderMs } })} />
              </Row>
            ) : null}
          </> : null}
        </> : null}
      </Card>
      <CommandShortcuts t={t} config={config} change={change} gameSafe={gameSafe} />
    </>,
    performance: <>
      <Card id="performance-profile" title={t.performance} hint={t.performanceIntro}>
        <div className="performance-choices">
          <VisualChoices label={t.performance} hideLabel value={config.appearance.performance ?? "balanced"}
            columns={3}
            options={[
              { value: "max", label: t.performanceMax, preview: <Glyph name="bolt" size={22} /> },
              { value: "balanced", label: t.performanceBalanced, preview: <Glyph name="balance" size={22} /> },
              { value: "visual", label: t.performanceVisual, preview: <Glyph name="sparkles" size={22} /> },
            ]}
            onChange={(performance) => change({ appearance: { performance } })} />
          <p className="card-note">{t.performanceHint}</p>
        </div>
      </Card>
      <Card id="performance-quick" title={t.performanceDisableEffects}>
        <Row label={t.performanceDisableEffects} hint={t.performanceEffectsHint}>
          <button type="button" className="tonal-button" onClick={() => change({
            appearance: {
              neonFrame: false,
              transparency: { enabled: false },
              startupAnimation: false,
              shutdownAnimation: false,
            },
            launcher: { galleryAnimation: false },
          })}>{t.performanceDisableEffects}</button>
        </Row>
      </Card>
    </>,
    share: <ShareSettings t={t} settle={settle} onLoaded={setupLoaded} />,
    general: <>
      <Card id="general">
        <Row label={t.language}>
          <Select label={t.language} value={config.general.language}
            options={[{ value: "system", label: t.languageSystem }, ...LANGUAGE_OPTIONS]}
            onChange={(language) => change({ general: { language } })} />
        </Row>
        <Row label={t.autostart}>
          <Toggle label={t.autostart} checked={autostart}
            onChange={(enabled) => {
              setAutostartState(enabled);
              setAutostart(enabled).catch((e) => { setAutostartState(!enabled); setError(String(e)); });
            }} />
        </Row>
      </Card>
      <Card id="updates" title={t.updates}>
        <Row label={t.checkUpdates}>
          <Toggle label={t.checkUpdates} checked={config.general.checkUpdates}
            onChange={(checkUpdates) => change({ general: { checkUpdates } })} />
        </Row>
        <SubRow open={config.general.checkUpdates} label={t.autoUpdate}>
          <Toggle label={t.autoUpdate} checked={config.general.autoUpdate}
            onChange={(autoUpdate) => change({ general: { autoUpdate } })} />
        </SubRow>
        <Row label={t.checkNow} hint={checking === "checking" ? t.checking : checking === "current" ? t.upToDate : checking === "failed" ? t.checkFailed : undefined}>
          <button type="button" className="tonal-button" disabled={checking === "checking"} onClick={checkForUpdate}>{t.checkNow}</button>
        </Row>
      </Card>
      <div id="reset" className="danger-zone">
        <button type="button" className="text-button" onClick={reset}>{t.reset}</button>
      </div>
    </>,
    plugins: <Plugins t={t} lang={resolveLanguage(config.general.language, navigator.language)} />,
    about: <>
      <Card id="about">
        <div className="about">
          <img className="about-logo brand-logo" src={norbannerLogo} alt="" />
          <div>
            <h2 className="about-title">Norbanner</h2>
            <p className="about-body">{t.aboutBody}</p>
            <p className="about-version">
              {t.version} {version}
              {gameSafe ? <>{" "}<span className="game-safe-pill">{t.gameSafeBadge}</span></> : null}
            </p>
          </div>
        </div>
        <Row label={t.repository}>
          <button type="button" className="tonal-button" onClick={() => void openRepository()}>GitHub</button>
        </Row>
      </Card>
    </>,
  };

  return (
    <div className="app" style={paletteStyle(palette)} data-mode={config.theme.mode}
      data-scheme={isLightPalette(palette) ? "light" : "dark"}>
      <nav className="nav" data-tauri-drag-region>
        <div className="nav-header" data-tauri-drag-region>
          <img className="nav-logo brand-logo" src={norbannerLogo} alt="" />
          <span className="nav-titles" data-tauri-drag-region>
            <span className="nav-title">{t.title}</span>
            <span className="nav-subtitle">{t.subtitle}</span>
          </span>
        </div>
        {SECTIONS.map((id) => (
          <button key={id} type="button" className="nav-item" aria-current={section === id ? "page" : undefined}
            onClick={() => { setSection(id); setSearchOpen(false); setSearch(""); setJump(null); }}>
            <NavIcon section={id} />
            <span>{sectionLabel(t, id)}</span>
          </button>
        ))}
        <div className="nav-foot" data-tauri-drag-region>
          <span className="nav-foot-dot" />
          <span>Norbanner{version ? ` v${version}` : ""}</span>
          {gameSafe ? <span className="game-safe-pill">{t.gameSafeBadge}</span> : null}
        </div>
      </nav>
      <main className="content">
        <header className="content-header" data-tauri-drag-region>
          <div className="header-title" data-tauri-drag-region>
            <span className="header-eyebrow" data-tauri-drag-region>{t.title}</span>
            <h1 data-tauri-drag-region>{sectionLabel(t, section)}</h1>
          </div>
          <div className="header-search" ref={searchWrap}>
            <div className={searchOpen ? "search-box is-open" : "search-box"}>
              <Glyph name="search" size={17} />
              <input
                ref={searchInput}
                value={search}
                placeholder={t.searchPlaceholder}
                aria-label={t.searchPlaceholder}
                spellCheck={false}
                onChange={(event) => { setSearch(event.target.value); setSearchOpen(true); setSearchIndex(0); }}
                onFocus={() => setSearchOpen(true)}
                onKeyDown={(event) => {
                  if (event.key === "Escape") {
                    event.preventDefault();
                    setSearchOpen(false);
                    setSearch("");
                    searchInput.current?.blur();
                  } else if (query && searchResults.length > 0) {
                    if (event.key === "ArrowDown") {
                      event.preventDefault();
                      setSearchIndex((current) => (current + 1) % searchResults.length);
                    } else if (event.key === "ArrowUp") {
                      event.preventDefault();
                      setSearchIndex((current) => (current - 1 + searchResults.length) % searchResults.length);
                    } else if (event.key === "Enter") {
                      event.preventDefault();
                      const result = searchResults[searchIndex] ?? searchResults[0];
                      if (result) jumpTo(result.section, result.target);
                    }
                  }
                }}
              />
              <kbd>Ctrl K</kbd>
            </div>
            {searchOpen ? (
              <div className="search-popover" role="dialog" aria-label={t.searchPlaceholder}
                onMouseDown={(event) => event.preventDefault()}>
                {query === "" ? <>
                  <p className="search-heading">{t.quickActions}</p>
                  <QuickActions t={t} config={config} change={change} />
                  <p className="search-heading">{t.searchSections}</p>
                  <div className="search-sections">
                    {SECTIONS.map((id) => (
                      <button key={id} type="button" className="search-section" onClick={() => jumpTo(id)}>
                        <NavIcon section={id} />
                        <span>{sectionLabel(t, id)}</span>
                      </button>
                    ))}
                  </div>
                </> : searchResults.length ? (
                  <div className="search-results">
                    {searchResults.map((result, index) => (
                      <button key={`${result.section}-${result.label}-${result.target ?? ""}`} type="button"
                        className="search-result" data-active={index === Math.min(searchIndex, searchResults.length - 1)}
                        onMouseEnter={() => setSearchIndex(index)}
                        onClick={() => jumpTo(result.section, result.target)}>
                        <span className="search-result-icon"><NavIcon section={result.section} /></span>
                        <span className="search-result-text">
                          <strong>{result.label}</strong>
                          {result.hint ? <small>{result.hint}</small> : null}
                        </span>
                        <span className="search-result-section">{sectionLabel(t, result.section)}</span>
                      </button>
                    ))}
                  </div>
                ) : <p className="search-empty">{t.searchNoResults}</p>}
              </div>
            ) : null}
          </div>
          <span className="window-buttons">
            <button type="button" aria-label={t.windowMinimize} title={t.windowMinimize} onClick={() => void getCurrentWindow().minimize()}>
              <WindowGlyph><path d="M2 6h8" /></WindowGlyph>
            </button>
            <button type="button" aria-label={maximized ? t.windowRestore : t.windowMaximize} title={maximized ? t.windowRestore : t.windowMaximize}
              onClick={() => void getCurrentWindow().toggleMaximize()}>
              <WindowGlyph>{maximized
                ? <><rect x="1.5" y="3.5" width="7" height="7" rx="1.2" /><path d="M4 3.5v-1a1 1 0 0 1 1-1h4.5a1 1 0 0 1 1 1V7a1 1 0 0 1-1 1h-1" /></>
                : <rect x="1.8" y="1.8" width="8.4" height="8.4" rx="1.4" />}</WindowGlyph>
            </button>
            <button type="button" aria-label={t.windowClose} title={t.windowClose} onClick={() => void getCurrentWindow().close()}>
              <WindowGlyph><path d="m2 2 8 8M10 2l-8 8" /></WindowGlyph>
            </button>
          </span>
        </header>
        {gameSafe ? (
          <section className="game-safe-banner" role="status">
            <span className="game-safe-icon" aria-hidden="true">
              <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                <path d="M12 3 5 6v6c0 4.5 3 7.8 7 9 4-1.2 7-4.5 7-9V6l-7-3Z" />
                <path d="m9.5 12 1.8 1.8 3.5-3.6" />
              </svg>
            </span>
            <div className="game-safe-text">
              <p className="game-safe-title">{t.gameSafeBannerTitle}</p>
              <p className="game-safe-detail">{t.gameSafeBannerBody}</p>
            </div>
            <button
              type="button"
              className={`game-safe-action${gamePaused ? " active" : ""}`}
              onClick={() => {
                const next = !gamePaused;
                setGamePause(next).then(setGamePaused).catch(() => {});
              }}
            >
              {gamePaused ? t.gameSafeResumeButton : t.gameSafePauseButton}
            </button>
          </section>
        ) : null}
        {update && !updateHidden ? (
          <UpdateBanner t={t} info={update} progress={progress} installing={installing} failed={installFailed}
            onInstall={() => {
              setInstalling(true);
              setInstallFailed(false);
              installUpdate().catch(() => { setInstalling(false); setInstallFailed(true); });
            }}
            onLater={() => setUpdateHidden(true)}
            onNotes={() => { if (update.notes) void openReleaseNotes(update.notes); }} />
        ) : null}
        {error ? <p className="error" role="alert">{error}</p> : null}
        <div className="page" key={section}>{pages[section]}</div>
      </main>
    </div>
  );
}

const WindowGlyph = ({ children }: { children: ReactNode }) =>
  <svg viewBox="0 0 12 12" width="12" height="12" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{children}</svg>;

/** Whether the window fills the screen. It opens the way it was left. */
function useMaximized() {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    let alive = true;
    let stop: (() => void) | undefined;
    const settings = getCurrentWindow();
    const read = () => settings.isMaximized().then((now) => {
      if (!alive) return;
      setMaximized(now);
      localStorage.setItem("maximized", String(now));
    }).catch(() => {});
    const start = async () => {
      if (localStorage.getItem("maximized") === "true" && !(await settings.isMaximized())) await settings.toggleMaximize();
      const unlisten = await settings.onResized(() => {
        // Minimised is neither: it comes back as it was.
        settings.isMinimized().then((hidden) => { if (!hidden) void read(); }).catch(() => {});
      });
      if (alive) stop = unlisten; else unlisten();
      await read();
    };
    start().catch(() => {});
    return () => { alive = false; stop?.(); };
  }, []);
  return maximized;
}
