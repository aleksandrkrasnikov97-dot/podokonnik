// Подоконник 6.1.4: «Виджеты» — часы, календарь, заметка, калькулятор, плеер, погода, нагрузка и интернет
// прямо на рабочем столе.
// Оформление в духе виджетов macOS; у каждого виджета — своё оформление и тонкая настройка стекла.
import { invoke, SeelenCommand, SeelenEvent, subscribe } from "@seelen-ui/lib";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { Button, ColorPicker, Input, Popconfirm, Segmented } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useSearchParams } from "react-router";

import { PkGroup, PkH2, PkRange, PkRow, PkSwitch } from "../../components/pk/index.tsx";

import cs from "./index.module.css";

type Style = "night" | "ocean" | "glass" | "light" | "custom";

interface DeskItem {
  id: string;
  kind: "calc" | "clock" | "note" | "calendar" | "player" | "folder" | "weather" | "system" | "net";
  locked: boolean;
  bg: string;
  alpha: number;
  radius: number;
  text: string;
  style: Style;
  accent: string;
  variant: string;
  size: "s" | "m" | "l" | "";
  tint: number;
  glow: number;
  edge: number;
  sheen: boolean;
  shadow: boolean;
  font: string;
  fg: string;
  coverBg: boolean;
  opacity: number;
  zoom: number;
  textScale: number;
  weight: string;
  blur: boolean;
  /** погода: свой город ("" — из «Как на улице») */
  city: string;
}

const KINDS: { kind: DeskItem["kind"]; icon: string }[] = [
  { kind: "clock", icon: "TbClock" },
  { kind: "calendar", icon: "TbCalendar" },
  { kind: "player", icon: "TbMusic" },
  { kind: "note", icon: "TbNote" },
  { kind: "calc", icon: "TbCalculator" },
  { kind: "folder", icon: "TbFolder" },
  { kind: "weather", icon: "TbCloud" },
  { kind: "system", icon: "TbCpu" },
  { kind: "net", icon: "TbArrowsDownUp" },
];

const VARIANTS: Partial<Record<DeskItem["kind"], string[]>> = {
  clock: ["digital", "analog"],
  calendar: ["month", "date"],
};

/** как выглядит плитка каждого оформления — для кнопок выбора */
const STYLES: { style: Style; swatch: string }[] = [
  { style: "glass", swatch: "linear-gradient(160deg, rgba(255,255,255,0.55), rgba(255,255,255,0.12)), #6d7f9c" },
  { style: "night", swatch: "radial-gradient(90% 80% at 100% 110%, #3d6db8, transparent 65%), #141a26" },
  { style: "ocean", swatch: "linear-gradient(150deg, #3b62c0, #23347f)" },
  { style: "light", swatch: "radial-gradient(90% 80% at 100% 110%, #c9dcff, transparent 65%), #f6f8fd" },
  { style: "custom", swatch: "conic-gradient(#ff8fc0, #f5cf6b, #6fe0b8, #7db3ff, #9b8cff, #ff8fc0)" },
];

/** сколько чего у оформления «как задумано» — то же, что в самом виджете (theme.ts) */
const STYLE_DEFAULTS: Record<Style, { tint: number; glow: number; edge: number }> = {
  glass: { tint: 12, glow: 35, edge: 70 },
  night: { tint: 100, glow: 45, edge: 12 },
  ocean: { tint: 100, glow: 40, edge: 25 },
  light: { tint: 100, glow: 35, edge: 20 },
  custom: { tint: 80, glow: 0, edge: 0 },
};

const ACCENTS = ["#7db3ff", "#9b8cff", "#6fe0b8", "#f5cf6b", "#ffb38a", "#ff8fc0", "#ffffff"];
const FONTS = ["", "strict", "mono", "serif", "hand"];

const FINE_RESET: Partial<DeskStyle> = {
  tint: -1,
  glow: -1,
  edge: -1,
  sheen: true,
  shadow: true,
  fg: "",
  weight: "",
  blur: true,
};

/** всё, что относится к оформлению: одинаково у отдельного виджета и у общего стиля */
type DeskStyle = Pick<
  DeskItem,
  | "style"
  | "bg"
  | "accent"
  | "opacity"
  | "font"
  | "textScale"
  | "tint"
  | "glow"
  | "edge"
  | "sheen"
  | "shadow"
  | "weight"
  | "blur"
  | "fg"
  | "radius"
