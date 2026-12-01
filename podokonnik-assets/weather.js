(() => {
  const hero = document.querySelector('.hero');
  const canvas = document.querySelector('.particles');
  const context = canvas.getContext('2d');
  const backdrop = document.querySelector('.hero-backdrop');
  const art = [...backdrop.querySelectorAll('[data-art]')];
  const controls = [...hero.querySelectorAll('[data-set-season]')];
  const hint = document.querySelector('#season-status');
  const toggle = document.querySelector('.animation-toggle');
  const readable = [...hero.querySelectorAll('#hero-title, .lede, .actions a, .hero-meta, .season-demo')];
  const motion = matchMedia('(prefers-reduced-motion: reduce)');
  const canHover = matchMedia('(hover: hover) and (pointer: fine)');

  const themes = {
    winter: { hint: 'Нажмите на небо, чтобы поднять вихрь снежинок.', still: 'Зима · снегопад', count: 142, size: 4, fall: 55, wind: 17, sway: 18, force: 155, colors: ['#eaf8ff', '#a7d9ff', '#ffffff'], draw: drawSnow },
    spring: { hint: 'Нажмите на небо, чтобы подхватить лепестки сакуры.', still: 'Весна · лепестки сакуры', count: 88, size: 9, fall: 36, wind: -26, sway: 32, force: 210, colors: ['#f6a0c0', '#ffcbdb', '#d270a3', '#ffe4ec'], draw: drawPetal },
    summer: { hint: 'Наведите курсор или нажмите на небо, чтобы приманить светлячков.', still: 'Лето · светлячки', count: 78, size: 3, fall: -12, wind: 3, sway: 26, force: -190, colors: ['#e4ffa0', '#c5fb70', '#ffe7a0'], draw: drawFirefly },
    autumn: { hint: 'Нажмите на небо, чтобы разогнать кленовые листья.', still: 'Осень · листопад', count: 77, size: 13, fall: 48, wind: 64, sway: 43, force: 290, colors: ['#f3aa50', '#dd7451', '#fbd18a', '#b64b45', '#ffd48f'], draw: drawLeaf },
  };

  let season = 'winter';
  let theme = themes.winter;
  let particles = [];
  let bursts = [];
  let quietZones = [];
  let width = 0;
  let height = 0;
  let time = 0;
  let age = 0;
  let pointer = null;
  let visible = true;
  let paused = false;
  let frame = 0;
  let lastFrame = 0;

  const light = document.createElement('canvas');
  light.width = light.height = 36;
  const lightContext = light.getContext('2d');
  if (lightContext) {
    const glow = lightContext.createRadialGradient(18, 18, 0, 18, 18, 18);
    glow.addColorStop(0, '#e4ff91');
    glow.addColorStop(.18, '#cbfd6ba2');
    glow.addColorStop(.52, '#a8ec412e');
    glow.addColorStop(1, '#a8ec4100');
    lightContext.fillStyle = glow;
    lightContext.fillRect(0, 0, 36, 36);
  }

  function loadArt(layer) {
    if (layer.dataset.src && !layer.hasAttribute('src')) layer.src = layer.dataset.src;
    return (layer.querySelector('img') ?? layer).decode();
  }

  async function showArt(next) {
    const layer = art.find(item => item.dataset.art === next);
    try {
      await loadArt(layer);
    } catch {
      return;
    }
    if (next !== season) return;
    for (const item of art) item.toggleAttribute('data-active', item === layer);
  }

  function preheatArt() {
    for (const layer of art.slice(1)) loadArt(layer).catch(() => {});
  }

  function drawSnow(particle, angle, opacity) {
    context.globalAlpha = opacity;
    context.fillStyle = particle.color;
    context.beginPath();
    if (particle.radius < 1.9 || particle.depth < .55) {
      context.arc(0, 0, particle.radius * .7, 0, Math.PI * 2);
      context.fill();
      return;
    }
    context.rotate(angle * .34);
    context.strokeStyle = particle.color;
    context.lineWidth = .65 + particle.depth * .31;
    for (let arm = 0; arm < 6; arm++) {
      const r = particle.radius * 1.28;
      context.moveTo(0, 0);
      context.lineTo(0, r);
      context.moveTo(-r * .28, r * .48);
      context.lineTo(0, r * .72);
      context.lineTo(r * .28, r * .48);
      context.rotate(Math.PI / 3);
    }
    context.stroke();
  }

  function drawPetal(particle, angle, opacity) {
    context.globalAlpha = opacity;
    context.rotate(angle);
    context.scale(particle.radius, particle.radius * (.52 + .38 * Math.abs(Math.cos(angle * 1.4))));
    context.fillStyle = particle.color;
    context.beginPath();
    context.moveTo(-.94, .27);
    context.bezierCurveTo(-.62, -.7, .31, -.88, .82, -.73);
    context.quadraticCurveTo(1.07, -.62, .78, -.2);
    context.quadraticCurveTo(1.28, -.17, .88, .34);
    context.quadraticCurveTo(.18, 1, -.94, .27);
    context.fill();
  }

  function drawFirefly(particle, angle, opacity) {
    const pulse = .21 + .79 * (.5 + .5 * Math.sin(angle * 2.4)) ** 2;
    const halo = particle.radius * (3.8 + 2.4 * pulse);
    context.globalAlpha = opacity * pulse;
    context.drawImage(light, -halo, -halo, halo * 2, halo * 2);
    context.fillStyle = particle.color;
    context.beginPath();
    context.arc(0, 0, particle.radius * .52, 0, Math.PI * 2);
    context.fill();
  }

  const maple = [[0, -1], [.19, -.45], [.56, -.66], [.47, -.2], [.91, -.3], [.67, -.02], [.86, .13], [.36, .38], [.31, .61], [.05, .53], [0, .94], [-.07, .94], [-.04, .54], [-.37, .61], [-.32, .37], [-.89, .14], [-.69, -.02], [-.91, -.29], [-.47, -.19], [-.56, -.65], [-.2, -.43]];

  function drawLeaf(particle, angle, opacity) {
    context.globalAlpha = opacity;
    context.rotate(angle);
    context.scale(particle.radius * (.48 + .52 * Math.abs(Math.cos(angle))), particle.radius);
    context.fillStyle = particle.color;
    context.beginPath();
    context.moveTo(...maple[0]);
    for (const [x, y] of maple) context.lineTo(x, y);
    context.closePath();
    context.fill();
    context.strokeStyle = '#471d23a0';
    context.lineWidth = .055;
    context.beginPath();
    context.moveTo(0, .54);
    context.lineTo(0, -.65);
    context.moveTo(-.56, .03);
    context.lineTo(0, .36);
    context.lineTo(.56, .03);
    context.stroke();
  }

  function makeParticle() {
    const depth = .27 + Math.random() * .73;
    return {
      x: Math.random() * width,
      y: Math.random() * height,
      radius: .65 + theme.size * depth ** 1.7,
      depth,
      phase: Math.random() * Math.PI * 2,
      spin: (.25 + Math.random() * .75) * (Math.random() < .5 ? -1 : 1),
      color: theme.colors[Math.floor(Math.random() * theme.colors.length)],
      vx: 0,
      vy: 0,
    };
  }

  function measureQuietZones() {
    const { left, top } = canvas.getBoundingClientRect();
    quietZones = readable.map(element => {
      const box = element.getBoundingClientRect();
      return { left: box.left - left, top: box.top - top, right: box.right - left, bottom: box.bottom - top };
    });
  }

  function gapFromCopy(x, y) {
    let gap = Infinity;
    for (const box of quietZones) {
      const dx = Math.max(box.left - x, x - box.right, 0);
      const dy = Math.max(box.top - y, y - box.bottom, 0);
      gap = Math.min(gap, Math.max(dx, dy));
    }
    return gap;
  }

  function releaseWeather(x, y) {
    if (gapFromCopy(x, y) < 8) return;
    const count = width < 620 ? 10 : 16;
    const phase = Math.random() * Math.PI * 2;
    bursts = bursts.slice(-48);
    for (let index = 0; index < count; index++) {
      const particle = makeParticle();
      const angle = phase + index * Math.PI * 2 / count;
      const speed = 60 + Math.random() * 210;
      particle.x = x;
      particle.y = y;
      particle.vx = Math.cos(angle) * speed;
      particle.vy = Math.sin(angle) * speed - 26;
      particle.life = particle.duration = .55 + Math.random() * .55;
      bursts.push(particle);
    }
  }

  function moveParticle(particle, delta, cursor, wake) {
    const { phase, depth } = particle;
    const drag = Math.exp(-delta * 2.65);
    particle.vx *= drag;
    particle.vy *= drag;
    if (cursor && delta) {
      const dx = particle.x - cursor.x;
      const dy = particle.y - cursor.y;
      const range = season === 'summer' ? 265 : 130;
      const distance = Math.hypot(dx, dy);
      if (distance < range) {
        const weight = (1 - distance / range) ** .75;
        const push = theme.force * weight / Math.max(distance, 25);
        particle.vx += (dx * push + cursor.vx * wake * .12 * weight) * delta;
        particle.vy += (dy * push + cursor.vy * wake * .12 * weight) * delta;
      }
    }

    const wave = Math.sin(time * (1.15 + depth) + phase);
    particle.x += ((theme.wind + wave * theme.sway) * depth + particle.vx) * delta;
    particle.y += ((theme.fall + wave * 10) * depth + particle.vy) * delta;
    if (particle.y > height + 20) particle.y = -20;
    if (particle.y < -20) particle.y = height + 20;
    if (particle.x < -20) particle.x = width + 20;
    if (particle.x > width + 20) particle.x = -20;
  }

  function drawParticle(particle, opacity) {
    const reach = particle.radius * (season === 'summer' ? 6.2 : 1.65);
    const clear = Math.min(1, Math.max(0, (gapFromCopy(particle.x, particle.y) - reach - 3) / 25));
    if (!clear) return;
    context.save();
    context.translate(particle.x, particle.y);
    theme.draw(particle, particle.phase + time * particle.spin, opacity * clear * (.35 + particle.depth * .5));
    context.restore();
  }

  function paint(delta) {
    if (!context) return;
    time += delta;
    age += delta;
    const now = performance.now();
    const cursor = pointer && now < pointer.until ? pointer : null;
    const wake = cursor ? Math.max(0, 1 - (now - cursor.stamp) / 170) : 0;
    context.clearRect(0, 0, width, height);
    const haloRadius = cursor ? Math.min(92, gapFromCopy(cursor.x, cursor.y) - 4) : 0;
    if (haloRadius > 8 && season === 'summer' && !paused && !motion.matches) {
      const glow = context.createRadialGradient(cursor.x, cursor.y, 0, cursor.x, cursor.y, haloRadius);
      glow.addColorStop(0, '#d7ffa73d');
      glow.addColorStop(1, '#d7ffa700');
      context.fillStyle = glow;
      context.fillRect(cursor.x - haloRadius, cursor.y - haloRadius, haloRadius * 2, haloRadius * 2);
    }
    const fade = motion.matches || paused ? 1 : Math.min(1, .27 + age * 1.4);
    for (const particle of particles) {
      moveParticle(particle, delta, cursor, wake);
      drawParticle(particle, fade);
    }
    bursts = bursts.filter(particle => {
      particle.life -= delta;
      if (particle.life <= 0) return false;
      moveParticle(particle, delta, null, 0);
      drawParticle(particle, Math.min(1, 2.1 * particle.life / particle.duration));
      return true;
    });
  }

  function animate(now) {
    paint(lastFrame ? Math.min((now - lastFrame) / 1000, .045) : 0);
    lastFrame = now;
    frame = requestAnimationFrame(animate);
  }

  function refresh() {
    cancelAnimationFrame(frame);
    lastFrame = 0;
    toggle.hidden = !context || motion.matches;
    hint.textContent = motion.matches ? theme.still : theme.hint;
    if (context) measureQuietZones();
    if (context && !paused && !motion.matches && visible && !document.hidden) frame = requestAnimationFrame(animate);
    else paint(0);
  }

  function scatter() {
    age = 0;
    bursts = [];
    const density = Math.max(.49, Math.min(1.18, width / 1100));
    particles = Array.from({ length: Math.round(theme.count * density) }, makeParticle);
    refresh();
  }

  function steer(event, tap = false) {
    if (paused || motion.matches || (!tap && event.pointerType === 'touch')) return;
    const bounds = canvas.getBoundingClientRect();
    const x = event.clientX - bounds.left;
    const y = event.clientY - bounds.top;
    const now = performance.now();
    const interval = pointer ? Math.max(16, now - pointer.stamp) : 0;
    const speed = amount => Math.max(-500, Math.min(500, amount / interval * 1000));
    pointer = { x, y, vx: interval ? speed(x - pointer.x) : 0, vy: interval ? speed(y - pointer.y) : 0, stamp: now, until: event.pointerType === 'touch' ? now + 1100 : Infinity };
    if (tap) releaseWeather(x, y);
    if (canHover.matches) {
      backdrop.style.setProperty('--pan-x', `${(x / width - .5) * -23}px`);
      backdrop.style.setProperty('--pan-y', `${(y / height - .5) * -15}px`);
    }
  }

  function clearPointer() {
    pointer = null;
    backdrop.style.removeProperty('--pan-x');
    backdrop.style.removeProperty('--pan-y');
  }

  if (context) {
    toggle.addEventListener('click', () => {
      paused = !paused;
      toggle.setAttribute('aria-pressed', String(paused));
      toggle.title = paused ? 'Возобновить анимацию' : 'Пауза анимации';
      refresh();
    });
    new ResizeObserver(([entry]) => {
      ({ width, height } = entry.contentRect);
      const scale = Math.min(devicePixelRatio || 1, 1.65);
      canvas.width = Math.round(width * scale);
      canvas.height = Math.round(height * scale);
      context.setTransform(scale, 0, 0, scale, 0, 0);
      scatter();
    }).observe(canvas);
    document.fonts.ready.then(measureQuietZones);
    new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      refresh();
    }).observe(canvas);
    hero.addEventListener('pointermove', event => steer(event), { passive: true });
    hero.addEventListener('pointerdown', event => {
      if (!event.target.closest('button, a')) steer(event, true);
    }, { passive: true });
    hero.addEventListener('pointerleave', event => {
      if (event.pointerType !== 'touch') clearPointer();
    });
    motion.addEventListener('change', () => { clearPointer(); refresh(); });
    document.addEventListener('visibilitychange', refresh);
  }

  for (const control of controls) {
    control.addEventListener('click', () => {
      const next = control.dataset.setSeason;
      if (season === next) return;
      season = next;
      theme = themes[next];
      hero.dataset.season = next;
      document.documentElement.dataset.season = next;
      for (const button of controls) button.setAttribute('aria-pressed', String(button === control));
      showArt(next);
      scatter();
    });
  }

  loadArt(art[0]).catch(() => {}).then(() => {
    if ('requestIdleCallback' in window) window.requestIdleCallback(preheatArt, { timeout: 1800 });
    else setTimeout(preheatArt, 0);
  });
})();
