import { getRootContainer } from "libs/ui/react/utils/index.ts";
import { mount } from "svelte";
import App from "./App.svelte";
import { SeelenCommand, Widget } from "@seelen-ui/lib";
import { invoke } from "@tauri-apps/api/core";
import { onFileDragLeave, onFileDragOver, onFileDrop } from "./fileDrop.ts";

import "./styles/variables.css";
import "@seelen-ui/lib/styles/reset.css";
import "./styles/global.css";

await Widget.getCurrent().init();

mount(App, {
  target: getRootContainer(),
});

Widget.self.window.onDragDropEvent(async (e) => {
  const p = e.payload;
  if (p.type === "enter" || p.type === "over") {
    onFileDragOver(p.position.x, p.position.y);
  } else if (p.type === "leave") {
    onFileDragLeave();
  } else if (p.type === "drop") {
    if (await onFileDrop(p.position.x, p.position.y, p.paths).catch(() => false)) return;
    for (const path of p.paths) {
      await invoke(SeelenCommand.WegPinItem, { path });
    }
  }
});
