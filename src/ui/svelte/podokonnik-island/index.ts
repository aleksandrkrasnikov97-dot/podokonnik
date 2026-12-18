// Подоконник 6.1.4: «Музыкальный остров» (просили в группе, в духе Atoll / Dynamic Island) — вверху экрана
// маленькая чёрная плашка с тем, что играет; по наведению раскрывается в плеер. Включается в «Музыке».
import { mount } from "svelte";
import { Widget } from "@seelen-ui/lib";
import App from "./App.svelte";

import "@seelen-ui/lib/styles/reset.css";

// темы включены: цвет, прозрачность, свечение и скругление — из «Оформления», как у всех плашек
await Widget.self.init({ saveAndRestoreLastRect: false });
mount(App, { target: document.getElementById("root")! });
await Widget.self.ready({ show: false });
