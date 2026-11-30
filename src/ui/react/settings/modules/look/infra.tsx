import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { getResourceText } from "libs/ui/react/utils/index.ts";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";

import type { ThemeId } from "@seelen-ui/lib/types";
import { Button, ColorPicker } from "antd";

import { saveSettings, settings } from "../../state/mod.ts";
import { widgets } from "../../state/resources.ts";

import { PkGroup, PkH2, PkRange, PkRow, PkSwitch } from "../../components/pk/index.tsx";

const DEFAULT_THEME = "@default/theme" as ThemeId;

/** вид панелей — переменные стандартной темы (default/metadata.yml → settings) */
const VARS = {
  custom: ["--pk-panel-custom", "0"],
  color: ["--pk-panel-color", "#1e1e28"],
  dock: ["--pk-dock-alpha", "0.8"],
  bar: ["--pk-bar-alpha", "0.9"],
  items: ["--pk-items-alpha", "1"],
  round: ["--pk-round", "1"],
} as const;
type VarKey = keyof typeof VARS;

function getVar(k: VarKey): string {
  const [name, def] = VARS[k];
  return settings.value.byTheme[DEFAULT_THEME]?.[name] ?? def;
}

let saveTimer: ReturnType<typeof setTimeout> | undefined;
/** панели меняются сразу: сохраняем чуть погодя, пока тянут ползунок */
function saveSoon() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => saveSettings().catch(() => {}), 400);
}

function setVars(patch: Partial<Record<VarKey, string | null>>) {
  const cur = { ...(settings.value.byTheme[DEFAULT_THEME] ?? {}) };
  for (const [k, v] of Object.entries(patch) as [VarKey, string | null][]) {
    const name = VARS[k][0];
    if (v === null) delete cur[name];
    else cur[name] = v;
  }
  settings.value = { ...settings.value, byTheme: { ...settings.value.byTheme, [DEFAULT_THEME]: cur } };
  saveSoon();
}

const num = (k: VarKey) => Number(getVar(k)) || 0;

/** «Оформление»: док, верхняя панель, окна — список, каждая строка ведёт к своим настройкам */
export function LookView() {
  const { t, i18n } = useTranslation();
  const navigate = useNavigate();

  const order = ["@seelen/weg", "@seelen/fancy-toolbar", "@seelen/window-manager", "@seelen/task-switcher", "@seelen/flyouts"];
  const list = widgets.value
    .filter((w) => !w.hidden && w.id !== "@seelen/wallpaper-manager")
    .toSorted((a, b) => {
      const ia = order.indexOf(a.id);
      const ib = order.indexOf(b.id);
      return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib);
    });

  return (
    <>
      <PkH2>{t("podokonnik.look.style")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.look.custom")} desc={t("podokonnik.look.custom_d")}>
          {getVar("custom") === "1" && (
            <ColorPicker
              value={getVar("color")}
              disabledAlpha
              onChangeComplete={(c) => setVars({ color: c.toHexString() })}
            />
          )}
          <PkSwitch value={getVar("custom") === "1"} onChange={(on) => setVars({ custom: on ? "1" : "0" })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.dock_tr")} desc={t("podokonnik.look.dock_tr_d")}>
          <PkRange
            value={Math.round((1 - num("dock")) * 100)}
            onChange={(v) => setVars({ dock: String(1 - v / 100) })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.look.bar_tr")} desc={t("podokonnik.look.bar_tr_d")}>
          <PkRange
            value={Math.round((1 - num("bar")) * 100)}
            onChange={(v) => setVars({ bar: String(1 - v / 100) })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.look.items")} desc={t("podokonnik.look.items_d")}>
          <PkRange value={Math.round(num("items") * 100)} onChange={(v) => setVars({ items: String(v / 100) })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.round")} desc={t("podokonnik.look.round_d")}>
          <PkRange value={Math.round(num("round") * 100)} max={300} onChange={(v) => setVars({ round: String(v / 100) })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.reset")} desc={t("podokonnik.look.reset_d")}>
          <Button
            onClick={() =>
              setVars({ custom: null, color: null, dock: null, bar: null, items: null, round: null })}
          >
            {t("podokonnik.look.reset_btn")}
          </Button>
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.look.panels")}</PkH2>
      <PkGroup>
        {list.map((w) => (
          <PkRow
            key={w.id}
            title={
              <span style={{ display: "inline-flex", gap: 10, alignItems: "center" }}>
                <Icon iconName={(w.icon as any) || "BiSolidWidget"} />
                {getResourceText(w.metadata.displayName, i18n.language)}
              </span>
            }
            desc={t(`podokonnik.nav.widget_${(w.id.split("/").pop() ?? "").replace(/-/g, "_")}`, {
              defaultValue: getResourceText(w.metadata.description, i18n.language),
            })}
            onClick={() => navigate(`/widget?${new URLSearchParams({ id: w.id })}`)}
          >
            <Icon iconName="FaChevronRight" />
          </PkRow>
        ))}
      </PkGroup>
    </>
  );
}