>;

interface StyleProps {
  it: DeskStyle;
  /** показать сразу, пока тянут ползунок */
  local: (p: Partial<DeskStyle>) => void;
  /** и сохранить */
  patch: (p: Partial<DeskStyle>) => void;
}

function StyleRows({ it, local, patch }: StyleProps) {
  const { t } = useTranslation();
  return (
    <>
      <PkRow title={t("podokonnik.desk.style")}>
        <div className={cs.styles}>
          {STYLES.map(({ style, swatch }) => (
            <button
              key={style}
              className={cs.style}
              aria-pressed={it.style === style}
              onClick={() => patch({ style })}
            >
              <span className={cs.swatch} style={{ background: swatch }} />
              {t(`podokonnik.desk.st_${style}`)}
            </button>
          ))}
        </div>
      </PkRow>
      {it.style === "custom" && (
        <PkRow title={t("podokonnik.desk.bg")}>
          <ColorPicker
            value={it.bg}
            disabledAlpha
            onChangeComplete={(c) => patch({ bg: c.toHexString() })}
          />
        </PkRow>
      )}
      <PkRow title={t("podokonnik.desk.accent")} desc={t("podokonnik.desk.accent_d")}>
        <div className={cs.accents}>
          {ACCENTS.map((c) => (
            <button
              key={c}
              className={cs.accent}
              style={{ background: c }}
              aria-pressed={it.accent?.toLowerCase() === c}
              aria-label={c}
              onClick={() => patch({ accent: c })}
            />
          ))}
          <ColorPicker
            size="small"
            value={it.accent}
            disabledAlpha
            onChangeComplete={(c) => patch({ accent: c.toHexString() })}
          />
        </div>
      </PkRow>
      <PkRow title={t("podokonnik.desk.opacity")} desc={t("podokonnik.desk.opacity_d")}>
        <PkRange
          value={it.opacity || 100}
          min={15}
          max={100}
          unit="%"
          onChange={(opacity) => local({ opacity })}
          onChangeComplete={(opacity) => patch({ opacity })}
        />
      </PkRow>
      <PkRow title={t("podokonnik.desk.font")}>
        <Segmented
          value={it.font || ""}
          options={FONTS.map((f) => ({ value: f, label: t(`podokonnik.desk.f_${f || "system"}`) }))}
          onChange={(font) => patch({ font: String(font) })}
        />
      </PkRow>
      <PkRow title={t("podokonnik.desk.ts")} desc={t("podokonnik.desk.ts_d")}>
        <PkRange
          value={it.textScale || 100}
          min={50}
          max={200}
          unit="%"
          onChange={(textScale) => local({ textScale })}
          onChangeComplete={(textScale) => patch({ textScale })}
        />
      </PkRow>
    </>
  );
}

