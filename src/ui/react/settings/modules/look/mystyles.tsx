// Подоконник 6.1.4: «Мои стили» — свои темы дока и верхней панели: сохранить, как сейчас, и переключаться.
// Хранятся в папке данных окна настроек (data/seelen-settings/styles.json) — попадают в резервную копию.
import { invoke, SeelenCommand } from "@seelen-ui/lib";
import { signal } from "@preact/signals";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { Button, Input, Modal } from "antd";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { saveSettings, settings } from "../../state/mod.ts";
import { PkRow } from "../../components/pk/index.tsx";
import { DEFAULT_THEME, VARS } from "./vars.ts";
import cs from "./mystyles.module.css";
import { applyStyle, type LookStyle, MAX_STYLES, parseStyles, sameLook, snapshot, upsert } from "./styles.ts";

const FILE = "styles.json";
const NAMES = Object.values(VARS).map((v) => v[0]);
const DEF = Object.fromEntries(Object.values(VARS)) as Record<string, string>;

const styles = signal<LookStyle[] | null>(null);

function load() {
  if (styles.value) return;
  invoke(SeelenCommand.ReadFile, { filename: FILE })
    .then((text) => {
      styles.value = parseStyles(text, NAMES);
    })
    .catch(() => {
      styles.value = [];
    });
}

function store(list: LookStyle[]) {
  styles.value = list;
  invoke(SeelenCommand.WriteFile, { filename: FILE, content: JSON.stringify(list) }).catch(() => {});
}

export function MyStyles() {
  const { t } = useTranslation();
  const [naming, setNaming] = useState<string | null>(null);
  useEffect(load, []);

  const list = styles.value ?? [];
  const now = snapshot("", settings.value, DEFAULT_THEME, NAMES);

  const v = (st: LookStyle, name: string) => st.vars[name] ?? DEF[name]!;
  const summary = (st: LookStyle) =>
    [
      t(`podokonnik.look.kind_${v(st, "--pk-style") === "1" ? 1 : 0}`),
      v(st, "--pk-panel-custom") === "1" ? v(st, "--pk-panel-color").toUpperCase() : t("podokonnik.look.style_win"),
      st.weg.size ? t("podokonnik.look.style_dock", { n: st.weg.size }) : "",
    ].filter(Boolean).join(" · ");

  const apply = (st: LookStyle) => {
    settings.value = applyStyle(settings.value, st, DEFAULT_THEME, NAMES);
    saveSettings().catch(() => {});
  };

  const remove = (st: LookStyle) =>
    Modal.confirm({
      title: t("podokonnik.look.style_del_q", { name: st.name }),
      okText: t("podokonnik.look.style_del"),
      cancelText: t("podokonnik.app.cancel"),
      centered: true,
      onOk: () => store(list.filter((x) => x !== st)),
    });

  const save = () => {
    const name = (naming ?? "").trim();
    if (!name) return;
    store(upsert(list, snapshot(name, settings.value, DEFAULT_THEME, NAMES)));
    setNaming(null);
  };

  return (
    <>
      {list.map((st) => {
        const current = sameLook(st, now, NAMES);
        return (
          <PkRow key={st.name} title={st.name} desc={summary(st)}>
            {current
              ? <span className={cs.note}>{t("podokonnik.look.style_now")}</span>
              : <Button onClick={() => apply(st)}>{t("podokonnik.look.style_apply")}</Button>}
            <Button
              type="text"
              aria-label={t("podokonnik.look.style_del")}
              title={t("podokonnik.look.style_del")}
              icon={<Icon iconName="IoTrashOutline" />}
              onClick={() => remove(st)}
            />
          </PkRow>
        );
      })}
      <PkRow title={t("podokonnik.look.style_save")} desc={t("podokonnik.look.style_save_d")}>
        <Button
          disabled={list.length >= MAX_STYLES}
          onClick={() => setNaming(t("podokonnik.look.style_name_def", { n: list.length + 1 }))}
        >
          {t("podokonnik.look.style_save_btn")}
        </Button>
      </PkRow>
      <Modal
        open={naming !== null}
        title={t("podokonnik.look.style_save")}
        okText={t("podokonnik.look.style_save_btn")}
        cancelText={t("podokonnik.app.cancel")}
        okButtonProps={{ disabled: !(naming ?? "").trim() }}
        centered
        destroyOnHidden
        onOk={save}
        onCancel={() => setNaming(null)}
      >
        <Input
          autoFocus
          maxLength={60}
          value={naming ?? ""}
          placeholder={t("podokonnik.look.style_name")}
          onChange={(e) => setNaming((e.target as HTMLInputElement).value)}
          onPressEnter={save}
        />
        {list.some((x) => x.name.trim().toLowerCase() === (naming ?? "").trim().toLowerCase()) && (
          <p className={cs.hint}>
            {t("podokonnik.look.style_replace")}
          </p>
        )}
      </Modal>
    </>
  );
}
