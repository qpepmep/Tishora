<div align="center">

<img src="assets/logo.svg" alt="Tishora" width="72" height="72">

# Tishora

**Спокойный музыкальный плеер для Windows, Linux и Android.**  
Яндекс Музыка, VK Музыка, Spotify и локальные файлы — в одном тихом интерфейсе.

Раньше плеер назывался Novera; в версии 0.1.2-бета он сменил имя на Tishora и получил новый логотип. Текущая версия — **0.2.4** для Windows и Linux (Arch Linux): переработанное оформление — отдельные «Тёмная» и «Светлая», девять тем, живой Liquid Glass с рабочими ползунками «Матовость» и «Выразительность» и окно «Сменить стиль» в шапке. Для Android актуальна версия **0.2.0**.

[![Скачать Tishora.exe](https://img.shields.io/badge/скачать-Tishora.exe-9ad1c3?style=flat-square&labelColor=0b0c0e&logo=windows&logoColor=9ad1c3)](https://github.com/qpepmep/Tishora/releases/latest/download/Tishora.exe)
[![Скачать пакет Arch Linux](https://img.shields.io/badge/скачать-Arch%20Linux%20x86__64-1793d1?style=flat-square&labelColor=0b0c0e&logo=archlinux&logoColor=9ad1c3)](https://github.com/qpepmep/Tishora/releases/download/v0.2.4/tishora-0.2.4-1-x86_64.pkg.tar.zst)
[![Сайт Tishora](https://img.shields.io/badge/Сайт-Tishora-9ad1c3?style=flat-square&labelColor=0b0c0e&logo=githubpages&logoColor=9ad1c3)](https://qpepmep.github.io/Tishora/)

[Скачать для Windows](https://github.com/qpepmep/Tishora/releases/latest) · [Linux (Arch)](#linux-arch-linux-pacman-пакет) · [VK Музыка](#vk-музыка) · [Яндекс Музыка](#яндекс-музыка-вход-по-коду-и-воспроизведение) · [Spotify](#spotify)

</div>

![Главная страница Tishora в теме «Тёмная»](screenshots/home-1440.jpg)

## Что такое Tishora

Tishora — лёгкий музыкальный плеер с одним акцентным цветом, плоскими поверхностями и тонкими линиями. В нём нет рекламы, бесконечных лент и визуального шума: только ваша музыка и аккуратные списки. Приложение для Windows (`Tishora.exe`) написано на **Rust** (egui/eframe) и не использует WebView2: окно открывается быстро и почти не нагружает процессор и память.

- **Только ваша музыка** — встроенных демо-треков нет. Пока не подключён хотя бы один сервис, показывается спокойный экран подключения; уже выполненный вход (например, в `Tishora.exe`) подхватывается сразу.
- **Фирменная заставка при запуске** — 3,4 секунды в стиле Tishora: светящийся знак, посимвольное появление слова «Tishora» фирменным шрифтом с бликом, линия индиго→мята, слоган «МУЗЫКА В ТВОЁМ СТИЛЕ» и тонкая полоса загрузки. Заставка не обрывается, даже если всё уже загрузилось: 2,8 секунды она полностью непрозрачна, а затем 0,6 секунды плавно растворяется в готовый интерфейс.
- **9 тем и живой Liquid Glass** — «Тёмная» (основная, строго чёрно-белая), «Светлая» и семь цветных: Aurora, Nebula, Neon, Vinyl, Sakura, Cyber и Sunset. Каждая тема работает в плотном режиме и в мягком Liquid Glass, плавно перетекая при переключении. Кнопка **«Сменить стиль»** в шапке открывает окно выбора: темы, оттенок стекла, «Матовость» и «Выразительность»; у «Тёмной» и «Светлой» стекло остаётся чёрно-белым, а ползунки меняют его плотность и контраст.
- **«Моя волна»** — персональная подборка на главной: выберите настроение (спокойная, грустная, весёлая, бодрая, для сна, в дорогу, романтическая, фокус) и альбом-опору (или доверьте выбор вкусам), а Tishora соберёт до 32 треков по жанрам из ваших сервисов и локальных файлов. Кнопка «Другая волна» перемешивает подборку, «Слушать волну» запускает её целиком.
- **Живые анимации** — на главной плавно появляются блоки, парят обложка и логотипы сервисов, вращаются орбиты и дышат световые пятна, а строки «Волны» переливаются. Кнопки «Назад», «Play/Pause» и «Вперёд» в панели плеера и на экране «Сейчас играет» отзываются на наведение и нажатие, показывают импульс, перетекание Play↔Pause, индикатор загрузки и дугу прогресса.
- **4 спокойных визуализатора** — «Столбцы», «Горизонт», «Точки» и «Зеркало». Двигаются в такт треку, на паузе затихают.
- **Полноценный плеер** — очередь, перемешивание, повтор, громкость, кроссфейд, таймер сна, скорость, эквалайзер с восемью пресетами, избранное, недавно прослушанное.
- **Синхронизированные тексты**, полноэкранный режим «Сейчас играет», боковая панель с очередью, текстом и звуком, адаптивная вёрстка для узких окон.
- **Библиотека** — свои плейлисты, лайки, локальные MP3/WAV/FLAC/OGG/M4A-файлы (хранятся локально на устройстве), история.
- **Надёжные лайки** — треки, отмеченные сердечком, сохраняются вместе с метаданными (до 600, без дублей) и не теряются после перезапуска; старые отметки автоматически догружаются через API Яндекс Музыки, VK Музыки и Spotify, а в «Мне нравится» видны загрузка, ошибка и кнопка «Повторить».
- **Поиск и командная палитра** (`Ctrl+K`), горячие клавиши, контекстные меню, уведомления.
- **Интеграции**: Яндекс Музыка (вход через Яндекс ID по коду и воспроизведение), VK Музыка (вход через VK: в приложении открывается страница входа VK в браузере, после чего ссылка или токен вставляются в Tishora), Spotify (вход по PKCE в один клик со встроенным Client ID сборки или со своим Client ID, импорт лайков и плейлистов, поиск, отдельная «Волна Spotify», 30-секундные превью с ленивой загрузкой, «Spotify по ссылке» без входа и Premium и кнопка «Открыть в Spotify»; в личном тарифе Spotify Developer API работает только у владельца приложения с активной подпиской Spotify Premium и у аккаунтов из User Management — до 5 пользователей). В приложении у сервисов узнаваемые логотипы. На странице «Сервисы и интеграции» — три компактные карточки. SoundCloud удалён в 0.1.1-бета (бывшая 1.3.0): сервис закрыл сторонним плеерам доступ к API, и воспроизведение перестало работать.
- **Окно без рамки и «Что нового»** — `Tishora.exe` открывается в собственном нативном окне без стандартной рамки, с аккуратной шапкой и кнопками окна, а страница «Что нового» простыми словами рассказывает, что изменилось в каждом выпуске. История версий ведётся в новом порядке: текущая — `0.2.4`, прежние выпуски — `0.2.3`, `0.2.2`, `0.2.1`, `0.2.0`, `0.1.x` и `0.0.x` с припиской «бета».
- **Автообновление в `Tishora.exe`** — приложение само проверяет свежий выпуск на GitHub. Когда выходит новая версия, в заголовке окна появляется кнопка **«Обновить до …»**: она скачивает `Tishora.exe`, сверяет размер, sha256 и PE-заголовок, заменяет файл и перезапускает Tishora уже в новой версии. Старые выпуски с номерами `v1.x` и `v2.0.0` игнорируются — они относятся к прошлому порядку версий.

| Сейчас играет | Сервисы и интеграции |
| --- | --- |
| ![Сейчас играет](screenshots/nowplaying.jpg) | ![Сервисы](screenshots/integrations.jpg) |

| Экран подключения | Светлая тема |
| --- | --- |
| ![Экран подключения](screenshots/gate-1440.jpg) | ![Светлая тема](screenshots/theme-light.jpg) |

| Тема Neon | Тема Sakura |
| --- | --- |
| ![Тема Neon](screenshots/theme-neon.jpg) | ![Тема Sakura](screenshots/theme-sakura.jpg) |

![Окно «Сменить стиль»: девять тем и Liquid Glass](screenshots/modal-change-style.jpg)

## Скачать и запустить

### Windows: `Tishora.exe`

1. Скачайте [**Tishora.exe**](https://github.com/qpepmep/Tishora/releases/latest/download/Tishora.exe) (~8 МБ).
2. Запустите файл. Это портативное приложение: установка не нужна, рядом с exe ничего не создаётся.
3. При первом запуске Windows SmartScreen может предупредить, что издатель не указан (файл не подписан сертификатом) — нажмите **«Подробнее» → «Выполнить в любом случае»**.

Как это работает: `Tishora.exe` — нативное приложение на **Rust** (крейты `eframe`/`egui`/`egui_glow`, `rodio`, `ureq`, `image`). Никакого WebView2, Python и локального сервера внутри нет: интерфейс рисуется средствами egui, запросы к API сервисов идут напрямую из приложения, звук декодирует и проигрывает `rodio`, а данные хранятся в `%APPDATA%\Tishora\tishora.json`. Окно без стандартной рамки: его можно перетаскивать за шапку, кнопки свернуть/развернуть/закрыть — в правом верхнем углу. При первом запуске настройки, входы и библиотека переносятся из профиля WebView2 прошлой версии (см. «Перенос данных»).

### Автообновление `Tishora.exe`

Tishora проверяет `https://api.github.com/repos/qpepmep/Tishora/releases/latest` при запуске (и раз в несколько часов, пока открыто). Если на GitHub вышел выпуск с версией больше установленной и в нём есть ассет `Tishora.exe`, в заголовке окна появляется кнопка **«Обновить до X.Y.Z»**, на странице «Что нового» — баннер, а в настройках — строка о доступной версии.

1. Нажмите «Обновить до X.Y.Z» — откроется окно со списком изменений; кнопка «Обновить до X.Y.Z» запускает загрузку в `%LOCALAPPDATA%\Tishora\Updates\Tishora.exe` (сначала во временный `.part`).
2. После загрузки файл проверяется: размер и `sha256` из ответа GitHub API, первые байты `MZ` (это действительно Windows-exe). При любой ошибке показывается причина и кнопка «Повторить», рядом — ссылки «Страница выпуска» и «Скачать вручную».
3. Затем Tishora переименовывает работающий `Tishora.exe` в `Tishora.exe.old`, копирует новый файл на его место и запускает его с флагами `--after-update --wait-pid <pid>`. Новый процесс ждёт выхода старого, удаляет `Tishora.exe.old` и открывает Tishora уже в новой версии; старый процесс закрывается. Пользовательские данные в `%APPDATA%\Tishora\tishora.json` при этом остаются на месте.
4. Если заменить файл на месте не удалось (например, папка только для чтения), скачанный exe запускается с `--apply-update <путь> --wait-pid <pid>`: он дожидается выхода старого процесса, заменяет файл и запускает обновлённую Tishora.

Проверка использует только HTTPS и домены GitHub (`api.github.com`, `github.com`, `*.githubusercontent.com`) — сторонние адреса из ответа API отклоняются. Выпуски-пререлизы, теги с суффиксом (`-бета`) и старые теги с мажорной версией `1` и выше игнорируются. Если новая версия не вышла или GitHub недоступен, никаких кнопок и ошибок не появляется; в настройках («Обновления») можно нажать «Проверить обновления» вручную.

> Версии до 0.1.0-бета (бывшая 1.2.0) и прошлая Python-оболочка не умеют обновляться до Rust-версии сами: для перехода на 0.1.3 нужно один раз скачать `Tishora.exe` вручную. Дальше кнопка «Обновить до …» работает автоматически.

### Перенос данных из прошлой версии

При первом запуске Rust-версия переносит данные из профиля прошлой Tishora / Novera: читает LevelDB из `%APPDATA%\Tishora\WebView2\EBWebView\Default\Local Storage\leveldb` (или `%APPDATA%\Novera\WebView2\...`), достаёт ключи `tishora.*` и `novera.*` и сохраняет результат в `%APPDATA%\Tishora\tishora.json`. Подключённые сервисы (Яндекс Музыка, VK Музыка, Spotify), плейлисты, лайки, история и выбранная тема остаются на месте. Локальные аудиофайлы из IndexedDB прошлой версии перенести нельзя — их нужно один раз снова добавить на странице «Локальные файлы» (файлы никуда не загружаются).

### Linux: Arch Linux (pacman-пакет)

1. Скачайте [**`tishora-0.2.4-1-x86_64.pkg.tar.zst`**](https://github.com/qpepmep/Tishora/releases/download/v0.2.4/tishora-0.2.4-1-x86_64.pkg.tar.zst) (~5,9 МБ), а для пересборки — [`PKGBUILD`](https://github.com/qpepmep/Tishora/releases/download/v0.2.4/PKGBUILD) и контрольную сумму `tishora-0.2.4-1-x86_64.pkg.tar.zst.sha256`.
2. Установите пакет: `sudo pacman -U ./tishora-0.2.4-1-x86_64.pkg.tar.zst` (зависимости подтянутся из репозиториев Arch). Пакет ставит `/usr/bin/tishora`, ярлык `/usr/share/applications/tishora.desktop` и иконку в `hicolor` — Tishora появится в меню приложений, запускается также командой `tishora`.
3. Обновляйтесь обычным `sudo pacman -Syu`, когда выйдет новый пакет: встроенного автообновления в Linux-версии нет.

Linux-версия собрана из того же Rust-кода (egui/eframe), что и `Tishora.exe`: те же девять тем и Liquid Glass, «Сменить стиль», Яндекс Музыка, VK Музыка, Spotify, локальные файлы и «Моя волна». Особенности платформы:

- **Данные** хранятся по XDG-путям: настройки, входы и библиотека — `~/.config/tishora/tishora.json`, кэш — `~/.cache/tishora`, данные — `~/.local/share/tishora` (учитываются `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_DATA_HOME`).
- **Обновления** ставятся только через pacman; страницы «Обновления» и «О приложении» в Linux-сборке говорят об этом и не пытаются скачать `Tishora.exe`.
- **Discord Rich Presence** работает через Unix-сокет Discord (`$XDG_RUNTIME_DIR/discord-ipc-0…9`, запасной путь — `$TMPDIR`/`/tmp`).
- **Файловые диалоги** (локальные треки, фон) открываются через `xdg-desktop-portal`; для GTK- и KDE-рабочих столов нужны бэкенды `xdg-desktop-portal-gtk` или `xdg-desktop-portal-kde`.
- **Звук** идёт через ALSA (`alsa-lib`); при PipeWire или PulseAudio поставьте `pipewire-alsa` или `pulseaudio-alsa`.
- **Шрифты** — системный DejaVu (`ttf-dejavu`) для текста и встроенный набор Material Icons для иконок.
- **Зависимости пакета:** `alsa-lib`, `hicolor-icon-theme`, `libglvnd`, `libx11`, `libxcursor`, `libxi`, `libxkbcommon`, `libxkbcommon-x11`, `libxrandr`, `ttf-dejavu`, `wayland`, `xdg-utils`.

Пересборка из PKGBUILD (нужны `base-devel`, `rust` и `pkgconf`; сборка занимает несколько минут и прогоняет тесты `cargo test` — 72 passed, 4 ignored):

```bash
mkdir -p ~/tishora-pkg && cd ~/tishora-pkg
curl -LO https://github.com/qpepmep/Tishora/releases/download/v0.2.4/PKGBUILD
makepkg -si          # скачает архив исходников, сверит sha256, соберёт и установит пакет
```

PKGBUILD закреплён за коммитом `8c75ac93fdf9185238e176b64186de8e52e05fb3` в `main` (в теге `v0.2.4` Linux-кода ещё нет). В `build()` отключены LTO и отдельный debug-пакет (`options=('!lto' '!debug')`): LTO из `makepkg.conf` ломает линковку `ring`. Готовый CI-файл для GitHub Actions лежит в [`packaging/ci/linux.yml`](packaging/ci/linux.yml) — его нужно скопировать в `.github/workflows/linux.yml` (для пуша файлов workflow токену gh нужен scope `workflow`).

## Интеграции

Плеер открывается только после подключения хотя бы одного сервиса: пока сервисов нет, показывается экран подключения, а встроенных демо-треков в Tishora нет. Уже выполненный вход (например, в `Tishora.exe`) подхватывается сразу. У каждой карточки сервиса есть кнопка «Как подключить» с пошаговой инструкцией.

Все токены и ключи хранятся только на вашем устройстве (`%APPDATA%\Tishora\tishora.json`) и отправляются только в API самих сервисов.

### Яндекс Музыка: вход по коду и воспроизведение

Tishora входит в Яндекс Музыку по **OAuth Device Flow** (как на ТВ-приставках): вы нажимаете «Войти через Яндекс», Tishora показывает код и открывает `ya.ru/device`, вы вводите код на сайте Яндекса и подтверждаете вход. Пароль вводится только на сайте Яндекса — Tishora его не видит. Вставлять токен вручную не нужно.

Почему так, а не через «обычное» OAuth-приложение с oauth.yandex.ru: токены сторонних приложений Яндекс ID API Яндекс Музыки не принимает (аккаунт возвращается анонимным, `/account/status` без `uid`, поиск и плейлисты — `401`). Поэтому используется Device Flow с публичными ключами официального клиента Яндекс Музыки — теми же, что в открытых клиентах (MarshalX/yandex-music-token, yamu и др.).

Вход выполняется за несколько секунд:

1. Откройте **Сервисы и интеграции → Яндекс Музыка**.
2. Нажмите **«Войти через Яндекс»** — откроется окно с кодом (например, `iarucnra`) и страница `ya.ru/device` в браузере.
3. Введите код на `ya.ru/device` и подтвердите вход под своим Яндекс ID.
4. Tishora сама заметит подтверждение, получит токен и синхронизирует аккаунт, плейлисты и треки. Код действует 5 минут; если истёк — нажмите «Получить новый код».

Что происходит под капотом:

- `POST https://oauth.yandex.ru/device/code` (`client_id`, `device_id`, `device_name=Tishora`) возвращает `device_code`, `user_code`, `verification_url` и интервал опроса;
- Tishora опрашивает `POST https://oauth.yandex.ru/token` (`grant_type=device_code`, `code`, `client_id`, `client_secret`), пока Яндекс не вернёт токен; ответы `authorization_pending` / `slow_down` / `expired_token` / `access_denied` обрабатываются, а при закрытии окна опрос останавливается;
- токен, `refresh_token` и срок действия сохраняются только в локальном хранилище; при истечении выполняется `grant_type=refresh_token`;
- старые токены, полученные через собственное OAuth-приложение (вход по PKCE в версиях до 1.0.0), при запуске автоматически отбрасываются: API Музыки их не принимает, поэтому нужно войти заново по коду.

Воспроизведение треков Яндекс Музыки:

- перед стартом трека Tishora запрашивает `GET /tracks/{id}/download-info` (с `Authorization: OAuth <токен>` и заголовком мобильного клиента `X-Yandex-Music-Client`) и выбирает лучший MP3 без пометки `preview` (обычно 320 кбит/с);
- по `downloadInfoUrl` (`storage.mds.yandex.net` и другие хосты `*.yandex.net`, без передачи токена) загружается JSON/XML с полями `host`, `path`, `ts`, `s`, из которых вычисляется подпись `md5('XGRlBW9FXlekgbPrRHuSiA' + path[1:] + s)` и собирается прямая ссылка `https://{host}/get-mp3/{sign}/{ts}{path}`;
- ссылка на поток получается заново перед каждым воспроизведением; поток декодирует `rodio`, музыка идёт напрямую с CDN Яндекса;
- если Яндекс отдаёт только предпросмотр (`preview: true`), трек всё равно играет, а Tishora предупреждает, что полная версия доступна с подпиской Яндекс Плюс; если поток не получен — показывается причина (VPN/451, истёкший токен, нет подписки) и кнопка «Открыть» в Яндекс Музыке.

> **VPN и HTTP 451.** Если включён VPN с зарубежным сервером (например, Германия или ЕС), API Яндекс Музыки отвечает `451 Unavailable For Legal Reasons` — поиск, синхронизация и воспроизведение не работают. Отключите VPN для Tishora или выберите российский сервер: Tishora покажет понятное сообщение вместо пустого списка.

> API Яндекс Музыки неофициальный. Tishora импортирует метаданные, плейлисты и поиск и воспроизводит треки по прямым ссылкам, которые отдаёт сам Яндекс; без подписки Яндекс Плюс часть треков может быть доступна только как 30-секундный предпросмотр. Кнопка «Открыть в сервисе» остаётся запасным вариантом.

### VK Музыка

Вход в VK Музыку — в один клик, пароль от аккаунта VK Tishora не видит и не запрашивает.

**В `Tishora.exe`:**

1. Откройте **Сервисы → VK Музыка** и нажмите **«Открыть VK для входа»**.
2. Войдите в аккаунт VK в браузере и разрешите доступ к музыке.
3. Скопируйте всю ссылку из адресной строки (она начинается с `https://oauth.vk.ru/blank.html#access_token=…`), вставьте её в поле в Tishora и нажмите **«Подключить»** — приложение само достанет токен, подключит VK Музыку и импортирует треки и плейлисты.

Если окно входа недоступно, в блоке «Уже есть токен или ссылка» можно вставить токен `vk1.…` или ссылку с `access_token=…` вручную (принимается и строка с префиксом `Bearer`).

Что поддерживается:

- **Каталог, поиск, плейлисты и любимые треки** для современных токенов `vk1.…` — через `https://api.vk.ru/method/catalog.*` (`v=5.282`, `client_id=6767438` — официальное приложение «VK Музыка», под которым теперь выдаётся токен), а также `execute.getPlaylist` для треков плейлистов;
- **старые токены** (не `vk1.…`) — через `audio.get`, `audio.getPlaylists` и `audio.getById` по `api.vk.ru/method/` (`v=5.131`);
- треки воспроизводятся по прямым ссылкам `Audio.url` (MP3/HLS), которые возвращает сам VK; ссылки живут ограниченное время и автоматически обновляются через `audio.getById`;
- если VK не отдал поток или запретил доступ к аудио, Tishora объясняет причину и предлагает кнопку **«Открыть»** — трек откроется в VK (`vk.com/audio?z=audio_<owner>_<id>`);
- ошибки сопоставляются с понятными сообщениями: истёкший токен (код 5), доступ запрещён (15), слишком много запросов (6), капча (14), недоступность API.

> API VK Music неофициальный и не имеет публичной документации для сторонних плееров; набор методов и требования могут измениться со стороны VK. Tishora не хранит медиатеку и использует только те потоки, которые отдаёт сервис. Токен хранится локально и отправляется только в `api.vk.ru`.

### Spotify

Вход через Spotify устроен по **Authorization Code + PKCE**: пароль от аккаунта Tishora не видит, а токен продлевается без повторного входа. Вход — в один клик:

- **Встроенный Client ID Tishora.** Если сборка сделана с переменной `TISHORA_SPOTIFY_CLIENT_ID`, Client ID публичного PKCE-приложения уже внутри (это не секрет — такой ID виден в любом OAuth-клиенте). В окне Spotify достаточно нажать **«Войти через Spotify»** — поля Client ID и Redirect URI спрятаны в «Расширенных настройках» и нужны только для своего приложения или другого аккаунта. В `Tishora.exe` откроется браузер, после согласия Spotify вернёт на `http://127.0.0.1:47317/__tishora/spotify/callback` (если порт занят — берётся следующий из 47317–47356), и Tishora сама получит токен, импортирует лайки и плейлисты, включит поиск и «Волну Spotify».
- **Свой Client ID.** Если встроенного ID в сборке нет (например, вы собрали её сами без переменной), окно сразу показывает шаги настройки: создайте приложение в [Spotify Developer Dashboard](https://developer.spotify.com/dashboard) → **Create app**, добавьте Redirect URI из карточки Spotify, скопируйте Client ID и нажмите «Войти через Spotify». Запасной вариант — вписать свой Client ID в «Расширенных настройках» и при наличии встроенного.

> **Важно с 2026 года (тарифы Spotify Developer).** В тарифе **Personal** Spotify разрешает Web API только владельцу приложения с активной подпиской **Spotify Premium** и аккаунтам, добавленным в **User Management** приложения (до 5 пользователей). Остальным аккаунтам вход и продление токена работают, но библиотека, поиск и волна получают `403` («not registered» / «premium subscription required»), а число запросов ограничено квотой. Чтобы Client ID работал для **любых** пользователей без добавления в User Management, Spotify выдаёт его только приложениям тарифа **Business** (нужна регистрация юрлица/ИП — KYB). Обойти это кодом нельзя: Tishora показывает обе причины понятными словами в окне входа и в карточке Spotify, а токены при этом сохраняются — после добавления аккаунта в User Management или оформления Premium достаточно нажать «Синхронизировать» ещё раз.
>
> **Как собрать со встроенным Client ID:** создайте приложение в Spotify Developer Dashboard (тариф Personal или Business), добавьте Redirect URI `http://127.0.0.1:47317/__tishora/spotify/callback`, а затем соберите Tishora с переменной окружения `TISHORA_SPOTIFY_CLIENT_ID=<ваш Client ID>` — для Windows (`cargo build --release` в папке `rust`) и для Android (`gradlew assembleRelease` в папке `android`). Без переменной сборка работает как раньше: попросит свой Client ID.

Что поддерживается:

- **Импорт библиотеки:** любимые треки (до 300 — 6 страниц по 50), первые 12 плейлистов (до 200 треков каждый; с 2026 года — через `/playlists/{id}/items`, элемент в `items[].item`), имя и аватар профиля. Редакционные плейлисты самого Spotify (`403`/`404`) просто пропускаются и не ломают синхронизацию;
- **поиск** по каталогу Spotify (`/search?type=track`, страницы по 10 треков — больше Spotify в 2026 году не отдаёт, Tishora листает до двух страниц);
- **«Волна Spotify»** — отдельный источник волны рядом с «Моей волной» Яндекса и ВК Миксом. Сиды: топ-треки за 4 недели и полгода, недавно прослушанные, сохранённые треки и недавние треки Spotify из истории Tishora. Любимые исполнители и их жанры запрашиваются через `/artists?ids=`, похожие треки ищутся через `/search` по исполнителям и жанрам; к 24 новым трекам добавляются 12 знакомых и всё перемешивается. Раньше Spotify удалил Recommendations API — волна строится без него. При прокрутке к концу очереди порция догружается;
- **продление токена:** `refresh_token` обновляется заранее и ещё раз — если API внезапно ответил `401`, запрос повторяется. Refresh-токен Spotify живёт 6 месяцев: после `invalid_grant` Tishora попросит войти заново;
- **воспроизведение:** с 2026 года Spotify больше не отдаёт `preview_url` в Web API, поэтому 30-секундное превью Tishora достаёт **лениво при воспроизведении** со страницы `https://open.spotify.com/embed/track/{id}` (`audioPreview.url` → `https://p.scdn.co/...`) и запоминает в локальных данных. Если у трека превью нет, плеер пропускает пару таких треков подряд и показывает понятную подсказку с кнопкой **«Открыть в Spotify»** (полный трек открывается по `external_url`). Полноценный стриминг через Web Playback SDK намеренно не подключается: он требует Premium, DRM и плохо работает в сторонних плеерах;
- **«Spotify по ссылке» — без Client ID, входа и Premium:** в карточке Spotify (Настройки → Сервисы → Spotify) вставьте ссылку на трек `https://open.spotify.com/track/…` (подойдёт и `/intl-xx/track/…`, и URI `spotify:track:…`) и нажмите «Слушать превью». Tishora читает публичную embed-страницу `open.spotify.com/embed/track/{id}` (без авторизации и Web API), сохраняет трек (до 30 ссылок) и сразу играет его 30-секундное превью через обычный плеер; полный трек открывается в Spotify по кнопке со стрелкой — подойдёт бесплатный аккаунт. Сохранённые треки видны на Главной и в «Библиотеке», учитываются в истории и offline-волне;
- **понятные ошибки:** `403` с требованием Premium или «not registered» — подсказка про Premium владельца и User Management (до 5 пользователей); `429` — превышена квота, подождите; `invalid_client` — неверный Client ID; `invalid_grant` — сессия истекла, войдите заново; `404` — плейлист недоступен через Web API; `5xx` — Spotify временно недоступен.
- **повторный вход после обновления:** если токен выдан старой версией и в нём нет доступов для волны (`user-top-read`, `user-read-recently-played`), карточка Spotify предложит нажать «Войти заново».

Запросы разрешений: `user-read-private`, `playlist-read-private`, `playlist-read-collaborative`, `user-library-read`, `user-top-read`, `user-read-recently-played`. Токены и Client ID хранятся только в локальном хранилище на устройстве; Redirect URI показывается прямо в карточке Spotify и в расширенных настройках.

> **Почему нельзя обойтись без Client ID и тарифов Spotify?** Spotify выдаёт токены только зарегистрированным приложениям: вшить чужой Client ID или анонимный токен веб-плеера нельзя — это нарушает правила Spotify и ломается при первом же изменении. Встроенный Client ID Tishora — это собственное публичное PKCE-приложение без секрета; его лимиты (владелец + 5 пользователей в Personal, квота запросов) задаёт сам Spotify, поэтому для публичного доступа всем пользователям нужно приложение Business-тарифа.

### SoundCloud — удалён в 0.1.1-бета (бывшая 1.3.0)

В версии 0.1.1-бета (бывшая 1.3.0) мы убрали SoundCloud: сервис закрыл сторонним плеерам доступ к API, и воспроизведение перестало работать. Мы удалили нерабочую карточку, чтобы не тратить ваше время, и сосредоточились на трёх сервисах, которые подключаются по-настоящему: Яндекс Музыке, VK Музыке и Spotify. Старые данные SoundCloud на устройстве (`tishora.provider.soundcloud*`) очищаются автоматически при запуске, а треки из истории и лайков, которые больше не поддерживаются, отфильтровываются.

## Структура репозитория

```
rust/                      нативное приложение Tishora.exe на Rust (egui/eframe)
  Cargo.toml, src/main.rs  точка входа, CLI-режимы обновления
  src/ui.rs                интерфейс: экраны, плеер, диалоги
  src/api.rs               Яндекс Музыка, VK Музыка, Spotify, обновления
  src/player.rs            воспроизведение (rodio) и кэш потоков
  src/store.rs             модель данных, tishora.json, миграция из WebView2
  src/theme.rs             девять тем оформления и Liquid Glass
  src/discord.rs           Discord Rich Presence (Windows pipe и Linux Unix-сокет)
packaging/
  arch/PKGBUILD            PKGBUILD для Arch Linux (пакет tishora)
  arch/tishora.desktop     ярлык приложения для меню (.desktop)
  smoke-test.sh            smoke-тест окна под Xvfb (Linux)
  ci/linux.yml             CI для GitHub Actions (Arch Linux), копируется в .github/workflows/
assets/                    логотип и логотипы сервисов для приложения и README
launcher.py                прошлая Python-оболочка (оставлена для истории и тестов)
Tishora.spec                конфигурация PyInstaller прошлой сборки
icon.ico, icon.png         иконка приложения
build.ps1                  сборка dist\Tishora.exe через cargo
tools/                     вспомогательные скрипты (генератор логотипов, legacy-тесты)
screenshots/               скриншоты для README
```

Приложения для Windows и Linux написаны на Rust (egui/eframe). Windows-сборка не использует внешние шрифты и CDN; Linux-сборка берёт системный DejaVu и встроенный Material Icons.

## Разработка

```powershell
# 1) Нативное приложение на Rust (нужен Rust 1.85+ и MSVC Build Tools)
cd rust
cargo run --release                    # окно Tishora без WebView2

# 1a) Сборка exe (cargo build --release + копирование в dist\)
.\build.ps1                            # dist\Tishora.exe (~8 МБ)

# 1b) Прошлая Python-оболочка (legacy, не входит в новые выпуски)
python -m pip install -r requirements-build.txt
python launcher.py                     # старое окно WebView2

# 2) Тесты автообновления
python -X utf8 tools/test_updater.py   # юнит-тесты логики обновления (legacy launcher.py): версии, разбор релиза, sha256, подмена exe
#    E2E-обновление Rust-версии проверяется вручную: выпуск v0.1.4 с локального mock API
#    (TISHORA_UPDATE_API) и кнопка «Обновить до 0.1.4»
```

```bash
# 3) Linux (Arch Linux): зависимости, проверки, сборка и smoke-тест под Xvfb
sudo pacman -S --needed base-devel rust pkgconf alsa-lib hicolor-icon-theme \
  libx11 libxcursor libxrandr libxi libxkbcommon libxkbcommon-x11 wayland \
  libglvnd mesa ttf-dejavu xdg-utils desktop-file-utils \
  xorg-server-xvfb xorg-xwininfo xkeyboard-config imagemagick
cd rust
cargo check --tests --locked            # 0 предупреждений
cargo test --locked                     # 72 passed; 4 ignored
cargo build --release --locked --bin Tishora
bash ../packaging/smoke-test.sh target/release/Tishora ../dist/linux raw

# 3a) Пакет Arch Linux из packaging/arch/PKGBUILD
mkdir -p ../../dist/linux
cd ../packaging/arch
PKGDEST=../../dist/linux makepkg --cleanbuild --force   # dist/linux/tishora-0.2.4-1-x86_64.pkg.tar.zst
sudo pacman -U ../../dist/linux/tishora-0.2.4-1-x86_64.pkg.tar.zst
```

`tools/uitest_webview.py` (legacy, для прошлой Python-оболочки) проверяет `Tishora.exe` через CDP (в том числе раздел «Обновления» в настройках, методы `update_*` в pywebview API, карточку Spotify с loopback Redirect URI и, при `TISHORA_SPOTIFY_AUTH_URL=test`, встроенное окно входа Spotify: успешный вход с обменом кода, импортом 227 треков и закрытием окна, а также отмену по закрытию окна):

`tools/test_updater.py` проверяет legacy-логику обновления без запуска exe: сравнение версий (включая игнор старых тегов `v2.0.0`), разбор ответа GitHub API, запрет сторонних URL, скачивание с проверкой размера/sha256/`MZ`, ошибку при неверной контрольной сумме и подмену файла `swap_executable`. `tools/uitest_update.py` относится к прошлой Python-оболочке с pywebview.

```powershell
$env:TISHORA_REMOTE_DEBUG = '9333'  # только для legacy Python-оболочки
$env:TISHORA_VK_AUTH_URL = 'test'       # локальная заглушка окна входа VK вместо настоящей страницы VK
$env:TISHORA_SPOTIFY_AUTH_URL = 'test'  # локальные заглушки входа, token-endpoint, Web API и превью Spotify
Start-Process .\dist\Tishora.exe
python tools/uitest_webview.py
```

С `TISHORA_VK_AUTH_URL=test` оболочка открывает в окне входа локальную страницу-заглушку, которая через пару секунд возвращает тестовый `access_token` — так проверяются кнопка «Войти через VK», передача токена из окна входа в основное окно, сохранение и отключение VK, а также закрытие окна входа (отмена). Без этой переменной окно входа открывает настоящую страницу VK.

С `TISHORA_SPOTIFY_AUTH_URL=test` кнопка «Войти через Spotify» открывает встроенное окно с локальной страницей-заглушкой `__tishora/spotify-test/authorize`, которая перенаправляет на loopback-колбэк `__tishora/spotify/callback` с тестовым кодом. Оболочка читает адрес окна, закрывает его и отправляет событие `tishora:spotify-login`; дальше страница обращается к локальным заглушкам token-endpoint и Web API (`__tishora/spotify-test/...`) — так без аккаунта Spotify проверяется весь путь входа, синхронизации и отмены. В обычном режиме эти адреса отвечают `404`, а окно входа открывает настоящий `accounts.spotify.com`.

### Как выпустить новую версию

```powershell
git add -A; git commit -m "…"; git push

# exe — вручную прикладываем к GitHub Release
.\build.ps1
gh release create v0.2.4 dist\Tishora.exe --latest --title "Tishora 0.2.4" --notes-file notes.md --target main
```

Для Windows-обновлений к релизу прикладывается `Tishora.exe`; начиная с 0.2.1 к релизу дополнительно приложен `Tishora-android.apk` версии 0.2.0, чтобы ссылки сайта на `releases/latest` для Android продолжали работать. Для Linux к релизу 0.2.4 приложены `tishora-0.2.4-1-x86_64.pkg.tar.zst`, `PKGBUILD` и `tishora-0.2.4-1-x86_64.pkg.tar.zst.sha256` (собираются `makepkg` в `packaging/arch`, вручную или шагами из `packaging/ci/linux.yml`).

## Лицензия и правовая информация

Код и контент репозитория распространяются по лицензии [MIT](LICENSE). Яндекс Музыка, VK Музыка и Spotify — товарные знаки соответствующих правообладателей; Tishora не аффилирована с ними, использует публичные API (для Яндекса и VK — неофициальные, для Spotify — официальный Web API) и не хранит медиатеку сервисов. SoundCloud удалён в 0.1.1-бета (бывшая 1.3.0) и больше не используется.

---

**English (short):** Tishora is a calm, minimalist Russian-language music player distributed as a portable Windows executable ([Tishora.exe](https://github.com/qpepmep/Tishora/releases/latest/download/Tishora.exe)), an Arch Linux package ([tishora-0.2.4-1-x86_64.pkg.tar.zst](https://github.com/qpepmep/Tishora/releases/download/v0.2.4/tishora-0.2.4-1-x86_64.pkg.tar.zst)) and an Android app ([Tishora-android.apk](https://github.com/qpepmep/Tishora/releases/latest/download/Tishora-android.apk)). Version 0.2.4 is the current Windows and Linux release: a native Rust app (egui/eframe, no WebView2, ~9 MB) with a reworked appearance — nine themes including strictly black-and-white Dark (default) and Light, dense panels or soft Liquid Glass for every theme, a “Change style” window in the title bar with glass tints and working Matte and Expressiveness sliders (monochrome themes stay colourless), a branded 3.4-second startup splash (fully opaque for 2.8 s, then a 0.6 s fade into the interface), reliable liked tracks (metadata stored in tishora.json, up to 600, and automatic recovery of older likes via the Yandex, VK and Spotify APIs), a frameless window, a calm minimalist interface, My Wave with background glow, VK Mix, a separate Spotify Wave, Spotify link playback without sign-in or Premium (30-second previews from public embed pages), lazy preview loading for signed-in Spotify, covers in search results, Discord Rich Presence with live status, built-in auto-updater and the new Tishora logo. Android is at 0.2.0 (Kotlin, Jetpack Compose, Media3). There is no built-in demo music: the player stays on a setup screen until at least one service is connected — Yandex Music (device-code login), VK Music (login link in the browser, then paste the link/token) or Spotify (optional built-in Client ID or your own Client ID + Authorization Code with PKCE; imports liked tracks and playlists, plays 30-second previews and offers «Открыть в Spotify» otherwise; Spotify's Personal-tier Web API requires an active Spotify Premium subscription on the app owner's account or a user added to User Management). Earlier releases are 0.1.x / 0.0.x beta (old 2.0.0 → 0.1.2-бета, 1.3.0 → 0.1.1-бета, etc.); the updater ignores legacy v1.x / v2.0.0 tags. The old Python launcher remains only as legacy. Sources: [`rust/`](rust/) for the Windows/Linux app and [`android/`](android/) for the Android app; build the exe with `.\build.ps1` (cargo build --release), and the Arch package with `makepkg` from [`packaging/arch/PKGBUILD`](packaging/arch/PKGBUILD) (install with `sudo pacman -U`; settings live in `~/.config/tishora/tishora.json`, and the Linux build has no built-in auto-updater — update via `sudo pacman -Syu`).