function FineRows({ it, local, patch, open, toggle }: StyleProps & { open: boolean; toggle: () => void }) {
  const { t } = useTranslation();

  /** ползунок тонкой настройки: −1 в данных — «как задумано», показываем число оформления */
  const fine = (key: "tint" | "glow" | "edge") => {
    const auto = STYLE_DEFAULTS[it.style]?.[key] ?? 50;
    const v = it[key] >= 0 ? it[key] : auto;
    return (
      <PkRange
        value={v}
        min={0}
        max={100}
        unit="%"
        onChange={(x) => local({ [key]: x })}
        onChangeComplete={(x) => patch({ [key]: x })}
      />
    );
  };

  return (
    <>
      <button className={cs.fineToggle} onClick={toggle}>
        <Icon iconName="TbAdjustmentsHorizontal" />
        <span>{t("podokonnik.desk.fine")}</span>
        <Icon iconName="TbChevronDown" className={open ? cs.chevOpen : undefined} />
      </button>

      {open && (
        <>
          <PkRow
            title={t("podokonnik.desk.tint")}
            desc={t(`podokonnik.desk.tint_d_${it.style === "glass" ? "glass" : "tile"}`)}
          >
            {fine("tint")}
          </PkRow>
          <PkRow title={t("podokonnik.desk.glow")} desc={t("podokonnik.desk.glow_d")}>
            {fine("glow")}
          </PkRow>
          <PkRow title={t("podokonnik.desk.edge")} desc={t("podokonnik.desk.edge_d")}>
            {fine("edge")}
          </PkRow>
          <PkRow title={t("podokonnik.desk.sheen")} desc={t("podokonnik.desk.sheen_d")}>
            <PkSwitch value={it.sheen} onChange={(sheen) => patch({ sheen })} />
          </PkRow>
          <PkRow title={t("podokonnik.desk.shadow")} desc={t("podokonnik.desk.shadow_d")}>
            <PkSwitch value={it.shadow} onChange={(shadow) => patch({ shadow })} />
          </PkRow>
          <PkRow title={t("podokonnik.desk.weight")}>
            <Segmented
              value={it.weight || ""}
              options={["light", "", "bold"].map((w) => ({
                value: w,
                label: t(`podokonnik.desk.w_${w || "normal"}`),
              }))}
              onChange={(weight) => patch({ weight: String(weight) })}
            />
          </PkRow>
          {it.style === "glass" && (
            <PkRow title={t("podokonnik.desk.blur")} desc={t("podokonnik.desk.blur_d")}>
              <PkSwitch value={it.blur !== false} onChange={(blur) => patch({ blur })} />
            </PkRow>
          )}
          <PkRow title={t("podokonnik.desk.fg")} desc={t("podokonnik.desk.fg_d")}>
            <PkSwitch
              value={!!it.fg}
              onChange={(on) => patch({ fg: on ? (it.style === "light" ? "#1b2333" : "#ffffff") : "" })}
            />
            {!!it.fg && (
              <ColorPicker
                value={it.fg}
                disabledAlpha
                onChangeComplete={(c) => patch({ fg: c.toHexString() })}
              />
            )}
          </PkRow>
          <PkRow title={t("podokonnik.desk.radius")}>
            <PkRange
              value={it.radius}
              min={0}
              max={40}
              unit=" px"
              onChange={(radius) => local({ radius })}
              onChangeComplete={(radius) => patch({ radius })}
            />
          </PkRow>
          <PkRow title={t("podokonnik.desk.reset")} desc={t("podokonnik.desk.reset_d")}>
            <Button onClick={() => patch({ ...FINE_RESET, radius: 22 })}>
              <Icon iconName="TbRestore" /> {t("podokonnik.desk.reset_btn")}
            </Button>
          </PkRow>
        </>
      )}
    </>
  );
}

interface SortState {
  auto: boolean;
  folders: number;
}

/** 6.1.4: ярлыки рабочего стола — по папкам, как на телефоне */
function SortCard({ list }: { list: DeskItem[] }) {
  const { t } = useTranslation();
  const [state, setState] = useState<SortState | null>(null);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");
  const refresh = () =>
    invoke(SeelenCommand.PodokonnikDeskSortState).then((s) => setState(s as unknown as SortState)).catch(() => {});

  // папки могли появиться или исчезнуть
  useEffect(() => {
    refresh();
  }, [list.length]);

  const run = async (job: () => Promise<unknown>) => {
    setBusy(true);
    setNote("");
    try {
      const r = (await job()) as { apps?: number; folders?: number; stayed?: number } | null;
      if (r && typeof r.apps === "number") {
        const done = r.apps > 0
          ? t("podokonnik.desk.sort_done", { apps: r.apps, folders: r.folders })
          : t("podokonnik.desk.sort_none");
        setNote(r.stayed ? `${done} ${t("podokonnik.desk.sort_stayed", { count: r.stayed })}` : done);
      }
    } catch (e) {
      setNote(String(e));
    }
    await refresh();
    setBusy(false);
  };

  return (
    <>
      <PkH2>{t("podokonnik.desk.sort")}</PkH2>
      <div className={cs.item}>
        <PkGroup>
          <PkRow title={t("podokonnik.desk.sort_now")} desc={note || t("podokonnik.desk.sort_now_d")}>
            <Button type="primary" loading={busy} onClick={() => run(() => invoke(SeelenCommand.PodokonnikDeskSort))}>
              <Icon iconName="TbFolders" /> {t("podokonnik.desk.sort_btn")}
            </Button>
          </PkRow>
          <PkRow title={t("podokonnik.desk.sort_auto")} desc={t("podokonnik.desk.sort_auto_d")}>
            <PkSwitch
              value={!!state?.auto}
              onChange={(on) => run(() => invoke(SeelenCommand.PodokonnikDeskSortAuto, { on }))}
            />
          </PkRow>
          {!!state?.folders && (
            <PkRow title={t("podokonnik.desk.unsort")} desc={t("podokonnik.desk.unsort_d")}>
              <Button disabled={busy} onClick={() => run(() => invoke(SeelenCommand.PodokonnikDeskUnsort))}>
                <Icon iconName="TbArrowBackUp" /> {t("podokonnik.desk.unsort_btn")}
              </Button>
            </PkRow>
          )}
        </PkGroup>
      </div>
    </>
  );
}

