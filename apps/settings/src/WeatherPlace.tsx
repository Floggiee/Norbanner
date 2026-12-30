import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Row } from "./controls";
import type { Texts } from "./i18n";

interface Place {
  name: string;
  /** What the settings keep: the name and where it is. */
  kept: string;
}

/** The name in what the settings keep, without where it is. */
export function placeName(kept: string): string {
  return kept.replace(/\s*\(-?[\d.]+,\s*-?[\d.]+\)\s*$/, "");
}

/** Which city the weather is of: found by the connection, or chosen. */
export function WeatherPlace({ t, value, language, onChange }: {
  t: Texts;
  value: string;
  language: string;
  onChange: (kept: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<Place[] | null>(null);
  const [failed, setFailed] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const asked = query.trim();

  useEffect(() => { if (open) input.current?.focus(); }, [open]);

  useEffect(() => {
    setFailed(false);
    if (asked.length < 2) {
      setFound(null);
      return;
    }
    // An answer to what is no longer written is dropped.
    let current = true;
    const timer = window.setTimeout(() => {
      invoke<Place[]>("search_places", { query: asked, language })
        .then((places) => { if (current) setFound(places); })
        .catch(() => { if (current) { setFound(null); setFailed(true); } });
    }, 300);
    return () => { current = false; window.clearTimeout(timer); };
  }, [asked, language]);

  const choose = (kept: string) => {
    onChange(kept);
    setOpen(false);
    setQuery("");
  };

  return <>
    <Row label={t.weatherCity} hint={t.weatherCityHint}>
      <span className="place-now" dir="auto">{value ? placeName(value) : t.weatherAuto}</span>
      <button type="button" className="tonal-button" aria-expanded={open} onClick={() => setOpen(!open)}>
        {t.weatherChange}
      </button>
    </Row>
    {open ? <div className="place-search">
      <input ref={input} className="text-input wide" value={query} placeholder={t.weatherSearch}
        aria-label={t.weatherSearch} onChange={(event) => setQuery(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Escape") { event.stopPropagation(); setOpen(false); }
          if (event.key === "Enter" && found?.[0]) choose(found[0].kept);
        }} />
      <ul className="place-list">
        {value ? <li><button type="button" onClick={() => choose("")}>{t.weatherAuto}</button></li> : null}
        {found?.map((place) => <li key={place.kept}>
          <button type="button" dir="auto" onClick={() => choose(place.kept)}>{place.name}</button>
        </li>)}
      </ul>
      {found?.length === 0 ? <p className="place-note">{t.weatherNone}</p> : null}
      {failed ? <p className="place-note" role="alert">{t.weatherOffline}</p> : null}
    </div> : null}
  </>;
}
