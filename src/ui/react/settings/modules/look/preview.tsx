import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { useEffect, useState } from "react";

import type { FancyToolbarSettings, SeelenWegSettings } from "@seelen-ui/lib/types";
import { SeelenWegMode } from "@seelen-ui/lib/types";

import { settings } from "../../state/mod.ts";
import { getVar } from "./vars.ts";

import cs from "./preview.module.css";

const APPS: { icon: string; color: string; open?: boolean }[] = [
  { icon: "PiFolderFill", color: "#f4c542", open: true },
  { icon: "FaChrome", color: "#4c8bf5", open: true },
  { icon: "FaTelegramPlane", color: "#2aa3e0", open: true },
  { icon: "FaSpotify", color: "#1ed760" },
  { icon: "FaSteam", color: "#c7d5e0" },
  { icon: "FaDiscord", color: "#7b8cff" },
  { icon: "FaYoutube", color: "#ff3d3d" },
];

function clock() {
  const d = new Date();
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/** живой пример дока и верхней панели: меняется сразу, как двигают настройки (стили — копия default/weg.scss) */
export function LookPreview() {
  const [time, setTime] = useState(clock);
  useEffect(() => {
    const id = setInterval(() => setTime(clock()), 15_000);
    return () => clearInterval(id);
  }, []);

  const w: SeelenWegSettings = settings.value.byWidget["@seelen/weg"];
  const b: FancyToolbarSettings = settings.value.byWidget["@seelen/fancy-toolbar"];
  const custom = getVar("custom") === "1";

  const vars = {
    "--pv-base": custom ? getVar("color") : "#202020",
    "--pv-dock-a": getVar("dock"),
    "--pv-bar-a": getVar("bar"),
    "--pv-items-a": getVar("items"),
    "--pv-round": getVar("round"),
    "--pv-glow": getVar("glow"),
    "--pv-glow-color": getVar("glowColor"),
    "--pv-mag": Math.min(1.4, Math.max(1, Number(getVar("magnify")) || 1)),
    "--pv-size": `${w.size}px`,
    "--pv-gap": `${w.spaceBetweenItems}px`,
    "--pv-pad": `${w.padding}px`,
    "--pv-margin": `${w.margin}px`,
    "--pv-bar-size": `${b.itemSize}px`,
    "--pv-bar-margin": `${b.margin}px`,
  } as React.CSSProperties;

  return (
    <div
      className={cs.stage}
      style={vars}
      data-glass={getVar("style") === "1" ? "" : undefined}
      data-sheen={getVar("sheen") === "1" ? "" : undefined}
      data-dock={w.position.toLowerCase()}
      data-bar={b.position.toLowerCase()}
      data-full={w.mode === SeelenWegMode.FullWidth ? "" : undefined}
      data-bar-off={b.enabled === false ? "" : undefined}
      data-dock-off={w.enabled === false ? "" : undefined}
    >
      <div className={cs.bar} data-margin={b.margin > 0 ? "" : undefined}>
        <span className={cs.barGroup}>
          <span className={cs.barItem}>
            <Icon iconName="BsWindows" />
          </span>
          <span className={cs.barItem}>Подоконник</span>
        </span>
        <span className={cs.barItem}>{time}</span>
        <span className={cs.barGroup}>
          <span className={cs.barItem}>
            <Icon iconName="FaWifi" />
          </span>
          <span className={cs.barItem}>
            <Icon iconName="FaVolumeUp" />
          </span>
          <span className={cs.barItem}>
            <Icon iconName="IoBatteryFull" />
          </span>
        </span>
      </div>

      <div className={cs.pop}>
        <b>{time}</b>
        <small>{new Date().toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" })}</small>
        <div className={cs.popRow}>
          <Icon iconName="FaVolumeUp" />
          <i className={cs.popBar} />
        </div>
        <div className={cs.popRow}>
          <Icon iconName="FaWifi" />
          <span>Wi-Fi</span>
        </div>
      </div>

      <div className={cs.dockWrap}>
        <div className={cs.dock}>
          {APPS.map((a) => (
            <div key={a.icon} className={cs.slot}>
              <div className={cs.item}>
                <Icon iconName={a.icon as any} style={{ color: a.color }} />
              </div>
              {a.open && <i className={cs.dot} />}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
