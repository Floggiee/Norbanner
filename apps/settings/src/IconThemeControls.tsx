import { useState } from "react";
import { logoPreview, pickLogo, type BarPin, type IconTheme } from "./config";
import { Row, Segmented, Select, Slider, SubRow, Toggle } from "./controls";
import type { Texts } from "./i18n";

interface Props {
  t: Texts;
  pins: BarPin[] | null;
  label: string;
  theme: IconTheme;
  onChange: (patch: Partial<IconTheme>) => void;
}

export function IconThemeControls({ t, pins, label, theme, onChange }: Props) {
  const [selected, setSelected] = useState("");
  const [error, setError] = useState("");
  // Keep exceptions editable even after an app is unpinned.
  const apps = new Map((pins ?? []).map(pin => [pin.id.toLowerCase(), pin]));
  for (const { id } of theme.overrides) {
    const key = id.toLowerCase();
    if (!apps.has(key)) apps.set(key, { id, name: id.split(/[\\/]/).slice(-2).join("/") });
  }
  const names = new Map<string, number>();
  for (const { name } of apps.values()) names.set(name, (names.get(name) ?? 0) + 1);
  const options = Array.from(apps.values(), ({ id, name }) => ({
    value: id,
    label: names.get(name) === 1 ? name : name + " · " + id.split(/[\\/]/).slice(-2, -1).join(""),
  }));
  const id = apps.get(selected.toLowerCase())?.id ?? options[0]?.value;
  const override = theme.overrides.find(entry => entry.id.toLowerCase() === id?.toLowerCase());
  const mode = !override ? "theme" : override.artwork ? "image" : "original";
  const choose = async (choice: "theme" | "image" | "original") => {
    if (!id) return;
    setError("");
    const overrides = theme.overrides.filter(entry => entry !== override);
    if (choice === "image") {
      try {
        const artwork = await pickLogo(t.logoImages);
        if (!artwork) return;
        if (!await logoPreview(artwork, false)) {
          setError(t.iconImageError);
          return;
        }
        overrides.push({ id, artwork });
      } catch {
        setError(t.iconImageError);
        return;
      }
    } else if (choice === "original") {
      overrides.push({ id, artwork: "" });
    }
    onChange({ overrides });
  };
  return <>
    <Row label={t.enabled} hint={t.iconThemeHint}>
      <Toggle label={label} checked={theme.enabled} onChange={enabled => onChange({ enabled })} />
    </Row>
    <SubRow open={theme.enabled} label={t.iconTint}>
      <Segmented label={t.iconTint} value={theme.tint ?? "tonal"} onChange={tint => onChange({ tint })}
        options={[
          { value: "tonal", label: t.iconTonal },
          { value: "colorBlend", label: t.iconColorBlend },
        ]} />
    </SubRow>
    <SubRow open={theme.enabled} label={t.iconStrength}>
      <Slider label={t.iconStrength} unit="%" min={0} max={100} value={theme.strength}
        onChange={strength => onChange({ strength })} />
    </SubRow>
    {id && <>
      <SubRow open={theme.enabled} label={t.iconApp}>
        <Select label={t.iconApp} value={id} options={options}
          onChange={value => { setSelected(value); setError(""); }} />
      </SubRow>
      <SubRow open={theme.enabled} label={t.iconStyle} hint={error || undefined}>
        <Segmented label={t.iconStyle} value={mode} onChange={choose} options={[
          { value: "theme", label: t.iconThemed },
          { value: "original", label: t.iconOriginal },
          { value: "image", label: t.iconSizeCustom },
        ]} />
      </SubRow>
      {override?.artwork && <SubRow open={theme.enabled} label={t.logoCustom}
        hint={override.artwork.split(/[\\/]/).pop()}>
        <button type="button" className="tonal-button" onClick={() => choose("image")}>
          {t.logoChoose}
        </button>
      </SubRow>}
    </>}
  </>;
}
