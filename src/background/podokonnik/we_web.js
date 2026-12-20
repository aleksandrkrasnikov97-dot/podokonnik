/*pk-we-shim*//*v2*/(function () {
  // Подоконник 6.1.4: обои Wallpaper Engine типа «web» ждут от программы её JS-API: настройки из project.json
  // (wallpaperPropertyListener), звук компьютера (wallpaperRegisterAudioListener), сведения о музыке и мышь.
  // Без них такие обои часто не запускаются вовсе (вызов неизвестной функции роняет скрипт) или стоят
  // без часов и эквалайзера. Здесь — то же API; данные присылает Подоконник сообщениями.
  var PROPS = __PK_PROPS__;
  var post = function (m) { try { parent.postMessage(m, "*"); } catch (e) {} };
  var L = { audio: [], status: [], props: [], thumb: [], playback: [], timeline: [] };
  var want = {};
  var reg = function (kind, ask) {
    return function (cb) {
      if (typeof cb !== "function") return;
      L[kind].push(cb);
      if (!want[ask]) { want[ask] = 1; post({ cmd: ask }); }
    };
  };
  window.wallpaperMediaIntegration = { PLAYBACK_STOPPED: 0, PLAYBACK_PLAYING: 1, PLAYBACK_PAUSED: 2 };
  window.wallpaperRegisterAudioListener = reg("audio", "want-audio");
  window.wallpaperRegisterMediaStatusListener = reg("status", "want-media");
  window.wallpaperRegisterMediaPropertiesListener = reg("props", "want-media");
  window.wallpaperRegisterMediaThumbnailListener = reg("thumb", "want-media");
  window.wallpaperRegisterMediaPlaybackListener = reg("playback", "want-media");
  window.wallpaperRegisterMediaTimelineListener = reg("timeline", "want-media");
  window.wallpaperRequestRandomFileForProperty = function () {};
  var call = function (list, arg) { for (var i = 0; i < list.length; i++) { try { list[i](arg); } catch (e) { console.error(e); } } };

  var applied = false;
  var apply = function () {
    var l = window.wallpaperPropertyListener;
    if (!l || applied) return applied;
    applied = true;
    try { l.applyGeneralProperties && l.applyGeneralProperties({ fps: 60 }); } catch (e) { console.error(e); }
    try { l.applyUserProperties && l.applyUserProperties(PROPS); } catch (e) { console.error(e); }
    return true;
  };
  var tries = 0;
  var tick = function () { if (!apply() && ++tries < 40) setTimeout(tick, 250); };
  if (document.readyState === "complete") setTimeout(tick, 0);
  else addEventListener("load", function () { setTimeout(tick, 0); });

  var fire = function (type, x, y, buttons) {
    var el = document.elementFromPoint(x, y) || document.body || document.documentElement;
    var o = { clientX: x, clientY: y, screenX: x, screenY: y, pageX: x, pageY: y, bubbles: true, cancelable: true, view: window, button: 0, buttons: buttons };
    try {
      var pt = type.replace("mouse", "pointer");
      if (pt !== "click" && window.PointerEvent) el.dispatchEvent(new PointerEvent(pt, Object.assign({ pointerId: 1, pointerType: "mouse", isPrimary: true }, o)));
    } catch (e) {}
    el.dispatchEvent(new MouseEvent(type, o));
  };
  var down = 0;
  // как в 5.x: наведение — кнопки и картинки на обоях подсвечиваются под курсором (mouseover/mouseenter…)
  var hover = null;
  var hoverTo = function (x, y) {
    var t = document.elementFromPoint(x, y) || document.body || document.documentElement;
    if (t === hover) return;
    var o = { clientX: x, clientY: y, screenX: x, screenY: y, pageX: x, pageY: y, view: window, button: 0, buttons: down };
    var ev = function (el, type, bubbles) {
      try {
        if (type.indexOf("pointer") === 0) el.dispatchEvent(new PointerEvent(type, Object.assign({ pointerId: 1, pointerType: "mouse", isPrimary: true, bubbles: bubbles }, o)));
        else el.dispatchEvent(new MouseEvent(type, Object.assign({ bubbles: bubbles, cancelable: true }, o)));
      } catch (e) {}
    };
    if (hover && hover.isConnected) { ev(hover, "pointerout", true); ev(hover, "mouseout", true); ev(hover, "pointerleave", false); ev(hover, "mouseleave", false); }
    ev(t, "pointerover", true); ev(t, "mouseover", true); ev(t, "pointerenter", false); ev(t, "mouseenter", false);
    hover = t;
  };
  // пауза (обои закрыты окнами) — останавливаем и видео со звуком страницы, потом запускаем те же самые
  var stopped = [];
  var media = function () { return Array.prototype.slice.call(document.querySelectorAll("video,audio")); };
  addEventListener("message", function (e) {
    var m = e.data;
    if (!m || typeof m !== "object" || e.source !== parent) return;
    var x = (+m.x || 0) * innerWidth, y = (+m.y || 0) * innerHeight;
    switch (m.cmd) {
      case "mouse": hoverTo(x, y); fire("mousemove", x, y, down); break;
      case "click":
        if (m.down) { down = 1; fire("mousedown", x, y, 1); }
        else { down = 0; fire("mouseup", x, y, 0); fire("click", x, y, 0); }
        break;
      case "audio": if (m.a) call(L.audio, m.a); break;
      case "media":
        call(L.status, { enabled: !!m.title });
        if (m.title != null) call(L.props, { title: m.title || "", artist: m.artist || "", subTitle: "", albumTitle: "", albumArtist: m.artist || "", genres: "", contentType: "music" });
        call(L.thumb, { thumbnail: m.thumbnail || "", primaryColor: "#ffffff", secondaryColor: "#cccccc", tertiaryColor: "#999999", textColor: "#ffffff", highContrastColor: "#ffffff" });
        call(L.playback, { state: m.title ? (m.playing ? 1 : 2) : 0 });
        call(L.timeline, { position: +m.position || 0, duration: +m.duration || 0 });
        break;
      case "pause":
        try { window.wallpaperPropertyListener && window.wallpaperPropertyListener.setPaused && window.wallpaperPropertyListener.setPaused(true); } catch (e) {}
        media().forEach(function (v) { if (!v.paused) { stopped.push(v); try { v.pause(); } catch (e) {} } });
        break;
      case "play":
        try { window.wallpaperPropertyListener && window.wallpaperPropertyListener.setPaused && window.wallpaperPropertyListener.setPaused(false); } catch (e) {}
        stopped.forEach(function (v) { try { var p = v.play(); p && p.catch && p.catch(function () {}); } catch (e) {} });
        stopped = [];
        break;
      case "mute": media().forEach(function (v) { v.muted = !!m.value; }); break;
    }
  });
})();
