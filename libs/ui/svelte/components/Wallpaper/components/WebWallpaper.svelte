<script lang="ts">
  // Подоконник: веб-обои (папка с index.html — каталог Подоконника, обои Wallpaper Engine «web»)
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { SeelenEvent, subscribe } from "@seelen-ui/lib";
  import { monitors } from "libs/ui/svelte/runes/monitors.svelte.ts";
  import type { DefinedWallProps } from "../types";

  let { definition, onLoad }: DefinedWallProps = $props();
  let frame = $state<HTMLIFrameElement>();

  // курсор — сценам для параллакса (как в 5.x): доли ширины и высоты этих обоев
  $effect(() => {
    if (!frame) return;
    const el = frame;
    let last = 0;
    const un = subscribe(SeelenEvent.GlobalMouseMove, ({ payload }) => {
      const now = performance.now();
      if (now - last < 33) return;
      last = now;
      const r = el.getBoundingClientRect();
      if (!r.width || !r.height) return;
      const d = monitors.desktopRect;
      const x = (payload[0] - d.left - r.left) / r.width;
      const y = (payload[1] - d.top - r.top) / r.height;
      el.contentWindow?.postMessage({ cmd: "mouse", x, y }, "*");
    });
    return () => {
      un.then((f) => f());
    };
  });

  // по сегментам, а не целиком: иначе относительные ссылки внутри страницы (script.js, img/…) не найдутся
  const src = $derived.by(() => {
    const full = definition.metadata.path + "/" + (definition.filename ?? "index.html");
    return convertFileSrc("") + full.split(/[\\/]+/).map(encodeURIComponent).join("/");
  });
</script>

<iframe
  bind:this={frame}
  id={definition.id}
  class="wallpaper"
  title=""
  {src}
  onload={onLoad}
  sandbox="allow-scripts allow-same-origin"
></iframe>

<style>
  .wallpaper {
    position: relative;
    width: 100%;
    height: 100%;
    border: 0;
    pointer-events: none;
  }
</style>
