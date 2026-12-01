// Подоконник: VPN через Happ — включить, выключить, кнопка на верхней панели.
import { invoke, SeelenCommand, SeelenEvent, subscribe } from "@seelen-ui/lib";
import type { PodokonnikVpn } from "@seelen-ui/lib/types";
import { Button, Modal } from "antd";
import { Icon } from "libs/ui/react/components/Icon/index.tsx";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { PkGroup, PkH2, PkRow, PkSwitch } from "../../components/pk/index.tsx";

/** VPN, которым пользуется автор Подоконника */
const MY_VPN_URL = "https://t.me/dino_vpnbot?start=partner_5234160353";

export function VpnPage() {
  const { t } = useTranslation();
  const [vpn, setVpn] = useState<PodokonnikVpn | null>(null);
  const [want, setWant] = useState<boolean | null>(null);
  const [guide, setGuide] = useState(false);

  useEffect(() => {
    invoke(SeelenCommand.PodokonnikVpnGet).then(setVpn).catch(() => {});
    const un = subscribe(SeelenEvent.PodokonnikVpn, (e) => setVpn(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);

  if (!vpn) {
    return null;
  }

  const set = async (on: boolean) => {
    setWant(on);
    try {
      await invoke(SeelenCommand.PodokonnikVpnSet, { on });
    } catch {
      // итог придёт в vpn.message
    }
    setWant(null);
  };

  const status = !vpn.found
    ? t("podokonnik.vpn.st_none")
    : vpn.busy
    ? t(want === false ? "podokonnik.vpn.st_stopping" : "podokonnik.vpn.st_starting")
    : vpn.connected
    ? t("podokonnik.vpn.st_on")
    : vpn.running
    ? t("podokonnik.vpn.st_open")
    : t("podokonnik.vpn.st_off");

  const hint = vpn.message === "need_connect"
    ? t("podokonnik.vpn.need_connect")
    : vpn.message === "no_happ"
    ? t("podokonnik.vpn.no_happ")
    : vpn.message.startsWith("error:")
    ? t("podokonnik.vpn.error", { e: vpn.message.slice(6) })
    : "";

  return (
    <>
      <PkGroup>
        <PkRow
          title={
            <>
              <Icon iconName={vpn.connected ? "BsShieldFillCheck" : "BsShieldSlash"} /> {t("podokonnik.vpn.main")}
            </>
          }
          desc={status}
          off={!vpn.found}
        >
          <PkSwitch value={want ?? vpn.connected} onChange={set} />
        </PkRow>
        <PkRow title={t("podokonnik.vpn.mine")} desc={t("podokonnik.vpn.mine_d")}>
          <Button type="primary" href={MY_VPN_URL} target="_blank">
            <Icon iconName="FaTelegramPlane" /> {t("podokonnik.vpn.mine_btn")}
          </Button>
        </PkRow>
        {hint && <PkRow title={t("podokonnik.vpn.hint")} desc={hint} />}
        <PkRow title={t("podokonnik.vpn.open")} desc={t("podokonnik.vpn.open_d")} off={!vpn.found}>
          <Button onClick={() => invoke(SeelenCommand.PodokonnikVpnOpen).catch(() => {})} disabled={!vpn.found}>
            {t("podokonnik.vpn.open_btn")}
          </Button>
        </PkRow>
      </PkGroup>

      <PkH2>{t("podokonnik.vpn.more")}</PkH2>
      <PkGroup>
        <PkRow title={t("podokonnik.vpn.button")} desc={t("podokonnik.vpn.button_d")}>
          <PkSwitch
            value={vpn.button}
            onChange={(on) => invoke(SeelenCommand.PodokonnikVpnButton, { on }).catch(() => {})}
          />
        </PkRow>
        <PkRow title={t("podokonnik.vpn.auto")} desc={t("podokonnik.vpn.auto_d")}>
          <Button onClick={() => setGuide(true)}>
            <Icon iconName="TbBook" /> {t("podokonnik.vpn.guide_btn")}
          </Button>
        </PkRow>
      </PkGroup>

      <Modal
        open={guide}
        title={t("podokonnik.vpn.guide_title")}
        onCancel={() => setGuide(false)}
        footer={<Button type="primary" onClick={() => setGuide(false)}>{t("podokonnik.vpn.guide_ok")}</Button>}
      >
        <ol style={{ paddingLeft: 20, display: "flex", flexDirection: "column", gap: 10, margin: 0 }}>
          {[1, 2, 3, 4, 5].map((n) => (
            <li key={n}>
              <b>{t(`podokonnik.vpn.g${n}`)}</b>
              <div>{t(`podokonnik.vpn.g${n}_d`)}</div>
            </li>
          ))}
        </ol>
      </Modal>
    </>
  );
}
