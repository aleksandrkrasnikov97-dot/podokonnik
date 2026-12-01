# Подоконник

Бесплатная программа для Windows 10 и 11: снег, листья и лепестки падают поверх окон и копятся на них, как на настоящем подоконнике. Четыре сезона, праздники, кот на подоконнике, живые обои, музыка и радио.

Сайт: https://aleksandrkrasnikov97-dot.github.io/podokonnik/

Скачать: [установщик](Podokonnik-Setup.exe) или [архив без установки](podokonnik.zip)

Музыка: Kevin MacLeod (incompetech.com), CC BY 4.0. Видео для обоев: авторы Wikimedia Commons.


Сцены Wallpaper Engine воспроизводятся движком [WebWallGL](https://github.com/WTStarMark/webwallgl) (MIT).

Каталог обоев: [catalog/catalog.json](catalog/catalog.json) — обои собственного изготовления, CC0.

## Как устроен репозиторий

Сайт открывается по адресу https://aleksandrkrasnikov97-dot.github.io/podokonnik/ — это GitHub Pages из ветки `main`.
Пути ниже — часть адресов, по которым программа скачивает обновления, обои, значки и курсоры, поэтому их не переносим.

**Ветка `main` — сайт и всё, что раздаётся с сайта**

| Путь | Что это |
| --- | --- |
| `index.html`, `privacy.html`, `*.webp`, `demo.*`, `preview.jpg` | страницы и картинки сайта |
| `version.json`, `Podokonnik.exe`, `Podokonnik-Setup.exe`, `podokonnik.zip` | Подоконник 5.x: обновления и скачивание с сайта |
| `podokonnik-source.zip` | исходники 5.x |
| `test/app.json` | тестовый канал 6.x: какая версия и ссылка на установщик (сам установщик — в Releases) |
| `test/version.json`, `test/Podokonnik-6.exe` | переходник 5.x → 6.x для тестового канала |
| `catalog/` | каталог обоев (CC0) |
| `icons/`, `cur/` | паки значков и курсоров |
| `community/` | сервер обоев сообщества (Cloudflare Worker), разворачивается из этой папки |

**Другие ветки**

| Ветка | Что это |
| --- | --- |
| `app` | исходный код Подоконника 6 (на основе Seelen UI, AGPL-3.0); сборка — Actions → «Podokonnik app build» |
| `community` | список обоев сообщества, обновляется автоматически каждые 15 минут |
| `stats` | счётчики скачиваний, обновляются автоматически |

**Releases**

- `v…` — версии 5.x (установщик и архив);
- `test-6.…` — тестовые версии 6.x (хранятся 5 последних);
- `community-N` — файлы обоев сообщества.

**Как выложить тестовую версию 6.x:** собрать ветку `app`, затем Actions → «Publish test update» → указать номер сборки, версию и что нового.
