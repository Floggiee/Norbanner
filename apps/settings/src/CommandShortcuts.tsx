import { useRef, useState } from "react";
import { Card, Row } from "./controls";
import type { Config, Patch } from "./config";
import type { Texts } from "./i18n";
import { SHORTCUT_COMMANDS, sameShortcut, shortcutOf, shortcutWithSuper, showShortcut } from "./shortcuts";

interface ShortcutKeyProps {
  t: Texts;
  label: string;
  value: string;
  superEnabled: boolean;
  superChord: string;
  /** Who already has these keys, if anyone. */
  owner: (keys: string) => string | undefined;
  onChange: (keys: string) => void;
}

/** A button that takes the next keys pressed as the shortcut. */
function ShortcutKey({ t, label, value, superEnabled, superChord, owner, onChange }: ShortcutKeyProps) {
  const [listening, setListening] = useState(false);
  const [superPrefix, setSuperPrefix] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const stop = () => { setListening(false); setSuperPrefix(false); setProblem(null); };
  const commit = (keys: string) => {
    const other = owner(keys);
    if (other) {
      setProblem(t.shortcutTaken.replace("{name}", other).replace("{keys}", showShortcut(keys)));
      return;
    }
    onChange(keys);
    stop();
  };
  return <span className="shortcut">
    {problem ? <span className="shortcut-problem" role="alert">{problem}</span> : null}
    {superEnabled ? (
      <button type="button" className="shortcut-super"
        data-active={superPrefix || (value !== "" && value.split("+").includes("super"))}
        title={t.shortcutSuperHint}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => {
          setProblem(null);
          setListening(true);
          setSuperPrefix((prev) => !listening ? true : !prev);
          buttonRef.current?.focus();
        }}>
        Super +
      </button>
    ) : null}
    <button ref={buttonRef} type="button" className="shortcut-keys" data-listening={listening} data-set={value !== ""}
      aria-label={`${label}: ${listening ? (superPrefix ? "Super + …" : t.shortcutPress) : value ? showShortcut(value) : t.hotkeyNone}`}
      onClick={() => { setListening(true); setSuperPrefix(false); setProblem(null); }}
      onBlur={stop}
      onKeyDown={(event) => {
        if (!listening) return;
        const plain = !event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey;
        // Tab still leaves the button, Escape the capture.
        if (event.key === "Tab" && plain && !superPrefix) return;
        event.preventDefault();
        event.stopPropagation();
        if (event.key === "Escape") { stop(); return; }
        if (event.key === "Backspace" && plain && !superPrefix) { onChange(""); stop(); return; }
        if (superPrefix) {
          const pressed = shortcutWithSuper(event, superChord);
          if (pressed === "pending") return;
          commit(pressed.keys);
          return;
        }
        const pressed = shortcutOf(event);
        if (pressed === "pending") return;
        if (pressed === "typing") { setProblem(t.shortcutInvalid); return; }
        if (superEnabled && sameShortcut(pressed.keys, superChord)) {
          setSuperPrefix(true);
          setProblem(null);
          return;
        }
        commit(pressed.keys);
      }}>
      {listening ? (superPrefix ? "Super + …" : t.shortcutPress) : value ? (value === "custom_super" ? t.hotkeyCustomSuper : showShortcut(value)) : t.hotkeyNone}
    </button>
    <button type="button" className="shortcut-clear" aria-label={`${t.shortcutClear}: ${label}`} title={t.shortcutClear}
      disabled={!value} onClick={() => { onChange(""); stop(); }}>✕</button>
  </span>;
}

/** A shortcut for each of the launcher's commands. */
export function CommandShortcuts({ t, config, change, gameSafe = false }: { t: Texts; config: Config; change: (patch: Patch<Config>) => void; gameSafe?: boolean }) {
  const names = t.commandNames as Record<string, string>;
  const shortcuts = config.launcher.shortcuts ?? {};
  const superEnabled = !gameSafe && !!config.launcher.superKeyEnabled;
  const superChord = config.launcher.superKey ?? "alt+space";
  const owner = (id: string) => (keys: string) => {
    if (sameShortcut(keys, config.launcher.hotkey)) return t.launcher;
    if (sameShortcut(keys, config.session.hotkey)) return t.session;
    if (config.launcher.superKeyEnabled && sameShortcut(keys, superChord)) return t.superKey;
    const other = Object.keys(shortcuts).find((k) => k !== id && sameShortcut(keys, shortcuts[k]));
    return other && (names[other] ?? other);
  };
  return <Card id="shortcut-commands" title={t.shortcutsCommands} hint={gameSafe ? t.shortcutsHintSafe : (superEnabled ? t.shortcutsHintSuper : t.shortcutsHint)}>
    {SHORTCUT_COMMANDS.map((id) => <Row key={id} label={names[id]} hint={`${config.launcher.actionPrefix}${id}`}>
      <ShortcutKey t={t} label={names[id]} value={shortcuts[id] ?? ""}
        superEnabled={superEnabled} superChord={superChord} owner={owner(id)}
        // Empty, not missing: a patch merges, and the shell drops empty ones.
        onChange={(keys) => change({ launcher: { shortcuts: { [id]: keys } } })} />
    </Row>)}
  </Card>;
}
