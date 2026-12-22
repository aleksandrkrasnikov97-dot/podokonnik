import { Settings, Widget } from "@seelen-ui/lib";
import { lazyRune } from "libs/ui/svelte/utils";
import { locale } from "../i18n/index.ts";
import { is, optional, shape } from "libs/ui/check.ts";

let settings = lazyRune(() => Settings.getAsync());
await Settings.onChange((s) => (settings.value = s));
await settings.init();

$effect.root(() => {
  $effect(() => {
    locale.set(settings.value.language);
  });
});

interface WidgetConfig {
  placement: string;
  margin: number;
  timeToShow: number;
  showVolumeChange: boolean;
  showBrightnessChange: boolean;
  showMediaPlayerChange: boolean;
  /** Подоконник 6.1.4: окно с песней висит, пока трек играет */
  mediaWholeTrack?: boolean;
  showWorkspaceChange: boolean;
  showNotifications: boolean;
}
const WidgetConfigSchema = shape<WidgetConfig>({
  placement: is.string,
  margin: is.number,
  timeToShow: is.number,
  showVolumeChange: is.boolean,
  showBrightnessChange: is.boolean,
  showMediaPlayerChange: is.boolean,
  mediaWholeTrack: optional(is.boolean),
  showWorkspaceChange: is.boolean,
  showNotifications: is.boolean,
});

const widgetConfig = $derived.by(
  () =>
    WidgetConfigSchema.tryParse(settings.value.getCurrentWidgetConfig()) ??
      (Widget.self.getDefaultConfig() as unknown as WidgetConfig),
);

export const ConfigState = {
  get config() {
    return widgetConfig;
  },
};