export function DeskPage() {
  const { t } = useTranslation();
  const [list, setList] = useState<DeskItem[] | null>(null);
  const [common, setCommon] = useState<DeskStyle | null>(null);
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const [params] = useSearchParams();
  const target = params.get("w");

  useEffect(() => {
    invoke(SeelenCommand.PodokonnikDeskStyle).then((v) => setCommon(v as unknown as DeskStyle));
    invoke(SeelenCommand.PodokonnikDeskList).then((l) =>
      setList(Array.isArray(l) ? (l as unknown as DeskItem[]) : [])
    );
    const un = subscribe(SeelenEvent.PodokonnikDesk, ({ payload }) => {
      if (Array.isArray(payload)) setList(payload as unknown as DeskItem[]);
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  // открыли из меню виджета — прокрутить к нему и раскрыть тонкую настройку
  const loaded = list !== null;
  useEffect(() => {
    if (!target || !loaded) return;
    setOpen((o) => ({ ...o, [target]: true }));
    setTimeout(
      () => document.getElementById(`desk-${target}`)?.scrollIntoView({ behavior: "smooth", block: "start" }),
      50,
    );
  }, [target, loaded]);

  if (!list) return null;

  const local = (id: string, p: Partial<DeskItem>) => setList(list.map((i) => (i.id === id ? { ...i, ...p } : i)));
  const patch = (id: string, p: Partial<DeskItem>) => {
    local(id, p);
    invoke(SeelenCommand.PodokonnikDeskUpdate, { id, patch: p });
  };

  // общий стиль: меняем сразу все виджеты, новые тоже появятся в нём
  const localAll = (p: Partial<DeskStyle>) => {
    setCommon((c) => c && { ...c, ...p });
    setList(list.map((i) => ({ ...i, ...p })));
  };
  const patchAll = (p: Partial<DeskStyle>) => {
    localAll(p);
    invoke(SeelenCommand.PodokonnikDeskStyleAll, { patch: p });
  };

  const add = (kind: string) => invoke(SeelenCommand.PodokonnikDeskAdd, { kind });
  const remove = (id: string) => invoke(SeelenCommand.PodokonnikDeskRemove, { id });

  const count: Record<string, number> = {};

  return (
    <>
      <div className={cs.add}>
        {KINDS.map(({ kind, icon }) => (
          <button key={kind} className={cs.tile} onClick={() => add(kind)}>
            <Icon iconName={icon as any} size={28} className={cs.ticon} />
            <b>{t(`podokonnik.desk.k_${kind}`)}</b>
            <small>
              <Icon iconName="TbPlus" /> {t("podokonnik.desk.add")}
            </small>
          </button>
        ))}
      </div>
      <p className={cs.hint}>{t("podokonnik.desk.hint")}</p>

      <SortCard list={list} />

      {common && (
        <>
          <PkH2>{t("podokonnik.desk.all")}</PkH2>
          <p className={cs.hint}>{t("podokonnik.desk.all_d")}</p>
          <div className={cs.item}>
            <PkGroup>
              <StyleRows it={common} local={localAll} patch={patchAll} />
              <FineRows
                it={common}
                open={!!open.all}
                toggle={() => setOpen({ ...open, all: !open.all })}
                local={localAll}
                patch={patchAll}
              />
              <PkRow title={t("podokonnik.desk.all_apply")} desc={t("podokonnik.desk.all_apply_d")}>
                <Button type="primary" disabled={list.length === 0} onClick={() => patchAll(common)}>
                  <Icon iconName="TbChecks" /> {t("podokonnik.desk.all_apply_btn")}
                </Button>
              </PkRow>
            </PkGroup>
          </div>
        </>
      )}

      {list.length > 0 && <PkH2>{t("podokonnik.desk.placed")}</PkH2>}
      {list.map((it) => {
        count[it.kind] = (count[it.kind] ?? 0) + 1;
        const name = `${t(`podokonnik.desk.k_${it.kind}`)}${count[it.kind]! > 1 ? ` ${count[it.kind]}` : ""}`;
        const variants = VARIANTS[it.kind];
        const isOpen = !!open[it.id];
        return (
          <div key={it.id} id={`desk-${it.id}`} className={cs.item}>
            <div className={cs.itemHead}>
              <Icon iconName={(KINDS.find((k) => k.kind === it.kind)?.icon ?? "TbApps") as any} />
              <b>{name}</b>
              <Popconfirm
                title={t("podokonnik.desk.remove_q")}
                okText={t("podokonnik.desk.remove")}
                cancelText={t("podokonnik.desk.cancel")}
                onConfirm={() => remove(it.id)}
              >
                <Button danger>
                  <Icon iconName="TbTrash" /> {t("podokonnik.desk.remove")}
                </Button>
              </Popconfirm>
            </div>
            <PkGroup>
              {variants && (
                <PkRow title={t("podokonnik.desk.variant")}>
                  <Segmented
                    value={it.variant || variants[0]}
                    options={variants.map((v) => ({ value: v, label: t(`podokonnik.desk.v_${v}`) }))}
                    onChange={(variant) => patch(it.id, { variant: String(variant) })}
                  />
                </PkRow>
              )}
              <PkRow title={t("podokonnik.desk.size")} desc={t("podokonnik.desk.size_d")}>
                <Segmented
                  value={it.size || "custom"}
                  options={[
                    { value: "s", label: t("podokonnik.desk.size_s") },
                    { value: "m", label: t("podokonnik.desk.size_m") },
                    { value: "l", label: t("podokonnik.desk.size_l") },
                    ...(it.size ? [] : [{ value: "custom", label: t("podokonnik.desk.size_c"), disabled: true }]),
                  ]}
                  onChange={(size) => size !== "custom" && patch(it.id, { size: size as DeskItem["size"] })}
                />
              </PkRow>
              <PkRow title={t("podokonnik.desk.zoom")} desc={t("podokonnik.desk.zoom_d")}>
                <PkRange
                  value={it.zoom || 100}
                  min={50}
                  max={200}
                  unit="%"
                  onChange={(zoom) => local(it.id, { zoom })}
                  onChangeComplete={(zoom) => patch(it.id, { zoom })}
                />
              </PkRow>
              <StyleRows it={it} local={(p) => local(it.id, p)} patch={(p) => patch(it.id, p)} />
              {it.kind === "weather" && (
                <PkRow title={t("podokonnik.desk.city")} desc={t("podokonnik.desk.city_d")}>
                  <Input
                    allowClear
                    style={{ maxWidth: 220 }}
                    defaultValue={it.city}
                    placeholder={t("podokonnik.desk.city_ph")}
                    onBlur={(e) => {
                      const city = (e.target as HTMLInputElement).value.trim();
                      if (city !== it.city) patch(it.id, { city });
                    }}
                    onPressEnter={(e) => (e.target as HTMLInputElement).blur()}
                  />
                </PkRow>
              )}
              {it.kind === "player" && (
                <PkRow title={t("podokonnik.desk.cover_bg")} desc={t("podokonnik.desk.cover_bg_d")}>
                  <PkSwitch value={it.coverBg} onChange={(coverBg) => patch(it.id, { coverBg })} />
                </PkRow>
              )}
              <PkRow title={t("podokonnik.desk.locked")} desc={t("podokonnik.desk.locked_d")}>
                <PkSwitch value={it.locked} onChange={(locked) => patch(it.id, { locked })} />
              </PkRow>

              <FineRows
                it={it}
                open={isOpen}
                toggle={() => setOpen({ ...open, [it.id]: !isOpen })}
                local={(p) => local(it.id, p)}
                patch={(p) => patch(it.id, p)}
              />
            </PkGroup>
          </div>
        );
      })}
    </>
  );
}
