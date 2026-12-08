// Подоконник 6.1.4: «Виджеты» — калькулятор, часы, заметка и календарь прямо на рабочем столе.
import { invoke, SeelenCommand, SeelenEvent, subscribe } from "@seelen-ui/lib";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { Button, ColorPicker, Popconfirm } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { PkGroup, PkH2, PkRange, PkRow, PkSwitch } from "../../components/pk/index.tsx";

import cs from "./index.module.css";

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
}

const KINDS: { kind: DeskItem["kind"]; icon: string }[] = [
  { kind: "calc", icon: "TbCalculator" },
  { kind: "clock", icon: "TbClock" },
  { kind: "note", icon: "TbNote" },
  { kind: "calendar", icon: "TbCalendar" },
];

/** готовые сочетания цветов: фон, текст, обводка */
const PRESETS: { bg: string; text: string; border: string }[] = [
  { bg: "#14161c", text: "#ffffff", border: "#ffffff" },
  { bg: "#ffffff", text: "#1b1d22", border: "#000000" },
  { bg: "#1e2a4a", text: "#dfe8ff", border: "#8fb2ff" },
  { bg: "#2b1d3d", text: "#f2e6ff", border: "#c79bff" },
  { bg: "#183528", text: "#e2fff0", border: "#7fe0b0" },
  { bg: "#fff4c2", text: "#3b2f00", border: "#e0b400" },
];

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

  const patch = (id: string, p: Partial<DeskItem>) => {
    setList(list.map((i) => (i.id === id ? { ...i, ...p } : i)));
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
              <PkRow title={t("podokonnik.desk.locked")} desc={t("podokonnik.desk.locked_d")}>
                <PkSwitch value={it.locked} onChange={(locked) => patch(it.id, { locked })} />
              </PkRow>
              <PkRow title={t("podokonnik.desk.colors")} desc={t("podokonnik.desk.colors_d")}>
                <div className={cs.presets}>
                  {PRESETS.map((p, i) => (
                    <button
                      key={i}
                      className={cs.preset}
                      style={{ background: p.bg, color: p.text, borderColor: p.border }}
                      aria-pressed={p.bg === it.bg && p.text === it.text}
                      onClick={() => patch(it.id, p)}
                    >
                      Aa
                    </button>
                  ))}
                </div>
              </PkRow>
              <PkRow title={t("podokonnik.desk.bg")}>
                <ColorPicker
                  value={it.bg}
                  disabledAlpha
                  onChangeComplete={(c) => patch(it.id, { bg: c.toHexString() })}
                />
                <PkRange
                  value={it.alpha}
                  onChange={(alpha) => setList(list.map((i) => (i.id === it.id ? { ...i, alpha } : i)))}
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
                  onChange={(borderW) => setList(list.map((i) => (i.id === it.id ? { ...i, borderW } : i)))}
                  onChangeComplete={(borderW) => patch(it.id, { borderW })}
                />
              </PkRow>
              <PkRow title={t("podokonnik.desk.radius")}>
                <PkRange
                  value={it.radius}
                  min={0}
                  max={32}
                  unit=" px"
                  onChange={(radius) => setList(list.map((i) => (i.id === it.id ? { ...i, radius } : i)))}
                  onChangeComplete={(radius) => patch(it.id, { radius })}
                />
              </PkRow>
            </PkGroup>
          </div>
        );
      })}
    </>
  );
}
