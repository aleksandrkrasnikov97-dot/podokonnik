<script lang="ts">
  import { t } from "./i18n";
  import { invoke, SeelenCommand, Widget } from "@seelen-ui/lib";
  import StartMenuBody from "./components/layout/StartMenuBody.svelte";
  import StartMenuFooter from "./components/layout/StartMenuFooter.svelte";
  import { globalState } from "./state/mod.svelte";
  import { searchState } from "./state/search.svelte";
  import { StartDisplayMode, StartView } from "./constants";
  import { createInputKeyDownHandler } from "./keyboard-navigation";

  let inputElement: HTMLInputElement;
  /** «домашний» вид: закреплённые значками или плитками; «Все приложения» возвращает сюда */
  let home = $state<StartView>(StartView.Favorites);
  $effect(() => {
    void globalState.version;
    const d = globalState.defaultView;
    if (d !== StartView.All) home = d;
  });
  let menuElement: HTMLDivElement;

  // Подоконник 6.1.4: сообщаем точную форму панели (с учётом масштаба Windows и своего скругления) —
  // по ней обрезается размытие под меню. Иначе за меню был виден тёмный прямоугольник.
  let lastShape = "";
  let blurOk = $state(false);
  invoke(SeelenCommand.PodokonnikBlurOk)
    .then((ok) => (blurOk = ok))
    .catch(() => {});
  function reportShape() {
    if (!menuElement) return;
    const k = window.devicePixelRatio || 1;
    const r = menuElement.getBoundingClientRect();
    const radius = parseFloat(getComputedStyle(menuElement).borderTopLeftRadius) || 0;
    const shape = {
      x: Math.round(r.left * k),
      y: Math.round(r.top * k),
      w: Math.round(r.width * k),
      h: Math.round(r.height * k),
      radius: Math.round(radius * k),
    };
    const key = JSON.stringify(shape);
    if (key === lastShape || shape.w < 2 || shape.h < 2) return;
    lastShape = key;
    invoke(SeelenCommand.PodokonnikStartMenuShape, shape).catch(() => {});
  }

  $effect(() => {
    const ro = new ResizeObserver(() => reportShape());
    ro.observe(menuElement);
    ro.observe(document.documentElement);
    const onDpi = () => reportShape();
    window.addEventListener("resize", onDpi);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", onDpi);
    };
  });

  // при каждом показе и смене режима (во весь экран / обычный) — заново
  $effect(() => {
    void globalState.version;
    void globalState.displayMode;
    requestAnimationFrame(() => reportShape());
  });

  // Detect and manage query prefix
  const queryPrefix = $derived.by(() => {
    const query = searchState.searchQuery.trim();
    const match = query.match(/^(apps|files|settings|web):/i);
    return match ? match[1]?.toLowerCase() || "" : "";
  });

  function handlePrefixChange(newPrefix: string) {
    const query = searchState.searchQuery.trim();
    const match = query.match(/^(apps|files|settings|web):/i);
    const search = match ? query.slice(match[0].length).trim() : query;

    if (newPrefix) {
      searchState.searchQuery = `${newPrefix}:${search ? " " + search : ""}`;
    } else {
      searchState.searchQuery = search;
    }

    inputElement.focus();
  }

  function handleDocKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      Widget.self.hide();
    }
  }

  const handleInputKeyDown = createInputKeyDownHandler({
    onEnter: (_event) => {
      // Check for web: prefix
      const query = searchState.searchQuery.trim();
      const webPrefixMatch = query.match(/^web:/i);

      if (webPrefixMatch) {
        Widget.self.hide();
        const searchQuery = query.slice(4).trim();
        const encodedQuery = encodeURIComponent(searchQuery);
        invoke(SeelenCommand.OpenFile, {
          path: `https://www.google.com/search?q=${encodedQuery}`,
        });
        return true;
      }

      return false;
    },
  });

  // reset state when menu is shown
  $effect(() => {
    if (globalState.version) {
      searchState.searchQuery = "";
      inputElement.focus();
    }
  });

  // Searching always shows results in the "all apps" view
  $effect(() => {
    if (searchState.searchQuery) {
      globalState.view = StartView.All;
    }
  });

  $effect(() => {
    Widget.self.ready({ show: false });
  });
</script>

<svelte:window onkeydown={handleDocKeyDown} />
<div class="apps-menu" bind:this={menuElement} data-blur={blurOk} data-fullscreen={globalState.displayMode === StartDisplayMode.Fullscreen}>
  <div class="apps-menu-header">
    <input
      bind:this={inputElement}
      bind:value={searchState.searchQuery}
      type="search"
      data-skin="transparent"
      placeholder={$t("applications")}
      onkeydown={handleInputKeyDown}
    />

    {#if searchState.searchQuery}
      <select
        data-skin="default"
        value={queryPrefix}
        onchange={(e) => handlePrefixChange(e.currentTarget.value)}
      >
        <option value="">{$t("query.all")}</option>
        <option value="apps">{$t("query.apps")}</option>
        <option value="files">{$t("query.files")}</option>
        <option value="settings">{$t("query.settings")}</option>
        <option value="web">{$t("query.web")}</option>
      </select>
    {/if}

    <!-- Подоконник 6.1.4: переключатель «Значки / Плитки» -->
    <button
      data-skin="default"
      title={home === StartView.Tiles ? $t("tiles.icons") : $t("tiles.tiles")}
      onclick={() => {
        home = home === StartView.Tiles ? StartView.Favorites : StartView.Tiles;
        globalState.view = home;
        try {
          localStorage.setItem("pk-start-home", home);
        } catch {
          // без хранилища выбор продержится до закрытия меню
        }
        searchState.searchQuery = "";
      }}
    >
      {home === StartView.Tiles ? $t("tiles.icons") : $t("tiles.tiles")}
    </button>

    <button
      data-skin="default"
      onclick={() => {
        globalState.view = globalState.view === StartView.All ? home : StartView.All;
        searchState.searchQuery = "";
      }}
    >
      {#if globalState.view !== StartView.All}
        {$t("all")}
      {:else}
        {$t("back")}
      {/if}
    </button>
  </div>

  <StartMenuBody />
  <StartMenuFooter />
</div>
