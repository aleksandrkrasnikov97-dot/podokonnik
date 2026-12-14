// Подоконник 6.1.4: «Виджеты» — калькулятор, часы, заметка и календарь прямо на рабочем столе.
// Оформление в духе виджетов macOS: тёмная плитка со свечением акцентного цвета, крупные цифры, размеры S/M/L.
import { invoke, SeelenCommand, SeelenEvent, subscribe } from "@seelen-ui/lib";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { Button, ColorPicker, Popconfirm, Segmented } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { PkGroup, PkH2, PkRange, PkRow, PkSwitch } from "../../components/pk/index.tsx";

import cs from "./index.module.css";

type Style = "night" | "ocean" | "glass" | "light" | "custom";

interface DeskItem {
  id: string;
  kind: "calc" | "clock" | "note" | "calendar";
  locked: boolean;
  bg: string;
  alpha: number;
  border: string;
  borderW: number;
  radius: number;
  text: string;
  note: string;
  style: Style;
  accent: string;
  variant: string;
  size: "s" | "m" | "l" | "";
}

const KINDS: { kind: DeskItem["kind"]; icon: string }[] = [
  { kind: "clock", icon: "TbClock" },
  { kind: "calendar", icon: "TbCalendar" },
  { kind: "note", icon: "TbNote" },
  { kind: "calc", icon: "TbCalculator" },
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

const ACCENTS = ["#7db3ff", "#9b8cff", "#6fe0b8", "#f5cf6b", "#ffb38a", "#ff8fc0"];

export function DeskPage() {
  const { t } = useTranslation();
  const [list, setList] = useState<DeskItem[] | null>(null);

  useEffect(() => {
    invoke(SeelenCommand.PodokonnikDeskList).then((l) => setList(Array.isArray(l) ? (l as unknown as DeskItem[]) : []));
    const un = subscribe(SeelenEvent.PodokonnikDesk, ({ payload }) => {
      if (Array.isArray(payload)) setList(payload as unknown as DeskItem[]);
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  if (!list) return null;

  const local = (id: string, p: Partial<DeskItem>) => setList(list.map((i) => (i.id === id ? { ...i, ...p } : i)));
  const patch = (id: string, p: Partial<DeskItem>) => {
    local(id, p);
    invoke(SeelenCommand.PodokonnikDeskUpdate, { id, patch: p });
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

      {list.length > 0 && <PkH2>{t("podokonnik.desk.placed")}</PkH2>}
      {list.map((it) => {
        count[it.kind] = (count[it.kind] ?? 0) + 1;
        const name = `${t(`podokonnik.desk.k_${it.kind}`)}${count[it.kind]! > 1 ? ` ${count[it.kind]}` : ""}`;
        const variants = VARIANTS[it.kind];
        const custom = it.style === "custom";
        return (
          <div key={it.id} className={cs.item}>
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
              <PkRow title={t("podokonnik.desk.style")}>
                <div className={cs.styles}>
                  {STYLES.map(({ style, swatch }) => (
                    <button
                      key={style}
                      className={cs.style}
                      aria-pressed={it.style === style}
                      onClick={() => patch(it.id, { style })}
                    >
                      <span className={cs.swatch} style={{ background: swatch }} />
                      {t(`podokonnik.desk.st_${style}`)}
                    </button>
                  ))}
                </div>
              </PkRow>
              {!custom && (
                <PkRow title={t("podokonnik.desk.accent")} desc={t("podokonnik.desk.accent_d")}>
                  <div className={cs.accents}>
                    {ACCENTS.map((c) => (
                      <button
                        key={c}
                        className={cs.accent}
                        style={{ background: c }}
                        aria-pressed={it.accent?.toLowerCase() === c}
                        aria-label={c}
                        onClick={() => patch(it.id, { accent: c })}
                      />
                    ))}
                    <ColorPicker
                      size="small"
                      value={it.accent}
                      disabledAlpha
                      onChangeComplete={(c) => patch(it.id, { accent: c.toHexString() })}
                    />
                  </div>
                </PkRow>
              )}
              {custom && (
                <>
                  <PkRow title={t("podokonnik.desk.bg")}>
                    <ColorPicker
                      value={it.bg}
                      disabledAlpha
                      onChangeComplete={(c) => patch(it.id, { bg: c.toHexString() })}
                    />
                    <PkRange
                      value={it.alpha}
                      onChange={(alpha) => local(it.id, { alpha })}
                      onChangeComplete={(alpha) => patch(it.id, { alpha })}
                    />
                  </PkRow>
                  <PkRow title={t("podokonnik.desk.text")}>
                    <ColorPicker
                      value={it.text}
                      disabledAlpha
                      onChangeComplete={(c) => patch(it.id, { text: c.toHexString() })}
                    />
                  </PkRow>
                  <PkRow title={t("podokonnik.desk.border")} desc={t("podokonnik.desk.border_d")}>
                    <ColorPicker
                      value={it.border}
                      disabledAlpha
                      disabled={it.borderW === 0}
                      onChangeComplete={(c) => patch(it.id, { border: c.toHexString() })}
                    />
                    <PkRange
                      value={it.borderW}
                      min={0}
                      max={6}
                      unit=" px"
                      onChange={(borderW) => local(it.id, { borderW })}
                      onChangeComplete={(borderW) => patch(it.id, { borderW })}
                    />
                  </PkRow>
                </>
              )}
              <PkRow title={t("podokonnik.desk.radius")}>
                <PkRange
                  value={it.radius}
                  min={0}
                  max={40}
                  unit=" px"
                  onChange={(radius) => local(it.id, { radius })}
                  onChangeComplete={(radius) => patch(it.id, { radius })}
                />
              </PkRow>
              <PkRow title={t("podokonnik.desk.locked")} desc={t("podokonnik.desk.locked_d")}>
                <PkSwitch value={it.locked} onChange={(locked) => patch(it.id, { locked })} />
              </PkRow>
            </PkGroup>
          </div>
        );
      })}
    </>
  );
}
