import { useEffect, useState } from "react";
import type { BarPin, Config, Patch, PinDesktop } from "./config";
import type { Texts } from "./i18n";
import { OrderedList, Select } from "./controls";

/** Reordering needs no new shortcut lookup. Ignore obsolete name lookups. */
export function usePins(ready: boolean, ids: string[] | null | undefined, load: () => Promise<BarPin[]>) {
  const [resolved, setResolved] = useState<BarPin[] | null>(null);
  const [error, setError] = useState(false);
  const members = ids && JSON.stringify([...ids].sort());
  useEffect(() => {
    if (!ready) return;
    let active = true;
    setError(false);
    load().then((pins) => {
      if (active) setResolved(pins);
    }).catch(() => {
      if (active) setError(true);
    });
    return () => { active = false; };
  }, [ready, members, load]);
  const names = new Map(resolved?.map((pin) => [pin.id, pin]));
  const pins = ids ? ids.map((id) => names.get(id) ?? { id, name: id }) : resolved;
  return { pins, error };
}

/** The shell stores one interleaved order. Only replace this group's slots. */
export function reorderGroup(all: string[], next: string[]) {
  const live = new Set(all);
  const ordered = next.filter((id) => live.has(id));
  const members = new Set(ordered);
  let index = 0;
  return all.map((id) => members.has(id) ? ordered[index++] : id);
}

export function BarPins({ pins, desktops, grouped, homes, t, change }: {
  pins: BarPin[];
  desktops: PinDesktop[];
  grouped: boolean;
  homes: Record<string, string>;
  t: Texts;
  change: (patch: Patch<Config>) => void;
}) {
  const ids = pins.map((pin) => pin.id);
  const names = Object.fromEntries(pins.map((pin) => [pin.id, pin.name]));
  const labels = { names, upLabel: t.moveUp, downLabel: t.moveDown };
  if (!grouped) return <OrderedList {...labels} items={ids}
    onChange={(pins) => change({ bar: { pins } })} />;

  const options = desktops.map(({ id, name }, index) => ({
    value: id, label: name?.trim() ? `${index + 1} · ${name}` : t.pinWorkspace.replace("{n}", String(index + 1)),
  }));
  const groups = options.map(() => [] as string[]);
  for (const id of ids) {
    const home = homes[id]?.toLowerCase();
    const index = options.findIndex((option) => option.value.toLowerCase() === home);
    // Missing or removed desktops fall back to the first, just as on the bar.
    groups[Math.max(index, 0)]?.push(id);
  }
  return <>{options.map(({ value, label }, index) => (
    <section className="pin-group" key={value} aria-label={label}>
      <h3 dir="auto">{label} <span>({groups[index].length})</span></h3>
      <OrderedList {...labels} items={groups[index]}
        action={(id) => <Select value={value} label={`${t.workspaces} · ${names[id]}`} options={options}
          onChange={(desktop) => change({ bar: { pinDesktops: { [id]: desktop } } })} />}
        onChange={(next) => change({ bar: { pins: reorderGroup(ids, next) } })} />
    </section>
  ))}</>;
}
