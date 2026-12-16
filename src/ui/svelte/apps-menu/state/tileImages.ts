// Подоконник 6.1.4: стандартные картинки плиток (набор Start11 SET, 360×360 WebP в public/tiles).
// Подбираются по названию программы: совпадает целиком или название начинается с ключа и пробела
// («Visual Studio Code» → visual studio code; «VEGAS Pro 21.0» → vegas pro).

const TILE_IMAGES: { file: string; keys: string[] }[] = [
  {
    "file": "avermedia-nexus",
    "keys": [
      "avermedia nexus"
    ]
  },
  {
    "file": "avermedia-recentral-4",
    "keys": [
      "avermedia recentral 4",
      "recentral"
    ]
  },
  {
    "file": "adobe-after-effects",
    "keys": [
      "adobe after effects",
      "after effects"
    ]
  },
  {
    "file": "adobe-audition",
    "keys": [
      "adobe audition"
    ]
  },
  {
    "file": "adobe-creative-cloud",
    "keys": [
      "adobe creative cloud",
      "creative cloud"
    ]
  },
  {
    "file": "adobe-illustrator",
    "keys": [
      "adobe illustrator"
    ]
  },
  {
    "file": "adobe-lightroom",
    "keys": [
      "adobe lightroom",
      "adobe lightroom classic",
      "lightroom"
    ]
  },
  {
    "file": "adobe-media-encoder",
    "keys": [
      "adobe media encoder"
    ]
  },
  {
    "file": "adobe-photoshop",
    "keys": [
      "adobe photoshop",
      "photoshop"
    ]
  },
  {
    "file": "adobe-premiere-pro",
    "keys": [
      "adobe premiere pro",
      "premiere pro"
    ]
  },
  {
    "file": "adobe-xd",
    "keys": [
      "adobe xd"
    ]
  },
  {
    "file": "battle-net",
    "keys": [
      "battle net"
    ]
  },
  {
    "file": "call-of-duty-modern-warfare-2",
    "keys": [
      "call of duty",
      "call of duty modern warfare 2",
      "call of duty modern warfare ii"
    ]
  },
  {
    "file": "cinema-4d",
    "keys": [
      "cinema 4d",
      "maxon cinema 4d"
    ]
  },
  {
    "file": "counter-strike-global-offensive",
    "keys": [
      "counter strike 2",
      "counter strike global offensive",
      "cs2"
    ]
  },
  {
    "file": "cyberpunk-2077",
    "keys": [
      "cyberpunk 2077"
    ]
  },
  {
    "file": "dsx",
    "keys": [
      "dsx"
    ]
  },
  {
    "file": "discord",
    "keys": [
      "discord"
    ]
  },
  {
    "file": "ea",
    "keys": [
      "ea",
      "ea app",
      "ea desktop"
    ]
  },
  {
    "file": "epic-games-launcher",
    "keys": [
      "epic games launcher"
    ]
  },
  {
    "file": "faceit",
    "keys": [
      "faceit",
      "faceit ac"
    ]
  },
  {
    "file": "fl-studio",
    "keys": [
      "fl studio"
    ]
  },
  {
    "file": "forza-horizon-5",
    "keys": [
      "forza horizon 5"
    ]
  },
  {
    "file": "g-hub",
    "keys": [
      "g hub",
      "lghub",
      "logitech g hub"
    ]
  },
  {
    "file": "gog",
    "keys": [
      "gog",
      "gog com",
      "gog galaxy"
    ]
  },
  {
    "file": "geforce-experience",
    "keys": [
      "geforce experience",
      "nvidia app",
      "nvidia geforce experience"
    ]
  },
  {
    "file": "go-xlr",
    "keys": [
      "go xlr",
      "goxlr",
      "goxlr app"
    ]
  },
  {
    "file": "google-chrome",
    "keys": [
      "google chrome"
    ]
  },
  {
    "file": "grand-theft-auto-v",
    "keys": [
      "grand theft auto v",
      "grand theft auto v enhanced",
      "gta 5",
      "gta v"
    ]
  },
  {
    "file": "intellij-idea",
    "keys": [
      "intellij idea"
    ]
  },
  {
    "file": "logi-options",
    "keys": [
      "logi options"
    ]
  },
  {
    "file": "marvel-s-spider-man-miles-morales",
    "keys": [
      "marvel s spider man miles morales",
      "spider man miles morales"
    ]
  },
  {
    "file": "minecraft",
    "keys": [
      "minecraft",
      "minecraft launcher"
    ]
  },
  {
    "file": "mozilla-firefox",
    "keys": [
      "firefox",
      "mozilla firefox"
    ]
  },
  {
    "file": "nzxt-cam",
    "keys": [
      "nzxt cam"
    ]
  },
  {
    "file": "need-for-speed-unbound",
    "keys": [
      "need for speed unbound"
    ]
  },
  {
    "file": "notion",
    "keys": [
      "notion"
    ]
  },
  {
    "file": "obs",
    "keys": [
      "obs",
      "obs studio"
    ]
  },
  {
    "file": "opera",
    "keys": [
      "opera"
    ]
  },
  {
    "file": "origin",
    "keys": [
      "origin"
    ]
  },
  {
    "file": "red-dead-redemption-2",
    "keys": [
      "red dead redemption 2"
    ]
  },
  {
    "file": "rockstar-games-launcher",
    "keys": [
      "rockstar games launcher"
    ]
  },
  {
    "file": "spotify",
    "keys": [
      "spotify"
    ]
  },
  {
    "file": "steam",
    "keys": [
      "steam"
    ]
  },
  {
    "file": "streamix",
    "keys": [
      "streamix"
    ]
  },
  {
    "file": "surfshark",
    "keys": [
      "surfshark"
    ]
  },
  {
    "file": "telegram",
    "keys": [
      "telegram",
      "telegram desktop"
    ]
  },
  {
    "file": "ubisoft-connect",
    "keys": [
      "ubisoft connect"
    ]
  },
  {
    "file": "valorant",
    "keys": [
      "valorant"
    ]
  },
  {
    "file": "vegas-pro",
    "keys": [
      "vegas pro"
    ]
  },
  {
    "file": "viber",
    "keys": [
      "viber"
    ]
  },
  {
    "file": "visual-studio-code",
    "keys": [
      "visual studio code"
    ]
  },
  {
    "file": "voice-meeter",
    "keys": [
      "voice meeter",
      "voicemeeter",
      "voicemeeter banana",
      "voicemeeter potato"
    ]
  },
  {
    "file": "voicemod",
    "keys": [
      "voicemod"
    ]
  },
  {
    "file": "xbox",
    "keys": [
      "xbox"
    ]
  },
  {
    "file": "yandex-browser",
    "keys": [
      "=yandex",
      "yandex browser",
      "yandex браузер",
      "=яндекс",
      "яндекс браузер"
    ]
  },
  {
    "file": "yandex-music",
    "keys": [
      "yandex music",
      "яндекс музыка"
    ]
  },
  {
    "file": "zoom",
    "keys": [
      "zoom",
      "zoom workplace"
    ]
  }
];

export function normalizeAppName(s: string): string {
  return s
    .toLowerCase()
    .replace(/[^0-9a-zа-яё]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

const cache = new Map<string, string | null>();

/** адрес стандартной картинки для программы или null, если такой нет */
export function defaultTileImage(displayName: string): string | null {
  const name = normalizeAppName(displayName);
  if (cache.has(name)) return cache.get(name)!;
  let best: { file: string; len: number } | null = null;
  for (const entry of TILE_IMAGES) {
    for (const raw of entry.keys) {
      // «=» — только точное совпадение (просто «Yandex» — браузер, а «Yandex Disk» — нет)
      const exact = raw.startsWith("=");
      const key = exact ? raw.slice(1) : raw;
      const hit = name === key || (!exact && name.startsWith(key + " "));
      if (hit && (!best || key.length > best.len)) {
        best = { file: entry.file, len: key.length };
      }
    }
  }
  const url = best ? `./tiles/${best.file}.webp` : null;
  cache.set(name, url);
  return url;
}
