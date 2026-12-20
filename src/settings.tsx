import { useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  settings,
  setSetting,
  type FullDiskAccess,
  type MenubarDisplay,
  type Settings,
  type SettingSwitch,
} from "./api";
import { SYSTEM_THEME, THEMES } from "./theme";
import { Icon } from "./ui";

const MENUBAR_CHOICES: [MenubarDisplay, string][] = [
  ["freeSpace", "Free space"],
  ["iconOnly", "Icon only"],
  ["hidden", "Hidden"],
];

const FDA_NOTE: Record<FullDiskAccess, string> = {
  granted: "On. Scans can read every folder.",
  denied: "Off. Scans miss the folders macOS keeps private.",
  unknown: "macOS didn’t say whether it is on.",
};

function Toggle({ on, label, onChange }: { on: boolean; label: string; onChange: (on: boolean) => void }) {
  return (
    <button className="sw" role="switch" aria-checked={on} aria-label={label} onClick={() => onChange(!on)}>
      <i />
    </button>
  );
}

/** The app's preferences in one sheet: ⌘, from the app menu, the menu bar item or ⌘K. */
export function SettingsSheet(props: {
  theme: string;
  onTheme: (id: string) => void;
  menubar: MenubarDisplay;
  onMenubar: (d: MenubarDisplay) => void;
  checking: boolean;
  onCheck: () => void;
  fda: FullDiskAccess;
  onFda: () => void;
  onClose: () => void;
  fail: (e: unknown) => void;
}) {
  const { fail } = props;
  const [now, setNow] = useState<Settings | null>(null);
  const [scrolled, setScrolled] = useState(false);
  const close = useRef<HTMLButtonElement>(null);
  useLayoutEffect(() => close.current?.focus(), []);
  useEffect(() => {
    settings().then(setNow, fail);
  }, [fail]);

  const flip = (name: SettingSwitch, on: boolean) => {
    setNow((s) => (s ? { ...s, [name]: on } : s));
    setSetting(name, on).catch((e: unknown) => {
      setNow((s) => (s ? { ...s, [name]: !on } : s));
      fail(e);
    });
  };

  return (
    <div className="scrim" onClick={props.onClose}>
      <div
        className="dialog settings"
        role="dialog"
        aria-modal="true"
        aria-labelledby="set-t"
        onClick={(e) => e.stopPropagation()}
      >
        <div className={scrolled ? "set-h scrolled" : "set-h"}>
          <h2 id="set-t">Settings</h2>
          <button className="ibtn" ref={close} aria-label="Close" onClick={props.onClose}>
            <Icon name="x" size={14} />
          </button>
        </div>

        <div className="set-b" onScroll={(e) => setScrolled(e.currentTarget.scrollTop > 0)}>
          <section className="set-g">
            <h3>Appearance</h3>
            <label className="set-r">
              <span>Theme</span>
              <select value={props.theme} onChange={(e) => props.onTheme(e.target.value)}>
                <option value={SYSTEM_THEME}>Match macOS</option>
                {THEMES.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name}
                  </option>
                ))}
              </select>
            </label>
          </section>

          <section className="set-g">
            <h3>Menu bar</h3>
            <div className="set-r">
              <span>Show</span>
              <div className="seg" role="group" aria-label="Menu bar item">
                {MENUBAR_CHOICES.map(([d, title]) => (
                  <button key={d} aria-pressed={props.menubar === d} onClick={() => props.onMenubar(d)}>
                    {title}
                  </button>
                ))}
              </div>
            </div>
            <div className="set-r">
              <span>
                Keep running when the window closes
                <small>Quit with ⌘Q or from the menu bar item.</small>
              </span>
              <Toggle
                on={now?.keepRunning ?? true}
                label="Keep running when the window closes"
                onChange={(on) => flip("keepRunning", on)}
              />
            </div>
            <div className="set-r">
              <span>Open at login</span>
              <Toggle on={now?.openAtLogin ?? false} label="Open at login" onChange={(on) => flip("openAtLogin", on)} />
            </div>
          </section>

          <section className="set-g">
            <h3>Privacy</h3>
            <div className="set-r">
              <span>
                Full Disk Access
                <small>{FDA_NOTE[props.fda]}</small>
              </span>
              <button className="btn sm" onClick={props.onFda}>
                Open Settings…
              </button>
            </div>
          </section>

          <section className="set-g">
            <h3>Updates</h3>
            <div className="set-r">
              <span>Check for updates automatically</span>
              <Toggle
                on={now?.checkAutomatically ?? true}
                label="Check for updates automatically"
                onChange={(on) => flip("checkAutomatically", on)}
              />
            </div>
            <div className="set-r">
              <span className="u">leandisk {now?.version ?? ""}</span>
              <button className="btn sm" disabled={props.checking} onClick={props.onCheck}>
                {props.checking ? "Checking…" : "Check Now"}
              </button>
            </div>
          </section>
        </div>
      </div>
    </div>
  );
}
