<script lang="ts">
  import { deskState } from "../state.svelte.ts";
  import { locale } from "../i18n.ts";

  let now = $state(new Date());

  const analog = $derived(deskState.item?.variant === "analog");
  // секундная стрелка — у стрелочных
  const seconds = $derived(analog);

  // 6.1.4: цифровым часам незачем просыпаться каждую секунду — будим ровно к смене минуты
  // (стрелочным с секундной стрелкой — раз в секунду, без неё — раз в 10 секунд)
  $effect(() => {
    const step = seconds ? 1000 : analog ? 10_000 : 60_000;
    let t: ReturnType<typeof setTimeout>;
    const tick = () => {
      // время берём в локальную переменную: если читать `now` внутри эффекта, эффект подпишется на него
      // и, записав `now`, перезапустит сам себя — бесконечный цикл (effect_update_depth_exceeded в 6.1.4)
      const d = new Date();
      now = d;
      const wait = step - (d.getTime() % step) + 15;
      t = setTimeout(tick, wait);
    };
    tick();
    return () => clearTimeout(t);
  });
  const time = $derived(now.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" }));
  const weekday = $derived(now.toLocaleDateString(locale, { weekday: "long" }));
  const date = $derived(now.toLocaleDateString(locale, { day: "numeric", month: "long" }));

  // углы стрелок, в градусах
  const sec = $derived(now.getSeconds() * 6);
  const min = $derived(now.getMinutes() * 6 + now.getSeconds() * 0.1);
  const hour = $derived((now.getHours() % 12) * 30 + now.getMinutes() * 0.5);
</script>

{#if analog}
  <div class="analog">
    <svg viewBox="0 0 200 200">
      <circle class="face" cx="100" cy="100" r="96" />
      {#each Array.from({ length: 12 }, (_, i) => i) as i (i)}
        <line
          class="tick"
          class:major={i % 3 === 0}
          x1="100"
          y1={i % 3 === 0 ? 14 : 16}
          x2="100"
          y2={i % 3 === 0 ? 34 : 28}
          transform="rotate({i * 30} 100 100)"
        />
      {/each}
      <line class="hand hour" x1="100" y1="108" x2="100" y2="54" transform="rotate({hour} 100 100)" />
      <line class="hand min" x1="100" y1="110" x2="100" y2="30" transform="rotate({min} 100 100)" />
      {#if seconds}
        <line class="hand sec" x1="100" y1="118" x2="100" y2="24" transform="rotate({sec} 100 100)" />
      {/if}
      <circle class="pin" cx="100" cy="100" r="5" />
    </svg>
  </div>
{:else}
  <div class="digital">
    <div class="day">{weekday}</div>
    <div class="time">{time}</div>
    <div class="date">{date}</div>
  </div>
{/if}

<style>
  .analog {
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    /* у маленького виджета циферблат — почти на всю плитку */
    margin: calc(-1 * clamp(4px, 4cqmin, 12px));
  }

  .analog svg {
    width: 100%;
    height: 100%;
  }

  .face {
    fill: var(--w-key);
  }

  .tick {
    stroke: var(--w-fg3);
    stroke-width: 4;
    stroke-linecap: round;
  }

  .tick.major {
    stroke: var(--w-fg2);
    stroke-width: 6;
  }

  .hand {
    stroke-linecap: round;
  }

  .hour {
    stroke: var(--w-fg);
    stroke-width: 9;
  }

  .min {
    stroke: var(--w-fg);
    stroke-width: 6;
  }

  .sec {
    stroke: var(--w-solid);
    stroke-width: 2.5;
  }

  .pin {
    fill: var(--w-solid);
    stroke: var(--w-on);
    stroke-width: 2;
  }

  .digital {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 0.2cqh;
  }

  .day {
    font-size: min(calc((clamp(11px, min(11cqh, 7cqw), 30px)) * var(--w-ts, 1)), 14cqh, 11cqw);
    font-weight: 700;
    color: var(--w-fg2);
    text-transform: capitalize;
  }

  .time {
    /* крупный текст не должен вылезать за плитку: дальше этого не растёт */
    font-size: min(calc((min(48cqh, 27cqw)) * var(--w-ts, 1)), 52cqh, 29cqw);
    font-weight: 700;
    line-height: 0.95;
    letter-spacing: -0.02em;
    font-variant-numeric: tabular-nums;
  }

  .date {
    font-size: min(calc((clamp(11px, min(11cqh, 7cqw), 30px)) * var(--w-ts, 1)), 14cqh, 11cqw);
    font-weight: 600;
    color: var(--w-fg2);
  }
</style>
