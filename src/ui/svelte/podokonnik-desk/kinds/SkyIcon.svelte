<script lang="ts">
  // картинка погоды: солнце, луна, облака, дождь, снег, туман, гроза — простые фигуры, как у виджетов macOS
  import type { Sky } from "./stats.ts";

  let { sky }: { sky: Sky } = $props();

  const cloudy = $derived(sky !== "clear" && sky !== "night");
  const sun = $derived(sky === "clear" || sky === "partly");
</script>

<svg class="sky" viewBox="0 0 64 64" aria-hidden="true">
  {#if sun}
    <g class="sun" transform={sky === "partly" ? "translate(-8 -8) scale(0.8)" : ""}>
      <circle cx="32" cy="32" r="12" />
      {#each Array.from({ length: 8 }, (_, i) => i) as i (i)}
        <line x1="32" y1="9" x2="32" y2="14" transform="rotate({i * 45} 32 32)" />
      {/each}
    </g>
  {/if}
  {#if sky === "night"}
    <path class="moon" d="M40 14a18 18 0 1 0 10 30A15 15 0 0 1 40 14z" />
  {/if}
  {#if cloudy}
    <path
      class="cloud"
      class:dark={sky === "storm" || sky === "rain"}
      d="M20 46h26a10 10 0 0 0 0-20 14 14 0 0 0-26-3 11 11 0 0 0 0 23z"
      transform={sky === "partly" ? "translate(6 6) scale(0.9)" : ""}
    />
  {/if}
  {#if sky === "rain" || sky === "drizzle"}
    {#each [22, 32, 42] as x, i (x)}
      <line class="drop" x1={x} y1="50" x2={x - 3} y2={sky === "rain" ? 59 : 55} style="opacity: {i === 1 ? 1 : 0.8}" />
    {/each}
  {/if}
  {#if sky === "snow"}
    {#each [22, 32, 42] as x (x)}
      <circle class="flake" cx={x} cy={x === 32 ? 57 : 53} r="2.6" />
    {/each}
  {/if}
  {#if sky === "storm"}
    <path class="bolt" d="M34 44l-7 10h6l-3 8 9-12h-6l3-6z" />
  {/if}
  {#if sky === "fog"}
    {#each [50, 56] as y (y)}
      <line class="fog" x1="14" y1={y} x2="50" y2={y} />
    {/each}
  {/if}
</svg>

<style>
  .sky {
    width: 100%;
    height: 100%;
    overflow: visible;
  }

  .sun circle {
    fill: #ffd25a;
  }

  .sun line {
    stroke: #ffd25a;
    stroke-width: 3.5;
    stroke-linecap: round;
  }

  .moon {
    fill: #e9edf8;
  }

  .cloud {
    fill: var(--w-fg);
    opacity: 0.92;
  }

  .cloud.dark {
    opacity: 0.75;
  }

  .drop {
    stroke: #7db3ff;
    stroke-width: 3.5;
    stroke-linecap: round;
  }

  .flake {
    fill: var(--w-fg);
  }

  .bolt {
    fill: #ffd25a;
  }

  .fog {
    stroke: var(--w-fg2);
    stroke-width: 3.5;
    stroke-linecap: round;
  }
</style>
