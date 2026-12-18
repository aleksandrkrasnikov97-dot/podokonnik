import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { getResourceText } from "libs/ui/react/utils/index.ts";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router";
import { type ReactNode, useEffect, useState } from "react";

import type { FancyToolbarSettings, SeelenWegSettings, ToolbarState, WegItems, WidgetId } from "@seelen-ui/lib/types";
import {
  FancyToolbarSide,
  HideMode,
  SeelenWegMode,
  SeelenWegSide,
  WegMiddleClickAction,
} from "@seelen-ui/lib/types";
import { Button, ColorPicker, message } from "antd";

import { saveSettings, settings } from "../../state/mod.ts";
import { widgets } from "../../state/resources.ts";

import { PkGroup, PkH2, PkRange, PkRow, PkSeg, PkSwitch } from "../../components/pk/index.tsx";
import { LookPreview } from "./preview.tsx";
import { MyStyles } from "./mystyles.tsx";
import { WindowsFxPage } from "../windowsfx/infra.tsx";
import { loadWin, saveWin, winSettings, xstyleSupported } from "../windowsfx/store.ts";
import { DEFAULT_THEME, getVar, VARS, type VarKey } from "./vars.ts";
import { barHas, barSet, buttonsPlace, DOCK_HIDDEN, DOCK_MEDIA, dockHas, dockSet, placeButtons } from "./buttons.ts";
import { plugins } from "../../state/resources.ts";
import { isWidgetEnabled, patchWidgetConfig } from "../resources/Widget/application.ts";
import { importFromWindowsTaskbar } from "../resources/Widget/seelenweg/application.ts";

const WEG = "@seelen/weg";
const BAR = "@seelen/fancy-toolbar";
const START = "@seelen/apps-menu" as WidgetId;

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

function weg(): SeelenWegSettings {
  return settings.value.byWidget[WEG];
}
function bar(): FancyToolbarSettings {
  return settings.value.byWidget[BAR];
}
function patchWidget<T>(id: typeof WEG | typeof BAR, patch: Partial<T>) {
  settings.value = {
    ...settings.value,
    byWidget: { ...settings.value.byWidget, [id]: { ...settings.value.byWidget[id], ...patch } },
  };
  saveSoon();
}
const setWeg = (p: Partial<SeelenWegSettings>) => patchWidget<SeelenWegSettings>(WEG, p);
const setBar = (p: Partial<FancyToolbarSettings>) => patchWidget<FancyToolbarSettings>(BAR, p);

const num = (k: VarKey) => Number(getVar(k)) || 0;
const pct = (v: number) => String(Math.round(v) / 100);

/** состав дока и панели поменяли в одном блоке страницы — другие перечитывают */
const PANEL_ITEMS_EVENT = "pk-panel-items-changed";

