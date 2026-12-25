<script lang="ts">
  // Подоконник 6.1.4: «Интернет» на рабочем столе (просили в группе) — скорость загрузки и отдачи сейчас
  // и график за последние пару минут. Берём самый быстрый адаптер (с VPN трафик не считается дважды).
  import { invoke, SeelenCommand } from "@seelen-ui/lib";
  import { deskState } from "../state.svelte.ts";
  import { locale, tr } from "../i18n.ts";
  import { netRates, pushHistory, sparkPath, speed } from "./stats.ts";

  let down = $state<number[]>([]);
  let up = $state<number[]>([]);

  const size = $derived(deskState.layout);
  const units = $derived([tr("kbit"), tr("mbit"), tr("gbit")] as [string, string, string]);

  async function poll() {
    const list = await invoke(SeelenCommand.GetSystemNetwork).catch(() => []);
    const r = netRates(list);
    down = pushHistory(down, r.down);
    up = pushHistory(up, r.up);
  }

  $effect(() => {
    poll();
    const t = setInterval(poll, 3000);
    return () => clearInterval(t);
  });

  const now = (list: number[]) => speed(list.at(-1) ?? 0, locale, units);
  const d = $derived(now(down));
  const u = $derived(now(up));
</script>

<div class="net" data-size={size}>
  <div class="title">{tr("net_title")}</div>
  <div class="cols">
    <div class="col">
      <div class="lbl">↓ {size === "s" ? "" : tr("net_down")}</div>
      <div class="v"><b>{d[0]}</b> <span>{d[1]}</span></div>
      {#if size !== "s"}
        <svg class="spark" viewBox="0 0 100 30" preserveAspectRatio="none">
          <path d={sparkPath(down, 100, 30)} />
        </svg>
      {/if}
    </div>
    <div class="col up">
      <div class="lbl">↑ {size === "s" ? "" : tr("net_up")}</div>
      <div class="v"><b>{u[0]}</b> <span>{u[1]}</span></div>
      {#if size !== "s"}
        <svg class="spark" viewBox="0 0 100 30" preserveAspectRatio="none">
          <path d={sparkPath(up, 100, 30)} />
        </svg>
      {/if}
    </div>
  </div>
  {#if size === "s"}
    <svg class="spark" viewBox="0 0 100 30" preserveAspectRatio="none">
      <path d={sparkPath(down, 100, 30)} />
    </svg>
  {/if}
</div>

<style>
  .net {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 2cqh;
  }

  .title {
    font-size: min(calc((clamp(11px, min(10cqh, 7cqw), 22px)) * var(--w-ts, 1)), 13cqh, 10cqw);
    font-weight: 700;
  }

  .net[data-size="l"] .title {
    font-size: min(calc((clamp(11px, 5.5cqh, 24px)) * var(--w-ts, 1)), 6.5cqh);
  }

  .cols {
    display: flex;
    flex-direction: column;
    gap: 2cqh;
  }

  .net:not([data-size="s"]) .cols {
    flex: 1;
    flex-direction: row;
    gap: 6cqw;
    min-height: 0;
  }

  .net[data-size="l"] .cols {
    flex-direction: column;
    gap: 4cqh;
  }

  .col {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }

  .net[data-size="s"] .col {
    flex-direction: row;
    align-items: baseline;
    gap: 6px;
  }

  .lbl {
    font-size: min(calc((clamp(10px, min(9cqh, 6.5cqw), 20px)) * var(--w-ts, 1)), 11cqh, 9cqw);
    font-weight: 700;
    color: var(--w-fg2);
    white-space: nowrap;
  }

  .net[data-size="l"] .lbl {
    font-size: min(calc((clamp(10px, 4.4cqh, 20px)) * var(--w-ts, 1)), 5.2cqh);
  }

  .v {
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }

  .v b {
    font-size: min(calc((min(20cqh, 13cqw)) * var(--w-ts, 1)), 22cqh, 16cqw);
    font-weight: 700;
    letter-spacing: -0.02em;
  }

  .net:not([data-size="s"]) .v b {
    font-size: min(calc((min(22cqh, 8cqw)) * var(--w-ts, 1)), 24cqh, 8.4cqw);
  }

  .net[data-size="m"] .v span {
    font-size: min(calc((clamp(9px, min(8cqh, 5.5cqw), 18px)) * var(--w-ts, 1)), 9cqh, 5cqw);
  }

  .net[data-size="l"] .v b {
    font-size: min(calc((min(10cqh, 14cqw)) * var(--w-ts, 1)), 12cqh);
  }

  .v span {
    font-size: min(calc((clamp(9px, min(8cqh, 5.5cqw), 18px)) * var(--w-ts, 1)), 9cqh, 7cqw);
    font-weight: 600;
    color: var(--w-fg2);
  }

  .net[data-size="l"] .v span {
    font-size: min(calc((clamp(9px, 4cqh, 18px)) * var(--w-ts, 1)), 5cqh);
  }

  .up .v b {
    color: var(--w-fg2);
  }

  .spark {
    flex: 1;
    min-height: 12px;
    width: 100%;
    overflow: visible;
  }

  .spark path {
    fill: none;
    stroke: var(--w-solid);
    stroke-width: 2;
    stroke-linejoin: round;
    stroke-linecap: round;
    vector-effect: non-scaling-stroke;
  }

  .up .spark path {
    stroke: var(--w-fg3);
  }
</style>
