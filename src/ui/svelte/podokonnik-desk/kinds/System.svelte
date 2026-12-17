<script lang="ts">
  // Подоконник 6.1.4: «Нагрузка» на рабочем столе (просили в группе) — процессор, память и видеокарта.
  // Числа те же, что у верхней панели: программа меряет их раз в несколько секунд.
  import { invoke, SeelenCommand } from "@seelen-ui/lib";
  import type { Memory } from "@seelen-ui/lib/types";
  import { deskState } from "../state.svelte.ts";
  import { locale, tr } from "../i18n.ts";
  import { cpuPercent, gpuPercent, memPercent, memText } from "./stats.ts";

  let cpu = $state<number | null>(null);
  let mem = $state<Memory | null>(null);
  let gpu = $state<number | null>(null);
  let brand = $state("");
  let gpuName = $state("");

  const size = $derived(deskState.item?.size || "s");

  async function poll() {
    const [cores, memory, gpus] = await Promise.all([
      invoke(SeelenCommand.GetSystemCores).catch(() => []),
      invoke(SeelenCommand.GetSystemMemory).catch(() => null),
      invoke(SeelenCommand.GetSystemGpus).catch(() => []),
    ]);
    cpu = cpuPercent(cores);
    mem = memory;
    gpu = gpuPercent(gpus);
    brand = cores[0]?.brand?.trim() ?? "";
    gpuName = gpus.toSorted((a, b) => b.usage - a.usage)[0]?.name ?? "";
  }

  $effect(() => {
    poll();
    const t = setInterval(poll, 3000);
    return () => clearInterval(t);
  });

  const rows = $derived(
    [
      { key: "cpu", short: tr("sys_cpu_s"), long: tr("sys_cpu"), v: cpu, sub: brand },
      { key: "mem", short: tr("sys_mem_s"), long: tr("sys_mem"), v: memPercent(mem), sub: memText(mem, locale, tr("gb")) },
      { key: "gpu", short: tr("sys_gpu_s"), long: tr("sys_gpu"), v: gpu, sub: gpuName },
    ].filter((r) => r.v !== null) as { key: string; short: string; long: string; v: number; sub: string }[],
  );

  // кольцо: длина окружности r=40 → 251.3
  const C = 2 * Math.PI * 40;
</script>

{#if size === "s"}
  <div class="bars">
    <div class="title">{tr("sys_title")}</div>
    {#each rows as r (r.key)}
      <div class="bar">
        <div class="lbl"><span>{r.short}</span><b>{Math.round(r.v)}%</b></div>
        <div class="track"><div class="fill" style="width: {r.v}%"></div></div>
      </div>
    {/each}
  </div>
{:else}
  <div class="rings" data-size={size}>
    {#each rows as r (r.key)}
      <div class="ring">
        <svg viewBox="0 0 100 100">
          <circle class="bg" cx="50" cy="50" r="40" />
          <circle
            class="fg"
            cx="50"
            cy="50"
            r="40"
            stroke-dasharray="{(C * r.v) / 100} {C}"
            transform="rotate(-90 50 50)"
          />
          <text x="50" y="50">{Math.round(r.v)}%</text>
        </svg>
        {#if size === "l"}
          <div class="info">
            <div class="name">{r.long}</div>
            {#if r.sub}<div class="sub" title={r.sub}>{r.sub}</div>{/if}
          </div>
        {:else}
          <div class="name">{r.short}</div>
        {/if}
      </div>
    {/each}
  </div>
{/if}

<style>
  .bars {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    min-height: 0;
  }

  .title {
    font-size: calc((clamp(11px, min(10cqh, 7cqw), 22px)) * var(--w-ts, 1));
    font-weight: 700;
  }

  .bar {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .lbl {
    display: flex;
    justify-content: space-between;
    font-size: calc((clamp(10px, min(9cqh, 6.5cqw), 20px)) * var(--w-ts, 1));
    font-weight: 600;
    color: var(--w-fg2);
    font-variant-numeric: tabular-nums;
  }

  .lbl b {
    color: var(--w-fg);
  }

  .track {
    height: max(4px, 4cqh);
    border-radius: 99px;
    background: var(--w-key);
    overflow: hidden;
  }

  .fill {
    height: 100%;
    border-radius: inherit;
    background: var(--w-solid);
    transition: width 0.6s ease;
  }

  .rings {
    flex: 1;
    display: flex;
    justify-content: space-around;
    align-items: center;
    gap: 4cqw;
    min-height: 0;
  }

  .ring {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }

  .ring svg {
    width: min(100%, 62cqh);
    aspect-ratio: 1;
  }

  /* большой — три строки: кольцо слева, название и подробности справа */
  .rings[data-size="l"] {
    flex-direction: column;
    align-items: stretch;
    gap: 3cqh;
  }

  .rings[data-size="l"] .ring {
    flex-direction: row;
    gap: 6cqw;
    min-height: 0;
  }

  .rings[data-size="l"] .ring svg {
    width: auto;
    height: min(100%, 26cqh);
    flex: none;
  }

  .info {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .rings[data-size="l"] .name {
    font-size: calc((clamp(11px, 5cqh, 22px)) * var(--w-ts, 1));
    color: var(--w-fg);
  }

  .ring .bg {
    fill: none;
    stroke: var(--w-key);
    stroke-width: 10;
  }

  .ring .fg {
    fill: none;
    stroke: var(--w-solid);
    stroke-width: 10;
    stroke-linecap: round;
    transition: stroke-dasharray 0.6s ease;
  }

  .ring text {
    fill: var(--w-fg);
    font-size: 22px;
    font-weight: 700;
    text-anchor: middle;
    dominant-baseline: central;
    font-variant-numeric: tabular-nums;
  }

  .name {
    font-size: calc((clamp(10px, min(9cqh, 4.5cqw), 20px)) * var(--w-ts, 1));
    font-weight: 700;
    color: var(--w-fg2);
  }

  .sub {
    max-width: 100%;
    font-size: calc((clamp(9px, 3.8cqh, 16px)) * var(--w-ts, 1));
    font-weight: 600;
    color: var(--w-fg2);
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
</style>
