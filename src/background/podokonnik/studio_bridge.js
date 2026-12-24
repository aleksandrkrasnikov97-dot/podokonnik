/*pk-studio-bridge3*/
// Подоконник 6.1.4: мост между программой и обоями из Студии. Вставляется в страницу обоев ПЕРЕД podscene.js.
//  • курсор: программа присылает его в долях монитора (мышь до обоев под значками не доходит);
//  • пауза и звук: движок ждёт их от окна Подоконника 5, а здесь они приходят обычным сообщением — раньше терялись,
//    и закрытые окнами обои продолжали рисоваться;
//  • кадры: движок перерисовывал весь экран 60+ раз в секунду, даже если в обоях одна неподвижная картинка.
//    Теперь: есть движение — до 60 кадров, картинка только следит за мышью — кадры, пока едет, иначе — раз в секунду;
//  • память: если в обоях вообще ничего не меняется, оставляем снимок сцены, а движок и видеопамять отпускаем.
(function () {
  if (window.__pkBridge3) return;
  window.__pkBridge3 = 1;
  var HEAVY = { video: 1, gif: 1, sprite: 1, particles: 1, sound: 1 };
  var follow = 1;
  var paused = false;
  var wantPause = false;
  // пока сцена грузится — рисуем как обычно: иначе на паузе остался бы пустой экран
  var warmUntil = performance.now() + 4000;
  var wakeUntil = 0;
  var alive = true;
  var chases = 0;
  var seconds = false;
  // ни движения, ни слежения за мышью, ни часов: картинка всегда одна и та же
  var still = false;
  var frozen = false;

  /** что в сцене движется само, а что — только за мышью */
  function look(scene) {
    alive = false;
    chases = 0;
    seconds = false;
    var clock = false;
    var layers = (scene && scene.layers) || null;
    if (!layers) {
      alive = true; // формат незнакомый — ничего не урезаем
      return;
    }
    for (var i = 0; i < layers.length; i++) {
      var l = layers[i];
      if (l.visible === false && l.type !== "group") continue;
      var m = l.motion || {};
      var fx = (l.effects || []).some(function (e) {
        return e && e.on;
      });
      if (HEAVY[l.type] || l.anim || l.clip || fx || m.sway || m.spin || m.pulse) alive = true;
      if (l.type === "text" && l.bind === "timeSec") seconds = true;
      if (l.type === "text" && l.bind && l.bind !== "none") clock = true;
      if (m.depth || m.follow) {
        // сколько слой догоняет курсор: тот же расчёт сглаживания, что в движке
        var b = 0.005 + (1 - (m.smooth || 0) / 100) * 0.295;
        chases = Math.max(chases, Math.min(20000, (Math.log(0.001) / Math.log(1 - b) / 60) * 1000));
      }
    }
    still = !alive && !chases && !clock;
  }
  if (window.PODSCENE) look(window.PODSCENE);

  // ------------------------------------------------ кадры
  var raf = window.requestAnimationFrame.bind(window);
  var caf = window.cancelAnimationFrame.bind(window);
  var queue = new Map();
  var nextId = 1;
  var frame = 0;
  var timer = 0;
  var last = 0;

  function gap(now) {
    if (now < warmUntil || alive || now < wakeUntil) return 0;
    return seconds ? 250 : 1000;
  }
  function plan() {
    if (frame || timer || !queue.size || paused || frozen) return;
    var now = performance.now();
    var wait = gap(now) - (now - last);
    if (wait > 20) {
      timer = setTimeout(function () {
        timer = 0;
        if (!paused) frame = raf(run);
      }, wait);
    } else frame = raf(run);
  }
  function run(t) {
    frame = 0;
    // на мониторах 120–240 Гц обоям хватает 60 кадров
    if (t - last < 14.5) {
      frame = raf(run);
      return;
    }
    last = t;
    var now = queue;
    queue = new Map();
    now.forEach(function (f) {
      try {
        f(t);
      } catch (e) {
        console.error(e);
      }
    });
    if (still && t > warmUntil) freeze();
    plan();
  }

  // ------------------------------------------------ снимок неподвижной сцены
  var calm = 0;
  /** картинки всех слоёв скачаны */
  function loaded() {
    var got = performance.getEntriesByType("resource").filter(function (r) {
      return r.responseEnd > 0;
    });
    return window.PODSCENE.layers.every(function (l) {
      if (!l.src || l.visible === false || /^(data|blob):/.test(l.src)) return true;
      var full = new URL(l.src, location.href).href;
      return got.some(function (r) {
        return r.name === full;
      });
    });
  }
  /** вызывать сразу после кадра: позже буфер холста уже пуст */
  function freeze() {
    if (frozen) return;
    // после загрузки последней картинки — ещё два кадра (секунда каждый), чтобы она точно попала на холст
    calm = loaded() ? calm + 1 : 0;
    if (calm < 3) return;
    var canvas = document.querySelector("canvas");
    if (!canvas || !canvas.width || !canvas.height) return;
    var w = canvas.width;
    var h = canvas.height;
    canvas.toBlob(function (blob) {
      if (!blob || frozen || canvas.width !== w || canvas.height !== h) return;
      var img = new Image();
      img.onload = function () {
        if (frozen || canvas.width !== w || canvas.height !== h) return;
        frozen = true;
        img.style.cssText = "position:fixed;inset:0;width:100%;height:100%;display:block";
        document.body.appendChild(img);
        tell({ cmd: "pause" });
        queue.clear();
        // снимок уже на экране — отпускаем движок
        raf(function () {
          raf(function () {
            var gl = canvas.getContext("webgl2") || canvas.getContext("webgl");
            var ext = gl && gl.getExtension("WEBGL_lose_context");
            if (ext) ext.loseContext();
            canvas.remove();
            canvas.width = canvas.height = 1;
          });
        });
      };
      img.src = URL.createObjectURL(blob);
    });
  }
  /** кадр нужен сейчас, а не через секунду */
  function wake() {
    if (timer) {
      clearTimeout(timer);
      timer = 0;
    }
    plan();
  }
  window.requestAnimationFrame = function (f) {
    var id = nextId++;
    queue.set(id, f);
    plan();
    return id;
  };
  window.cancelAnimationFrame = function (id) {
    queue.delete(id);
  };
  addEventListener("resize", function () {
    if (frozen) {
      // другой размер экрана — собираем сцену заново
      location.reload();
      return;
    }
    wakeUntil = Math.max(wakeUntil, performance.now() + 500);
    wake();
  });

  // ------------------------------------------------ пауза, звук, курсор
  var host = (window.__pkStudio = window.__pkStudio || new EventTarget());
  function tell(data) {
    host.dispatchEvent(new MessageEvent("message", { data: data }));
  }
  function applyPause() {
    if (paused === wantPause) return;
    if (wantPause && performance.now() < warmUntil) {
      setTimeout(applyPause, warmUntil - performance.now() + 20);
      return;
    }
    paused = wantPause;
    tell({ cmd: paused ? "pause" : "play" });
    if (paused) {
      if (frame) caf(frame);
      if (timer) clearTimeout(timer);
      frame = timer = 0;
    } else {
      wakeUntil = performance.now() + 500;
      wake();
    }
  }
  addEventListener("message", function (e) {
    var m = e.data;
    if (!m || typeof m !== "object") return;
    if (m.cmd === "pause" || m.cmd === "play") {
      wantPause = m.cmd === "pause";
      applyPause();
    } else if (m.cmd === "mute") {
      tell({ cmd: "mute", value: !!m.value });
    } else if (m.cmd === "mouse-follow") {
      var v = +m.value;
      follow = v >= 0 && v <= 2 ? v : 1;
    } else if (m.cmd === "mouse") {
      if (paused) return;
      var x = 0.5 + (m.x - 0.5) * follow;
      var y = 0.5 + (m.y - 0.5) * follow;
      document.dispatchEvent(
        new MouseEvent("mousemove", { clientX: x * innerWidth, clientY: y * innerHeight, bubbles: true }),
      );
      if (chases && !alive) {
        wakeUntil = performance.now() + chases;
        wake();
      }
    }
  });
})();
