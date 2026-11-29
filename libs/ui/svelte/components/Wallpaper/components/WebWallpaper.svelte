<script lang="ts">
  // Подоконник: веб-обои (папка с index.html — каталог Подоконника, обои Wallpaper Engine «web»)
  import { convertFileSrc } from "@tauri-apps/api/core";
  import type { DefinedWallProps } from "../types";

  let { definition, onLoad }: DefinedWallProps = $props();

  // по сегментам, а не целиком: иначе относительные ссылки внутри страницы (script.js, img/…) не найдутся
  const src = $derived.by(() => {
    const full = definition.metadata.path + "/" + (definition.filename ?? "index.html");
    return convertFileSrc("") + full.split(/[\\/]+/).map(encodeURIComponent).join("/");
  });
</script>

<iframe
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
