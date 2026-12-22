<script lang="ts">
  import { Widget } from "@seelen-ui/lib";
  import { onMount } from "svelte";
  import debounce from "lodash/debounce.js";
  import Toolbar from "./components/Toolbar.svelte";
  import { focused, widgetStatuses, windowsState } from "./state/windows.svelte.ts";
  import { settingsState } from "./state/settings.svelte.ts";

  const startMenuExes = ["SearchHost.exe", "StartMenuExperienceHost.exe"];

  // Подоконник 6.1.4: игры на весь экран, которых нет в списке обычных окон (часть игр в эксклюзивном
  // полноэкранном режиме), док не видел и висел поверх игры. Смотрим ещё и на активное окно.
  const desktopClasses = ["WorkerW", "Progman", "Shell_TrayWnd"];
  const focusedIsFullscreen = $derived.by(() => {
    const f = focused.value;
    if (!f?.isFullscreened || f.monitor !== Widget.self.decoded.monitorId) return false;
    if (desktopClasses.includes(f.class)) return false;
    // свои окна Подоконника (меню, всплывашки) не считаем
    return !widgetStatuses.value.some((w) => w.webviewWindowId === f.id);
  });
  const topWindowIsFullscreen = $derived(windowsState.topInteractableWindow?.isFullscreen || focusedIsFullscreen);

  const focusedIsAppsMenu = $derived(
    startMenuExes.some((program) => (focused.value?.exe || "").endsWith(program)) ||
      widgetStatuses.value.some(
        (w) => w.widgetId === "@seelen/apps-menu" && w.webviewWindowId === focused.value?.id,
      ),
  );

  // 6.1.4: в игре на весь экран по Win открывается «Пуск», а с ним — док и верхняя панель. Раньше они пропадали,
  // как только щёлкнешь по ним самим или по их всплывашке (громкость, сеть, меню): фокус уходил с «Пуска», а игра
  // оставалась верхним окном. Теперь они видны, пока в фокусе любое окно Подоконника, и прячутся, когда вернёшься в игру.
  const notOwnUi = ["@seelen/wallpaper-manager", "@seelen/podokonnik-desk"];
  const focusedIsOwnUi = $derived(
    widgetStatuses.value.some(
      (w) => w.webviewWindowId === focused.value?.id && !notOwnUi.includes(w.widgetId),
    ),
  );

  const showWidget = $derived(!topWindowIsFullscreen || focusedIsAppsMenu || focusedIsOwnUi);
  const setWidgetVisibility = debounce((value: boolean) => {
    if (value) {
      Widget.self.show();
    } else {
      Widget.self.hide();
    }
  }, 100);

  $effect(() => {
    if (settingsState.isReady) {
      setWidgetVisibility(showWidget);
    }
  });

  onMount(() => {
    Widget.self.ready({ show: false }).then(() => {
      settingsState.isReady = true;
    });
  });
</script>

<Toolbar />