/** 6.1.4: часы и кнопки (трей, язык, сеть и звук, уведомления) — на верхней панели или на доке, как в Windows */
function ButtonsPlaceRow() {
  const { t } = useTranslation();
  const [place, setPlace] = useState<"bar" | "dock" | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const load = () =>
      invoke(SeelenCommand.StateGetWegItems)
        .then((items) => setPlace(buttonsPlace(items)))
        .catch(() => setPlace("bar"));
    load();
    window.addEventListener(PANEL_ITEMS_EVENT, load);
    return () => window.removeEventListener(PANEL_ITEMS_EVENT, load);
  }, []);

  async function move(to: "bar" | "dock") {
    if (busy || to === place) return;
    setBusy(true);
    try {
      const [wegItems, tbItems] = await Promise.all([
        invoke(SeelenCommand.StateGetWegItems),
        invoke(SeelenCommand.StateGetToolbarItems),
      ]);
      const next = placeButtons(to, wegItems, tbItems);
      await invoke(SeelenCommand.PodokonnikApplyPanelItems, { weg: next.weg, toolbar: next.toolbar });
      // кнопки переехали туда, что выключено, — включаем, иначе они просто пропадут
      if (to === "dock" && !weg().enabled) setWeg({ enabled: true });
      if (to === "bar" && !bar().enabled) setBar({ enabled: true });
      setPlace(to);
      window.dispatchEvent(new Event(PANEL_ITEMS_EVENT));
    } catch (e) {
      message.error(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <PkRow title={t("podokonnik.look.buttons_place")} desc={t("podokonnik.look.buttons_place_d")}>
      <PkSeg
        value={place ?? "bar"}
        onChange={(v) => move(v)}
        options={[
          { value: "bar", label: t("podokonnik.look.buttons_bar") },
          { value: "dock", label: t("podokonnik.look.buttons_dock") },
        ]}
      />
    </PkRow>
  );
}

/** 6.1.4: что стоит на доке и на верхней панели — выключатели вместо правого клика «Модули» */
function PanelContents() {
  const { t, i18n } = useTranslation();
  const [items, setItems] = useState<{ weg: WegItems; tb: ToolbarState } | null>(null);

  useEffect(() => {
    const load = () =>
      Promise.all([invoke(SeelenCommand.StateGetWegItems), invoke(SeelenCommand.StateGetToolbarItems)])
        .then(([weg, tb]) => setItems({ weg, tb }))
        .catch(() => {});
    load();
    window.addEventListener(PANEL_ITEMS_EVENT, load);
    return () => window.removeEventListener(PANEL_ITEMS_EVENT, load);
  }, []);

  if (!items) return null;
  const cur = items;

  async function apply(next: { weg: WegItems; tb: ToolbarState }) {
    setItems(next);
    try {
      await invoke(SeelenCommand.PodokonnikApplyPanelItems, { weg: next.weg, toolbar: next.tb });
      window.dispatchEvent(new Event(PANEL_ITEMS_EVENT));
    } catch (e) {
      message.error(String(e));
      setItems(cur);
    }
  }

  const name = (p: { metadata: { displayName: any } }) => getResourceText(p.metadata.displayName, i18n.language);
  const dockPlugins = plugins.value
    .filter((p) => p.target === WEG && !DOCK_HIDDEN.includes(p.id))
    .toSorted((a, b) => name(a).localeCompare(name(b), i18n.language));
  const barPlugins = plugins.value
    .filter((p) => p.target === BAR)
    .toSorted((a, b) => name(a).localeCompare(name(b), i18n.language));
  const icon = (p: { icon?: string | null }) => <Icon iconName={(p.icon as any) || "BiSolidWidget"} />;
  const label = (ic: ReactNode, text: string) => (
    <span style={{ display: "inline-flex", gap: 10, alignItems: "center" }}>
      {ic}
      {text}
    </span>
  );

  return (
    <>
      <PkH2>{t("podokonnik.look.dock_items")}</PkH2>
      <PkGroup>
        <PkRow title={label(<Icon iconName="IoMusicalNotes" />, t("podokonnik.look.dock_media"))} off={!weg().enabled}>
          <PkSwitch
            value={dockHas(cur.weg, DOCK_MEDIA)}
            onChange={(on) => apply({ ...cur, weg: dockSet(cur.weg, DOCK_MEDIA, on) })}
          />
        </PkRow>
        {dockPlugins.map((p) => (
          <PkRow key={p.id} title={label(icon(p), name(p))} off={!weg().enabled}>
            <PkSwitch value={dockHas(cur.weg, p.id)} onChange={(on) => apply({ ...cur, weg: dockSet(cur.weg, p.id, on) })} />
          </PkRow>
        ))}
      </PkGroup>

      <PkH2>{t("podokonnik.look.bar_items")}</PkH2>
      <PkGroup>
        {barPlugins.map((p) => (
          <PkRow key={p.id} title={label(icon(p), name(p))} off={!bar().enabled}>
            <PkSwitch value={barHas(cur.tb, p.id)} onChange={(on) => apply({ ...cur, tb: barSet(cur.tb, p.id, on) })} />
          </PkRow>
        ))}
      </PkGroup>
    </>
  );
}

/** «Оформление»: живой пример, вид дока и панели (вместе), размер и место, список панелей */
export function LookView() {
  const { t, i18n } = useTranslation();
  const navigate = useNavigate();

  const order = ["@seelen/window-manager", "@seelen/task-switcher", "@seelen/flyouts"];
  const list = widgets.value
    // док и верхняя панель целиком настраиваются здесь — отдельные страницы им больше не нужны
    .filter((w) => !w.hidden && ![WEG, BAR, "@seelen/wallpaper-manager"].includes(w.id))
    .toSorted((a, b) => {
      const ia = order.indexOf(a.id);
      const ib = order.indexOf(b.id);
      return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib);
    });

  const glass = getVar("style") === "1";
  const linked = getVar("link") === "1";
  const w = weg();
  const b = bar();
  // штатная панель задач и «Пуск» Windows 11 в стиле Подоконника 5 (настройки окон — общие со стеклом ниже)
  useEffect(() => loadWin(), []);
  const win = winSettings.value;
  const xs = xstyleSupported.value;

  // прозрачность: вместе — один ползунок двигает и док, и панель
  const dockTr = Math.round((1 - num("dock")) * 100);
  const barTr = Math.round((1 - num("bar")) * 100);

  return (
    <>
      <LookPreview />

      <PkH2>{t("podokonnik.look.parts")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.look.part_dock")} desc={t(xs ? "podokonnik.look.part_dock_d" : "podokonnik.look.part_dock_d10")}>
          <PkSeg
            value={w.enabled ? "pk" : xs && win?.oldTaskbar ? "old" : "win"}
            onChange={(v) => {
              if (v !== "pk") saveWin({ oldTaskbar: v === "old" });
              setWeg({ enabled: v === "pk" });
            }}
            options={[
              { value: "pk", label: t("podokonnik.look.tb_pk") },
              ...(xs ? [{ value: "old", label: t("podokonnik.look.tb_old") }] : []),
              { value: "win", label: t("podokonnik.look.tb_win") },
            ]}
          />
        </PkRow>
        {!w.enabled && xs && win?.oldTaskbar && (
          <PkRow title={t("podokonnik.look.tb_theme")} desc={t("podokonnik.look.tb_theme_d")}>
            <PkSeg
              value={win.oldTaskbarTheme}
              onChange={(oldTaskbarTheme) => saveWin({ oldTaskbarTheme })}
              options={[
                { value: "", label: t("podokonnik.look.tb_theme_pk") },
                { value: "Windows7", label: "Windows 7" },
                { value: "WinVista", label: "Vista" },
                { value: "WinXP", label: "Windows XP" },
              ]}
            />
          </PkRow>
        )}
        <PkRow title={t("podokonnik.look.part_bar")} desc={t("podokonnik.look.part_bar_d")}>
          <PkSwitch value={b.enabled} onChange={(enabled) => setBar({ enabled })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.part_start")} desc={t(xs ? "podokonnik.look.part_start_d" : "podokonnik.look.part_start_d10")}>
          <PkSeg
            value={isWidgetEnabled(START) ? "pk" : xs && win?.oldStart ? "old" : "win"}
            onChange={(v) => {
              if (v !== "pk") saveWin({ oldStart: v === "old" });
              patchWidgetConfig(START, { enabled: v === "pk" });
              saveSoon();
            }}
            options={[
              { value: "pk", label: t("podokonnik.look.sm_pk") },
              ...(xs ? [{ value: "old", label: t("podokonnik.look.tb_old") }] : []),
              { value: "win", label: t("podokonnik.look.tb_win") },
            ]}
          />
        </PkRow>
        <ButtonsPlaceRow />
      </PkGroup>

      <PkH2>{t("podokonnik.look.dock_behavior")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.look.dock_hide")} desc={t("podokonnik.look.dock_hide_d")} off={!w.enabled}>
          <PkSeg
            value={w.hideMode}
            onChange={(hideMode) => setWeg({ hideMode })}
            options={[
              { value: HideMode.Never, label: t("podokonnik.look.hide_never") },
              { value: HideMode.OnOverlap, label: t("podokonnik.look.hide_overlap") },
              { value: HideMode.Always, label: t("podokonnik.look.hide_always") },
            ]}
          />
        </PkRow>
        <PkRow title={t("podokonnik.look.show_title")} desc={t("podokonnik.look.show_title_d")} off={!w.enabled}>
          <PkSwitch value={w.showWindowTitle} onChange={(showWindowTitle) => setWeg({ showWindowTitle })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.counter")} desc={t("podokonnik.look.counter_d")} off={!w.enabled}>
          <PkSwitch value={w.showInstanceCounter} onChange={(showInstanceCounter) => setWeg({ showInstanceCounter })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.split")} desc={t("podokonnik.look.split_d")} off={!w.enabled}>
          <PkSwitch value={w.splitWindows} onChange={(splitWindows) => setWeg({ splitWindows })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.middle")} off={!w.enabled}>
          <PkSeg
            value={w.middleClickAction}
            onChange={(middleClickAction) => setWeg({ middleClickAction })}
            options={[
              { value: WegMiddleClickAction.CloseApp, label: t("podokonnik.look.middle_close") },
              { value: WegMiddleClickAction.OpenNewInstance, label: t("podokonnik.look.middle_new") },
            ]}
          />
        </PkRow>
        <PkRow title={t("podokonnik.look.import")} desc={t("podokonnik.look.import_d")} off={!w.enabled}>
          <Button
            onClick={() =>
              importFromWindowsTaskbar()
                .then((n) => message.success(t("podokonnik.look.import_done", { n })))
                .catch(() => message.error(t("podokonnik.look.import_err")))}
          >
            {t("podokonnik.look.import_btn")}
          </Button>
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.look.bar_behavior")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.look.bar_hide")} desc={t("podokonnik.look.bar_hide_d")} off={!b.enabled}>
          <PkSeg
            value={b.hideMode}
            onChange={(hideMode) => setBar({ hideMode })}
            options={[
              { value: HideMode.Never, label: t("podokonnik.look.hide_never") },
              { value: HideMode.OnOverlap, label: t("podokonnik.look.hide_overlap") },
              { value: HideMode.Always, label: t("podokonnik.look.hide_always") },
            ]}
          />
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.look.style")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.look.kind")} desc={t("podokonnik.look.kind_d")}>
          <PkSeg
            value={getVar("style")}
            onChange={(style) => setVars({ style })}
            options={[
              { value: "0", label: t("podokonnik.look.kind_0") },
              { value: "1", label: t("podokonnik.look.kind_1") },
            ]}
          />
        </PkRow>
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
        <PkRow title={t("podokonnik.look.glow")} desc={t("podokonnik.look.glow_d")} off={!glass}>
          <ColorPicker
            value={getVar("glowColor")}
            disabledAlpha
            disabled={!glass}
            onChangeComplete={(c) => setVars({ glowColor: c.toHexString() })}
          />
          <PkRange value={Math.round(num("glow") * 100)} onChange={(v) => setVars({ glow: pct(v) })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.sheen")} desc={t("podokonnik.look.sheen_d")} off={!glass}>
          <PkSwitch value={getVar("sheen") === "1"} onChange={(on) => setVars({ sheen: on ? "1" : "0" })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.link")} desc={t("podokonnik.look.link_d")}>
          <PkSwitch
            value={linked}
            onChange={(on) => setVars(on ? { link: "1", bar: getVar("dock") } : { link: "0" })}
          />
        </PkRow>
        {linked
          ? (
            <PkRow title={t("podokonnik.look.both_tr")} desc={t("podokonnik.look.dock_tr_d")}>
              <PkRange
                value={dockTr}
                onChange={(v) => setVars({ dock: String(1 - v / 100), bar: String(1 - v / 100) })}
              />
            </PkRow>
          )
          : (
            <>
              <PkRow title={t("podokonnik.look.dock_tr")} desc={t("podokonnik.look.dock_tr_d")}>
                <PkRange value={dockTr} onChange={(v) => setVars({ dock: String(1 - v / 100) })} />
              </PkRow>
              <PkRow title={t("podokonnik.look.bar_tr")} desc={t("podokonnik.look.bar_tr_d")}>
                <PkRange value={barTr} onChange={(v) => setVars({ bar: String(1 - v / 100) })} />
              </PkRow>
            </>
          )}
        <PkRow title={t("podokonnik.look.items")} desc={t("podokonnik.look.items_d")}>
          <PkRange value={Math.round(num("items") * 100)} onChange={(v) => setVars({ items: pct(v) })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.round")} desc={t("podokonnik.look.round_d")}>
          <PkRange value={Math.round(num("round") * 100)} max={300} onChange={(v) => setVars({ round: pct(v) })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.magnify")} desc={t("podokonnik.look.magnify_d")}>
          <PkRange
            value={Math.round((num("magnify") - 1) * 100)}
            max={40}
            onChange={(v) => setVars({ magnify: String(1 + v / 100) })}
            format={(v) => (v === 0 ? t("podokonnik.look.off") : `+${v}%`)}
          />
        </PkRow>
        <PkRow title={t("podokonnik.look.reset")} desc={t("podokonnik.look.reset_d")}>
          <Button
            onClick={() =>
              setVars({
                custom: null,
                color: null,
                dock: null,
                bar: null,
                items: null,
                round: null,
                style: null,
                glow: null,
                glowColor: null,
                sheen: null,
                magnify: null,
                link: null,
              })}
          >
            {t("podokonnik.look.reset_btn")}
          </Button>
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.look.my_styles")}</PkH2>
      <PkGroup>
        <MyStyles />
      </PkGroup>

      <PkH2>{t("podokonnik.look.size")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.look.icon_size")} desc={t("podokonnik.look.icon_size_d")}>
          <PkRange value={w.size} min={16} max={64} unit=" px" onChange={(size) => setWeg({ size })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.gap")} desc={t("podokonnik.look.gap_d")}>
          <PkRange
            value={w.spaceBetweenItems}
            min={0}
            max={20}
            unit=" px"
            onChange={(spaceBetweenItems) => setWeg({ spaceBetweenItems })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.look.padding")} desc={t("podokonnik.look.padding_d")}>
          <PkRange value={w.padding} min={2} max={20} unit=" px" onChange={(padding) => setWeg({ padding })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.margin")} desc={t("podokonnik.look.margin_d")}>
          <PkRange value={w.margin} min={0} max={32} unit=" px" onChange={(margin) => setWeg({ margin })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.full")} desc={t("podokonnik.look.full_d")}>
          <PkSwitch
            value={w.mode === SeelenWegMode.FullWidth}
            onChange={(on) => setWeg({ mode: on ? SeelenWegMode.FullWidth : SeelenWegMode.MinContent })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.look.dock_pos")}>
          <PkSeg
            value={w.position}
            onChange={(position) => setWeg({ position })}
            options={[
              { value: SeelenWegSide.Bottom, label: t("podokonnik.look.pos_bottom") },
              { value: SeelenWegSide.Left, label: t("podokonnik.look.pos_left") },
              { value: SeelenWegSide.Right, label: t("podokonnik.look.pos_right") },
              { value: SeelenWegSide.Top, label: t("podokonnik.look.pos_top") },
            ]}
          />
        </PkRow>
        <PkRow title={t("podokonnik.look.bar_size")} desc={t("podokonnik.look.bar_size_d")}>
          <PkRange value={b.itemSize} min={12} max={40} unit=" px" onChange={(itemSize) => setBar({ itemSize })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.ui_scale")} desc={t("podokonnik.look.ui_scale_d")}>
          <PkRange
            value={Math.round((num("scale") || 1) * 100)}
            min={75}
            max={125}
            step={5}
            unit="%"
            onChange={(v) => setVars({ scale: v === 100 ? null : pct(v) })}
          />
        </PkRow>
        <PkRow title={t("podokonnik.look.bar_margin")} desc={t("podokonnik.look.bar_margin_d")}>
          <PkRange value={b.margin} min={0} max={24} unit=" px" onChange={(margin) => setBar({ margin })} />
        </PkRow>
        <PkRow title={t("podokonnik.look.bar_pos")}>
          <PkSeg
            value={b.position}
            onChange={(position) => setBar({ position })}
            options={[
              { value: FancyToolbarSide.Top, label: t("podokonnik.look.pos_top") },
              { value: FancyToolbarSide.Bottom, label: t("podokonnik.look.pos_bottom") },
            ]}
          />
        </PkRow>
      </PkGroup>

      <PanelContents />

      {/* стекло окон других программ (бывший раздел «Окна») */}
      <WindowsFxPage />

      <PkH2>{t("podokonnik.look.panels")}</PkH2>
      <PkGroup>
        {list.map((wd) => (
          <PkRow
            key={wd.id}
            title={
              <span style={{ display: "inline-flex", gap: 10, alignItems: "center" }}>
                <Icon iconName={(wd.icon as any) || "BiSolidWidget"} />
                {getResourceText(wd.metadata.displayName, i18n.language)}
              </span>
            }
            desc={t(`podokonnik.nav.widget_${(wd.id.split("/").pop() ?? "").replace(/-/g, "_")}`, {
              defaultValue: getResourceText(wd.metadata.description, i18n.language),
            })}
            onClick={() => navigate(`/widget?${new URLSearchParams({ id: wd.id })}`)}
          >
            <Icon iconName="FaChevronRight" />
          </PkRow>
        ))}
      </PkGroup>
    </>
  );
}
