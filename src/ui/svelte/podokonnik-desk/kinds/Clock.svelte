<script lang="ts">
  import { onMount } from "svelte";
  import { locale } from "../i18n.ts";

  let now = $state(new Date());

  onMount(() => {
    const t = setInterval(() => (now = new Date()), 1000);
    return () => clearInterval(t);
  });

  const hm = $derived(now.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" }));
  const sec = $derived(String(now.getSeconds()).padStart(2, "0"));
  const date = $derived(now.toLocaleDateString(locale, { weekday: "long", day: "numeric", month: "long" }));
</script>

<div class="clock">
  <div class="clock-time">
    <span>{hm}</span><span class="clock-sec">{sec}</span>
  </div>
  <div class="clock-date">{date}</div>
</div>

<style>
  .clock {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    container-type: size;
  }

  .clock-time {
    font-size: min(42cqh, 24cqw);
    font-weight: 300;
    line-height: 1;
    font-variant-numeric: tabular-nums;
    display: flex;
    align-items: baseline;
    gap: 0.12em;
  }

  .clock-sec {
    font-size: 0.35em;
    color: var(--desk-fg-soft);
  }

  .clock-date {
    margin-top: 6px;
    font-size: min(12cqh, 7cqw);
    color: var(--desk-fg-soft);
    text-transform: capitalize;
  }
</style>
