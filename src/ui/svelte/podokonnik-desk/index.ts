// Подоконник 6.1.4: виджет на рабочем столе (калькулятор, часы, заметка, календарь).
// Каждое окно — один виджет; что это за виджет, где стоит и как выглядит, хранит фон (podokonnik/desk.rs).
import { mount } from "svelte";
import { invoke, SeelenCommand, SeelenEvent, subscribe, Widget } from "@seelen-ui/lib";
import App from "./App.svelte";
import { deskState, type DeskItem } from "./state.svelte.ts";

import "@seelen-ui/lib/styles/reset.css";

const widget = Widget.getCurrent();
await widget.init({ saveAndRestoreLastRect: false, useThemes: false });

const myId = widget.decoded.instanceId;

function pick(list: unknown): DeskItem | null {
  return ((Array.isArray(list) ? list : []) as DeskItem[]).find((i) => i.id === myId) ?? null;
}

subscribe(SeelenEvent.PodokonnikDesk, (e) => {
  const it = pick(e.payload);
  if (it) deskState.receive(it);
});

const list = (await invoke(SeelenCommand.PodokonnikDeskList)) as unknown as DeskItem[];
deskState.receive(pick(list));
const index = Array.isArray(list) ? list.findIndex((i) => i.id === myId) : 0;

invoke(SeelenCommand.PodokonnikLowEnd)
  .then((v) => (deskState.lowEnd = !!(v as { on?: boolean } | null)?.on))
  .catch(() => {});

mount(App, { target: document.getElementById("root")! });

await deskState.place(Math.max(0, index));
await widget.ready({ show: true });
deskState.watchRect();
