const shots = {
  season: ['Обзор: сезон и что включено', 'Выберите сезон или оставьте «по календарю» — снег, лепестки и листья сменяют друг друга сами.'],
  wallpapers: ['Раздел «Живые обои»', 'Каталог, обои от сообщества и ваши видео и картинки. Видео больше экрана облегчаются сами.'],
  look: ['Раздел «Оформление»', 'Цвет и прозрачность дока и верхней панели, скругление углов — в пару движений.'],
  cursors: ['Раздел «Курсоры»', 'Наборы курсоров, их размер, сезонный курсор и след за мышкой.'],
  music: ['Музыка и радио', 'Сезонные подборки, своя музыка и интернет-радио, таймер сна.'],
  pet: ['Питомец на подоконнике', 'Соберите своего питомца: он гуляет по краям окон и по доку, спит и бегает за курсором.'],
  settings: ['Настройки Подоконника', 'Автозапуск, язык, экономия памяти и обновления.'],
};

const tabs = [...document.querySelectorAll('[role="tab"]')];
const shot = document.querySelector('#shot');
const shotImage = document.querySelector('#shot-image');
const shotCaption = document.querySelector('#shot-caption');
let shotRevision = 0;

function selectTab(selected, focus = false) {
  for (const tab of tabs) {
    const active = tab === selected;
    tab.setAttribute('aria-selected', String(active));
    tab.tabIndex = active ? 0 : -1;
  }
  const key = selected.dataset.tab;
  const [description, caption] = shots[key];
  shotImage.src = `podokonnik-assets/ui-${key}.webp`;
  shotImage.alt = description;
  shotCaption.textContent = caption;
  shot.setAttribute('aria-labelledby', selected.id);
  const revision = ++shotRevision;
  shot.classList.remove('is-changing');
  shotImage.decode().then(() => {
    if (revision === shotRevision) shot.classList.add('is-changing');
  }).catch(() => {});
  if (focus) selected.focus();
}

for (const [index, tab] of tabs.entries()) {
  tab.addEventListener('click', () => selectTab(tab));
  tab.addEventListener('keydown', event => {
    const positions = {
      ArrowRight: (index + 1) % tabs.length,
      ArrowDown: (index + 1) % tabs.length,
      ArrowLeft: (index - 1 + tabs.length) % tabs.length,
      ArrowUp: (index - 1 + tabs.length) % tabs.length,
      Home: 0,
      End: tabs.length - 1,
    };
    const next = positions[event.key];
    if (next === undefined) return;
    event.preventDefault();
    selectTab(tabs[next], true);
  });
}

for (const link of document.querySelectorAll('[data-show-tab]')) {
  link.addEventListener('click', () => selectTab(tabs.find(tab => tab.dataset.tab === link.dataset.showTab)));
}


// Сколько раз скачали: число раз в полчаса считает GitHub Actions (ветка stats),
// запасной путь — GitHub API; если не вышло ни то ни другое — последнее известное число.
(() => {
  const els = [...document.querySelectorAll('.dl-count')];
  if (!els.length || !window.fetch) return;
  const KEY = 'dlstat2';
  const plural = n => { const a = n % 10, b = n % 100; return (a >= 2 && a <= 4 && (b < 10 || b >= 20)) ? 'раза' : 'раз'; };
  const apply = d => {
    if (!d || !(d.n > 0)) return;
    for (const el of els) {
      el.innerHTML = '<svg class="icon" aria-hidden="true"><use href="#i-download"/></svg>Скачали ' + d.n.toLocaleString('ru-RU') + ' ' + plural(d.n);
      el.hidden = false;
    }
  };
  let cached = null;
  try { cached = JSON.parse(localStorage.getItem(KEY) || 'null'); } catch {}
  if (cached) apply(cached);
  if (cached && Date.now() - cached.t < 600000) return;
  const save = d => { d.t = Date.now(); try { localStorage.setItem(KEY, JSON.stringify(d)); } catch {} apply(d); };
  const fromApi = () => fetch('https://api.github.com/repos/aleksandrkrasnikov97-dot/podokonnik/releases?per_page=100')
    .then(r => r.ok ? r.json() : null)
    .then(rel => {
      if (!rel || !rel.length) return null;
      let n = 0;
      for (const x of rel) {
        if (x.draft || x.tag_name.startsWith('community')) continue;
        for (const a of x.assets || []) if (/setup\.exe$|\.zip$/i.test(a.name)) n += a.download_count;
      }
      return { n };
    });
  fetch('https://raw.githubusercontent.com/aleksandrkrasnikov97-dot/podokonnik/stats/stats.json?t=' + Math.floor(Date.now() / 300000))
    .then(r => r.ok ? r.json() : null)
    .then(d => d && d.n > 0 ? d : fromApi(), fromApi)
    .then(d => { if (d && d.n > 0) save(d); })
    .catch(() => {});
})();
