<script lang="ts">
  // слой поверх обоев: синеватая ночь, тёплый закат, звёзды, вспышка молнии
  import { tod } from "./tod.svelte.ts";

  let { paused = false }: { paused?: boolean } = $props();

  let canvas = $state<HTMLCanvasElement>();
  let flash = $state(0);
  let flashFast = $state(false);

  const on = $derived(tod.value.on);
  const night = $derived(on ? tod.value.night : 0);
  const warm = $derived(on ? tod.value.warm : 0);
  const starsOn = $derived(on && night >= 0.05 && !paused);

  // вспышка: два всполоха
  let lastFlash = tod.flashes;
  $effect(() => {
    const n = tod.flashes;
    if (n === lastFlash) return;
    lastFlash = n;
    if (!on || paused) return;
    const timers: number[] = [];
    flashFast = true;
    flash = 0.55;
    timers.push(setTimeout(() => ((flashFast = false), (flash = 0)), 70));
    timers.push(setTimeout(() => ((flashFast = true), (flash = 0.35)), 220));
    timers.push(setTimeout(() => ((flashFast = false), (flash = 0)), 270));
    return () => timers.forEach(clearTimeout);
  });

  // звёзды мерцают
  $effect(() => {
    if (!starsOn || !canvas) return;
    const cv = canvas;
    const cx = cv.getContext("2d");
    if (!cx) return;
    let stars: number[][] = [];
    const size = () => {
      const d = devicePixelRatio || 1;
      cv.width = cv.clientWidth * d;
      cv.height = cv.clientHeight * d;
      stars = [];
      for (let i = 0; i < 140; i++) {
        stars.push([Math.random(), Math.pow(Math.random(), 1.4), Math.random() * 6.28, 0.4 + Math.random() * 1.3]);
      }
    };
    size();
    const ro = new ResizeObserver(size);
    ro.observe(cv);
    let tm = 0;
    const draw = () => {
      const w = cv.width, h = cv.height, t = performance.now() / 1000, d = devicePixelRatio || 1;
      cx.clearRect(0, 0, w, h);
      cx.fillStyle = "#fff";
      for (const s of stars) {
        cx.globalAlpha = 0.35 + 0.65 * Math.abs(Math.sin(t * 0.9 + s[2]!));
        cx.beginPath();
        cx.arc(s[0]! * w, s[1]! * h, s[3]! * d, 0, 6.283);
        cx.fill();
      }
      tm = setTimeout(draw, 120);
    };
    draw();
    return () => {
      clearTimeout(tm);
      ro.disconnect();
    };
  });
</script>

<div class="tod night" style:opacity={(night * 0.55).toFixed(3)}></div>
<div class="tod warm" style:opacity={(warm * 0.9).toFixed(3)}></div>
<canvas class="tod stars" bind:this={canvas} style:opacity={starsOn ? (night * 0.55).toFixed(3) : 0}></canvas>
<div class="tod flash" class:fast={flashFast} style:opacity={flash}></div>

<style>
  .tod {
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: 3;
    transition: opacity 5s;
  }

  .night {
    background: #22306e;
    mix-blend-mode: multiply;
  }

  .warm {
    background: linear-gradient(to top, rgba(255, 110, 40, 0.6), rgba(255, 150, 80, 0.28) 45%, rgba(255, 170, 120, 0) 80%);
    mix-blend-mode: soft-light;
  }

  .stars {
    width: 100%;
    height: 42%;
    -webkit-mask-image: linear-gradient(#000, transparent);
    mask-image: linear-gradient(#000, transparent);
  }

  .flash {
    background: #e4ecff;
    mix-blend-mode: screen;
    z-index: 4;
    transition: opacity 0.4s;
  }

  .flash.fast {
    transition: none;
  }
</style>
