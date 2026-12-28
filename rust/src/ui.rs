//! Интерфейс Tishora на egui/eframe — нативное окно без WebView.
//! Оформление повторяет Minimal-интерфейс веб-версии: те же палитры, отступы, карточки и плеер.

use crate::api;
use crate::discord;
use crate::player::{AudioCmd, AudioHandle, Playback, State as PlayState};
use crate::store::*;
use crate::theme::{self, alpha, hex, mix, opaque, Palette};
use crate::wave;
use eframe::egui;
use egui::{
    pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Frame, Id, Key, Label, Layout, Margin, Order, Pos2, ProgressBar, Rect, Response, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, TextEdit, TextureHandle, TextureOptions, Ui, ViewportCommand,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const PROV_IDS: [&str; 3] = ["yandex", "vk", "spotify"];

fn prov_name(id: &str) -> &'static str {
    match id {
        "yandex" => "Яндекс Музыка",
        "vk" => "VK Музыка",
        "spotify" => "Spotify",
        _ => "Сервис",
    }
}

fn prov_desc(id: &str) -> String {
    match id {
        "yandex" => "Вход через Яндекс ID по коду. Треки играют по подписке Яндекс Плюс, без неё доступен предпросмотр.".to_string(),
        "vk" => "Войдите через VK в браузере и вставьте ссылку после входа или токен. Каталог VK Музыки поддерживается современными токенами.".to_string(),
        _ if api::spotify_has_builtin_client() => "Вход через Spotify в один клик: библиотека, плейлисты, поиск, 30-секундные превью и отдельная «Волна Spotify». Полные треки открываются в Spotify.".to_string(),
        _ => "Личное приложение Spotify: укажите Client ID из Developer Dashboard и войдите в браузере. Доступны библиотека, плейлисты, поиск, 30-секундные превью и «Волна Spotify».".to_string(),
    }
}

const LOGO_YANDEX: &[u8] = include_bytes!("../../assets/logo-yandex.png");
const LOGO_VK: &[u8] = include_bytes!("../../assets/logo-vk.png");
const LOGO_SPOTIFY: &[u8] = include_bytes!("../../assets/logo-spotify.png");
const LOGO_APP: &[u8] = include_bytes!("../../icon.png");
/// Белый фирменный знак (T + дуги) без кольца: тонируется цветом текста темы.
const LOGO_MARK: &[u8] = include_bytes!("../../assets/logo-mark.png");

pub struct Rel {
    pub version: &'static str,
    pub date: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub changes: &'static [&'static str],
}

/// История версий в новом порядке: текущая 0.2.4, прежние выпуски — 0.2.3, 0.2.2, 0.2.1, 0.2.0, 0.1.x и 0.0.x с припиской «бета».
pub const CHANGELOG: &[Rel] = &[
    Rel {
        version: "0.2.4",
        date: "28 декабря 2026",
        title: "Оформление: «Тёмная», «Светлая» и живой Liquid Glass",
        summary: "Tishora получила переработанное оформление: «Тёмная» и «Светлая» стали отдельными строгими чёрно-белыми темами, все девять тем работают в плотном режиме и в мягком Liquid Glass, а менять тему, оттенок стекла, «Матовость» и «Выразительность» теперь удобно в окне «Сменить стиль».",
        changes: &[
            "Девять тем: «Тёмная» (основная, по умолчанию) и «Светлая» — строго чёрно-белые, без цветного оттенка; Aurora, Nebula, Neon, Vinyl, Sakura, Cyber и Sunset — цветные. У каждой темы своя палитра, плавное перетекание при переключении и аккуратные непрозрачные рамки. Прежняя тема Minimal при обновлении становится «Тёмной» или «Светлой» — смотря по тому, была ли включена тёмная тема.",
            "Кнопка «Сменить стиль» в шапке окна открывает окно выбора поверх приложения: карточки всех девяти тем с описаниями, анимированный тумблер Liquid Glass, оттенки стекла (6+5, «Стандарт» — текущий акцент), ползунки «Матовость» и «Выразительность» с процентами. Окно закрывается по крестику, клику мимо или Esc и целиком помещается в окне 1240×800.",
            "Liquid Glass для всех тем и в обоих режимах: плотный режим — ровные непрозрачные панели, мягкий Liquid Glass — полупрозрачное стекло. У цветных тем стекло тонируется выбранным оттенком, у «Тёмной» и «Светлой» остаётся чёрно-белым. «Матовость» управляет плотностью панелей и «морозной дымкой» (светлее в тёмных темах, темнее в светлых), «Выразительность» — насыщенностью оттенка стекла и акцентов, а у монохромных тем — контрастом стеклянных панелей.",
            "Ползунки «Матовость» и «Выразительность» теперь действительно меняют интерфейс: панели, акценты и фон перетекают вслед за движком, а значения сохраняются в tishora.json. Свотчи оттенков показывают фактический цвет при текущей выразительности.",
            "Настройки → Оформление: секция переименована в «Тему и панели» — карточка с текущим стилем (например, «Тёмная · Liquid Glass») и кнопкой «Сменить стиль» вместо дублирующего заголовка; подсказки к ползункам объясняют, что они меняют.",
            "Android: без изменений — версия остаётся 0.2.0, APK 0.2.0 приложен к выпуску.",
        ],
    },
    Rel {
        version: "0.2.3",
        date: "28 декабря 2026",
        title: "Заставка при запуске и надёжные лайки",
        summary: "Tishora получила фирменную заставку при запуске, а раздел «Мне нравится» снова показывает треки, отмеченные сердечком: метаданные лайков теперь сохраняются, а старые отметки догружаются через API сервисов.",
        changes: &[
            "Заставка при запуске: полноэкранная индиго-заставка в стиле Tishora — светящийся фирменный знак, посимвольное появление слова «Tishora» фирменным шрифтом с бликом, линия индиго→мята, слоган «МУЗЫКА В ТВОЁМ СТИЛЕ», полоса загрузки и версия. Она идёт 3,4 секунды: 2,8 секунды полностью непрозрачна и 0,6 секунды плавно растворяется в готовый интерфейс.",
            "Таймлайн заставки не зависит от скорости загрузки: синхронизация и запросы к сервисам стартуют в фоне с первого кадра, но заставка не обрывается, даже если всё уже загрузилось. Кнопки окна, перетаскивание и разворот двойным кликом работают, а основной интерфейс появляется под заставкой только в фазе растворения.",
            "«Мне нравится» снова показывает треки: метаданные треков, отмеченных сердечком (а также игравших и поставленных в очередь), сохраняются в tishora.json — до 600 треков, без дублей и без повторов из библиотеки. Раньше хранился только id, и после перезапуска раздел мог оставаться пустым.",
            "Восстановление старых лайков: отметки без метаданных догружаются через API Яндекс Музыки, VK Музыки и Spotify при синхронизации и при открытии «Мне нравится»; в разделе показываются «Загружаем…», понятная ошибка и кнопка «Повторить».",
            "Android: без изменений — версия остаётся 0.2.0, APK 0.2.0 приложен к выпуску.",
        ],
    },
    Rel {
        version: "0.2.2",
        date: "28 декабря 2026",
        title: "Spotify: волна, плеер по ссылке и чистый интерфейс",
        summary: "В Tishora появилась отдельная «Волна Spotify», Spotify можно слушать по ссылке без входа и Premium, а подключение Spotify стало понятнее. В интерфейсе — обложки в поиске, живой статус Discord RPC и значок «Моей волны» без синей плитки.",
        changes: &[
            "«Волна Spotify»: новый источник рядом с «Моей волной» Яндекса и ВК Миксом — топ-треки за 4 недели и полгода, недавно прослушанное, сохранённые треки, любимые исполнители и жанры, поиск по ним и догрузка по мере прослушивания.",
            "Spotify по ссылке — без входа, Client ID и Premium: вставьте ссылку на трек (open.spotify.com/track/… или spotify:track:…) в Настройках → Сервисы → Spotify и нажмите «Слушать превью». Tishora сохранит трек (до 30) и сыграет 30-секундное превью; полный трек открывается в Spotify.",
            "Вход через Spotify: сборку можно собрать со встроенным Client ID (переменная TISHORA_SPOTIFY_CLIENT_ID) для входа в один клик; без него показывается пошаговая инструкция, кнопка «Скопировать» для Redirect URI и поля в «Расширенных настройках».",
            "Spotify и API 2026 года: плейлисты через /playlists/{id}/items, поиск страницами по 10 треков, превью без preview_url достаётся лениво со страницы embed при воспроизведении и запоминается; ошибки 403/429/invalid_client/invalid_grant объясняются простыми словами.",
            "Интерфейс: обложки исполнителей, альбомов и плейлистов в поиске; живой статус Discord RPC в Настройках → Оформление; значок «Моей волны» — только полоски эквалайзера без синего квадрата.",
            "Стабильность: сборка Rust проходит без предупреждений (было 73), неиспользуемый код удалён; поведение приложения сохранено.",
            "Android: исходники получили «Волну Spotify», ленивые превью и вход со встроенным Client ID; версия остаётся 0.2.0, APK 0.2.0 приложен к выпуску.",
        ],
    },
    Rel {
        version: "0.2.1",
        date: "27 декабря 2026",
        title: "Новый облик Windows-версии",
        summary: "Windows-версия Tishora заметно преобразилась: спокойный минималистичный интерфейс с плавными анимациями, обновлённая «Моя волна» с фоновым свечением, отдельное окно настроек волны и ВК Микса, своя картинка на фоне и новый логотип без рамки.",
        changes: &[
            "Новый интерфейс: спокойный минималистичный стиль, плавные анимации, главное меню из четырёх разделов (Главная, Моя волна, Поиск, Библиотека) и настройки с вкладками «Оформление», «Интеграции», «Обновления» и «О приложении».",
            "«Моя волна»: обновлённая карточка с мягким фоновым свечением и лентами; настройки волны открываются в отдельном окне поверх приложения и закрываются по крестику, клику мимо или Esc.",
            "ВК Микс: выбор микса «Для вас» или «Мои треки», настройка категорий и жанра прямо в окне настроек, кнопка «Другая волна»; выбранные параметры сохраняются.",
            "Своя картинка на фон окна (PNG, JPEG, WebP, BMP и GIF) с регулируемым затемнением от 0 до 100% и сбросом. Liquid Glass стал спокойнее — почти непрозрачные панели и тонкие линии.",
            "Discord RPC: в настройках остался только переключатель «Discord RPC» со встроенным приложением Tishora Media.",
            "Новый логотип: фирменный знак Tishora (наклонная «T» с двумя дугами) без фона, рамки и кольца — в интерфейсе, значке приложения, на сайте и в README.",
            "Android-версия не изменилась (0.2.0); APK 0.2.0 приложен к выпуску, чтобы загрузка для Android оставалась доступной.",
        ],
    },
    Rel {
        version: "0.2.0",
        date: "25 декабря 2026",
        title: "Единая версия для Windows и Android",
        summary: "Tishora выходит на Android, а Windows-версия получает тот же номер 0.2.0: оба приложения развиваются вместе, а каталоги сервисов, «Моя волна» и локальные файлы работают на обеих платформах.",
        changes: &[
            "Нативное приложение для Android (Kotlin, Jetpack Compose, Media3): Яндекс Музыка, VK Музыка, Spotify и локальные файлы в одном плеере.",
            "«Моя волна», поиск по сервисам и локальной библиотеке, медиатека, любимые треки, история и собственные плейлисты — на телефоне и на компьютере.",
            "В Android-версии: импорт аудиофайлов через системный диалог, уведомление с управлением воспроизведением, таймер сна и настройки внешнего вида.",
            "Windows-версия 0.2.0 сохраняет все возможности 0.1.8 (включая ВК Микс, Discord Rich Presence и Liquid Glass) и получает общий с Android номер версии.",
            "Автообновление Windows-версии предлагает 0.2.0 в один клик; в «Настройках» появилась кнопка перехода на сайт Tishora.",
        ],
    },
    Rel {
        version: "0.1.8",
        date: "25 декабря 2026",
        title: "ВК Микс: настоящий поток и свои настройки",
        summary: "«ВК Микс» загружает поток рекомендаций ВКонтакте и продолжает его по мере воспроизведения; настройки Яндекс-волны и ВК Микса не смешиваются.",
        changes: &[
            "Поток ВК Микса: стартовая подборка и следующие партии треков подгружаются автоматически, когда очередь подходит к концу.",
            "Настроение, узнаваемость и язык ВК Микса берутся из ВКонтакте; выбранные параметры сохраняются и применяются при запуске.",
            "ВК Микс фильтрует поток по выбранному жанру и не смешивает его с плейлистами.",
            "У Яндекс-волны свои жанр, характер и язык, у ВК Микса — настройки ВК и собственный жанр; при смене сервиса показываются только настройки выбранной волны.",
        ],
    },
    Rel {
        version: "0.1.7",
        date: "24 декабря 2026",
        title: "Значок Tishora вернулся",
        summary: "Исправлен логотип приложения и встроен новый серебристый значок Tishora для окна, Проводника и Диспетчера задач.",
        changes: &[
            "Исправлена загрузка логотипа: в 0.1.6 файл icon.png был SVG с расширением PNG, поэтому значок не отображался в программе.",
            "Новый серебристый логотип Tishora с эффектом жидкого стекла используется в интерфейсе, окне и значке приложения.",
            "Значок Tishora.exe встроен в исполняемый файл и отображается в Проводнике, на панели задач и в Диспетчере задач.",
            "Discord Rich Presence и остальные возможности версии 0.1.6 сохранены.",
        ],
    },
    Rel {
        version: "0.1.6",
        date: "24 декабря 2026",
        title: "Discord Rich Presence",
        summary: "Текущий трек, исполнитель, прогресс и кнопка «Открыть трек» теперь могут отображаться в статусе Discord.",
        changes: &[
            "Discord Rich Presence включается в настройках; по умолчанию используется встроенное приложение Tishora Media.",
            "Application ID можно оставить пустым или указать ID собственного приложения из Discord Developer Portal.",
            "Статус обновляется при смене трека, паузе и перемотке, показывает прогресс и кнопку «Открыть трек» для треков со ссылкой.",
            "При остановке воспроизведения статус очищается, а при запуске или перезапуске Discord подключение восстанавливается автоматически.",
            "Настройка выключена по умолчанию; существующие параметры Tishora сохраняются при обновлении.",
        ],
    },
    Rel {
        version: "0.1.5",
        date: "24 декабря 2026",
        title: "Liquid Glass и тёмная тема",
        summary: "Добавлены настраиваемое Liquid Glass, тёмная тема, рекомендации сервисов, поиск по типам каталога и сгруппированные плейлисты.",
        changes: &[
            "Liquid Glass: 10 цветов акцента и вариант «Стандарт», который использует акцент текущей темы.",
            "Матовость и сила размытия настраиваются отдельно и сохраняются в пользовательских настройках.",
            "Тёмная тема работает как с обычным непрозрачным оформлением, так и с Liquid Glass; тёмное стекло получает глубокие панели и мягкое синее свечение.",
            "Убраны светлая обводка стеклянных панелей и системная рамка Windows.",
            "Подбор треков «Моей волной» ускорен для больших синхронизированных библиотек.",
            "«Моя волна» получает рекомендации из API подключённых сервисов и может добавить треки вне локальной библиотеки.",
            "Поиск группирует треки, исполнителей, альбомы и плейлисты, кэшируя ответы.",
            "Синхронизация загружает плейлисты и их треки постранично; группы плейлистов сворачиваются, добавлены сервисные коллекции «Понравилось».",
            "Настройки сохраняются при обновлении и получают безопасные значения по умолчанию.",
        ],
    },
    Rel {
        version: "0.1.4",
        date: "23 декабря 2026",
        title: "Исправления поиска и «Моей волны»",
        summary: "Внешний поиск теперь можно запускать из каталога, алгоритм «Моей волны» лучше справляется с повторами и пустыми результатами, а уведомление об обновлении подсказывает новую версию.",
        changes: &[
            "Результаты поиска VK без готовой ссылки на поток больше не скрываются: ссылка запрашивается при запуске воспроизведения.",
            "Найденный во внешнем каталоге трек можно поставить в очередь и включить; устаревшие ответы на предыдущий поисковый запрос не подменяют новые результаты.",
            "«Моя волна» исключает дубликаты и непроигрываемые треки, стабильнее выбирает альбом-опору и лучше чередует исполнителей и альбомы.",
            "Вход VK использует актуальный OAuth-домен oauth.vk.ru.",
            "При выходе обновления появляется уведомление «Обновить до X.Y.Z» и постоянная кнопка в заголовке.",
        ],
    },
    Rel {
        version: "0.1.3",
        date: "23 декабря 2026",
        title: "Нативное приложение на Rust",
        summary: "Tishora переписана на Rust: то же окно без WebView, заметно меньше нагрузки на процессор и память, а сервисы, темы и любимые треки остались на месте. На главной появились анимации и «Моя волна», а темы теперь меняют палитру всего интерфейса.",
        changes: &[
            "Приложение для Windows теперь нативное: Rust и egui вместо WebView2 — окно открывается быстрее и почти не нагружает систему.",
            "«Моя волна» на главной: выберите настроение — спокойная, грустная, весёлая, бодрая, для сна, в дорогу, романтическая или фокус — и альбом-опору, а Tishora подберёт треки по жанрам и вашим вкусам.",
            "Анимации на главной и в плеере: парящая обложка с орбитами, живые линии «Волны», плавное появление блоков, а кнопки «Назад», «Play/Pause» и «Вперёд» отзываются на наведение, нажатие и загрузку.",
            "Логотипы Яндекс Музыки, VK Музыки и Spotify в карточках сервисов и на сайте — узнаваемые знаки вместо букв.",
            "Первый запуск сам переносит входы, плейлисты, лайки, историю и настройки из прошлой версии Tishora.",
            "Все 8 тем меняют не только акцент, но и фон, панели и границы, плавно перетекая друг в друга при переключении.",
            "Автообновление проверяет новые выпуски на GitHub и ставит их в один клик.",
        ],
    },
    Rel {
        version: "0.1.2-бета",
        date: "22 декабря 2026",
        title: "Новое имя и логотип — Tishora (бывшая 2.0.0)",
        summary: "Плеер сменил имя на Tishora и получил новый логотип: белая буква «T» с двумя орбитальными росчерками. Сохранённые данные переезжают автоматически.",
        changes: &[
            "Tishora — новое имя плеера и новый логотип на тёмном скруглённом квадрате.",
            "Входы в сервисы, плейлисты, лайки, история и настройки переносятся со старого имени автоматически.",
            "Файл приложения называется Tishora.exe, автообновление продолжает работать.",
            "Ошибки Spotify объясняются простыми словами: Premium у владельца приложения и User Management до 5 аккаунтов.",
        ],
    },
    Rel {
        version: "0.1.1-бета",
        date: "22 декабря 2026",
        title: "Spotify в отдельном окне (бывшая 1.3.0)",
        summary: "Spotify подключается в отдельном окне входа и импортирует библиотеку глубже, а SoundCloud убран: сервис закрыл сторонним плеерам доступ к API.",
        changes: &[
            "Вход через Spotify в отдельном окне, токен продлевается автоматически.",
            "До 300 любимых треков и до 200 треков из каждого плейлиста; играют 30-секундные превью.",
            "SoundCloud удалён — остались три сервиса, которые подключаются по-настоящему.",
        ],
    },
    Rel {
        version: "0.1.0-бета",
        date: "22 декабря 2026",
        title: "Обновление в один клик (бывшая 1.2.0)",
        summary: "Приложение само проверяет выход новых версий и показывает кнопку «Обновить до …».",
        changes: &[
            "Кнопка «Обновить до …» скачивает обновление, проверяет файл и перезапускает плеер.",
            "Проверка обновлений при запуске и раз в несколько часов.",
            "Страница «Что нового» и раздел обновлений в настройках.",
        ],
    },
    Rel {
        version: "0.0.4-бета",
        date: "22 декабря 2026",
        title: "Вход через VK снова работает (бывшая 1.1.2)",
        summary: "VK обновил страницу входа: Tishora научилась принимать ссылку после входа и токен.",
        changes: &[
            "Вход через VK в браузере и вставка ссылки после входа или токена.",
            "Современные токены VK открывают каталог VK Музыки.",
        ],
    },
    Rel {
        version: "0.0.3-бета",
        date: "22 декабря 2026",
        title: "Вход через VK в один клик (бывшая 1.1.1)",
        summary: "VK Музыка подключается кнопкой «Войти через VK».",
        changes: &["Кнопка входа через VK и импорт библиотеки VK Музыки."],
    },
    Rel {
        version: "0.0.2-бета",
        date: "22 декабря 2026",
        title: "Плеер без лишнего (бывшая 1.1.0)",
        summary: "Спокойный минималистичный интерфейс, 8 тем и визуализаторы.",
        changes: &["8 тем оформления, визуализаторы, эквалайзер и боковая панель."],
    },
    Rel {
        version: "0.0.1-бета",
        date: "21 декабря 2026",
        title: "Первый выпуск (бывшая 1.0.0)",
        summary: "Первый выпуск плеера: Яндекс Музыка, локальные файлы, темы.",
        changes: &["Яндекс Музыка по коду устройства, локальные файлы, поиск и очередь."],
    },
];

pub fn viewport_builder() -> egui::ViewportBuilder {
    let mut vb = egui::ViewportBuilder::default()
        .with_title("Tishora")
        .with_inner_size([1240.0, 800.0])
        .with_min_inner_size([980.0, 640.0])
        .with_decorations(false)
        .with_transparent(true);
    // Wayland берёт app_id из окна, X11 — WM_CLASS; по нему окно связывается
    // с ярлыком tishora.desktop (StartupWMClass=tishora).
    #[cfg(target_os = "linux")]
    {
        vb = vb.with_app_id("tishora");
    }
    if let Ok(img) = image::load_from_memory(LOGO_APP) {
        let img = img.to_rgba8();
        let (w, h) = img.dimensions();
        vb = vb.with_icon(egui::IconData { rgba: img.into_raw(), width: w, height: h });
    }
    vb
}

/// Края и углы окна на Linux: системной рамки нет, поэтому изменение размера
/// делают невидимые полосы поверх краёв окна — они отправляют
/// `ViewportCommand::BeginResize` (поддерживается в X11 и Wayland).
#[cfg(target_os = "linux")]
fn linux_resize_handles(ctx: &egui::Context) {
    use egui::ResizeDirection;
    // У развёрнутого на весь экран окна менять размер не нужно: полосы только
    // мешали бы нажатиям у краёв.
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let s = ctx.screen_rect();
    if s.width() < 240.0 || s.height() < 240.0 {
        return;
    }
    let e = 5.0_f32; // толщина полосы у края окна
    let c = 12.0_f32; // сторона угла
    let (left, right, top, bottom) = (s.left(), s.right(), s.top(), s.bottom());
    // Сверху полоса не заходит на три кнопки окна (правый верхний угол), а
    // справа начинается ниже шапки — кнопки закрытия и разворота остаются
    // полностью кликабельными.
    let buttons_left = right - 138.0;
    let below_titlebar = top + 36.0;
    let items: [(Rect, ResizeDirection, CursorIcon); 7] = [
        (
            Rect::from_min_max(pos2(left + c, top), pos2(buttons_left, top + e)),
            ResizeDirection::North,
            CursorIcon::ResizeVertical,
        ),
        (
            Rect::from_min_max(pos2(left, top), pos2(left + c, top + c)),
            ResizeDirection::NorthWest,
            CursorIcon::ResizeNwSe,
        ),
        (
            Rect::from_min_max(pos2(left, top + c), pos2(left + e, bottom - c)),
            ResizeDirection::West,
            CursorIcon::ResizeHorizontal,
        ),
        (
            Rect::from_min_max(pos2(left, bottom - c), pos2(left + c, bottom)),
            ResizeDirection::SouthWest,
            CursorIcon::ResizeNeSw,
        ),
        (
            Rect::from_min_max(pos2(left + c, bottom - e), pos2(right - c, bottom)),
            ResizeDirection::South,
            CursorIcon::ResizeVertical,
        ),
        (
            Rect::from_min_max(pos2(right - c, bottom - c), pos2(right, bottom)),
            ResizeDirection::SouthEast,
            CursorIcon::ResizeNwSe,
        ),
        (
            Rect::from_min_max(pos2(right - e, below_titlebar), pos2(right, bottom - c)),
            ResizeDirection::East,
            CursorIcon::ResizeHorizontal,
        ),
    ];
    for (i, (rect, dir, cursor)) in items.into_iter().enumerate() {
        egui::Area::new(Id::new(("linux-resize", i)))
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .movable(false)
            .constrain(false)
            .interactable(true)
            .show(ctx, |ui| {
                let (_, resp) = ui.allocate_exact_size(rect.size(), Sense::drag());
                if resp.hovered() || resp.dragged() {
                    ui.ctx().set_cursor_icon(cursor);
                }
                if resp.drag_started() {
                    ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(dir));
                }
            });
    }
}

fn palette_for_state(state: &AppState) -> Palette {
    let base = theme::palette(&state.theme);
    if state.liquid_glass {
        theme::liquid_glass(base, state.glass_color, state.glass_matte, state.glass_blur)
    } else {
        base
    }
}

fn palette_key(state: &AppState) -> String {
    format!(
        "{}:{}:{}:{}:{}",
        state.theme,
        u8::from(state.liquid_glass),
        state.glass_color.min(10),
        state.glass_matte.min(100),
        state.glass_blur.min(100)
    )
}

/// Нормализует идентификатор микса VK: всё неизвестное считаем «Для вас».
fn vk_mix_id_or_default(id: &str) -> &'static str {
    if id == api::VK_MIX_MY_MUSIC {
        api::VK_MIX_MY_MUSIC
    } else {
        api::VK_MIX_FOR_YOU
    }
}

/// Человекочитаемое имя микса VK для заголовков и метаданных.
fn vk_mix_label(mix_id: &str) -> &'static str {
    if mix_id == api::VK_MIX_MY_MUSIC {
        "Мои треки"
    } else {
        "Для вас"
    }
}

/// В минималистичной теме у карточек нет тяжёлых теней — только тонкая рамка.
fn glass_shadow(_pal: &Palette) -> egui::Shadow {
    egui::Shadow::NONE
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    Home,
    Wave,
    Search,
    Library,
    Liked,
    Recent,
    Local,
    Settings,
}

/// Вкладки единого хаба «Настройки».
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SettingsTab {
    Appearance,
    Integrations,
    Updates,
    About,
}

impl SettingsTab {
    const ALL: [SettingsTab; 4] = [
        SettingsTab::Appearance,
        SettingsTab::Integrations,
        SettingsTab::Updates,
        SettingsTab::About,
    ];

    fn label(self) -> &'static str {
        match self {
            SettingsTab::Appearance => "Оформление",
            SettingsTab::Integrations => "Интеграции",
            SettingsTab::Updates => "Обновления",
            SettingsTab::About => "О приложении",
        }
    }

    fn glyph(self) -> &'static str {
        match self {
            SettingsTab::Appearance => IC_PALETTE,
            SettingsTab::Integrations => IC_PLUG,
            SettingsTab::Updates => IC_DOWNLOAD,
            SettingsTab::About => IC_INFO,
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }
}

#[derive(Clone)]
enum Resolved {
    Url { cache_key: String, url: String, preview: bool },
    File { path: String },
}

enum SyncCfg {
    Yandex(YandexCfg),
    Spotify(SpotifyCfg),
}

enum Msg {
    Synced { provider: &'static str, result: Result<api::Imported, String>, cfg: Option<SyncCfg> },
    Search {
        query: String,
        provider: &'static str,
        result: Result<api::CatalogSearch, String>,
        /// Обновлённый токен Spotify (refresh мог выпустить новый access/refresh).
        cfg: Option<SyncCfg>,
    },
    /// Ответ «Волны Spotify» вместе с обновлённым SpotifyCfg (токены могли обновиться).
    SpotifyWave {
        result: Result<Vec<Track>, String>,
        cfg: SpotifyCfg,
        /// true — догрузка в конец уже собранной волны.
        append: bool,
    },
    VkMixStarted {
        result: Result<(Vec<api::VkMixCategory>, api::VkMixOptions, Vec<Track>), String>,
        cfg: VkCfg,
        mix_id: String,
        seq: u64,
    },
    VkMixBatch {
        result: Result<Vec<Track>, String>,
        cfg: VkCfg,
        mix_id: String,
        seq: u64,
    },
    RotorSession { result: Result<api::YandexWaveSession, String>, cfg: YandexCfg },
    RotorBatch { result: Result<api::YandexWaveBatch, String>, cfg: YandexCfg },
    RotorFeedback(YandexCfg),
    PlayReady(String, Result<Resolved, String>),
    Cover(String, Result<Vec<u8>, String>),
    YandexCode { user_code: String, url: String },
    YandexDone(Result<YandexCfg, String>),
    SpotifyDone(Result<SpotifyCfg, String>),
    /// Трек, загруженный по ссылке Spotify (превью без входа и Premium).
    SpotifyLink(Result<Track, String>),
    UpdateChecked(Result<Option<api::UpdateInfo>, String>),
    UpdateDownloaded(Result<PathBuf, String>),
    /// Метаданные старых лайков, от которых в хранилище остался только id.
    LikedRecovered { result: Result<Vec<Track>, String>, cfg: Option<SyncCfg> },
}

struct YandexLoginUi {
    user_code: String,
    url: String,
}

#[derive(Default)]
struct UpdateUi {
    checking: bool,
    info: Option<api::UpdateInfo>,
    error: Option<String>,
    downloading: bool,
    download_error: Option<String>,
    manual: bool,
    last_checked: Option<Instant>,
}

#[derive(Default)]
struct SearchUi {
    groups: Vec<(&'static str, api::CatalogSearch)>,
    errors: Vec<(&'static str, String)>,
    in_flight: usize,
    finished: bool,
}

type DiscordSig = (
    bool,
    String,
    Option<(String, String, String, String, Option<String>)>,
    PlayState,
    i64,
    i64,
);

pub struct TishoraApp {
    store: Store,
    pal: Palette,
    audio: AudioHandle,
    play: Playback,
    last_finished_seq: u64,
    view: View,
    /// Активная вкладка хаба «Настройки».
    settings_tab: SettingsTab,
    /// Момент последней смены экрана — для плавного появления контента.
    view_enter: Instant,
    open_playlist: Option<Playlist>,
    nav_back: Vec<(View, Option<Playlist>)>,
    nav_fwd: Vec<(View, Option<Playlist>)>,
    now_playing: bool,
    queue_open: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    logos: HashMap<&'static str, TextureHandle>,
    /// Те же логотипы в оттенках серого — для монохромных тем.
    logos_bw: HashMap<&'static str, TextureHandle>,
    logo_mark: TextureHandle,
    /// Пользовательская картинка фона окна и путь, для которого она загружена.
    bg_tex: Option<TextureHandle>,
    bg_tex_path: String,
    bg_tex_error: String,
    covers: HashMap<String, TextureHandle>,
    cover_pending: HashSet<String>,
    query: String,
    last_query: String,
    search_pending: Option<Instant>,
    search: SearchUi,
    search_cache: HashMap<String, (Instant, api::CatalogSearch)>,
    discord: discord::DiscordRpc,
    discord_sig: Option<DiscordSig>,
    catalog_tracks: HashMap<String, Track>,
    current_id: Option<String>,
    pending_play: Option<String>,
    queue: Vec<String>,
    queue_index: usize,
    yandex_login: Option<YandexLoginUi>,
    yandex_stop: Arc<AtomicBool>,
    spotify_stop: Arc<AtomicBool>,
    spotify_logging: bool,
    /// Показаны ли расширенные настройки Spotify (свой Client ID и Redirect URI).
    spotify_advanced_open: bool,
    /// Последняя догрузка «Волны Spotify» не дала новых треков — не дёргаем Spotify повторно.
    spotify_wave_exhausted: bool,
    /// Сколько подряд треков Spotify остались без превью — после нескольких пропусков останавливаемся.
    spotify_preview_fail_streak: u8,
    /// id лайков, для которых в этом сеансе уже запрошены метаданные.
    liked_recovery_tried: HashSet<String>,
    /// Сколько фоновых запросов метаданных лайков ещё выполняется.
    liked_recovery_pending: usize,
    /// Последняя ошибка загрузки метаданных лайков (показывается в «Мне нравится»).
    liked_recovery_error: Option<String>,
    vk_input: String,
    spotify_input: String,
    /// Ссылка на трек Spotify для превью без входа и Premium.
    spotify_link_input: String,
    spotify_link_loading: bool,
    syncing: HashSet<&'static str>,
    last_sync_msg: HashMap<&'static str, String>,
    update: UpdateUi,
    update_dialog: bool,
    update_progress: Arc<AtomicU64>,
    next_update_check: Instant,
    toast: Option<(String, Instant)>,
    startup_done: bool,
    /// Момент запуска приложения — по нему отсчитывается заставка.
    launch_at: Instant,
    /// Заставка начала растворяться: интерфейс уже рисуется под ней.
    splash_revealed: bool,
    /// Время входа на главную — для плавного появления блоков.
    home_enter: Instant,
    /// Плавная смена темы: откуда, куда и когда начали.
    theme_target: String,
    theme_from: Palette,
    theme_start: Option<Instant>,
    /// Кэш «Моей волны»: пересобирается при смене настроения, альбома, библиотеки или seed.
    wave: Option<wave::WaveResult>,
    wave_key: String,
    wave_seed: u64,
    /// Кэш рекомендаций сервисов (отдельно от локальной библиотеки).
    remote_wave: HashMap<&'static str, Vec<Track>>,
    wave_loading: HashSet<&'static str>,
    wave_errors: HashMap<&'static str, String>,
    rotor_session: Option<api::YandexWaveSession>,
    rotor_loading: bool,
    rotor_batch_loading: bool,
    rotor_seen: HashSet<String>,
    rotor_batches: HashMap<String, String>,
    vk_mix_settings: Vec<api::VkMixCategory>,
    vk_mix_seen: HashSet<String>,
    vk_mix_batch_loading: bool,
    vk_mix_exhausted: bool,
    /// Номер последнего запроса VK Микса: ответы на устаревшие запросы игнорируются.
    vk_mix_request_seq: u64,
    /// После смены настроек уже играющий VK Микс должен зазвучать заново.
    vk_autoplay_on_start: bool,
    wave_queue_active: bool,
    /// Раскрыта ли панель настроек «Моей волны» / «ВК Микса» (кнопки «Изменить Волну» / «Настрой Микс»).
    wave_settings_open: bool,
    /// Открыто ли модальное окно «Сменить стиль» с выбором темы и Liquid Glass.
    style_window: bool,
    collapsed_playlist_groups: HashSet<&'static str>,
    /// Импульсы анимаций кнопок «назад», Play/Pause и «вперёд».
    pulse_prev: Option<Instant>,
    pulse_next: Option<Instant>,
    pulse_play: Option<Instant>,
}

fn tex_from_png(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    tex_from_png_opts(ctx, name, bytes, TextureOptions::LINEAR)
}

fn tex_from_png_opts(ctx: &egui::Context, name: &str, bytes: &[u8], opts: TextureOptions) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img.into_raw());
    Some(ctx.load_texture(name, ci, opts))
}

/// Чёрно-белая версия логотипа: те же альфа-канал и светотень, но без цветного тона.
fn tex_from_png_gray(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let mut raw = img.into_raw();
    for px in raw.chunks_exact_mut(4) {
        let l = (0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32)
            .round()
            .clamp(0.0, 255.0) as u8;
        px[0] = l;
        px[1] = l;
        px[2] = l;
    }
    let ci = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &raw);
    Some(ctx.load_texture(name, ci, TextureOptions::LINEAR))
}

/// Настраивает системный материал и скругляет углы окна средствами Windows 11 (DWM).
#[cfg(windows)]
fn enable_rounded_window(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    if let Ok(handle) = cc.window_handle() {
        if let RawWindowHandle::Win32(w) = handle.as_raw() {
            let hwnd = w.hwnd.get() as windows_sys::Win32::Foundation::HWND;
            let pref: i32 = windows_sys::Win32::Graphics::Dwm::DWMWCP_ROUND;
            unsafe {
                windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                    hwnd,
                    windows_sys::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    &pref as *const i32 as *const core::ffi::c_void,
                    core::mem::size_of::<i32>() as u32,
                );
                // Acrylic-подложка видна только там, где egui рисует полупрозрачные цвета.
                // В обычной теме палитра остаётся полностью непрозрачной.
                let backdrop: i32 = windows_sys::Win32::Graphics::Dwm::DWMSBT_TRANSIENTWINDOW;
                windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                    hwnd,
                    windows_sys::Win32::Graphics::Dwm::DWMWA_SYSTEMBACKDROP_TYPE as u32,
                    &backdrop as *const i32 as *const core::ffi::c_void,
                    core::mem::size_of::<i32>() as u32,
                );
                // Убираем светлую системную рамку вокруг окна: на тёмном стекле она
                // выглядела как белая обводка по краям и углам.
                let no_border: u32 = windows_sys::Win32::Graphics::Dwm::DWMWA_COLOR_NONE;
                windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                    hwnd,
                    windows_sys::Win32::Graphics::Dwm::DWMWA_BORDER_COLOR as u32,
                    &no_border as *const u32 as *const core::ffi::c_void,
                    core::mem::size_of::<u32>() as u32,
                );
            }
        }
    }
}

/// На Linux окно рисует собственную шапку и тянется за края
/// (`linux_resize_handles`), системный DWM не нужен.
#[cfg(not(windows))]
fn enable_rounded_window(_cc: &eframe::CreationContext<'_>) {}

fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Мягкий «пружинный» выезд с небольшим перелётом — для появления знака на заставке.
fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158_f32;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// Длительность заставки при запуске и длина её растворения в интерфейс (секунды).
/// Заставка идёт по собственному таймеру и не обрывается, даже если приложение уже
/// загрузилось: анимация всегда проигрывается целиком.
const SPLASH_TOTAL: f32 = 3.4;
const SPLASH_FADE: f32 = 0.6;
/// С какого момента заставка начинает растворяться и под ней проявляется интерфейс.
const SPLASH_FADE_START: f32 = SPLASH_TOTAL - SPLASH_FADE;

/// Множитель непрозрачности заставки: 1 — полный показ, 0 — заставка завершена.
fn splash_envelope(t: f32) -> f32 {
    1.0 - smoothstep01((t - SPLASH_FADE_START) / SPLASH_FADE)
}

/// Заполнение полосы загрузки на заставке: к началу растворения — 100%.
fn splash_progress(t: f32) -> f32 {
    let k = (t / SPLASH_FADE_START).clamp(0.0, 1.0);
    // Мягкий старт и плавное окончание, без резкого рывка.
    k * 0.5 + (k * k * (3.0 - 2.0 * k)) * 0.5
}

/// Радиальное свечение: меш-«звезда» из центра к прозрачному краю (без ступенек).
fn radial_glow(p: &egui::Painter, center: Pos2, radius: f32, color: Color32, inner_a: f32, outer_a: f32) {
    if radius <= 1.0 || (inner_a <= 0.002 && outer_a <= 0.002) {
        return;
    }
    const SEG: usize = 44;
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, alpha(color, inner_a));
    for i in 0..SEG {
        let ang = i as f32 / SEG as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(
            pos2(center.x + radius * ang.cos(), center.y + radius * ang.sin()),
            alpha(color, outer_a),
        );
    }
    for i in 0..SEG as u32 {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % SEG as u32);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Вертикальный градиент на весь прямоугольник (например, фон заставки).
fn vgradient(p: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    p.add(egui::Shape::mesh(mesh));
}

/// Ширина строки с разрядкой (egui не умеет letter-spacing — раскладываем по буквам).
fn tracked_width(p: &egui::Painter, text: &str, font: &FontId, tracking: f32) -> f32 {
    let mut w = 0.0;
    for ch in text.chars() {
        let g = p.layout_no_wrap(ch.to_string(), font.clone(), Color32::WHITE);
        w += g.size().x + tracking;
    }
    (w - tracking).max(0.0)
}

/// Рисует строку по буквам с разрядкой и выравниванием по центру по вертикали.
fn draw_tracked(
    p: &egui::Painter,
    x: f32,
    center_y: f32,
    text: &str,
    font: &FontId,
    tracking: f32,
    color: Color32,
) {
    let mut cx = x;
    for ch in text.chars() {
        let g = p.layout_no_wrap(ch.to_string(), font.clone(), color);
        let w = g.size().x;
        let h = g.size().y;
        if ch != ' ' {
            p.galley(pos2(cx, center_y - h * 0.5), g, color);
        }
        cx += w + tracking;
    }
}

/// Прогресс импульса кнопки: 0 в момент нажатия → 1 через 0.45 с.
fn pulse_progress(p: Option<Instant>, secs: f32) -> f32 {
    match p {
        Some(t) => (t.elapsed().as_secs_f32() / secs).clamp(0.0, 1.0),
        None => 1.0,
    }
}

/// Анимированный эквалайзер из трёх полосок. Если музыка не играет — полоски замирают.
fn draw_eq_bars(p: &egui::Painter, center: Pos2, time: f64, active: bool, color: Color32, w: f32, h: f32) {
    let heights: [f32; 3] = if active {
        let t = time as f32;
        [
            0.42 + 0.36 * (t * 5.1).sin().abs(),
            0.55 + 0.45 * (t * 6.7 + 1.3).sin().abs(),
            0.38 + 0.40 * (t * 4.3 + 2.4).sin().abs(),
        ]
    } else {
        [0.55, 0.95, 0.65]
    };
    let bw = (w * 0.26).max(2.0);
    let gap = (w - bw * 3.0) / 2.0;
    let x0 = center.x - w * 0.5;
    for (i, k) in heights.iter().enumerate() {
        let bh = (h * k).max(2.0);
        let x = x0 + i as f32 * (bw + gap);
        p.rect_filled(
            Rect::from_min_max(pos2(x, center.y - bh * 0.5), pos2(x + bw, center.y + bh * 0.5)),
            CornerRadius::same(1),
            color,
        );
    }
}

/// Дуга окружности (для прогресса и спиннера загрузки).
fn stroke_arc(p: &egui::Painter, c: Pos2, radius: f32, start: f32, span: f32, stroke: Stroke) {
    let segs = ((span.abs() * radius) / 3.0).ceil().clamp(8.0, 96.0) as usize;
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let a = start + span * i as f32 / segs as f32;
        pts.push(pos2(c.x + radius * a.cos(), c.y + radius * a.sin()));
    }
    // Единая ломаная без стыков — кольцо прогресса выглядит гладким, а не «бусинами».
    p.add(egui::Shape::line(pts, stroke));
}

/// Одна светящаяся лента волны. Полоса строится мешем: по ширине цвет плавно
/// перетекает через три опорных цвета, а по толщине яркость спадает от ядра
/// к прозрачным внешним кромкам — получается мягкое свечение без ступенек.
#[allow(clippy::too_many_arguments)]
fn wave_ribbon(
    p: &egui::Painter,
    rect: Rect,
    time: f32,
    energy: f32,
    bias: f32,
    amp: f32,
    cycles: f32,
    speed: f32,
    phase: f32,
    core: f32,
    halo: f32,
    alpha_core: f32,
    cols: [Color32; 3],
) {
    use std::f32::consts::{PI, TAU};
    const N: usize = 72;
    const ROW_ALPHA: [f32; 11] = [0.0, 0.03, 0.085, 0.20, 0.58, 1.0, 0.58, 0.20, 0.085, 0.03, 0.0];
    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve((N + 1) * ROW_ALPHA.len());
    mesh.indices.reserve(N * (ROW_ALPHA.len() - 1) * 6);
    let e = 0.72 + 0.28 * energy.clamp(0.0, 1.0);
    for i in 0..=N {
        let f = i as f32 / N as f32;
        let edge = smoothstep01(f / 0.10) * smoothstep01((1.0 - f) / 0.10);
        let x = rect.left() + rect.width() * f;
        let ang = f * TAU * cycles + phase + time * speed;
        let env = (f * PI).sin().powf(0.55);
        let y = rect.center().y
            + bias * rect.height()
            + (ang.sin() * 0.72 + (ang * 1.7 + 1.3).sin() * 0.28) * amp * rect.height() * e * env;
        let wobble = 0.62 + 0.38 * (f * TAU * 1.15 + phase * 0.7 - time * speed * 0.75).sin();
        let hw = (halo * wobble).max(core * 2.8);
        let offs = [
            -hw,
            -hw * 0.80,
            -hw * 0.58,
            -hw * 0.38,
            -core,
            0.0,
            core,
            hw * 0.38,
            hw * 0.58,
            hw * 0.80,
            hw,
        ];
        let col_f = if f < 0.5 {
            mix(cols[0], cols[1], f * 2.0)
        } else {
            mix(cols[1], cols[2], (f - 0.5) * 2.0)
        };
        for (r, off) in offs.iter().enumerate() {
            let a = alpha_core * ROW_ALPHA[r] * edge;
            mesh.colored_vertex(pos2(x, y + off), alpha(col_f, a));
        }
    }
    let rows = ROW_ALPHA.len() as u32;
    for i in 0..N as u32 {
        for r in 0..rows - 1 {
            let a = i * rows + r;
            let b = (i + 1) * rows + r;
            let c = a + 1;
            let d = b + 1;
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

/// Большая анимированная волна «Моей волны»: несколько разноцветных светящихся
/// лент, плавно перетекающих друг в друга, и мерцающие искры — как в Яндекс Музыке.
fn draw_wave_ribbons(
    p: &egui::Painter,
    rect: Rect,
    pal: &Palette,
    time: f64,
    energy: f32,
    glow: (Color32, Color32, Color32),
) {
    if rect.width() < 80.0 || rect.height() < 28.0 {
        return;
    }
    let (a, b, c) = glow;
    let tt = time as f32;
    let sparkle_k = if pal.dark { 1.0 } else { 0.55 };
    for i in 0..14usize {
        let fx = ((i as f32 * 0.618_034 + 0.13) % 1.0).clamp(0.04, 0.96);
        let fy = ((i as f32 * 0.381_966 + 0.29) % 1.0).clamp(0.10, 0.90);
        let seed = i as f32 * 1.7;
        let x = rect.left() + rect.width() * (fx + 0.010 * (tt * 0.22 + seed).sin());
        let y = rect.top() + rect.height() * (fy + 0.045 * (tt * 0.26 + seed * 1.3).cos());
        let tw = 0.5 + 0.5 * (tt * (0.55 + 0.07 * (i % 5) as f32) + seed * 2.3).sin();
        let tw = tw * tw;
        let col = match i % 3 {
            0 => a,
            1 => b,
            _ => c,
        };
        p.circle_filled(pos2(x, y), 2.2 + 1.8 * tw, alpha(col, (0.14 + 0.12 * tw) * sparkle_k));
        p.circle_filled(
            pos2(x, y),
            0.9 + 0.6 * tw,
            alpha(mix(col, Color32::WHITE, 0.35), (0.35 + 0.35 * tw) * sparkle_k),
        );
    }
    let bright = |col: Color32, k: f32| mix(col, Color32::WHITE, k);
    // Дальние мягкие ленты — атмосфера и объём.
    wave_ribbon(p, rect, tt, energy, 0.14, 0.15, 0.80, 0.52, 5.1, 5.0, 26.0, 0.20, [a, c, b]);
    // Средние цветные ленты.
    wave_ribbon(p, rect, tt, energy, 0.08, 0.19, 1.10, 1.22, 4.0, 1.9, 11.0, 0.46, [c, b, a]);
    wave_ribbon(p, rect, tt, energy, -0.05, 0.17, 1.90, 0.72, 2.1, 2.3, 13.0, 0.52, [b, a, c]);
    // Главная широкая лента.
    wave_ribbon(p, rect, tt, energy, 0.01, 0.23, 1.35, 0.95, 0.4, 3.2, 17.0, 0.70, [a, c, b]);
    wave_ribbon(p, rect, tt, energy, -0.10, 0.13, 2.45, 1.48, 1.2, 1.3, 7.0, 0.42, [b, c, a]);
    // Яркая тонкая линия поверх — блик.
    wave_ribbon(
        p,
        rect,
        tt,
        energy,
        0.0,
        0.25,
        1.55,
        1.05,
        3.2,
        1.05,
        5.5,
        0.80,
        [bright(a, 0.45), bright(b, 0.35), bright(c, 0.45)],
    );
}

fn smoothstep01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Цвета фонового свечения «Моей волны». У цветных тем берутся акценты палитры,
/// а у нейтральных (например, «Серебро» в Liquid Glass) они подмешиваются
/// к сине-голубым, чтобы свечение не превращалось в серое пятно.
fn wave_glow_colors(pal: &Palette) -> (Color32, Color32, Color32) {
    if pal.mono {
        // Чёрно-белые темы: свечение волны — только оттенки серого.
        return (
            pal.accent,
            mix(pal.accent, pal.text2, 0.65),
            mix(pal.accent, pal.text3, 0.55),
        );
    }
    let chroma = |c: Color32| {
        let mx = c.r().max(c.g()).max(c.b()) as f32;
        let mn = c.r().min(c.g()).min(c.b()) as f32;
        mx - mn
    };
    let gray = ((42.0 - chroma(pal.accent).min(chroma(pal.accent2))) / 42.0).clamp(0.0, 1.0);
    let a = mix(pal.accent, Color32::from_rgb(0x5b, 0x6c, 0xff), gray);
    let b = mix(pal.accent2, Color32::from_rgb(0x2f, 0xb8, 0xd9), gray);
    let violet = mix(pal.accent, Color32::from_rgb(0xe0, 0x7a, 0xc8), 0.45);
    let c = mix(violet, Color32::from_rgb(0xb8, 0x6b, 0xe6), gray);
    (a, b, c)
}

/// Мягкое многоцветное свечение внутри карточки: сетка с плавными цветными
/// пятнами, затухающими у самых краёв, чтобы не выходить за скруглённые углы.
/// `blobs`: (центр по X 0..1, центр по Y 0..1, радиус в долях ширины, цвет).
fn paint_card_glow(p: &egui::Painter, rect: Rect, blobs: &[(f32, f32, f32, Color32)]) {
    if !rect.is_positive() || rect.width() < 40.0 || rect.height() < 40.0 {
        return;
    }
    const NX: usize = 28;
    const NY: usize = 20;
    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve((NX + 1) * (NY + 1));
    mesh.indices.reserve(NX * NY * 6);
    for iy in 0..=NY {
        let fy = iy as f32 / NY as f32;
        let ey = smoothstep01(fy / 0.10) * smoothstep01((1.0 - fy) / 0.10);
        for ix in 0..=NX {
            let fx = ix as f32 / NX as f32;
            let ex = smoothstep01(fx / 0.07) * smoothstep01((1.0 - fx) / 0.07);
            let edge = ex * ey;
            let mut cr = 0.0f32;
            let mut cg = 0.0f32;
            let mut cb = 0.0f32;
            let mut ca = 0.0f32;
            if edge > 0.001 {
                for (bx, by, br, col) in blobs {
                    let dx = (fx - bx) * rect.width();
                    let dy = (fy - by) * rect.height();
                    let rr = (*br * rect.width()).max(1.0);
                    let d = ((dx * dx + dy * dy).sqrt() / rr).clamp(0.0, 1.0);
                    let w = (1.0 - d) * (1.0 - d);
                    if w > 0.0005 {
                        let a = w * edge * (col.a() as f32 / 255.0);
                        cr += col.r() as f32 * a;
                        cg += col.g() as f32 * a;
                        cb += col.b() as f32 * a;
                        ca += a;
                    }
                }
            }
            let a = ca.clamp(0.0, 1.0);
            let color = if ca > 0.0001 && a > 0.0 {
                Color32::from_rgba_unmultiplied(
                    (cr / ca).round().clamp(0.0, 255.0) as u8,
                    (cg / ca).round().clamp(0.0, 255.0) as u8,
                    (cb / ca).round().clamp(0.0, 255.0) as u8,
                    (a * 255.0).round() as u8,
                )
            } else {
                Color32::TRANSPARENT
            };
            mesh.colored_vertex(
                pos2(rect.left() + rect.width() * fx, rect.top() + rect.height() * fy),
                color,
            );
        }
    }
    for iy in 0..NY {
        for ix in 0..NX {
            let i = (iy * (NX + 1) + ix) as u32;
            let j = i + (NX + 1) as u32;
            mesh.add_triangle(i, i + 1, j);
            mesh.add_triangle(i + 1, j + 1, j);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

#[derive(Clone, Copy, PartialEq)]
enum TKind {
    Prev,
    Next,
    Play,
}

/// Кнопка управления воспроизведением с анимациями: плавное наведение, отклик на нажатие,
/// импульс-кольцо, перетекание Play↔Pause, вращающийся индикатор загрузки и дуга прогресса.
fn transport_button(
    ui: &mut Ui,
    pal: &Palette,
    id: Id,
    center: Pos2,
    radius: f32,
    kind: TKind,
    playing: bool,
    loading: bool,
    progress: f32,
    pulse: Option<Instant>,
) -> Response {
    let ctx = ui.ctx().clone();
    let hit_r = radius + 7.0;
    let hit = Rect::from_center_size(center, vec2(hit_r * 2.0, hit_r * 2.0));
    let resp = ui.interact(hit, id, Sense::click());
    if resp.hovered() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    let p = ui.painter();
    let time = ctx.input(|i| i.time) as f32;
    let hov = ctx.animate_bool_with_time(id.with("hv"), resp.hovered(), 0.18);
    let press = if resp.is_pointer_button_down_on() { 0.92 } else { 1.0 };
    let pa = pulse_progress(pulse, 0.45);
    let bounce = if pa < 1.0 { (std::f32::consts::PI * pa).sin() } else { 0.0 };

    // Импульс-кольцо после нажатия.
    if pa < 1.0 {
        let rr = radius * (1.05 + 0.55 * pa);
        let col = alpha(pal.accent, 0.42 * (1.0 - pa));
        stroke_arc(p, center, rr, 0.0, std::f32::consts::TAU - 0.001, Stroke::new(2.0 * (1.0 - pa) + 0.4, col));
    }

    match kind {
        TKind::Play => {
            let r = radius * (1.0 + 0.035 * hov) * press * (1.0 + 0.06 * bounce);
            if loading {
                p.circle_filled(center, r, alpha(pal.accent, 0.14));
                p.circle_stroke(center, r, Stroke::new(1.5_f32, alpha(pal.accent, 0.25)));
                let start = time * 4.6;
                stroke_arc(p, center, r + 4.5, start, 1.9, Stroke::new(2.8_f32, pal.accent));
                icon(p, center, r * 0.78, IC_PAUSE, pal.accent);
            } else {
                // Плавное перетекание Play ↔ Pause.
                let t = ctx.animate_bool_with_time(id.with("pp"), playing, 0.22);
                let morph = 4.0 * t * (1.0 - t); // 0 → 1 → 0
                // Иконка Play/Pause рисуется цветом, контрастным заливке (opaque, а не
                // полупрозрачный pal.bg из Liquid Glass — иначе значок исчезал на круге).
                let play_fg = opaque(pal.bg);
                let circle_fill = mix(pal.text, mix(pal.text, play_fg, 0.14), hov);
                // Мягкое свечение при наведении.
                if hov > 0.01 {
                    p.circle_filled(center, r + 5.0 + 2.0 * hov, alpha(pal.text, 0.07 * hov));
                }
                p.circle_filled(center, r, circle_fill);
                // Тонкая дуга прогресса вокруг кнопки во время воспроизведения.
                if playing && !loading {
                    let ring_r = radius + 6.0;
                    stroke_arc(p, center, ring_r, 0.0, std::f32::consts::TAU - 0.001, Stroke::new(2.0_f32, alpha(pal.text, 0.10)));
                    if progress > 0.002 {
                        let start = -std::f32::consts::FRAC_PI_2;
                        stroke_arc(p, center, ring_r, start, std::f32::consts::TAU * progress.clamp(0.0, 1.0), Stroke::new(2.2_f32, pal.accent));
                    }
                }
                let base_pause = radius * 0.80 * (1.0 + 0.13 * morph);
                let base_play = radius * 0.82 * (1.0 + 0.13 * morph);
                if t < 0.995 {
                    let col = alpha(play_fg, 1.0 - t);
                    let off = vec2(1.2 * radius / 19.0, 0.0);
                    icon(p, center + off, base_play, IC_PLAY, col);
                }
                if t > 0.005 {
                    let col = alpha(play_fg, t);
                    icon(p, center, base_pause, IC_PAUSE, col);
                }
            }
        }
        TKind::Prev | TKind::Next => {
            let r = radius * (1.0 + 0.06 * hov) * press * (1.0 + 0.08 * bounce);
            if hov > 0.01 {
                p.circle_filled(center, r, alpha(pal.surface2, 0.92 * hov));
                p.circle_stroke(center, r, Stroke::new(1.0_f32, alpha(pal.border_strong, 0.9 * hov)));
            }
            let col = mix(pal.text2, pal.text, hov);
            let dir = if kind == TKind::Prev { -1.0 } else { 1.0 };
            let nudge = dir * (2.6 * radius / 18.0) * bounce;
            let gs = radius * 0.88 * (1.0 + 0.08 * bounce);
            icon(p, center + vec2(nudge, 0.0), gs, if kind == TKind::Prev { IC_PREV } else { IC_NEXT }, col);
        }
    }
    resp
}

/// Тёмная приглушающая подложка ПОД панелями Liquid Glass: не даёт светлому
/// рабочему столу/окну «выбеливать» тёмное стекло (Acrylic просвечивает сквозь неё).
/// Рисуется в фоновом слое до панелей, поэтому не затемняет текст и виджеты.
fn glass_backdrop(ctx: &egui::Context, pal: &Palette) {
    let rect = ctx.screen_rect();
    if rect.is_positive() && pal.dark {
        let painter = ctx.layer_painter(egui::LayerId::background());
        let fill = if pal.mono {
            Color32::from_rgba_unmultiplied(0, 0, 0, 208)
        } else {
            Color32::from_rgba_unmultiplied(4, 6, 13, 200)
        };
        painter.rect_filled(rect, CornerRadius::ZERO, fill);
    }
}

// ------------------------------------------------------------------ минималистичное стекло

/// Плоская подложка панели: ровная заливка без градиентов, свечений и бликов.
/// `tone` (0..1) едва заметно подмешивает акцент — только для активных элементов.
fn glass_surface(p: &egui::Painter, pal: &Palette, rect: Rect, radius: u8, tone: f32) {
    if !rect.is_positive() || rect.width() < 2.0 || rect.height() < 2.0 {
        return;
    }
    let t = (tone * 0.5).clamp(0.0, 0.12);
    let fill = if t > 0.0 { mix(pal.surface, pal.accent, t) } else { pal.surface };
    p.rect_filled(rect, CornerRadius::same(radius), fill);
}

/// Плоская карточка: ровная заливка, тонкая рамка, без теней и бликов.
/// Возвращает результат замыкания; ширину выставляет по доступной.
fn glass_card<R>(
    ui: &mut Ui,
    pal: &Palette,
    radius: u8,
    tone: f32,
    margin: i8,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let t = (tone * 0.5).clamp(0.0, 0.12);
    let fill = if t > 0.0 { mix(pal.surface, pal.accent, t) } else { pal.surface };
    Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(Margin::same(margin))
        .stroke(Stroke::new(1.0_f32, pal.border))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Раскладывает элементы разной ширины по строкам (как flex-wrap): (индекс, ширина).
fn flow_rows(widths: &[f32], max_w: f32, gap: f32) -> Vec<Vec<(usize, f32)>> {
    let mut rows: Vec<Vec<(usize, f32)>> = Vec::new();
    let mut cur: Vec<(usize, f32)> = Vec::new();
    let mut x = 0.0f32;
    for (i, w) in widths.iter().enumerate() {
        let w = *w;
        if !cur.is_empty() && x + w > max_w + 0.5 {
            rows.push(std::mem::take(&mut cur));
            x = 0.0;
        }
        cur.push((i, w));
        x += w + gap;
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    rows
}

impl TishoraApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        load_ui_fonts(ctx);
        enable_rounded_window(cc);

        let store = Store::load_or_migrate();
        let pal = palette_for_state(&store.state);
        let (tx, rx) = mpsc::channel();
        let audio = AudioHandle::spawn();
        let mut logos = HashMap::new();
        let mut logos_bw = HashMap::new();
        for (id, bytes) in [("yandex", LOGO_YANDEX), ("vk", LOGO_VK), ("spotify", LOGO_SPOTIFY)] {
            if let Some(t) = tex_from_png(ctx, &format!("logo-{}", id), bytes) {
                logos.insert(id, t);
            }
            if let Some(t) = tex_from_png_gray(ctx, &format!("logo-{}-bw", id), bytes) {
                logos_bw.insert(id, t);
            }
        }
        // Знак логотипа с мип-уровнями: остаётся гладким при любом размере (20–56 px).
        let mark_opts = TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
        let logo_mark = tex_from_png_opts(ctx, "tishora-logo-mark", LOGO_MARK, mark_opts).unwrap_or_else(|| {
            ctx.load_texture("empty-mark", egui::ColorImage::new([2, 2], Color32::TRANSPARENT), TextureOptions::LINEAR)
        });
        let volume = if store.state.muted { 0.0 } else { store.state.volume };
        audio.send(AudioCmd::SetVolume(volume));
        let queue = store.state.queue_ids.clone();
        let spotify_input = store.providers.spotify.client_id.clone();
        // Если в сборке есть встроенный Client ID, «расширенные настройки» скрыты,
        // но сохранённый со старой версии свой Client ID сразу показываем — чтобы
        // его можно было очистить и перейти на встроенный ID Tishora.
        let spotify_advanced_open =
            !api::spotify_has_builtin_client() || !spotify_input.trim().is_empty();
        let theme_target = palette_key(&store.state);
        TishoraApp {
            store,
            pal,
            audio,
            play: Playback::default(),
            last_finished_seq: 0,
            view: View::Home,
            settings_tab: SettingsTab::Appearance,
            view_enter: Instant::now(),
            open_playlist: None,
            nav_back: Vec::new(),
            nav_fwd: Vec::new(),
            now_playing: false,
            queue_open: false,
            tx,
            rx,
            logos,
            logos_bw,
            logo_mark,
            bg_tex: None,
            bg_tex_path: String::new(),
            bg_tex_error: String::new(),
            covers: HashMap::new(),
            cover_pending: HashSet::new(),
            query: String::new(),
            last_query: String::new(),
            search_pending: None,
            search: SearchUi::default(),
            search_cache: HashMap::new(),
            discord: discord::DiscordRpc::spawn(),
            discord_sig: None,
            catalog_tracks: HashMap::new(),
            current_id: None,
            pending_play: None,
            queue,
            queue_index: 0,
            yandex_login: None,
            yandex_stop: Arc::new(AtomicBool::new(false)),
            spotify_stop: Arc::new(AtomicBool::new(false)),
            spotify_logging: false,
            spotify_advanced_open,
            spotify_wave_exhausted: false,
            spotify_preview_fail_streak: 0,
            liked_recovery_tried: HashSet::new(),
            liked_recovery_pending: 0,
            liked_recovery_error: None,
            vk_input: String::new(),
            spotify_input,
            spotify_link_input: String::new(),
            spotify_link_loading: false,
            syncing: HashSet::new(),
            last_sync_msg: HashMap::new(),
            update: UpdateUi::default(),
            update_dialog: false,
            update_progress: Arc::new(AtomicU64::new(0)),
            next_update_check: Instant::now() + Duration::from_secs(2),
            toast: None,
            startup_done: false,
            launch_at: Instant::now(),
            splash_revealed: false,
            home_enter: Instant::now(),
            theme_target,
            theme_from: pal,
            theme_start: None,
            wave: None,
            wave_key: String::new(),
            wave_seed: (now_ms() % 100_000) as u64 + 1,
            remote_wave: HashMap::new(),
            wave_loading: HashSet::new(),
            wave_errors: HashMap::new(),
            rotor_session: None,
            rotor_loading: false,
            rotor_batch_loading: false,
            rotor_seen: HashSet::new(),
            rotor_batches: HashMap::new(),
            vk_mix_settings: Vec::new(),
            vk_mix_seen: HashSet::new(),
            vk_mix_batch_loading: false,
            vk_mix_exhausted: false,
            vk_mix_request_seq: 0,
            vk_autoplay_on_start: false,
            wave_queue_active: false,
            wave_settings_open: false,
            style_window: false,
            collapsed_playlist_groups: ["yandex", "vk", "spotify"].into_iter().collect(),
            pulse_prev: None,
            pulse_next: None,
            pulse_play: None,
        }
    }
}

impl Drop for TishoraApp {
    fn drop(&mut self) {
        self.yandex_stop.store(true, Ordering::Relaxed);
        self.spotify_stop.store(true, Ordering::Relaxed);
        self.store.save();
    }
}

// ------------------------------------------------------------------ действия

impl TishoraApp {
    /// Фон «хрома» (панелей-рамок): при пользовательской картинке фона панели
    /// становятся полупрозрачными, чтобы картинка была видна под интерфейсом.
    fn chrome(&self, c: Color32, a: f32) -> Color32 {
        if self.bg_tex.is_some() {
            alpha(c, a)
        } else {
            c
        }
    }

    /// Перезагружает пользовательскую картинку фона, если путь в настройках изменился.
    fn sync_bg_image(&mut self, ctx: &egui::Context) {
        let want = self.store.state.bg_image.trim().to_string();
        if want == self.bg_tex_path {
            return;
        }
        self.bg_tex_path = want.clone();
        self.bg_tex = None;
        self.bg_tex_error.clear();
        if want.is_empty() {
            return;
        }
        match image::open(&want) {
            Ok(img) => {
                let img = img.to_rgba8();
                let (w, h) = img.dimensions();
                // Ограничиваем размер текстуры, чтобы большие обои не съедали память.
                let max_side = 2560u32;
                let (tw, th, rgba) = if w.max(h) > max_side {
                    let k = max_side as f32 / w.max(h) as f32;
                    let nw = ((w as f32 * k).round() as u32).max(1);
                    let nh = ((h as f32 * k).round() as u32).max(1);
                    let small = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle);
                    (nw, nh, small.into_raw())
                } else {
                    (w, h, img.into_raw())
                };
                let color = egui::ColorImage::from_rgba_unmultiplied([tw as usize, th as usize], &rgba);
                self.bg_tex = Some(ctx.load_texture("bg-image", color, egui::TextureOptions::LINEAR));
            }
            Err(err) => {
                self.bg_tex_error = format!("Не удалось открыть изображение: {err}");
            }
        }
    }

    /// Рисует фоновую картинку с заполнением окна (cover) и затемнением из настроек.
    fn paint_bg(&self, ctx: &egui::Context, tex: &TextureHandle) {
        let rect = ctx.screen_rect();
        if !rect.is_positive() {
            return;
        }
        let painter = ctx.layer_painter(egui::LayerId::background());
        let size = tex.size_vec2();
        if size.x <= 0.0 || size.y <= 0.0 {
            return;
        }
        let screen_aspect = rect.width() / rect.height().max(1.0);
        let img_aspect = size.x / size.y;
        let uv = if img_aspect > screen_aspect {
            let w = screen_aspect / img_aspect;
            let m = (1.0 - w) * 0.5;
            Rect::from_min_max(pos2(m, 0.0), pos2(1.0 - m, 1.0))
        } else {
            let h = img_aspect / screen_aspect;
            let m = (1.0 - h) * 0.5;
            Rect::from_min_max(pos2(0.0, m), pos2(1.0, 1.0 - m))
        };
        painter.image(tex.id(), rect, uv, Color32::WHITE);
        let dim = self.store.state.bg_dim.min(100) as f32 / 100.0;
        let scrim = alpha(opaque(self.pal.bg), 0.08 + 0.84 * dim);
        painter.rect_filled(rect, CornerRadius::ZERO, scrim);
    }

    fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn set_sync_error(&mut self, provider: &'static str, msg: &str) {
        self.last_sync_msg.insert(provider, msg.to_string());
        self.toast(format!("{}: {}", prov_name(provider), msg));
    }

    fn has_service(&self, p: &str) -> bool {
        match p {
            "yandex" => !self.store.providers.yandex.token.is_empty(),
            "vk" => !self.store.providers.vk.token.is_empty(),
            "spotify" => {
                !self.store.providers.spotify.access_token.is_empty()
                    || !self.store.providers.spotify.refresh_token.is_empty()
            }
            _ => false,
        }
    }

    fn start_sync(&mut self, provider: &'static str) {
        if self.syncing.contains(provider) {
            return;
        }
        if !self.has_service(provider) {
            self.toast(format!("Сначала подключите {}.", prov_name(provider)));
            return;
        }
        if provider == "spotify"
            && api::spotify_effective_client_id(&self.store.providers.spotify.client_id).is_empty()
        {
            self.toast("Spotify: укажите Client ID приложения в расширенных настройках Spotify.");
            return;
        }
        self.syncing.insert(provider);
        self.last_sync_msg.remove(provider);
        let tx = self.tx.clone();
        let mut ycfg = self.store.providers.yandex.clone();
        let vcfg = self.store.providers.vk.clone();
        let mut scfg = self.store.providers.spotify.clone();
        thread::spawn(move || {
            let (result, cfg) = match provider {
                "yandex" => {
                    let r = api::sync_yandex(&mut ycfg);
                    (r, Some(SyncCfg::Yandex(ycfg)))
                }
                "vk" => (api::sync_vk(&vcfg), None),
                _ => {
                    let r = api::sync_spotify(&mut scfg);
                    (r, Some(SyncCfg::Spotify(scfg)))
                }
            };
            let _ = tx.send(Msg::Synced { provider, result, cfg });
        });
    }

    /// Fetch remote recommendations without blocking the UI. Results are held
    /// separately from the user's saved library and merged only for the wave.
    fn start_wave_fetch(&mut self, provider: &'static str) {
        if self.wave_loading.contains(provider) || !self.has_service(provider) {
            return;
        }
        self.wave_loading.insert(provider);
        let tx = self.tx.clone();
        let mut ycfg = self.store.providers.yandex.clone();
        let mut vcfg = self.store.providers.vk.clone();
        let mut scfg = self.store.providers.spotify.clone();
        let vk_genre = self.store.state.wave_vk_genre.clone();
        if provider == "vk" {
            if vcfg.device_id.len() != 16
                || !vcfg.device_id.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                vcfg.device_id = format!("{:016x}", rand::random::<u64>());
            }
            self.store.providers.vk.device_id = vcfg.device_id.clone();
            self.store.save();
            let device_id = vcfg.device_id.clone();
            let mix_id = vk_mix_id_or_default(&self.store.state.wave_vk_mix_id).to_string();
            let saved_options = if mix_id == api::VK_MIX_MY_MUSIC {
                self.store.state.wave_vk_my_music_options.clone()
            } else {
                self.store.state.wave_vk_options.clone()
            };
            let tx = self.tx.clone();
            self.vk_mix_batch_loading = false;
            self.vk_mix_exhausted = false;
            self.vk_mix_seen.clear();
            self.vk_mix_request_seq = self.vk_mix_request_seq.wrapping_add(1);
            let seq = self.vk_mix_request_seq;
            thread::spawn(move || {
                let result = (|| -> Result<(Vec<api::VkMixCategory>, api::VkMixOptions, Vec<Track>), String> {
                    // Настройки — вспомогательный шаг: если VK не отдал категории для
                    // выбранного микса (обычная ситуация для «Моих треков»), поток
                    // всё равно запускается без фильтров.
                    let settings = api::vk_mix_settings(&vcfg, &device_id, &mix_id).unwrap_or_default();
                    let options = if settings.is_empty() {
                        api::VkMixOptions::new()
                    } else {
                        api::vk_mix_merge_options(&settings, &saved_options)
                    };
                    let mut tracks = api::vk_mix_tracks(&vcfg, &mix_id, &device_id, false, &options)?;
                    // Жанр — мягкий приоритет: треки жанра впереди, но поток не режется.
                    wave::prioritize_genre(&mut tracks, &vk_genre);
                    Ok((settings, options, tracks))
                })();
                let _ = tx.send(Msg::VkMixStarted { result, cfg: vcfg, mix_id, seq });
            });
            return;
        }
        if provider == "yandex" {
            self.rotor_loading = true;
            let wave_seeds = wave::rotor_seeds(
                &self.store.state.wave_mood,
                &self.store.state.wave_diversity,
                &self.store.state.wave_language,
                &self.store.state.wave_yandex_genre,
            );
            thread::spawn(move || {
                let result = api::rotor_session_new(&mut ycfg, &wave_seeds);
                let _ = tx.send(Msg::RotorSession { result, cfg: ycfg });
            });
            return;
        }
        if provider == "spotify" {
            self.spotify_wave_exhausted = false;
            let seeds = self.spotify_wave_seeds();
            thread::spawn(move || {
                let result = api::spotify_wave(&mut scfg, &seeds);
                let _ = tx.send(Msg::SpotifyWave { result, cfg: scfg, append: false });
            });
            return;
        }
        thread::spawn(move || {
            let result = match provider {
                "yandex" => unreachable!("Yandex uses Rotor sessions above"),
                "vk" => unreachable!("VK Mix uses its streaming endpoint above"),
                _ => api::spotify_wave(&mut scfg, &[]),
            };
            let _ = tx.send(Msg::SpotifyWave { result, cfg: scfg, append: false });
        });
    }

    /// Сиды для «Волны Spotify»: недавние треки Spotify из истории Tishora
    /// и, если истории мало, треки из сохранённой библиотеки Spotify.
    fn spotify_wave_seeds(&self) -> Vec<String> {
        let mut seeds: Vec<String> = self.store.state.history.iter()
            .filter_map(|v| v.get("id").and_then(|x| x.as_str()).map(str::to_string))
            .filter(|id| id.starts_with("spotify:"))
            .take(10).collect();
        if seeds.len() < 5 {
            for t in self.store.providers.spotify_lib.tracks.iter().take(5) {
                if !seeds.contains(&t.id) {
                    seeds.push(t.id.clone());
                }
            }
        }
        seeds
    }

    /// Догрузка следующей порции «Волны Spotify» в конец текущей очереди.
    fn fetch_more_spotify(&mut self) {
        if self.wave_loading.contains("spotify")
            || self.spotify_wave_exhausted
            || !self.has_service("spotify")
        {
            return;
        }
        self.wave_loading.insert("spotify");
        let tx = self.tx.clone();
        let mut scfg = self.store.providers.spotify.clone();
        let seeds = self.spotify_wave_seeds();
        thread::spawn(move || {
            let result = api::spotify_wave(&mut scfg, &seeds);
            let _ = tx.send(Msg::SpotifyWave { result, cfg: scfg, append: true });
        });
    }

    fn fetch_more_rotor(&mut self) {
        if self.rotor_batch_loading {
            return;
        }
        let Some(session) = self.rotor_session.clone() else {
            return;
        };
        if session.terminated {
            return;
        }
        self.rotor_batch_loading = true;
        let mut cfg = self.store.providers.yandex.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let result = api::rotor_session_tracks(&mut cfg, &session);
            let _ = tx.send(Msg::RotorBatch { result, cfg });
        });
    }

    fn fetch_more_vk_mix(&mut self) {
        if self.vk_mix_batch_loading || self.vk_mix_exhausted || self.wave_loading.contains("vk") {
            return;
        }
        self.vk_mix_batch_loading = true;
        let cfg = self.store.providers.vk.clone();
        let device_id = cfg.device_id.clone();
        let mix_id = vk_mix_id_or_default(&self.store.state.wave_vk_mix_id).to_string();
        let options = if mix_id == api::VK_MIX_MY_MUSIC {
            self.store.state.wave_vk_my_music_options.clone()
        } else {
            self.store.state.wave_vk_options.clone()
        };
        let seq = self.vk_mix_request_seq;
        let tx = self.tx.clone();
        thread::spawn(move || {
            // append=1 продолжает тот же поток с теми же настройками.
            let result = api::vk_mix_tracks(&cfg, &mix_id, &device_id, true, &options);
            let _ = tx.send(Msg::VkMixBatch { result, cfg, mix_id, seq });
        });
    }

    fn fetch_more_wave(&mut self) {
        match self.active_wave_provider() {
            "yandex" => self.fetch_more_rotor(),
            "vk" => self.fetch_more_vk_mix(),
            "spotify" => self.fetch_more_spotify(),
            _ => {}
        }
    }

    fn restart_rotor_wave(&mut self) {
        self.rotor_session = None;
        self.rotor_seen.clear();
        self.rotor_batches.clear();
        self.wave_queue_active = false;
        self.remote_wave.remove("yandex");
        self.wave_errors.remove("yandex");
        self.wave = None;
        self.wave_key.clear();
        if self.has_service("yandex") {
            self.wave_loading.remove("yandex");
            self.start_wave_fetch("yandex");
        }
    }

    fn active_wave_provider(&self) -> &'static str {
        match self.store.state.wave_provider.as_str() {
            "yandex" if self.has_service("yandex") => "yandex",
            "vk" if self.has_service("vk") => "vk",
            "spotify" if self.has_service("spotify") => "spotify",
            _ if self.has_service("yandex") => "yandex",
            _ if self.has_service("vk") => "vk",
            _ if self.has_service("spotify") => "spotify",
            _ => "local",
        }
    }

    fn restart_wave_provider(&mut self) {
        // Любые ответы VK Микса, отправленные до этого перезапуска, уже не актуальны.
        self.vk_mix_request_seq = self.vk_mix_request_seq.wrapping_add(1);
        self.vk_autoplay_on_start = false;
        self.wave_loading.remove("vk");
        self.vk_mix_batch_loading = false;
        match self.active_wave_provider() {
            "yandex" => self.restart_rotor_wave(),
            provider @ ("vk" | "spotify") => {
                self.remote_wave.remove(provider);
                self.wave_errors.remove(provider);
                self.wave_loading.remove(provider);
                if provider == "vk" {
                    self.wave_queue_active = false;
                    self.vk_mix_seen.clear();
                    self.vk_mix_batch_loading = false;
                    self.vk_mix_exhausted = false;
                }
                if provider == "spotify" {
                    self.spotify_wave_exhausted = false;
                }
                self.wave = None;
                self.wave_key.clear();
                self.start_wave_fetch(provider);
            }
            _ => {
                self.wave = None;
                self.wave_key.clear();
            }
        }
    }

    /// Перезапускает поток VK Микса с текущими настройками. Если волна сейчас
    /// играет, `autoplay` запускает свежую партию с начала — смена настроек
    /// слышна сразу, а не после следующего нажатия.
    fn restart_vk_mix(&mut self, autoplay: bool) {
        let was_wave_queue = self.wave_queue_active;
        self.vk_mix_request_seq = self.vk_mix_request_seq.wrapping_add(1);
        self.remote_wave.remove("vk");
        self.wave_errors.remove("vk");
        self.wave_loading.remove("vk");
        self.vk_mix_seen.clear();
        self.vk_mix_batch_loading = false;
        self.vk_mix_exhausted = false;
        self.vk_autoplay_on_start = autoplay && was_wave_queue;
        self.wave_queue_active = self.vk_autoplay_on_start;
        self.wave = None;
        self.wave_key.clear();
        self.start_wave_fetch("vk");
    }

    fn recover_rotor_wave(&mut self) {
        let keep_queue = self.wave_queue_active;
        self.restart_rotor_wave();
        self.wave_queue_active = keep_queue;
    }

    fn rotor_feedback(&self, event: &'static str, track_id: Option<String>, seconds: Option<f64>) {
        let (Some(session), Some(track_id)) = (self.rotor_session.as_ref(), track_id) else {
            return;
        };
        let session_id = session.radio_session_id.clone();
        let batch_id = self
            .rotor_batches
            .get(&track_id)
            .cloned()
            .unwrap_or_else(|| session.batch_id.clone());
        let mut cfg = self.store.providers.yandex.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let _ = api::rotor_feedback(
                &mut cfg,
                &session_id,
                &batch_id,
                event,
                Some(&track_id),
                seconds,
            );
            let _ = tx.send(Msg::RotorFeedback(cfg));
        });
    }

    fn start_search(&mut self, q: String) {
        let q = q.trim().to_string();
        self.search = SearchUi::default();
        if q.chars().count() < 2 {
            return;
        }
        let providers: Vec<&'static str> = PROV_IDS.iter().copied().filter(|p| self.has_service(p)).collect();
        if providers.is_empty() {
            self.toast("Подключите хотя бы один сервис, чтобы искать музыку.");
            return;
        }
        let mut pending = Vec::new();
        for p in providers {
            let cache_key = format!("{}|{}", p, q.to_lowercase());
            if let Some((at, cached)) = self.search_cache.get(&cache_key) {
                if at.elapsed() < Duration::from_secs(300) {
                    if !cached.tracks.is_empty() || !cached.artists.is_empty() || !cached.albums.is_empty() || !cached.playlists.is_empty() {
                        self.search.groups.push((p, cached.clone()));
                    }
                    continue;
                }
            }
            pending.push((p, cache_key));
        }
        self.search.in_flight = pending.len();
        if pending.is_empty() { self.search.finished = true; }
        for (p, cache_key) in pending {
            let tx = self.tx.clone();
            let q = q.clone();
            let query = q.clone();
            let mut ycfg = self.store.providers.yandex.clone();
            let vcfg = self.store.providers.vk.clone();
            let mut scfg = self.store.providers.spotify.clone();
            thread::spawn(move || {
                let res = match p {
                    "yandex" => api::yandex_catalog_search(&mut ycfg, &q),
                    "vk" => api::vk_catalog_search(&vcfg, &q),
                    _ => api::spotify_catalog_search(&mut scfg, &q),
                };
                let cfg = if p == "spotify" { Some(SyncCfg::Spotify(scfg)) } else { None };
                let _ = tx.send(Msg::Search { query, provider: p, result: res, cfg });
            });
            let _ = cache_key;
        }
    }

    fn start_yandex_login(&mut self) {
        self.yandex_stop.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.yandex_stop = stop.clone();
        let tx = self.tx.clone();
        let device_id = self.store.yandex_device_id.clone();
        thread::spawn(move || {
            let start = match api::yandex_device_start(&device_id) {
                Ok(s) => s,
                Err(e) => {
                    let _ = tx.send(Msg::YandexDone(Err(e)));
                    return;
                }
            };
            let _ = webbrowser::open(&start.url);
            let _ = tx.send(Msg::YandexCode { user_code: start.user_code.clone(), url: start.url.clone() });
            let started = Instant::now();
            let mut interval = start.interval.max(1);
            loop {
                thread::sleep(Duration::from_secs(interval));
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                if started.elapsed().as_secs() > start.expires_in + 30 {
                    let _ = tx.send(Msg::YandexDone(Err("Код устарел — нажмите «Войти через Яндекс» ещё раз.".into())));
                    return;
                }
                match api::yandex_device_poll(&start.device_code) {
                    api::DevicePoll::Ok(cfg) => {
                        let _ = tx.send(Msg::YandexDone(Ok(cfg)));
                        return;
                    }
                    api::DevicePoll::Pending => {}
                    api::DevicePoll::SlowDown(n) => interval = n.max(interval + 1),
                    api::DevicePoll::Expired => {
                        let _ = tx.send(Msg::YandexDone(Err("Код устарел — нажмите «Войти через Яндекс» ещё раз.".into())));
                        return;
                    }
                    api::DevicePoll::Denied => {
                        let _ = tx.send(Msg::YandexDone(Err("Вход через Яндекс отменён.".into())));
                        return;
                    }
                    api::DevicePoll::Error(e) => {
                        let _ = tx.send(Msg::YandexDone(Err(e)));
                        return;
                    }
                }
            }
        });
    }

    fn start_spotify_login(&mut self) {
        let client_id = self.store.providers.spotify.client_id.trim().to_string();
        if api::spotify_effective_client_id(&client_id).is_empty() {
            self.toast("Spotify: укажите Client ID приложения — шаги, как его получить, показаны в карточке Spotify.");
            return;
        }
        self.store.providers.spotify.client_id = client_id.clone();
        self.store.save();
        self.spotify_stop.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.spotify_stop = stop.clone();
        self.spotify_logging = true;
        self.last_sync_msg.remove("spotify");
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = api::spotify_login(&client_id, &stop);
            let _ = tx.send(Msg::SpotifyDone(res));
        });
    }

    /// Загружает трек по ссылке Spotify через публичную embed-страницу: вход,
    /// Client ID и Premium не нужны, играет 30-секундное превью.
    fn start_spotify_link(&mut self) {
        if self.spotify_link_loading {
            return;
        }
        let Some(id) = api::spotify_track_id_from_link(&self.spotify_link_input) else {
            self.toast("Вставьте ссылку на трек Spotify: https://open.spotify.com/track/…");
            return;
        };
        self.spotify_link_loading = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = api::spotify_embed_track(&id);
            let _ = tx.send(Msg::SpotifyLink(res));
        });
    }

    fn check_update_async(&mut self, manual: bool) {
        // В Linux-сборке встроенного автообновления нет (обновления ставит pacman).
        if !cfg!(windows) {
            let _ = manual;
            return;
        }
        if self.update.checking {
            return;
        }
        self.update.checking = true;
        self.update.manual = manual;
        if manual {
            self.update.error = None;
        }
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = api::check_update(APP_VERSION);
            let _ = tx.send(Msg::UpdateChecked(res));
        });
    }

    /// Установка скачанного обновления: подменяем exe и перезапускаемся.
    fn install_update(&mut self, ctx: &egui::Context, new_exe: PathBuf) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| format!("Не удалось определить путь к Tishora.exe: {}", e))?;
        let pid = std::process::id().to_string();
        let old = exe.with_extension("exe.old");
        let _ = std::fs::remove_file(&old);
        if std::fs::rename(&exe, &old).is_ok() {
            if std::fs::copy(&new_exe, &exe).is_ok() {
                let _ = std::process::Command::new(&exe)
                    .args(["--after-update", "--wait-pid", &pid])
                    .spawn();
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return Ok(());
            }
            let _ = std::fs::rename(&old, &exe);
        }
        // Папка только для чтения или файл занят: новый exe заменит старый сам.
        let target = exe.to_string_lossy().into_owned();
        std::process::Command::new(&new_exe)
            .args(["--apply-update", &target, "--wait-pid", &pid])
            .spawn()
            .map_err(|e| format!("Не удалось запустить обновление: {}", e))?;
        ctx.send_viewport_cmd(ViewportCommand::Close);
        Ok(())
    }

    fn handle_msg(&mut self, ctx: &egui::Context, msg: Msg) {
        match msg {
            Msg::Synced { provider, result, cfg } => {
                self.syncing.remove(provider);
                match cfg {
                    Some(SyncCfg::Yandex(c)) => self.store.providers.yandex = c,
                    Some(SyncCfg::Spotify(c)) => self.store.providers.spotify = c,
                    None => {}
                }
                match result {
                    Ok(imp) => {
                        self.wave = None;
                        let (nt, np) = (imp.tracks.len(), imp.playlists.len());
                        let lib = self.store.lib_mut(provider);
                        lib.user = imp.user;
                        lib.tracks = imp.tracks;
                        lib.playlists = imp.playlists;
                        lib.synced = Some(now_ms());
                        lib.live = true;
                        self.last_sync_msg.remove(provider);
                        self.store.save();
                        self.toast(format!("{}: {} треков, {} плейлистов", prov_name(provider), nt, np));
                        self.start_wave_fetch(provider);
                    }
                    Err(e) => {
                        self.store.save();
                        self.set_sync_error(provider, &e);
                    }
                }
                // Синхронизация обновила библиотеку и токены — можно догрузить
                // старые лайки, от которых сохранился только id.
                self.recover_missing_likes();
            }
            Msg::Search { query, provider: p, result: res, cfg } => {
                // Во время поиска Spotify мог обновить access/refresh-токен — сохраняем его,
                // даже если результаты уже неактуальны.
                if let Some(SyncCfg::Spotify(c)) = cfg {
                    let changed = self.store.providers.spotify.access_token != c.access_token
                        || self.store.providers.spotify.refresh_token != c.refresh_token
                        || self.store.providers.spotify.expires_at != c.expires_at
                        || self.store.providers.spotify.scope != c.scope
                        || self.store.providers.spotify.client_id != c.client_id;
                    self.store.providers.spotify = c;
                    if changed {
                        self.store.save();
                    }
                }
                if query != self.last_query {
                    return;
                }
                self.search.in_flight = self.search.in_flight.saturating_sub(1);
                if self.search.in_flight == 0 {
                    self.search.finished = true;
                }
                match res {
                    Ok(catalog) => {
                        self.search_cache.insert(
                            format!("{}|{}", p, query.to_lowercase()),
                            (Instant::now(), catalog.clone()),
                        );
                        for track in &catalog.tracks {
                            self.catalog_tracks.insert(track.id.clone(), track.clone());
                        }
                        if !catalog.tracks.is_empty() || !catalog.artists.is_empty() || !catalog.albums.is_empty() || !catalog.playlists.is_empty() {
                            self.search.groups.push((p, catalog));
                        }
                    }
                    Err(e) => self.search.errors.push((p, e)),
                }
            }
            Msg::SpotifyWave { result, cfg, append } => {
                self.wave_loading.remove("spotify");
                // Сохраняем обновлённый SpotifyCfg: refresh-токен и access-токен
                // могли поменяться во время запроса волны.
                let changed = self.store.providers.spotify.access_token != cfg.access_token
                    || self.store.providers.spotify.refresh_token != cfg.refresh_token
                    || self.store.providers.spotify.expires_at != cfg.expires_at
                    || self.store.providers.spotify.scope != cfg.scope
                    || self.store.providers.spotify.client_id != cfg.client_id;
                self.store.providers.spotify = cfg;
                if changed {
                    self.store.save();
                }
                match result {
                    Ok(tracks) => {
                        if append {
                            let mut added = Vec::new();
                            let existing: HashSet<String> = self
                                .remote_wave
                                .get("spotify")
                                .map(|v| v.iter().map(|t| t.id.clone()).collect())
                                .unwrap_or_default();
                            let mut seen = existing;
                            for track in tracks {
                                if seen.insert(track.id.clone()) {
                                    self.catalog_tracks.insert(track.id.clone(), track.clone());
                                    added.push(track);
                                }
                            }
                            if added.is_empty() {
                                // Spotify уже не даёт новых треков — больше не дёргаем его в этой волне.
                                self.spotify_wave_exhausted = true;
                            } else {
                                self.remote_wave.entry("spotify").or_default().extend(added);
                                self.wave_errors.remove("spotify");
                                self.wave = None;
                                self.wave_key.clear();
                            }
                        } else if tracks.is_empty() {
                            self.wave_errors.insert(
                                "spotify",
                                "Spotify не вернул треки для волны. Послушайте и сохраните несколько треков в Spotify и нажмите «Другая волна».".into(),
                            );
                        } else {
                            self.wave_errors.remove("spotify");
                            self.spotify_wave_exhausted = false;
                            for track in &tracks {
                                self.catalog_tracks.insert(track.id.clone(), track.clone());
                            }
                            self.remote_wave.insert("spotify", tracks);
                            self.wave = None;
                            self.wave_key.clear();
                        }
                    }
                    Err(err) => {
                        if !append {
                            // Локальная волна остаётся запасным вариантом, если Spotify
                            // временно ограничил запросы или не отдал рекомендации.
                            self.wave_errors.insert("spotify", err);
                        }
                    }
                }
            }
            Msg::VkMixStarted { result, cfg, mix_id, seq } => {
                self.store.providers.vk = cfg;
                let current_mix = vk_mix_id_or_default(&self.store.state.wave_vk_mix_id).to_string();
                // Пока запрос был в пути, пользователь мог сменить микс или настройки:
                // применяем только самый свежий ответ.
                if seq != self.vk_mix_request_seq || mix_id != current_mix {
                    return;
                }
                self.wave_loading.remove("vk");
                match result {
                    Ok((settings, options, tracks)) => {
                        // Сохранённые настройки каждого микса живут отдельно:
                        // переключение на «Мои треки» не затирает выбор «Для вас».
                        if mix_id == api::VK_MIX_MY_MUSIC {
                            self.store.state.wave_vk_my_music_options = options;
                        } else {
                            self.store.state.wave_vk_options = options;
                        }
                        self.vk_mix_settings = settings;
                        self.vk_mix_seen = tracks.iter().map(|track| track.id.clone()).collect();
                        for track in &tracks {
                            self.catalog_tracks.insert(track.id.clone(), track.clone());
                        }
                        let want_autoplay = self.vk_autoplay_on_start;
                        self.vk_autoplay_on_start = false;
                        if tracks.is_empty() {
                            self.wave_queue_active = false;
                            self.wave_errors.insert(
                                "vk",
                                "VK Микс вернул пустую партию треков. Попробуйте сменить настройки или запустить волну ещё раз.".into(),
                            );
                        } else {
                            self.wave_errors.remove("vk");
                        }
                        self.vk_mix_exhausted = false;
                        self.remote_wave.insert("vk", tracks.clone());
                        self.wave = None;
                        self.wave_key.clear();
                        if want_autoplay && !tracks.is_empty() {
                            self.play_context(&tracks, 0);
                        }
                    }
                    Err(error) => {
                        self.vk_autoplay_on_start = false;
                        self.wave_queue_active = false;
                        self.wave_errors.insert("vk", error);
                    }
                }
                self.store.save();
            }
            Msg::VkMixBatch { result, cfg, mix_id, seq } => {
                self.store.providers.vk = cfg;
                let current_mix = vk_mix_id_or_default(&self.store.state.wave_vk_mix_id).to_string();
                if seq != self.vk_mix_request_seq || mix_id != current_mix {
                    return;
                }
                self.vk_mix_batch_loading = false;
                match result {
                    Ok(batch) if batch.is_empty() => {
                        self.vk_mix_exhausted = true;
                        self.wave_errors.insert("vk", "VK Микс не вернул следующую партию.".into());
                    }
                    Ok(batch) => {
                        let mut added = Vec::new();
                        for track in batch {
                            if self.vk_mix_seen.insert(track.id.clone()) {
                                self.catalog_tracks.insert(track.id.clone(), track.clone());
                                if self.wave_queue_active {
                                    self.queue.push(track.id.clone());
                                }
                                added.push(track);
                            }
                        }
                        if let Some(existing) = self.remote_wave.get_mut("vk") {
                            existing.extend(added);
                        }
                        if self.wave_queue_active {
                            self.store.state.queue_ids = self.queue.clone();
                        }
                        self.wave_errors.remove("vk");
                        self.wave = None;
                        self.wave_key.clear();
                    }
                    Err(error) => {
                        self.wave_errors.insert("vk", error);
                    }
                }
                self.store.save();
            }
            Msg::RotorSession { result, cfg } => {
                self.store.providers.yandex = cfg;
                self.store.save();
                self.rotor_loading = false;
                self.wave_loading.remove("yandex");
                match result {
                    Ok(session) => {
                        self.wave_errors.remove("yandex");
                        self.rotor_seen = session
                            .tracks
                            .iter()
                            .map(|track| track.id.clone())
                            .collect();
                        self.rotor_batches.clear();
                        for track in &session.tracks {
                            self.catalog_tracks.insert(track.id.clone(), track.clone());
                            self.rotor_batches
                                .insert(track.id.clone(), session.batch_id.clone());
                            if self.wave_queue_active && !self.queue.contains(&track.id) {
                                self.queue.push(track.id.clone());
                            }
                        }
                        if self.wave_queue_active {
                            self.store.state.queue_ids = self.queue.clone();
                            self.store.save();
                        }
                        self.remote_wave.insert("yandex", session.tracks.clone());
                        let feedback_session = session.radio_session_id.clone();
                        let feedback_batch = session.batch_id.clone();
                        let mut cfg = self.store.providers.yandex.clone();
                        let tx = self.tx.clone();
                        thread::spawn(move || {
                            let _ = api::rotor_feedback(
                                &mut cfg,
                                &feedback_session,
                                &feedback_batch,
                                "radioStarted",
                                None,
                                None,
                            );
                            let _ = tx.send(Msg::RotorFeedback(cfg));
                        });
                        self.rotor_session = Some(session);
                        self.wave = None;
                        self.wave_key.clear();
                    }
                    Err(err) => {
                        self.rotor_session = None;
                        self.wave_errors.insert("yandex", err);
                    }
                }
            }
            Msg::RotorBatch { result, cfg } => {
                self.store.providers.yandex = cfg;
                self.store.save();
                self.rotor_batch_loading = false;
                match result {
                    Ok(batch) if batch.unknown_session => {
                        // Сервер сбросил временную сессию. Пересоздаём её по тем же настройкам.
                        self.recover_rotor_wave();
                    }
                    Ok(batch) => {
                        let batch_empty = batch.tracks.is_empty();
                        let batch_id = batch.batch_id.clone();
                        if let Some(session) = self.rotor_session.as_mut() {
                            session.batch_id = batch.batch_id;
                            session.terminated = batch.terminated || batch_empty;
                            session.queue.extend(batch.queue);
                        }
                        let mut added = Vec::new();
                        for track in batch.tracks {
                            if self.rotor_seen.insert(track.id.clone()) {
                                self.catalog_tracks.insert(track.id.clone(), track.clone());
                                self.rotor_batches
                                    .insert(track.id.clone(), batch_id.clone());
                                if self.wave_queue_active {
                                    self.queue.push(track.id.clone());
                                }
                                added.push(track);
                            }
                        }
                        if self.wave_queue_active {
                            self.store.state.queue_ids = self.queue.clone();
                            self.store.save();
                        }
                        if let Some(existing) = self.remote_wave.get_mut("yandex") {
                            existing.extend(added);
                        } else {
                            self.remote_wave.insert("yandex", added);
                        }
                        if batch_empty {
                            self.wave_errors.insert(
                                "yandex",
                                if batch.ads_only {
                                    "Rotor снова вернул только рекламу; рекомендации недоступны."
                                } else {
                                    "В этой сессии больше нет рекомендаций."
                                }
                                .into(),
                            );
                        } else {
                            self.wave_errors.remove("yandex");
                        }
                        self.wave = None;
                        self.wave_key.clear();
                    }
                    Err(err) => {
                        self.wave_errors.insert("yandex", err);
                    }
                }
            }
            Msg::RotorFeedback(cfg) => {
                self.store.providers.yandex = cfg;
                self.store.save();
            }
            Msg::PlayReady(id, res) => {
                if self.current_id.as_deref() != Some(id.as_str()) {
                    return;
                }
                self.pending_play = None;
                match res {
                    Ok(Resolved::Url { cache_key, url, preview }) => {
                        self.spotify_preview_fail_streak = 0;
                        // Запоминаем найденное превью Spotify, чтобы не запрашивать его снова.
                        if preview && cache_key.starts_with("spotify:") {
                            self.cache_spotify_preview(&id, &url);
                        }
                        let Some(track) = self.find_track(&id) else { return };
                        if self.rotor_seen.contains(&id) {
                            self.rotor_feedback("trackStarted", Some(track.provider_id.clone()), None);
                        }
                        self.record_history(&id);
                        let volume = if self.store.state.muted { 0.0 } else { self.store.state.volume };
                        self.audio.send(AudioCmd::PlayUrl {
                            id: id.clone(),
                            cache_key,
                            url,
                            volume,
                            fallback_duration: track.duration,
                        });
                        if preview {
                            if track.provider == "spotify" {
                                self.toast("Spotify: играет 30-секундное превью. Полный трек — в приложении Spotify.");
                            } else {
                                self.toast("Яндекс Музыка: доступен только предпросмотр — полная версия с Яндекс Плюс.");
                            }
                        }
                    }
                    Ok(Resolved::File { path }) => {
                        let Some(track) = self.find_track(&id) else { return };
                        if self.rotor_seen.contains(&id) {
                            self.rotor_feedback("trackStarted", Some(track.provider_id.clone()), None);
                        }
                        self.record_history(&id);
                        let volume = if self.store.state.muted { 0.0 } else { self.store.state.volume };
                        self.audio.send(AudioCmd::PlayFile {
                            id: id.clone(),
                            path,
                            volume,
                            fallback_duration: track.duration,
                        });
                    }
                    Err(e) => {
                        self.current_id = None;
                        self.audio.send(AudioCmd::Stop);
                        let track = self.find_track(&id);
                        let is_spotify = track.as_ref().map(|t| t.provider == "spotify").unwrap_or(false);
                        if !is_spotify {
                            self.toast(e);
                            return;
                        }
                        // У трека Spotify нет превью: пропускаем пару треков подряд,
                        // а если превью нет у всей подборки — открываем трек в Spotify.
                        self.spotify_preview_fail_streak = self.spotify_preview_fail_streak.saturating_add(1);
                        let len = self.queue.len();
                        let cur = self.queue_index.min(len.saturating_sub(1));
                        let has_next = len > 1
                            && (cur + 1 < len || self.store.state.repeat == "all");
                        if self.spotify_preview_fail_streak <= 3 && has_next {
                            self.next_track(true);
                        } else {
                            self.spotify_preview_fail_streak = 0;
                            if let Some(url) = track.and_then(|t| t.external_url) {
                                let _ = webbrowser::open(&url);
                                self.toast(format!("{} Открыли трек в Spotify.", e));
                            } else {
                                self.toast(e);
                            }
                        }
                    }
                }
            }
            Msg::Cover(url, res) => {
                if let Ok(bytes) = res {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        let rgba = img.to_rgba8();
                        let (w, h) = rgba.dimensions();
                        // Ограничиваем размер обложки, чтобы не тратить память, и сразу запекаем скруглённые углы.
                        let scale = (256.0 / w.max(h).max(1) as f32).min(1.0);
                        let resized = if scale < 1.0 {
                            let nw = ((w as f32 * scale).round() as u32).max(1);
                            let nh = ((h as f32 * scale).round() as u32).max(1);
                            image::imageops::resize(&rgba, nw, nh, image::imageops::FilterType::Triangle)
                        } else {
                            rgba
                        };
                        let (rw, rh) = resized.dimensions();
                        let mut raw = resized.into_raw();
                        let rad = rw.min(rh) as f32 * 0.09;
                        if rad > 2.0 {
                            for y in 0..rh {
                                for x in 0..rw {
                                    let px = x as f32 + 0.5;
                                    let py = y as f32 + 0.5;
                                    let dx = (rad - px).max(0.0) + (px - (rw as f32 - rad)).max(0.0);
                                    let dy = (rad - py).max(0.0) + (py - (rh as f32 - rad)).max(0.0);
                                    if dx > 0.0 && dy > 0.0 {
                                        let dist = (dx * dx + dy * dy).sqrt() - rad;
                                        let a = (0.5 - dist).clamp(0.0, 1.0);
                                        if a < 1.0 {
                                            let idx = ((y * rw + x) * 4 + 3) as usize;
                                            raw[idx] = (raw[idx] as f32 * a).round() as u8;
                                        }
                                    }
                                }
                            }
                        }
                        let ci = egui::ColorImage::from_rgba_unmultiplied([rw as usize, rh as usize], &raw);
                        let tex = ctx.load_texture(format!("cover-{}", url), ci, TextureOptions::LINEAR);
                        if self.covers.len() < 400 {
                            self.covers.insert(url, tex);
                        }
                    }
                }
            }
            Msg::YandexCode { user_code, url } => {
                self.yandex_login = Some(YandexLoginUi { user_code, url });
            }
            Msg::YandexDone(res) => {
                self.yandex_login = None;
                match res {
                    Ok(cfg) => {
                        self.store.providers.yandex = cfg;
                        self.store.save();
                        self.toast("Яндекс Музыка подключена");
                        self.start_sync("yandex");
                    }
                    Err(e) => self.set_sync_error("yandex", &e),
                }
            }
            Msg::SpotifyDone(res) => {
                self.spotify_logging = false;
                match res {
                    Ok(cfg) => {
                        self.store.providers.spotify = cfg;
                        self.store.save();
                        self.toast("Spotify подключён");
                        self.start_sync("spotify");
                    }
                    Err(e) => self.set_sync_error("spotify", &e),
                }
            }
            Msg::SpotifyLink(res) => {
                self.spotify_link_loading = false;
                match res {
                    Ok(track) => {
                        self.spotify_link_input.clear();
                        let has_preview = track.src.as_deref().is_some_and(|u| !u.is_empty());
                        self.store.spotify_links.retain(|t| t.id != track.id);
                        self.store.spotify_links.insert(0, track.clone());
                        self.store.spotify_links.truncate(30);
                        self.store.save();
                        if has_preview {
                            self.play_context(&[track], 0);
                        } else {
                            self.toast("У этого трека нет 30-секундного превью Spotify — полный трек можно открыть в Spotify.");
                        }
                    }
                    Err(e) => self.toast(e),
                }
            }
            Msg::UpdateChecked(res) => {
                self.update.checking = false;
                self.update.last_checked = Some(Instant::now());
                self.next_update_check = Instant::now() + Duration::from_secs(4 * 3600);
                match res {
                    Ok(Some(info)) => {
                        self.toast(format!("Обновить до {}", info.version));
                        self.update.info = Some(info);
                        self.update.error = None;
                    }
                    Ok(None) => {
                        self.update.info = None;
                        self.update.error = None;
                        if self.update.manual {
                            self.toast(format!("У вас последняя версия — {}", APP_VERSION));
                        }
                    }
                    Err(e) => {
                        self.update.error = Some(e);
                        if self.update.manual {
                            if let Some(err) = self.update.error.clone() {
                                self.toast(err);
                            }
                        }
                    }
                }
                self.update.manual = false;
            }
            Msg::UpdateDownloaded(res) => {
                self.update.downloading = false;
                match res {
                    Ok(path) => {
                        if let Err(e) = self.install_update(ctx, path) {
                            self.update.download_error = Some(e);
                        }
                    }
                    Err(e) => self.update.download_error = Some(e),
                }
            }
            Msg::LikedRecovered { result, cfg } => {
                self.liked_recovery_pending = self.liked_recovery_pending.saturating_sub(1);
                match cfg {
                    Some(SyncCfg::Yandex(c)) => {
                        // Запрос мог обновить токен Яндекса — забираем только изменившиеся поля.
                        let cur = &mut self.store.providers.yandex;
                        if c.token != cur.token || c.refresh_token != cur.refresh_token || c.expires_at != cur.expires_at {
                            cur.token = c.token;
                            cur.refresh_token = c.refresh_token;
                            cur.expires_at = c.expires_at;
                            self.store.save();
                        }
                    }
                    Some(SyncCfg::Spotify(c)) => {
                        let cur = &mut self.store.providers.spotify;
                        if c.access_token != cur.access_token || c.refresh_token != cur.refresh_token || c.expires_at != cur.expires_at {
                            cur.access_token = c.access_token;
                            cur.refresh_token = c.refresh_token;
                            cur.expires_at = c.expires_at;
                            self.store.save();
                        }
                    }
                    None => {}
                }
                match result {
                    Ok(tracks) => {
                        let still_liked: Vec<Track> = tracks
                            .into_iter()
                            .filter(|t| self.store.is_liked(&t.id))
                            .collect();
                        if !still_liked.is_empty() {
                            self.store.remember_tracks(&still_liked);
                            self.store.save();
                        }
                    }
                    Err(e) => {
                        if self.liked_recovery_error.is_none() {
                            self.liked_recovery_error = Some(e);
                        }
                    }
                }
            }
        }
    }

    fn drain_messages(&mut self, ctx: &egui::Context) {
        loop {
            let msg = match self.rx.try_recv() {
                Ok(m) => m,
                Err(_) => break,
            };
            self.handle_msg(ctx, msg);
        }
    }

    fn poll_audio(&mut self) {
        let snap = self.audio.snapshot();
        if snap.finished_seq != self.last_finished_seq {
            self.last_finished_seq = snap.finished_seq;
            if snap.finished_seq > 0 {
                self.on_track_finished();
            }
        }
        self.play = snap;
    }

    /// Передаёт Discord RPC только изменившийся снимок плеера, чтобы не
    /// клонировать трек и не дёргать мьютекс фонового потока каждый кадр.
    fn sync_discord(&mut self) {
        let enabled = self.store.state.discord_rpc;
        // Application ID всегда встроенный (Tishora Media) — менять его в интерфейсе нельзя.
        let client_id = discord::DEFAULT_CLIENT_ID.to_string();
        let state = self.play.state;
        let active = matches!(state, PlayState::Playing | PlayState::Paused);
        let track = if active { self.now_track() } else { None };
        let pos_sig = (self.play.pos * 10.0).round() as i64;
        let dur_sig = (self.play.duration * 10.0).round() as i64;
        let track_sig = track.as_ref().map(|t| {
            (
                t.id.clone(),
                t.title.clone(),
                t.artist.clone(),
                t.album.clone(),
                t.external_url.clone(),
            )
        });
        let sig: DiscordSig = (enabled, client_id.clone(), track_sig, state, pos_sig, dur_sig);
        if self.discord_sig.as_ref() == Some(&sig) {
            return;
        }
        self.discord_sig = Some(sig);
        self.discord.set(discord::Shared {
            enabled,
            client_id,
            track,
            state,
            pos: self.play.pos,
            duration: self.play.duration,
        });
    }

    fn find_track(&self, id: &str) -> Option<Track> {
        self.store.find_track(id).or_else(|| self.catalog_tracks.get(id).cloned())
    }

    fn record_history(&mut self, id: &str) {
        self.store.state.history.retain(|entry| {
            entry.get("id").and_then(|value| value.as_str()) != Some(id)
        });
        self.store
            .state
            .history
            .insert(0, serde_json::json!({ "id": id, "playedAt": now_ms() }));
        self.store.state.history.truncate(500);
        self.store.save();
    }

    fn now_track(&self) -> Option<Track> {
        self.current_id.as_ref().and_then(|id| self.find_track(id))
    }

    fn on_track_finished(&mut self) {
        let Some(cur) = self.current_id.clone() else { return };
        if self.rotor_seen.contains(&cur) {
            if let Some(track) = self.find_track(&cur) {
                self.rotor_feedback("trackFinished", Some(track.provider_id), Some(track.duration));
            }
        }
        if self.store.state.repeat == "one" {
            self.start_play_id(cur);
            return;
        }
        self.next_track(true);
    }

    fn play_context(&mut self, tracks: &[Track], index: usize) {
        if tracks.is_empty() || index >= tracks.len() {
            return;
        }
        self.queue = tracks.iter().map(|t| t.id.clone()).collect();
        self.wave_queue_active = !tracks.is_empty()
            && tracks.iter().all(|t| {
                self.rotor_seen.contains(&t.id) || self.vk_mix_seen.contains(&t.id)
            });
        self.queue_index = index;
        self.store.remember_tracks(tracks);
        self.store.state.queue_ids = self.queue.clone();
        self.store.save();
        if self.wave_queue_active && index + 2 >= self.queue.len() {
            self.fetch_more_wave();
        }
        let id = tracks[index].id.clone();
        self.start_play_id(id);
    }

    /// Сохраняет найденное превью Spotify в памяти: в каталоге поиска,
    /// в библиотеке Spotify и в текущей удалённой волне.
    fn cache_spotify_preview(&mut self, id: &str, url: &str) {
        let apply = |t: &mut Track| {
            if t.id == id {
                t.src = Some(url.to_string());
                t.playable = Some(true);
            }
        };
        if let Some(t) = self.catalog_tracks.get_mut(id) {
            apply(t);
        }
        for t in self.store.providers.spotify_lib.tracks.iter_mut() {
            apply(t);
        }
        for t in self.store.spotify_links.iter_mut() {
            apply(t);
        }
        for t in self.store.extras.iter_mut() {
            apply(t);
        }
        if let Some(list) = self.remote_wave.get_mut("spotify") {
            for t in list.iter_mut() {
                apply(t);
            }
        }
    }

    fn start_play_id(&mut self, id: String) {
        let Some(track) = self.find_track(&id) else {
            self.toast("Трек больше недоступен. Повторите поиск или синхронизируйте сервис.");
            return;
        };
        // Треки из поиска/волны сохраняем, чтобы очередь и история пережили перезапуск.
        self.store.remember_tracks(std::slice::from_ref(&track));
        self.audio.send(AudioCmd::Stop);
        self.current_id = Some(id.clone());
        self.pending_play = Some(id.clone());
        let tx = self.tx.clone();
        let ycfg = self.store.providers.yandex.clone();
        let vcfg = self.store.providers.vk.clone();
        thread::spawn(move || {
            let res: Result<Resolved, String> = match track.provider.as_str() {
                "local" => match track.path.clone() {
                    Some(p) => Ok(Resolved::File { path: p }),
                    None => Err("Локальный файл не найден. Добавьте его заново на странице «Локальные файлы».".into()),
                },
                "yandex" => match api::resolve_yandex_stream(&mut ycfg.clone(), &track.provider_id) {
                    Ok((url, preview)) => Ok(Resolved::Url {
                        cache_key: format!("yandex:{}:{}", track.provider_id, if preview { "p" } else { "f" }),
                        url,
                        preview,
                    }),
                    Err(e) => Err(e),
                },
                "vk" => match api::resolve_vk_stream(&vcfg, &track) {
                    Ok(url) => Ok(Resolved::Url {
                        cache_key: format!("vk:{}", track.provider_id),
                        url,
                        preview: false,
                    }),
                    Err(e) => Err(e),
                },
                "spotify" => {
                    // preview_url Spotify больше не отдаёт в Web API: если ссылки
                    // ещё нет, лениво достаём 30-секундное превью из embed-плеера.
                    let url = match track.src.clone().filter(|u| !u.is_empty()) {
                        Some(u) => Ok(u),
                        None => api::spotify_preview_url(&track.provider_id),
                    };
                    match url {
                        Ok(u) => Ok(Resolved::Url {
                            cache_key: format!("spotify:{}", track.provider_id),
                            url: u,
                            preview: true,
                        }),
                        Err(e) => Err(e),
                    }
                }
                _ => Err("Неизвестный сервис трека.".into()),
            };
            let _ = tx.send(Msg::PlayReady(id, res));
        });
    }

    fn toggle_play(&mut self) {
        match self.play.state {
            PlayState::Playing => self.audio.send(AudioCmd::Pause),
            PlayState::Paused => self.audio.send(AudioCmd::Resume),
            PlayState::Loading => {}
            PlayState::Stopped => {
                if let Some(id) = self.current_id.clone() {
                    self.start_play_id(id);
                } else if let Some(id) = self.queue.first().cloned() {
                    self.queue_index = 0;
                    self.start_play_id(id);
                } else {
                    let all = self.store.all_tracks();
                    if !all.is_empty() {
                        self.play_context(&all, 0);
                    } else {
                        self.toast("Нет треков для воспроизведения: подключите сервис или добавьте локальные файлы.");
                    }
                }
            }
        }
    }

    fn next_track(&mut self, auto: bool) {
        if self.queue.is_empty() {
            if auto {
                self.current_id = None;
            }
            return;
        }
        let len = self.queue.len();
        let cur = self.queue_index.min(len - 1);
        if !auto && self.wave_queue_active {
            if let Some(id) = self.queue.get(cur) {
                if self.rotor_seen.contains(id) {
                    if let Some(track) = self.find_track(id) {
                        self.rotor_feedback("skip", Some(track.provider_id), Some(self.play.pos));
                    }
                }
            }
        }
        let mut next = if self.store.state.shuffle && len > 1 {
            let mut r = cur;
            while r == cur {
                r = rand::random::<usize>() % len;
            }
            r
        } else {
            cur + 1
        };
        if next >= len {
            if self.store.state.repeat == "all" {
                next = 0;
            } else {
                if auto {
                    self.audio.send(AudioCmd::Stop);
                    self.current_id = None;
                }
                return;
            }
        }
        self.queue_index = next;
        if self.wave_queue_active && next + 2 >= len {
            self.fetch_more_wave();
        }
        let id = self.queue[next].clone();
        self.start_play_id(id);
    }

    fn prev_track(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        if self.play.pos > 3.0 && self.play.state != PlayState::Stopped {
            self.audio.send(AudioCmd::Seek(0.0));
            return;
        }
        let len = self.queue.len();
        let cur = self.queue_index.min(len - 1);
        if self.wave_queue_active {
            if let Some(id) = self.queue.get(cur) {
                if self.rotor_seen.contains(id) {
                    if let Some(track) = self.find_track(id) {
                        self.rotor_feedback("skip", Some(track.provider_id), Some(self.play.pos));
                    }
                }
            }
        }
        let prev = if cur == 0 { len - 1 } else { cur - 1 };
        self.queue_index = prev;
        let id = self.queue[prev].clone();
        self.start_play_id(id);
    }

    fn toggle_like(&mut self, id: &str) {
        let track = self.find_track(id);
        let liked = self.store.toggle_liked(id);
        // Лайк хранит только id, поэтому метаданные трека вне библиотеки
        // (поиск, волна, рекомендации) сохраняем в extras — иначе трек
        // не находился в «Мне нравится» и терялся после перезапуска.
        if liked {
            if let Some(t) = track {
                self.store.remember_tracks(std::slice::from_ref(&t));
            }
        }
        if self.rotor_seen.contains(id) {
            if let Some(track) = self.find_track(id) {
                self.rotor_feedback(
                    if liked { "like" } else { "unlike" },
                    Some(track.provider_id),
                    None,
                );
            }
        }
        self.wave = None;
        self.store.save();
        self.toast(if liked { "Добавлено в «Мне нравится»" } else { "Убрано из «Мне нравится»" });
    }

    /// Догружает метаданные лайков, от которых в хранилище остался только id
    /// (лайки из поиска/волны, сделанные до появления `extras`). Запросы идут
    /// в фоне; повторно одни и те же id не запрашиваются.
    fn recover_missing_likes(&mut self) {
        if self.liked_recovery_pending > 0 {
            return;
        }
        let missing: Vec<String> = self
            .store
            .state
            .liked
            .iter()
            .filter(|id| self.store.find_track(id).is_none() && !self.liked_recovery_tried.contains(*id))
            .cloned()
            .collect();
        if missing.is_empty() {
            return;
        }
        let mut yandex_ids: Vec<String> = Vec::new();
        let mut vk_ids: Vec<String> = Vec::new();
        let mut spotify_ids: Vec<String> = Vec::new();
        for id in &missing {
            if id.starts_with("yandex:") {
                yandex_ids.push(id.clone());
            } else if id.starts_with("vk:") {
                vk_ids.push(id.clone());
            } else if id.starts_with("spotify:") {
                spotify_ids.push(id.clone());
            }
        }
        // id помечаем запрошенными только у подключённых сервисов: если сервис
        // подключат позже, недостающие лайки догрузятся автоматически.
        self.liked_recovery_error = None;

        if !yandex_ids.is_empty() && self.has_service("yandex") {
            for id in &yandex_ids {
                self.liked_recovery_tried.insert(id.clone());
            }
            let tx = self.tx.clone();
            let mut cfg = self.store.providers.yandex.clone();
            self.liked_recovery_pending += 1;
            thread::spawn(move || {
                let result = api::yandex_tracks_by_ids(&mut cfg, &yandex_ids);
                let _ = tx.send(Msg::LikedRecovered { result, cfg: Some(SyncCfg::Yandex(cfg)) });
            });
        }
        if !vk_ids.is_empty() && self.has_service("vk") {
            for id in &vk_ids {
                self.liked_recovery_tried.insert(id.clone());
            }
            let tx = self.tx.clone();
            let cfg = self.store.providers.vk.clone();
            self.liked_recovery_pending += 1;
            thread::spawn(move || {
                let result = api::vk_tracks_by_ids(&cfg, &vk_ids);
                let _ = tx.send(Msg::LikedRecovered { result, cfg: None });
            });
        }
        if !spotify_ids.is_empty() {
            for id in &spotify_ids {
                self.liked_recovery_tried.insert(id.clone());
            }
            let tx = self.tx.clone();
            self.liked_recovery_pending += 1;
            if self.has_service("spotify") {
                let mut cfg = self.store.providers.spotify.clone();
                thread::spawn(move || {
                    let result = api::spotify_tracks_by_ids(&mut cfg, &spotify_ids);
                    let _ = tx.send(Msg::LikedRecovered { result, cfg: Some(SyncCfg::Spotify(cfg)) });
                });
            } else {
                // Без входа в Spotify метаданные доступны через публичную embed-страницу.
                thread::spawn(move || {
                    let tracks: Vec<Track> = spotify_ids
                        .iter()
                        .filter_map(|id| api::spotify_embed_track(id).ok())
                        .collect();
                    let result = if tracks.is_empty() {
                        Err("Spotify не вернул данные отмеченных треков.".to_string())
                    } else {
                        Ok(tracks)
                    };
                    let _ = tx.send(Msg::LikedRecovered { result, cfg: None });
                });
            }
        }
    }

    fn add_local_files(&mut self) {
        let Some(paths) = rfd::FileDialog::new()
            .set_title("Добавить аудиофайлы")
            .add_filter("Аудио", &["mp3", "wav", "flac", "ogg", "oga", "m4a", "aac", "opus"])
            .pick_files()
        else {
            return;
        };
        let mut added = 0usize;
        for path in paths {
            let p = path.to_string_lossy().into_owned();
            let id = format!("local:{}", {
                use md5::{Digest, Md5};
                let mut h = Md5::new();
                h.update(p.as_bytes());
                h.finalize().iter().map(|b| format!("{:02x}", b)).collect::<String>()
            });
            if self.store.local.iter().any(|t| t.id == id) {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Аудиофайл").to_string();
            let (title, artist) = match stem.split_once(" - ") {
                Some((a, t)) => (t.trim().to_string(), a.trim().to_string()),
                None => (stem, "Локальный файл".to_string()),
            };
            self.store.local.push(Track {
                id,
                provider: "local".into(),
                provider_id: p.clone(),
                title,
                artist,
                album: "Локальные файлы".into(),
                duration: 0.0,
                path: Some(p),
                playable: Some(true),
                ..Default::default()
            });
            added += 1;
        }
        if added > 0 {
            self.store.save();
            self.toast(format!("Добавлено файлов: {}", added));
        }
    }
}

// ------------------------------------------------------------------ интерфейс в стиле веб-версии

const SIDEBAR_W: f32 = 236.0;
const TOPBAR_H: f32 = 58.0;
const PLAYER_H: f32 = 84.0;

// Глифы Segoe Fluent Icons / Segoe MDL2 Assets (есть в Windows 10 и 11).
#[cfg(windows)]
mod glyphs {
    pub const IC_HOME: &str = "\u{E80F}";
    pub const IC_SEARCH: &str = "\u{E721}";
    pub const IC_LIBRARY: &str = "\u{E8F1}";
    pub const IC_HEART: &str = "\u{EB51}";
    pub const IC_HEART_O: &str = "\u{EB52}";
    pub const IC_FOLDER: &str = "\u{E8B7}";
    pub const IC_PLUS: &str = "\u{E710}";
    pub const IC_SPARKLES: &str = "\u{E734}";
    pub const IC_PALETTE: &str = "\u{E790}";
    pub const IC_CHEV_R: &str = "\u{E76C}";
    pub const IC_CHEV_L: &str = "\u{E76B}";
    pub const IC_CHEV_D: &str = "\u{E70D}";
    pub const IC_PLUG: &str = "\u{E83E}";
    pub const IC_CHECK: &str = "\u{E73E}";
    pub const IC_PLAY: &str = "\u{E768}";
    pub const IC_PAUSE: &str = "\u{E769}";
    pub const IC_PREV: &str = "\u{E892}";
    pub const IC_NEXT: &str = "\u{E893}";
    pub const IC_SHUFFLE: &str = "\u{E8B1}";
    pub const IC_REPEAT: &str = "\u{E8EE}";
    pub const IC_VOLUME: &str = "\u{E767}";
    pub const IC_MUTE: &str = "\u{E74F}";
    pub const IC_QUEUE: &str = "\u{E8FD}";
    pub const IC_SETTINGS: &str = "\u{E713}";
    pub const IC_FULLSCREEN: &str = "\u{E740}";
    pub const IC_DOWNLOAD: &str = "\u{E896}";
    pub const IC_CLOSE: &str = "\u{E711}";
    pub const IC_EXTERNAL: &str = "\u{E8A7}";
    pub const IC_TRASH: &str = "\u{E74D}";
    pub const IC_INFO: &str = "\u{E946}";
    pub const IC_SYNC: &str = "\u{E895}";
    pub const IC_NOTE: &str = "\u{E8D6}";
    pub const IC_ALBUM: &str = "\u{E958}";
}

// На Linux Segoe-шрифтов нет, поэтому иконки рисует встроенный открытый шрифт
// Material Icons (Apache 2.0). Тем же константам соответствуют его кодовые точки.
#[cfg(not(windows))]
mod glyphs {
    pub const IC_HOME: &str = "\u{E88A}"; // home
    pub const IC_SEARCH: &str = "\u{E8B6}"; // search
    pub const IC_LIBRARY: &str = "\u{E030}"; // library_music
    pub const IC_HEART: &str = "\u{E87D}"; // favorite
    pub const IC_HEART_O: &str = "\u{E87E}"; // favorite_border
    pub const IC_FOLDER: &str = "\u{E2C7}"; // folder
    pub const IC_PLUS: &str = "\u{E145}"; // add
    pub const IC_SPARKLES: &str = "\u{E65F}"; // auto_awesome
    pub const IC_PALETTE: &str = "\u{E40A}"; // palette
    pub const IC_CHEV_R: &str = "\u{E5CC}"; // chevron_right
    pub const IC_CHEV_L: &str = "\u{E5CB}"; // chevron_left
    pub const IC_CHEV_D: &str = "\u{E5CF}"; // expand_more
    pub const IC_PLUG: &str = "\u{E87B}"; // extension
    pub const IC_CHECK: &str = "\u{E5CA}"; // check
    pub const IC_PLAY: &str = "\u{E037}"; // play_arrow
    pub const IC_PAUSE: &str = "\u{E034}"; // pause
    pub const IC_PREV: &str = "\u{E045}"; // skip_previous
    pub const IC_NEXT: &str = "\u{E044}"; // skip_next
    pub const IC_SHUFFLE: &str = "\u{E043}"; // shuffle
    pub const IC_REPEAT: &str = "\u{E040}"; // repeat
    pub const IC_VOLUME: &str = "\u{E050}"; // volume_up
    pub const IC_MUTE: &str = "\u{E04F}"; // volume_off
    pub const IC_QUEUE: &str = "\u{E03D}"; // queue_music
    pub const IC_SETTINGS: &str = "\u{E8B8}"; // settings
    pub const IC_FULLSCREEN: &str = "\u{E5D0}"; // fullscreen
    pub const IC_DOWNLOAD: &str = "\u{E2C4}"; // file_download
    pub const IC_CLOSE: &str = "\u{E5CD}"; // close
    pub const IC_EXTERNAL: &str = "\u{E89E}"; // open_in_new
    pub const IC_TRASH: &str = "\u{E872}"; // delete
    pub const IC_INFO: &str = "\u{E88E}"; // info
    pub const IC_SYNC: &str = "\u{E627}"; // sync
    pub const IC_NOTE: &str = "\u{E405}"; // music_note
    pub const IC_ALBUM: &str = "\u{E019}"; // album
}

use glyphs::*;

fn fam(name: &'static str) -> FontFamily {
    FontFamily::Name(name.into())
}

fn f_rg(size: f32) -> FontId {
    FontId::proportional(size)
}

fn f_sb(size: f32) -> FontId {
    FontId::new(size, fam("sb"))
}

fn f_bold(size: f32) -> FontId {
    FontId::new(size, fam("bold"))
}

fn f_ic(size: f32) -> FontId {
    FontId::new(size, fam("ic"))
}

/// Шрифты интерфейса: обычный, полужирный, жирный и шрифт иконок.
/// Для каждой роли — содержимое файла шрифта, если его удалось найти.
type UiFonts = (Option<Vec<u8>>, Option<Vec<u8>>, Option<Vec<u8>>, Option<Vec<u8>>);

fn load_ui_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let (regular, semibold, bold, icons) = load_platform_fonts();
    if let Some(b) = regular {
        fonts.font_data.insert("ui-regular".into(), Arc::new(FontData::from_owned(b)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "ui-regular".into());
        fonts.families.entry(FontFamily::Monospace).or_default().push("ui-regular".into());
    }
    let base = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if let Some(b) = semibold {
        fonts.font_data.insert("ui-semibold".into(), Arc::new(FontData::from_owned(b)));
        let mut list = vec!["ui-semibold".to_string()];
        list.extend(base.iter().cloned());
        fonts.families.insert(fam("sb"), list);
    } else {
        fonts.families.insert(fam("sb"), base.clone());
    }
    if let Some(b) = bold {
        fonts.font_data.insert("ui-bold".into(), Arc::new(FontData::from_owned(b)));
        let mut list = vec!["ui-bold".to_string()];
        list.extend(base.iter().cloned());
        fonts.families.insert(fam("bold"), list);
    } else {
        let sb = fonts.families.get(&fam("sb")).cloned().unwrap_or_default();
        fonts.families.insert(fam("bold"), sb);
    }
    if let Some(b) = icons {
        fonts.font_data.insert("ui-icons".into(), Arc::new(FontData::from_owned(b)));
        fonts.families.insert(fam("ic"), vec!["ui-icons".into()]);
    } else {
        fonts.families.insert(fam("ic"), base.clone());
    }
    ctx.set_fonts(fonts);
}

/// Windows: Segoe UI разных насыщенностей и Segoe Fluent Icons (Segoe MDL2 Assets в Windows 10).
#[cfg(windows)]
fn load_platform_fonts() -> UiFonts {
    let regular = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf").ok();
    let semibold = std::fs::read("C:\\Windows\\Fonts\\seguisb.ttf").ok();
    let bold = std::fs::read("C:\\Windows\\Fonts\\segoeuib.ttf").ok();
    let icons = std::fs::read("C:\\Windows\\Fonts\\SegoeIcons.ttf")
        .ok()
        .or_else(|| std::fs::read("C:\\Windows\\Fonts\\segmdl2.ttf").ok());
    (regular, semibold, bold, icons)
}

/// Шрифт иконок Material Icons (Apache 2.0) встроен в Linux-сборку.
#[cfg(not(windows))]
const ICONS_FONT: &[u8] = include_bytes!("../assets/MaterialIcons-Regular.ttf");

/// Linux: ищем системный шрифт с кириллицей (DejaVu Sans, Noto Sans, Liberation Sans
/// и другие) в стандартных каталогах шрифтов; если ничего не нашлось, egui
/// использует собственные встроенные шрифты. Иконки — встроенный Material Icons.
#[cfg(not(windows))]
fn load_platform_fonts() -> UiFonts {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    fn scan(dir: &Path, depth: u8, out: &mut HashMap<String, PathBuf>) {
        if depth == 0 || out.len() > 8000 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                scan(&path, depth - 1, out);
            } else if ft.is_file() {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    let lower = name.to_ascii_lowercase();
                    if lower.ends_with(".ttf") || lower.ends_with(".otf") {
                        out.entry(lower).or_insert(path);
                    }
                }
            }
        }
    }

    fn pick(files: &HashMap<String, PathBuf>, names: &[&str]) -> Option<Vec<u8>> {
        for name in names {
            if let Some(path) = files.get(*name) {
                if let Ok(bytes) = std::fs::read(path) {
                    if bytes.len() > 1024 {
                        return Some(bytes);
                    }
                }
            }
        }
        None
    }

    let mut files: HashMap<String, PathBuf> = HashMap::new();
    let mut dirs = vec![
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
        PathBuf::from("/usr/share/X11/fonts"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        dirs.push(home.join(".local/share/fonts"));
        dirs.push(home.join(".fonts"));
    }
    for dir in &dirs {
        scan(dir, 4, &mut files);
    }

    let regular = pick(
        &files,
        &[
            "dejavusans.ttf",
            "notosans-regular.ttf",
            "liberationsans-regular.ttf",
            "freesans.ttf",
            "roboto-regular.ttf",
            "cantarell-regular.otf",
            "ubuntu-r.ttf",
            "ptsans.ttf",
            "pt-sans.ttf",
        ],
    );
    let semibold = pick(
        &files,
        &[
            "notosans-semibold.ttf",
            "roboto-medium.ttf",
            "cantarell-semibold.otf",
            "dejavusans-bold.ttf",
            "notosans-bold.ttf",
            "liberationsans-bold.ttf",
            "freesansbold.ttf",
            "roboto-bold.ttf",
            "cantarell-bold.otf",
            "ubuntu-m.ttf",
            "ubuntu-b.ttf",
        ],
    );
    let bold = pick(
        &files,
        &[
            "dejavusans-bold.ttf",
            "notosans-bold.ttf",
            "liberationsans-bold.ttf",
            "freesansbold.ttf",
            "roboto-bold.ttf",
            "cantarell-bold.otf",
            "ubuntu-b.ttf",
        ],
    );
    (regular, semibold, bold, Some(ICONS_FONT.to_vec()))
}

fn text3(pal: &Palette) -> Color32 {
    pal.text3
}

fn track_col(pal: &Palette) -> Color32 {
    alpha(pal.text, 0.14)
}

/// Залитый сердечко-лайк: в монохромных темах — акцентный чёрный/белый,
/// в цветных — мягкий розовый.
fn heart_col(pal: &Palette) -> Color32 {
    if pal.mono {
        pal.accent
    } else {
        Color32::from_rgb(0xe5, 0x8b, 0x9b)
    }
}

/// Индикатор подключённого сервиса: зелёный в цветных темах, ч/б акцент в монохромных.
fn green_on(pal: &Palette) -> Color32 {
    if pal.mono {
        pal.accent
    } else {
        Color32::from_rgb(0x6f, 0xbf, 0x95)
    }
}

fn prov_tint(pal: &Palette, id: &str) -> Color32 {
    if pal.mono {
        // Заглушка обложки остаётся тёмно-серой, чтобы белая буква читалась в обеих темах.
        return hex(match id {
            "yandex" => 0x242424,
            "vk" => 0x1e1e1e,
            "spotify" => 0x1a1a1a,
            "local" => 0x2a2a2a,
            _ => 0x202020,
        });
    }
    match id {
        "yandex" => hex(0x2a3b6e),
        "vk" => hex(0x6a2c4a),
        "spotify" => hex(0x1f6f4a),
        "local" => hex(0x2f5a6e),
        _ => hex(0x3a3f5c),
    }
}

fn prov_short_name(id: &str) -> &'static str {
    match id {
        "yandex" => "Яндекс",
        "vk" => "VK",
        "spotify" => "Spotify",
        _ => "Сервис",
    }
}

fn prov_tag(id: &str) -> &'static str {
    match id {
        "yandex" => "Вход через Яндекс ID",
        "vk" => "Вход через VK",
        _ => "Вход через Spotify",
    }
}

fn first_letter(s: &str) -> String {
    s.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "T".into())
}

fn text_w(ui: &Ui, s: &str, font: FontId) -> f32 {
    ui.fonts(|f| f.layout_no_wrap(s.to_string(), font, Color32::WHITE).size().x)
}

fn ellipsize(ui: &Ui, s: &str, font: &FontId, max_w: f32) -> String {
    if max_w <= 4.0 {
        return String::new();
    }
    let width = |t: &str| ui.fonts(|f| f.layout_no_wrap(t.to_string(), font.clone(), Color32::WHITE).size().x);
    if width(s) <= max_w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let mut t: String = chars[..mid].iter().collect();
        t.push('…');
        if width(&t) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut t: String = chars[..lo.min(chars.len())].iter().collect();
    t.push('…');
    t
}

fn paragraph(ui: &mut Ui, pos: Pos2, max_w: f32, s: &str, font: FontId, color: Color32) -> f32 {
    let gal = ui.painter().layout(s.to_string(), font, color, max_w);
    let h = gal.size().y;
    ui.painter().galley(pos, gal, color);
    h
}

fn rrect(p: &egui::Painter, r: Rect, rad: u8, fill: Color32, stroke: Color32) {
    if stroke == Color32::TRANSPARENT {
        if fill != Color32::TRANSPARENT {
            p.rect_filled(r, CornerRadius::same(rad), fill);
        }
    } else {
        p.rect(r, CornerRadius::same(rad), fill, Stroke::new(1.0_f32, stroke), StrokeKind::Inside);
    }
}

fn icon(p: &egui::Painter, c: Pos2, size: f32, glyph: &str, color: Color32) {
    p.text(c, Align2::CENTER_CENTER, glyph, f_ic(size), color);
}

fn paint_tex(p: &egui::Painter, tex: &TextureHandle, rect: Rect) {
    p.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
}

/// Логотип Tishora: фирменный знак (наклонная «T» с дугами) — без фона, рамки и кольца.
/// Белая текстура знака тонируется цветом текста темы.
fn draw_logo(p: &egui::Painter, mark: &TextureHandle, rect: Rect, tint: Color32) {
    let s = rect.width().min(rect.height());
    if s <= 1.0 {
        return;
    }
    let mr = Rect::from_center_size(rect.center(), vec2(s, s));
    p.image(mark.id(), mr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint);
}

fn fmt_time(secs: f64) -> String {
    if !secs.is_finite() || secs <= 0.0 {
        return "0:00".into();
    }
    let s = secs.round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Ошибки и предупреждения: в цветных темах — красный/янтарный, в монохромных —
/// только оттенки текста, чтобы не нарушать чёрно-белую палитру.
fn hex_red(pal: &Palette) -> Color32 {
    if pal.mono {
        pal.text
    } else {
        Color32::from_rgb(0xff, 0x5f, 0x6d)
    }
}

fn hex_amber(pal: &Palette) -> Color32 {
    if pal.mono {
        mix(pal.text, pal.text2, 0.25)
    } else {
        Color32::from_rgb(0xff, 0xc8, 0x6b)
    }
}

#[repr(C)]
#[cfg_attr(not(windows), allow(dead_code))]
struct WinSystemTime {
    year: u16,
    month: u16,
    dow: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    ms: u16,
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(st: *mut WinSystemTime);
}

#[cfg(windows)]
fn local_time() -> WinSystemTime {
    let mut st = WinSystemTime { year: 2026, month: 12, dow: 3, day: 23, hour: 12, minute: 0, second: 0, ms: 0 };
    unsafe {
        GetLocalTime(&mut st);
    }
    st
}

/// Местное время через `localtime_r`: учитывает часовой пояс системы.
#[cfg(unix)]
fn local_time() -> WinSystemTime {
    let mut st = WinSystemTime { year: 2026, month: 12, dow: 3, day: 23, hour: 12, minute: 0, second: 0, ms: 0 };
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if !libc::localtime_r(&now, &mut tm).is_null() {
            st.year = (tm.tm_year + 1900).clamp(0, u16::MAX as i32) as u16;
            st.month = (tm.tm_mon + 1).clamp(1, 12) as u16;
            st.dow = tm.tm_wday.clamp(0, 6) as u16;
            st.day = tm.tm_mday.clamp(1, 31) as u16;
            st.hour = tm.tm_hour.clamp(0, 23) as u16;
            st.minute = tm.tm_min.clamp(0, 59) as u16;
            st.second = tm.tm_sec.clamp(0, 59) as u16;
        }
    }
    st
}

fn greeting_date_line() -> String {
    let st = local_time();
    let greet = if st.hour < 5 {
        "Доброй ночи"
    } else if st.hour < 12 {
        "Доброе утро"
    } else if st.hour < 18 {
        "Добрый день"
    } else {
        "Добрый вечер"
    };
    let wd = ["воскресенье", "понедельник", "вторник", "среда", "четверг", "пятница", "суббота"];
    let mo = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
    let w = wd[(st.dow as usize).min(6)];
    let m = mo[((st.month as usize).saturating_sub(1)).min(11)];
    format!("{} · {}, {} {}", greet, w, st.day, m)
}

#[derive(Clone, Copy, PartialEq)]
enum BK {
    Primary,
    Glass,
    Ghost,
    Soft,
    VkBlue,
    SpotifyGreen,
}

fn paint_btn(
    ui: &mut Ui,
    pal: &Palette,
    id: Id,
    rect: Rect,
    label: &str,
    glyph: Option<&str>,
    kind: BK,
    enabled: bool,
    fs: f32,
    rad: u8,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.interact(rect, id, sense);
    let hov = resp.hovered() && enabled;
    let hk = ui.ctx().animate_bool_with_time(id.with("hov"), hov, 0.16);
    let mix_h = |a: Color32, b: Color32| mix(a, b, hk);
    let (fill, fg, stroke) = if !enabled {
        (alpha(pal.text, 0.02), pal.text3, pal.border)
    } else {
        match kind {
            BK::Primary => {
                // Фон кнопки — почти белый (в тёмной теме) или почти чёрный (в светлой),
                // поэтому текст обязан быть НЕПРОЗРАЧНЫМ цветом фона: в Liquid Glass
                // pal.bg полупрозрачный, и надпись сливалась с кнопкой.
                let fg = opaque(pal.bg);
                (mix_h(pal.text, mix(pal.text, fg, 0.14)), fg, Color32::TRANSPARENT)
            }
            BK::Glass => (
                mix_h(pal.surface, mix(pal.surface, pal.text, 0.06)),
                pal.text,
                mix_h(pal.border, pal.border_strong),
            ),
            BK::Ghost => (
                mix(Color32::TRANSPARENT, alpha(pal.text, 0.028), hk),
                mix_h(pal.text2, pal.text),
                Color32::TRANSPARENT,
            ),
            BK::Soft => (mix_h(pal.surface2, mix(pal.surface2, pal.text, 0.06)), pal.text, Color32::TRANSPARENT),
            BK::VkBlue if pal.mono => (mix_h(mix(pal.accent, pal.bg, 0.12), mix(pal.accent, pal.text, 0.12)), pal.on_accent, Color32::TRANSPARENT),
            BK::VkBlue => (mix_h(hex(0x5b8def), hex(0x4a7ee3)), Color32::WHITE, Color32::TRANSPARENT),
            BK::SpotifyGreen if pal.mono => (mix_h(mix(pal.accent, pal.bg, 0.12), mix(pal.accent, pal.text, 0.12)), pal.on_accent, Color32::TRANSPARENT),
            BK::SpotifyGreen => (mix_h(hex(0x1f9d55), hex(0x1b8a4b)), Color32::WHITE, Color32::TRANSPARENT),
        }
    };
    let corner = CornerRadius::same(rad);
    {
        let p = ui.painter();
        if fill != Color32::TRANSPARENT {
            p.rect_filled(rect, corner, fill);
        }
        if stroke != Color32::TRANSPARENT {
            p.rect(rect, corner, Color32::TRANSPARENT, Stroke::new(1.0_f32, stroke), StrokeKind::Inside);
        }
    }
    let font = f_sb(fs);
    let tw = text_w(ui, label, font.clone());
    let (iw, gap) = if glyph.is_some() { (15.0, 7.0) } else { (0.0, 0.0) };
    let total = iw + gap + tw;
    let x0 = rect.center().x - total * 0.5;
    let p = ui.painter();
    if let Some(g) = glyph {
        icon(p, pos2(x0 + iw * 0.5, rect.center().y), 13.5, g, fg);
    }
    p.text(pos2(x0 + iw + gap, rect.center().y), Align2::LEFT_CENTER, label, font, fg);
    if resp.hovered() && enabled {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn inline_btn(
    ui: &mut Ui,
    pal: &Palette,
    id: Id,
    label: &str,
    glyph: Option<&str>,
    kind: BK,
    enabled: bool,
) -> bool {
    let font = f_sb(13.0);
    let w = text_w(ui, label, font) + if glyph.is_some() { 22.0 } else { 0.0 } + 32.0;
    let (rect, _) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
    paint_btn(ui, pal, id, rect, label, glyph, kind, enabled, 13.0, 8).clicked()
}

fn icon_button(
    ui: &mut Ui,
    id: Id,
    rect: Rect,
    glyph: &str,
    glyph_size: f32,
    pal: &Palette,
    active: bool,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let resp = ui.interact(rect, id, sense);
    let hov = resp.hovered() && enabled;
    let hv = ui.ctx().animate_bool_with_time(id.with("hv"), hov, 0.15);
    let p = ui.painter();
    if active {
        p.rect_filled(
            rect,
            CornerRadius::same(8),
            mix(mix(pal.surface2, pal.accent, 0.16), mix(pal.surface2, pal.accent, 0.24), hv),
        );
    } else if hv > 0.01 {
        p.rect_filled(rect, CornerRadius::same(8), alpha(pal.text, 0.014 * hv));
    }
    let col = if !enabled {
        alpha(pal.text, 0.25)
    } else if active {
        mix(pal.accent, pal.text, 0.12 * hv)
    } else {
        mix(pal.text2, pal.text, hv)
    };
    let gs = glyph_size * (1.0 + 0.07 * hv);
    icon(p, rect.center(), gs, glyph, col);
    if hov {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn inline_pill(ui: &mut Ui, pal: &Palette, text: &str, on: bool, glyph: Option<&str>) {
    let font = f_sb(11.5);
    let tw = text_w(ui, text, font.clone());
    let gw = if glyph.is_some() { 14.0 } else { 0.0 };
    let w = tw + gw + 18.0;
    let (rect, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
    let p = ui.painter();
    let (fill, col) = if on {
        (mix(pal.surface2, pal.accent, 0.22), pal.text)
    } else {
        (pal.surface2, pal.text2)
    };
    p.rect_filled(rect, CornerRadius::same(7), fill);
    let mut x = rect.left() + 9.0;
    if let Some(g) = glyph {
        icon(p, pos2(x + 5.0, rect.center().y), 11.0, g, col);
        x += 14.0;
    }
    p.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, text, font, col);
}

/// Спокойный чип выбора: без рамок и градиентов; выбранный — мягкая
/// тонированная подложка, остальные — только текст с лёгким наведением.
fn chip(p: &egui::Painter, pal: &Palette, r: Rect, label: &str, font: FontId, selected: bool, hov: f32) {
    let cr = CornerRadius::same(8);
    if selected {
        p.rect_filled(r, cr, mix(pal.surface2, pal.accent, 0.22));
        p.rect(
            r,
            cr,
            Color32::TRANSPARENT,
            Stroke::new(1.0_f32, mix(pal.border, pal.accent, 0.55)),
            StrokeKind::Inside,
        );
        p.text(r.center(), Align2::CENTER_CENTER, label, font, pal.text);
    } else {
        if hov > 0.01 {
            p.rect_filled(r, cr, alpha(pal.text, 0.014 * hov));
        }
        p.text(r.center(), Align2::CENTER_CENTER, label, font, mix(pal.text2, pal.text, hov));
    }
}

/// Чип с произвольным акцентом (secondary accent для характера, языка и VK).
fn chip_accent(p: &egui::Painter, pal: &Palette, r: Rect, label: &str, font: FontId, selected: bool, hov: f32, accent: Color32) {
    let cr = CornerRadius::same(8);
    if selected {
        p.rect_filled(r, cr, mix(pal.surface2, accent, 0.22));
        p.rect(
            r,
            cr,
            Color32::TRANSPARENT,
            Stroke::new(1.0_f32, mix(pal.border, accent, 0.55)),
            StrokeKind::Inside,
        );
        p.text(r.center(), Align2::CENTER_CENTER, label, font, pal.text);
    } else {
        if hov > 0.01 {
            p.rect_filled(r, cr, alpha(pal.text, 0.014 * hov));
        }
        p.text(r.center(), Align2::CENTER_CENTER, label, font, mix(pal.text2, pal.text, hov));
    }
}

/// Плоский переключатель-ползунок (вкл/выкл): вытянутая дорожка и круглый бегунок.
/// Возвращает `true`, если состояние изменилось кликом.
fn toggle_switch(ui: &mut Ui, id: Id, pal: &Palette, on: &mut bool) -> bool {
    toggle_switch_sized(ui, id, pal, on, 40.0, 22.0)
}

/// Тот же переключатель произвольного размера: бегунок плавно перетекает
/// из левого положения в правое, дорожка окрашивается акцентом.
fn toggle_switch_sized(ui: &mut Ui, id: Id, pal: &Palette, on: &mut bool, w: f32, h: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let k = ui.ctx().animate_bool_with_time(id.with("anim"), *on, 0.22);
    let hv = ui.ctx().animate_bool_with_time(id.with("hov"), resp.hovered(), 0.12);
    let p = ui.painter();
    let radius = (h * 0.5).round() as u8;
    let track_fill = mix(pal.surface3, pal.accent, k);
    let track_stroke = mix(mix(pal.border_strong, pal.text2, 0.22 * hv), pal.accent, k);
    p.rect(
        rect,
        CornerRadius::same(radius),
        track_fill,
        Stroke::new(1.0_f32, track_stroke),
        StrokeKind::Inside,
    );
    let r = h * 0.5;
    let cx = rect.left() + r + (rect.width() - 2.0 * r) * k;
    let cy = rect.center().y;
    let thumb_r = (h * 0.5 - 3.0).max(4.0);
    if k > 0.001 {
        p.circle_filled(pos2(cx, cy + 0.5), thumb_r + 0.6, alpha(Color32::BLACK, 0.18 * k));
    }
    p.circle_filled(pos2(cx, cy), thumb_r, mix(pal.text2, pal.on_accent, k));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if (k > 0.001 && k < 0.999) || (hv > 0.001 && hv < 0.999) {
        ui.ctx().request_repaint();
    }
    if resp.clicked() {
        *on = !*on;
        return true;
    }
    false
}

fn draw_slider(ui: &mut Ui, pal: &Palette, id: Id, rect: Rect, frac: f32, show_thumb: bool) -> (Response, f32) {
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let f = frac.clamp(0.0, 1.0);
    let cy = rect.center().y;
    let bar = Rect::from_min_max(pos2(rect.left(), cy - 2.0), pos2(rect.right(), cy + 2.0));
    let p = ui.painter();
    p.rect_filled(bar, CornerRadius::same(2), track_col(pal));
    if f > 0.001 {
        p.rect_filled(
            Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * f, bar.bottom())),
            CornerRadius::same(2),
            pal.accent,
        );
    }
    let active = resp.clicked() || resp.dragged() || resp.drag_stopped();
    let new_f = if active {
        ui.ctx()
            .input(|i| i.pointer.interact_pos())
            .map(|m| ((m.x - bar.left()) / bar.width()).clamp(0.0, 1.0))
            .unwrap_or(f)
    } else {
        f
    };
    if show_thumb && (resp.hovered() || resp.dragged() || resp.drag_stopped()) {
        p.circle_filled(pos2(bar.left() + bar.width() * new_f, cy), 5.0, pal.text);
    }
    (resp, new_f)
}

fn input_field(ui: &mut Ui, pal: &Palette, text: &mut String, hint: &str, width: f32, password: bool) -> Response {
    Frame::new()
        .fill(mix(pal.surface2, pal.bg, 0.25))
        .corner_radius(CornerRadius::same(8))
        .stroke(Stroke::new(1.0_f32, pal.border))
        .shadow(glass_shadow(pal))
        .inner_margin(Margin::symmetric(10, 2))
        .show(ui, |ui| {
            let mut te = TextEdit::singleline(text)
                .frame(false)
                .hint_text(RichText::new(hint).color(text3(pal)))
                .font(f_rg(13.0))
                .desired_width(width)
                .margin(Margin::symmetric(2, 8));
            if password {
                te = te.password(true);
            }
            ui.add(te)
        })
        .inner
}

fn corner_mask(p: &egui::Painter, corner: Pos2, center: Pos2, a0: f32, a1: f32, rad: f32, color: Color32) {
    let n = 5;
    let mut prev = pos2(center.x + rad * a0.cos(), center.y + rad * a0.sin());
    for i in 1..=n {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        let cur = pos2(center.x + rad * a.cos(), center.y + rad * a.sin());
        p.add(egui::Shape::convex_polygon(vec![corner, prev, cur], color, Stroke::NONE));
        prev = cur;
    }
}

/// Закрашивает уголки-«уши» снаружи скругления цветом фона, чтобы градиентная обложка была скруглённой.
fn mask_corners(p: &egui::Painter, r: Rect, rad: f32, under: Color32) {
    if rad <= 0.5 || under == Color32::TRANSPARENT {
        return;
    }
    let pi = std::f32::consts::PI;
    corner_mask(p, r.left_top(), pos2(r.left() + rad, r.top() + rad), pi, 1.5 * pi, rad, under);
    corner_mask(p, r.right_top(), pos2(r.right() - rad, r.top() + rad), 1.5 * pi, 2.0 * pi, rad, under);
    corner_mask(p, r.right_bottom(), pos2(r.right() - rad, r.bottom() - rad), 0.0, 0.5 * pi, rad, under);
    corner_mask(p, r.left_bottom(), pos2(r.left() + rad, r.bottom() - rad), 0.5 * pi, pi, rad, under);
}

fn plural_ru(n: usize, one: &str, few: &str, many: &str) -> String {
    let n100 = n % 100;
    let n10 = n % 10;
    let word = if (11..=14).contains(&n100) {
        many
    } else if n10 == 1 {
        one
    } else if (2..=4).contains(&n10) {
        few
    } else {
        many
    };
    format!("{} {}", n, word)
}

fn tracks_word(n: usize) -> String {
    plural_ru(n, "трек", "трека", "треков")
}

fn duration_text(secs: f64) -> String {
    if !secs.is_finite() || secs <= 0.0 {
        return "0 мин".into();
    }
    let total_min = (secs / 60.0).round() as u64;
    let h = total_min / 60;
    let m = total_min % 60;
    if h > 0 {
        format!("{} ч {} мин", h, m)
    } else {
        format!("{} мин", m.max(1))
    }
}

fn total_duration(tracks: &[Track]) -> f64 {
    tracks.iter().map(|t| t.duration.max(0.0)).sum()
}

fn measure_h(ui: &Ui, text: &str, font: FontId, max_w: f32) -> f32 {
    ui.fonts(|f| f.layout(text.to_string(), font, Color32::WHITE, max_w).size().y)
}

fn recent_tracks(store: &Store) -> Vec<Track> {
    let mut out: Vec<Track> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for v in &store.state.history {
        let id = v.get("id").and_then(|x| x.as_str()).unwrap_or("");
        if id.is_empty() || !seen.insert(id.to_string()) {
            continue;
        }
        if let Some(t) = store.find_track(id) {
            out.push(t);
        }
        if out.len() >= 12 {
            break;
        }
    }
    out
}

fn section_head(ui: &mut Ui, pal: &Palette, title: &str, sub: Option<&str>, more: Option<&str>) -> bool {
    let w = ui.available_width();
    let h = if sub.is_some() { 48.0 } else { 32.0 };
    ui.add_space(24.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter().clone();
    let ty = if sub.is_some() { rect.top() + 12.0 } else { rect.center().y };
    p.text(pos2(rect.left() + 2.0, ty), Align2::LEFT_CENTER, title, f_bold(18.0), pal.text);
    if let Some(s) = sub {
        p.text(pos2(rect.left() + 2.0, rect.top() + 34.0), Align2::LEFT_CENTER, s, f_rg(12.5), pal.text2);
    }
    let mut clicked = false;
    if let Some(m) = more {
        let font = f_sb(12.5);
        let tw = text_w(ui, m, font.clone());
        let r = Rect::from_min_size(pos2(rect.right() - tw - 26.0 - 4.0, rect.top() + 3.0), vec2(tw + 30.0, 28.0));
        let resp = ui.interact(r, Id::new(("more", title)), Sense::click());
        if resp.hovered() {
            p.rect_filled(r, CornerRadius::same(6), pal.surface);
        }
        p.text(pos2(r.left() + 6.0, r.center().y), Align2::LEFT_CENTER, m, font, if resp.hovered() { pal.text } else { pal.text2 });
        icon(&p, pos2(r.right() - 10.0, r.center().y), 10.0, IC_CHEV_R, if resp.hovered() { pal.text } else { pal.text2 });
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        clicked = resp.clicked();
    }
    ui.add_space(12.0);
    clicked
}

fn page_head(ui: &mut Ui, pal: &Palette, eyebrow: &str, title: &str, sub: &str) -> Rect {
    ui.add_space(10.0);
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 118.0), Sense::hover());
    let p = ui.painter().clone();
    p.circle_filled(pos2(rect.left() + 6.0, rect.top() + 11.0), 3.0, pal.accent);
    p.text(pos2(rect.left() + 15.0, rect.top() + 11.0), Align2::LEFT_CENTER, eyebrow, f_sb(12.5), pal.text2);
    p.text(pos2(rect.left() + 1.0, rect.top() + 26.0), Align2::LEFT_TOP, title, f_bold(30.0), pal.text);
    paragraph(ui, pos2(rect.left() + 2.0, rect.top() + 70.0), (w - 8.0).max(120.0), sub, f_rg(13.0), pal.text2);
    ui.add_space(8.0);
    rect
}

fn grid_cols(avail: f32, min_w: f32, gap: f32) -> usize {
    (((avail + gap) / (min_w + gap)).floor() as usize).max(1)
}

impl TishoraApp {
    fn go(&mut self, v: View) {
        if self.open_playlist.is_some() || self.view != v {
            self.nav_back.push((self.view, self.open_playlist.clone()));
            self.nav_fwd.clear();
            self.view_enter = Instant::now();
        }
        if v == View::Home && (self.view != View::Home || self.open_playlist.is_some()) {
            self.home_enter = Instant::now();
        }
        self.view = v;
        self.open_playlist = None;
    }

    /// Открывает хаб «Настройки» сразу на нужной вкладке.
    fn open_settings(&mut self, tab: SettingsTab) {
        self.settings_tab = tab;
        if self.view != View::Settings || self.open_playlist.is_some() {
            self.go(View::Settings);
        }
    }

    fn open_playlist_nav(&mut self, pl: Playlist) {
        self.nav_back.push((self.view, self.open_playlist.clone()));
        self.nav_fwd.clear();
        self.view_enter = Instant::now();
        self.open_playlist = Some(pl);
    }

    fn back(&mut self) {
        if let Some((v, pl)) = self.nav_back.pop() {
            self.nav_fwd.push((self.view, self.open_playlist.clone()));
            self.view = v;
            self.open_playlist = pl;
            self.view_enter = Instant::now();
            if self.view == View::Home && self.open_playlist.is_none() {
                self.home_enter = Instant::now();
            }
        }
    }

    fn forward(&mut self) {
        if let Some((v, pl)) = self.nav_fwd.pop() {
            self.nav_back.push((self.view, self.open_playlist.clone()));
            self.view = v;
            self.open_playlist = pl;
            self.view_enter = Instant::now();
            if self.view == View::Home && self.open_playlist.is_none() {
                self.home_enter = Instant::now();
            }
        }
    }

    fn draw_cover(&mut self, p: &egui::Painter, rect: Rect, radius: u8, url: &str, tint: Color32, label: &str, under: Color32) {
        if !url.is_empty() {
            if let Some(tex) = self.covers.get(url) {
                p.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                return;
            }
            if !self.cover_pending.contains(url) && self.cover_pending.len() < 200 {
                self.cover_pending.insert(url.to_string());
                let tx = self.tx.clone();
                let u = url.to_string();
                thread::spawn(move || {
                    let res = api::http_bytes(&u, 12);
                    let _ = tx.send(Msg::Cover(u, res));
                });
            }
        }
        let base = if tint == Color32::TRANSPARENT { mix(self.pal.surface2, self.pal.bg, 0.2) } else { tint };
        let p2 = p.with_clip_rect(rect);
        p2.rect_filled(rect, CornerRadius::same(radius), base);
        if tint != Color32::TRANSPARENT {
            let w = rect.width();
            let h = rect.height();
            p2.circle_filled(pos2(rect.right() - w * 0.20, rect.top() + h * 0.26), w * 0.40, alpha(Color32::WHITE, 0.08));
            p2.circle_filled(pos2(rect.left() + w * 0.18, rect.bottom() - h * 0.14), w * 0.44, alpha(Color32::BLACK, 0.16));
            p2.circle_filled(pos2(rect.left() + w * 0.60, rect.bottom() - h * 0.36), w * 0.26, alpha(Color32::WHITE, 0.05));
            mask_corners(p, rect, radius as f32, under);
        }
        if label == "@logo" {
            let s = rect.width().min(rect.height()) * 0.72;
            let lr = Rect::from_center_size(rect.center(), vec2(s, s));
            draw_logo(&p2, &self.logo_mark, lr, self.pal.text);
        } else if let Some(pid) = label.strip_prefix("@pl:") {
            // Плейлист без обложки: логотип сервиса по центру градиентной плитки.
            let s = rect.width().min(rect.height()) * 0.34;
            let lr = Rect::from_center_size(rect.center(), vec2(s, s));
            if let Some(tex) = self.logo_tex(pid).cloned() {
                paint_tex(&p2, &tex, lr);
            } else {
                let ls = rect.width().min(rect.height()) * 0.58;
                let lr = Rect::from_center_size(rect.center(), vec2(ls, ls));
                draw_logo(&p2, &self.logo_mark, lr, self.pal.text);
            }
        } else if !label.is_empty() {
            let fs = (rect.width().min(rect.height()) * 0.22).clamp(10.0, 34.0);
            let lp = pos2(rect.left() + rect.width() * 0.085, rect.bottom() - rect.height() * 0.085);
            p2.text(lp, Align2::LEFT_BOTTOM, label, f_bold(fs), alpha(Color32::WHITE, 0.88));
        }
    }

    fn apply_style(&self, ctx: &egui::Context) {
        let pal = self.pal;
        let mut style = (*ctx.style()).clone();
        let mut v = if pal.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = pal.bg;
        v.window_fill = mix(pal.surface2, pal.bg, 0.25);
        v.window_stroke = Stroke::new(1.0_f32, pal.border);
        v.window_corner_radius = CornerRadius::same(16);
        if pal.bg.a() < 255 {
            v.window_shadow = egui::Shadow {
                offset: [0, 9],
                blur: 28,
                spread: 1,
                color: alpha(Color32::BLACK, 0.36),
            };
        }
        v.extreme_bg_color = mix(pal.surface2, pal.bg, 0.25);
        v.override_text_color = Some(pal.text);
        v.hyperlink_color = pal.accent2;
        v.widgets.noninteractive.bg_fill = pal.surface;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, pal.border);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, pal.text);
        v.widgets.inactive.bg_fill = pal.surface2;
        v.widgets.inactive.weak_bg_fill = pal.surface2;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border_strong);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.text2);
        v.widgets.hovered.bg_fill = pal.surface3;
        v.widgets.hovered.weak_bg_fill = pal.surface3;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.border_strong);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, pal.text);
        v.widgets.active.bg_fill = pal.accent;
        v.widgets.active.weak_bg_fill = pal.accent;
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.accent);
        // На залитой акцентом кнопке (в т.ч. выбранной вкладке) текст должен
        // контрастировать с акцентом, а не совпадать с ним по яркости.
        v.widgets.active.fg_stroke = Stroke::new(1.0_f32, pal.on_accent);
        v.selection.bg_fill = alpha(pal.accent, 0.22);
        v.selection.stroke = Stroke::new(1.0_f32, pal.accent);
        style.visuals = v;
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(12.0, 7.0);
        let mut scroll = egui::style::ScrollStyle::floating();
        scroll.bar_width = 7.0;
        scroll.floating_width = 4.0;
        scroll.floating_allocated_width = 0.0;
        scroll.bar_inner_margin = 4.0;
        scroll.dormant_handle_opacity = 0.0;
        scroll.active_handle_opacity = 0.55;
        scroll.interact_handle_opacity = 0.85;
        scroll.dormant_background_opacity = 0.0;
        scroll.active_background_opacity = 0.0;
        scroll.interact_background_opacity = 0.0;
        scroll.foreground_color = false;
        style.spacing.scroll = scroll;
        ctx.set_style(style);
    }

    fn titlebar(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        let mut goto_update = false;
        let title_fill = self.chrome(mix(pal.bg, pal.bg2, 0.35), 0.80);
        egui::TopBottomPanel::top("titlebar")
            .exact_height(36.0)
            .frame(Frame::new().fill(title_fill))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let p = ui.painter().clone();
                p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0_f32, alpha(pal.text, 0.016)));
                let lr = Rect::from_min_size(pos2(rect.left() + 10.0, rect.center().y - 12.0), vec2(24.0, 24.0));
                draw_logo(&p, &self.logo_mark, lr, pal.text);
                p.text(pos2(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, "Tishora", f_sb(13.5), pal.text);
                p.text(
                    pos2(rect.left() + 96.0, rect.center().y + 0.5),
                    Align2::LEFT_CENTER,
                    format!("v{}", APP_VERSION),
                    f_rg(11.5),
                    text3(&pal),
                );
                let drag = Rect::from_min_max(pos2(rect.left() + 150.0, rect.top()), pos2(rect.right() - 138.0, rect.bottom()));
                let resp = ui.interact(drag, Id::new("titlebar-drag"), Sense::click_and_drag());
                if resp.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
                if resp.double_clicked() {
                    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
                }
                if let Some(info) = self.update.info.clone() {
                    let label = format!("Обновить до {}", info.version);
                    let font = f_sb(12.0);
                    let tw = text_w(ui, &label, font);
                    let w = tw + 54.0;
                    let r = Rect::from_center_size(pos2(rect.right() - 138.0 - 10.0 - w / 2.0, rect.center().y), vec2(w, 24.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
                    if paint_btn(&mut child, &pal, Id::new("titlebar-upd"), r, &label, Some(IC_DOWNLOAD), BK::Soft, true, 12.0, 8).clicked() {
                        goto_update = true;
                    }
                }
                for (i, kind) in ["min", "max", "close"].iter().enumerate() {
                    let bx = rect.right() - 46.0 * (3.0 - i as f32);
                    let r = Rect::from_min_max(pos2(bx, rect.top()), pos2(bx + 46.0, rect.bottom()));
                    let rr = ui.interact(r, Id::new(("winbtn", i)), Sense::click());
                    let hov = rr.hovered();
                    if hov {
                        let fill = if *kind == "close" {
                            if pal.mono {
                                pal.accent
                            } else {
                                Color32::from_rgb(0xd6, 0x3a, 0x45)
                            }
                        } else {
                            pal.surface2
                        };
                        p.rect_filled(r, CornerRadius::ZERO, fill);
                    }
                    let close_fg = if pal.mono { pal.on_accent } else { Color32::WHITE };
                    let col = if hov && *kind == "close" { close_fg } else { pal.text2 };
                    let c = r.center();
                    match *kind {
                        "min" => {
                            p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], Stroke::new(1.3_f32, col));
                        }
                        "max" => {
                            p.rect(
                                Rect::from_center_size(c, vec2(9.0, 9.0)),
                                CornerRadius::same(1),
                                Color32::TRANSPARENT,
                                Stroke::new(1.3_f32, col),
                                StrokeKind::Inside,
                            );
                        }
                        _ => {
                            p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], Stroke::new(1.3_f32, col));
                            p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], Stroke::new(1.3_f32, col));
                        }
                    }
                    if rr.clicked() {
                        match *kind {
                            "min" => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                            "max" => {
                                let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
                            }
                            _ => {
                                self.store.save();
                                ctx.send_viewport_cmd(ViewportCommand::Close);
                            }
                        }
                    }
                }
            });
        if goto_update {
            self.update_dialog = true;
        }
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        let mut go: Option<View> = None;
        let mut pl_open: Option<Playlist> = None;
        let pls = self.store.all_playlists();
        let liked_count = self.store.state.liked.len();
        let current_pl: Option<String> = self.open_playlist.as_ref().map(|p| p.id.clone());
        // Четыре основных раздела: остальное живёт внутри «Библиотеки» и «Настроек».
        let nav = [
            (View::Home, IC_HOME, "Главная"),
            (View::Wave, IC_SPARKLES, "Моя волна"),
            (View::Search, IC_SEARCH, "Поиск"),
            (View::Library, IC_LIBRARY, "Библиотека"),
        ];
        let nav_active: Option<usize> = if current_pl.is_some() {
            None
        } else {
            nav.iter().position(|(v, _, _)| {
                self.view == *v
                    || (*v == View::Library
                        && matches!(self.view, View::Liked | View::Recent | View::Local))
            })
        };
        let side_fill = self.chrome(pal.bg2, 0.78);
        egui::SidePanel::left("sidebar")
            .exact_width(SIDEBAR_W)
            .resizable(false)
            .frame(Frame::new().fill(side_fill))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let p = ui.painter().clone();
                // Тонкая вертикальная линия вместо стеклянных кромок и бликов.
                p.line_segment(
                    [pos2(rect.right() - 0.5, rect.top()), pos2(rect.right() - 0.5, rect.bottom())],
                    Stroke::new(1.0_f32, alpha(pal.text, 0.016)),
                );
                let left = rect.left() + 12.0;
                let right = rect.right() - 12.0;
                let y = rect.top() + 16.0;

                // Навигация: плоские строки; активный пункт — мягкая подложка и акцентная иконка.
                let item_h = 36.0f32;
                let pitch = 38.0f32;
                for (i, (v, ic, label)) in nav.iter().enumerate() {
                    let r = Rect::from_min_size(pos2(left, y + i as f32 * pitch), vec2(right - left, item_h));
                    let resp = ui.interact(r, Id::new(("side-nav", i)), Sense::click());
                    let active = nav_active == Some(i);
                    let hv = ui.ctx().animate_bool_with_time(Id::new(("side-nav-hv", i)), resp.hovered(), 0.14);
                    if active {
                        p.rect_filled(r, CornerRadius::same(8), alpha(pal.text, 0.022));
                    } else if hv > 0.01 {
                        p.rect_filled(r, CornerRadius::same(8), alpha(pal.text, 0.010 * hv));
                    }
                    let col = if active { pal.text } else { mix(pal.text2, pal.text, hv) };
                    icon(
                        &p,
                        pos2(r.left() + 18.0, r.center().y),
                        16.0,
                        ic,
                        if active { pal.accent } else { col },
                    );
                    p.text(pos2(r.left() + 40.0, r.center().y), Align2::LEFT_CENTER, *label, f_sb(13.0), col);
                    if *v == View::Library && liked_count > 0 {
                        p.text(
                            pos2(r.right() - 12.0, r.center().y),
                            Align2::RIGHT_CENTER,
                            liked_count.to_string(),
                            f_rg(11.5),
                            if active { pal.text2 } else { text3(&pal) },
                        );
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        go = Some(*v);
                    }
                }
                let y = y + nav.len() as f32 * pitch + 12.0;

                // Плейлисты (прокручиваемая область до самого низа панели)
                let mid_bottom = (rect.bottom() - 12.0).max(y);
                if mid_bottom - y >= 8.0 {
                    let mid_rect = Rect::from_min_max(
                        pos2(rect.left() + 6.0, y),
                        pos2(rect.right() - 6.0, mid_bottom),
                    );
                    let mut scroll_ui = ui.new_child(egui::UiBuilder::new().max_rect(mid_rect));
                    ScrollArea::vertical()
                        .id_salt("side-scroll")
                        .auto_shrink([false, false])
                        .show(&mut scroll_ui, |ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                            ui.set_width(ui.available_width());
                            let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                            let sp = ui.painter().clone();
                            sp.text(
                                pos2(hr.left() + 6.0, hr.center().y + 1.0),
                                Align2::LEFT_CENTER,
                                "Плейлисты",
                                f_sb(11.0),
                                text3(&pal),
                            );
                            let plus_r = Rect::from_center_size(pos2(hr.right() - 15.0, hr.center().y), vec2(24.0, 24.0));
                            if icon_button(ui, Id::new("side-newpl"), plus_r, IC_PLUS, 12.5, &pal, false, true).clicked() {
                                go = Some(View::Library);
                            }
                            ui.add_space(2.0);
                            for (sid, title) in [
                                ("yandex", "Яндекс Плейлисты"),
                                ("vk", "VK Плейлисты"),
                                ("spotify", "Spotify Плейлисты"),
                            ] {
                                let service_playlists: Vec<&Playlist> =
                                    pls.iter().filter(|pl| pl.provider == sid).collect();
                                if service_playlists.is_empty() && !self.has_service(sid) {
                                    continue;
                                }
                                let open = !self.collapsed_playlist_groups.contains(sid);
                                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                                if !ui.is_rect_visible(r) {
                                    continue;
                                }
                                if resp.hovered() {
                                    sp.rect_filled(r, CornerRadius::same(7), alpha(pal.text, 0.012));
                                }
                                icon(
                                    &sp,
                                    pos2(r.left() + 12.0, r.center().y),
                                    9.5,
                                    if open { IC_CHEV_D } else { IC_CHEV_R },
                                    text3(&pal),
                                );
                                if let Some(tex) = self.logo_tex(sid) {
                                    paint_tex(
                                        &sp,
                                        tex,
                                        Rect::from_center_size(pos2(r.left() + 29.0, r.center().y), vec2(16.0, 16.0)),
                                    );
                                }
                                sp.text(
                                    pos2(r.left() + 43.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    title,
                                    f_sb(11.5),
                                    if resp.hovered() { pal.text } else { pal.text2 },
                                );
                                sp.text(
                                    pos2(r.right() - 8.0, r.center().y),
                                    Align2::RIGHT_CENTER,
                                    service_playlists.len().to_string(),
                                    f_rg(10.5),
                                    text3(&pal),
                                );
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                if resp.clicked() {
                                    if open {
                                        self.collapsed_playlist_groups.insert(sid);
                                    } else {
                                        self.collapsed_playlist_groups.remove(sid);
                                    }
                                }
                                if open {
                                    for pl in service_playlists {
                                        let (r, resp) =
                                            ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                                        if !ui.is_rect_visible(r) {
                                            continue;
                                        }
                                        let active = current_pl.as_deref() == Some(pl.id.as_str());
                                        if active {
                                            sp.rect_filled(r, CornerRadius::same(7), alpha(pal.text, 0.022));
                                        } else if resp.hovered() {
                                            sp.rect_filled(r, CornerRadius::same(7), alpha(pal.text, 0.012));
                                        }
                                        let title = ellipsize(ui, &pl.title, &f_rg(12.5), (r.width() - 46.0).max(30.0));
                                        sp.text(
                                            pos2(r.left() + 24.0, r.center().y),
                                            Align2::LEFT_CENTER,
                                            title,
                                            if active { f_sb(12.5) } else { f_rg(12.5) },
                                            if active {
                                                pal.text
                                            } else if resp.hovered() {
                                                mix(pal.text2, pal.text, 0.7)
                                            } else {
                                                pal.text2
                                            },
                                        );
                                        if resp.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        if resp.clicked() {
                                            pl_open = Some(pl.clone());
                                        }
                                    }
                                }
                            }
                        });
                }
            });
        if let Some(pl) = pl_open {
            self.open_playlist_nav(pl);
        } else if let Some(v) = go {
            if v == View::Home && self.open_playlist.is_none() && self.view == View::Home {
                // уже на главной — просто закрываем плейлист
                self.open_playlist = None;
            } else {
                self.go(v);
            }
        }
    }

    fn topbar(&mut self, ui: &mut Ui, bar: Rect) {
        let pal = self.pal;
        let p = ui.painter().clone();
        let cy = bar.center().y;
        // Плоская шапка: без капсул, бликов и рамок — только тонкая линия снизу.
        p.line_segment(
            [pos2(bar.left(), bar.bottom() - 0.5), pos2(bar.right(), bar.bottom() - 0.5)],
            Stroke::new(1.0_f32, alpha(pal.text, 0.016)),
        );
        let left = bar.left() + 18.0;
        let right = bar.right() - 18.0;

        // Назад / вперёд
        let back_r = Rect::from_min_size(pos2(left, cy - 15.0), vec2(30.0, 30.0));
        if icon_button(ui, Id::new("tb-back"), back_r, IC_CHEV_L, 15.0, &pal, false, !self.nav_back.is_empty()).clicked() {
            self.back();
        }
        let fwd_r = Rect::from_min_size(pos2(left + 30.0, cy - 15.0), vec2(30.0, 30.0));
        if icon_button(ui, Id::new("tb-fwd"), fwd_r, IC_CHEV_R, 15.0, &pal, false, !self.nav_fwd.is_empty()).clicked() {
            self.forward();
        }

        // Правая группа: очередь, заметная кнопка «Сменить стиль» и «Настройки».
        let set_label = "Настройки";
        let set_font = f_sb(12.5);
        let set_tw = text_w(ui, set_label, set_font.clone());
        let set_w = 12.0 + 14.0 + 7.0 + set_tw + 12.0;
        let style_label = "Сменить стиль";
        let style_font = f_sb(13.0);
        let style_tw = text_w(ui, style_label, style_font.clone());
        let style_w = 14.0 + 14.0 + 8.0 + style_tw + 15.0;
        let style_h = 36.0;
        let queue_w = 32.0;
        let right_total = queue_w + 6.0 + style_w + 6.0 + set_w;

        // Поиск: мягкая заливка без рамки.
        let search_left = left + 30.0 * 2.0 + 14.0;
        let search_w = (right - right_total - 16.0 - search_left).clamp(140.0, 360.0);
        let search_r = Rect::from_min_size(pos2(search_left, cy - 16.0), vec2(search_w, 32.0));
        let search_fill = if pal.dark {
            alpha(Color32::WHITE, 0.028)
        } else {
            alpha(pal.text, 0.028)
        };
        p.rect_filled(search_r, CornerRadius::same(9), search_fill);
        icon(&p, pos2(search_r.left() + 13.0, cy), 13.5, IC_SEARCH, text3(&pal));
        let edit_rect = Rect::from_min_max(
            pos2(search_r.left() + 28.0, search_r.top() + 1.0),
            pos2(search_r.right() - 48.0, search_r.bottom() - 1.0),
        );
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(edit_rect));
        child.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let te = TextEdit::singleline(&mut self.query)
                .id(Id::new("top-search"))
                .frame(false)
                .hint_text(RichText::new("Что послушаем?").color(text3(&pal)))
                .font(f_rg(13.0))
                .desired_width(edit_rect.width())
                .vertical_align(Align::Center)
                .margin(Margin::symmetric(0, 6));
            let resp = ui.add(te);
            if resp.changed() && self.view != View::Search {
                self.go(View::Search);
            }
            if resp.gained_focus() && self.view != View::Search {
                self.go(View::Search);
            }
        });
        // Подсказка Ctrl K
        let kbd_font = f_rg(10.5);
        let kw = text_w(ui, "Ctrl K", kbd_font.clone()) + 10.0;
        let kbd_r = Rect::from_center_size(pos2(search_r.right() - 8.0 - kw / 2.0, cy), vec2(kw, 18.0));
        p.rect(
            kbd_r,
            CornerRadius::same(5),
            Color32::TRANSPARENT,
            Stroke::new(1.0_f32, alpha(pal.text, 0.045)),
            StrokeKind::Inside,
        );
        p.text(kbd_r.center(), Align2::CENTER_CENTER, "Ctrl K", kbd_font, text3(&pal));

        let rx0 = right - right_total;
        // Очередь → экран «Сейчас играет»
        let q_r = Rect::from_min_size(pos2(rx0, cy - 16.0), vec2(queue_w, 32.0));
        if icon_button(ui, Id::new("tb-queue"), q_r, IC_QUEUE, 15.5, &pal, self.now_playing, true).clicked() {
            self.now_playing = true;
        }
        // Крупная основная кнопка «Сменить стиль» открывает окно выбора темы.
        let st_r = Rect::from_min_size(pos2(rx0 + queue_w + 6.0, cy - style_h * 0.5), vec2(style_w, style_h));
        let st_id = Id::new("tb-style");
        let st_resp = ui.interact(st_r, st_id, Sense::click());
        let st_hv = ui.ctx().animate_bool_with_time(st_id.with("hv"), st_resp.hovered(), 0.14);
        let st_fg = opaque(pal.bg);
        let st_fill = mix(pal.text, mix(pal.text, st_fg, 0.14), st_hv);
        p.rect_filled(st_r, CornerRadius::same(10), st_fill);
        let st_x = st_r.left() + 14.0;
        icon(&p, pos2(st_x + 7.0, cy), 14.5, IC_PALETTE, st_fg);
        p.text(pos2(st_x + 22.0, cy), Align2::LEFT_CENTER, style_label, style_font, st_fg);
        if st_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if st_resp.clicked() {
            self.style_window = true;
        }
        // Кнопка «Настройки» — шестерёнка с подписью.
        let s_r = Rect::from_min_size(pos2(rx0 + queue_w + 6.0 + style_w + 6.0, cy - 16.0), vec2(set_w, 32.0));
        let s_id = Id::new("tb-settings");
        let s_resp = ui.interact(s_r, s_id, Sense::click());
        let s_hv = ui.ctx().animate_bool_with_time(s_id.with("hv"), s_resp.hovered(), 0.14);
        let s_active = self.view == View::Settings && self.open_playlist.is_none();
        if s_active {
            p.rect_filled(s_r, CornerRadius::same(9), mix(pal.surface2, pal.accent, 0.22));
        } else if s_hv > 0.01 {
            p.rect_filled(s_r, CornerRadius::same(9), alpha(pal.text, 0.014 * s_hv));
        }
        let sx0 = s_r.left() + 12.0;
        let s_col = if s_active {
            mix(pal.accent, pal.text, 0.35)
        } else {
            mix(pal.text2, pal.text, s_hv)
        };
        icon(&p, pos2(sx0 + 7.0, cy), 14.0, IC_SETTINGS, if s_active { pal.accent } else { s_col });
        p.text(pos2(sx0 + 21.0, cy), Align2::LEFT_CENTER, set_label, set_font, s_col);
        if self.update.info.is_some() {
            p.circle_filled(pos2(s_r.left() + 9.0, s_r.top() + 8.0), 3.0, pal.accent);
        }
        if s_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        if s_resp.clicked() {
            let tab = self.settings_tab;
            self.open_settings(tab);
        }
    }

    fn player_bar(&mut self, ctx: &egui::Context) {
        let pal = self.pal;
        let track = self.now_track();
        let bar_fill = self.chrome(pal.bg2, 0.84);
        egui::TopBottomPanel::bottom("player")
            .exact_height(PLAYER_H)
            .frame(Frame::new().fill(bar_fill))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let p = ui.painter().clone();
                // Тонкая линия сверху отделяет плеер от контента.
                p.line_segment(
                    [pos2(rect.left(), rect.top() + 0.5), pos2(rect.right(), rect.top() + 0.5)],
                    Stroke::new(1.0_f32, alpha(pal.text, 0.018)),
                );
                let cy = rect.center().y;
                let cx = rect.center().x;
                let under = pal.bg2;

                // ---------------- слева: обложка, название, лайк
                let left_end = (cx - 216.0).max(rect.left() + 220.0);
                let cover_r = Rect::from_min_size(pos2(rect.left() + 24.0, cy - 22.0), vec2(44.0, 44.0));
                let (title, artist, cover_url, tint, letter) = match &track {
                    Some(t) => (
                        t.title.clone(),
                        t.artist.clone(),
                        t.cover.clone(),
                        prov_tint(&pal, &t.provider),
                        first_letter(&t.title),
                    ),
                    None => ("Tishora".to_string(), "Выберите трек".to_string(), String::new(), Color32::TRANSPARENT, "@logo".to_string()),
                };
                self.draw_cover(&p, cover_r, 6, &cover_url, tint, &letter, under);
                let cov_resp = ui.interact(Rect::from_min_size(pos2(rect.left() + 16.0, cy - 30.0), vec2(60.0, 60.0)), Id::new("pb-cover"), Sense::click());
                if cov_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if cov_resp.clicked() {
                    self.now_playing = true;
                }
                let tx = cover_r.right() + 12.0;
                let text_max = (left_end - tx - 40.0).max(40.0);
                let title_font = f_sb(13.5);
                let title_fit = ellipsize(ui, &title, &title_font, text_max - 26.0);
                p.text(pos2(tx, cy - 9.0), Align2::LEFT_CENTER, &title_fit, title_font.clone(), pal.text);
                let artist_fit = ellipsize(ui, &artist, &f_rg(12.0), text_max);
                p.text(pos2(tx, cy + 10.0), Align2::LEFT_CENTER, artist_fit, f_rg(12.0), pal.text2);
                if let Some(t) = &track {
                    let liked = self.store.is_liked(&t.id);
                    let hr = Rect::from_center_size(pos2(left_end - 14.0, cy), vec2(32.0, 32.0));
                    let hresp = ui.interact(hr, Id::new("pb-like"), Sense::click());
                    let hhv = ui.ctx().animate_bool_with_time(Id::new("pb-like-hv"), hresp.hovered(), 0.14);
                    if hhv > 0.01 {
                        p.rect_filled(hr, CornerRadius::same(8), alpha(pal.text, 0.014 * hhv));
                    }
                    icon(
                        &p,
                        hr.center(),
                        16.0,
                        if liked { IC_HEART } else { IC_HEART_O },
                        if liked { heart_col(&pal) } else { mix(pal.text2, pal.text, hhv) },
                    );
                    if hresp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if hresp.clicked() {
                        self.toggle_like(&t.id);
                    }
                }

                // ---------------- центр: управление и таймлайн
                let dur = if self.play.duration > 0.0 {
                    self.play.duration
                } else {
                    track.as_ref().map(|t| t.duration).unwrap_or(0.0)
                };
                let frac = if dur > 0.0 { (self.play.pos / dur).clamp(0.0, 1.0) as f32 } else { 0.0 };
                let half = 200.0_f32.min((cx - rect.left() - 240.0).max(150.0)).min((rect.right() - cx - 240.0).max(150.0));
                let playing = self.play.state == PlayState::Playing;
                let loading = self.pending_play.is_some() || self.play.state == PlayState::Loading;
                let ctrl_y = cy - 14.0;

                // Шафл и повтор — по краям группы.
                let shuffle_on = self.store.state.shuffle;
                let repeat_on = self.store.state.repeat != "off";
                let shuf_r = Rect::from_center_size(pos2(cx - 78.0, ctrl_y), vec2(34.0, 34.0));
                if icon_button(ui, Id::new("pb-shuffle"), shuf_r, IC_SHUFFLE, 16.0, &pal, shuffle_on, true).clicked() {
                    self.store.state.shuffle = !self.store.state.shuffle;
                    self.store.save();
                }
                let rep_r = Rect::from_center_size(pos2(cx + 78.0, ctrl_y), vec2(34.0, 34.0));
                if icon_button(ui, Id::new("pb-repeat"), rep_r, IC_REPEAT, 16.0, &pal, repeat_on, true).clicked() {
                    self.store.state.repeat = match self.store.state.repeat.as_str() {
                        "off" => "all".into(),
                        "all" => "one".into(),
                        _ => "off".into(),
                    };
                    self.store.save();
                }
                if self.store.state.repeat == "one" {
                    p.circle_filled(pos2(rep_r.right() - 7.0, rep_r.top() + 7.0), 5.5, pal.accent);
                    p.text(pos2(rep_r.right() - 7.0, rep_r.top() + 7.0), Align2::CENTER_CENTER, "1", f_bold(7.5), pal.on_accent);
                }

                // Назад · Play/Pause · Вперёд — анимированные кнопки.
                if transport_button(ui, &pal, Id::new("pb-prev"), pos2(cx - 38.0, ctrl_y), 17.0, TKind::Prev, false, false, 0.0, self.pulse_prev).clicked() {
                    self.pulse_prev = Some(Instant::now());
                    self.prev_track();
                }
                if transport_button(ui, &pal, Id::new("pb-play"), pos2(cx, ctrl_y), 20.0, TKind::Play, playing, loading, frac, self.pulse_play).clicked() {
                    self.pulse_play = Some(Instant::now());
                    self.toggle_play();
                }
                if transport_button(ui, &pal, Id::new("pb-next"), pos2(cx + 38.0, ctrl_y), 17.0, TKind::Next, false, false, 0.0, self.pulse_next).clicked() {
                    self.pulse_next = Some(Instant::now());
                    self.next_track(false);
                }

                let mut seek_to: Option<f64> = None;
                let bar_left = cx - half + 26.0;
                let bar_right = cx + half - 26.0;
                let bar_rect = Rect::from_min_max(pos2(bar_left, cy + 20.0), pos2(bar_right, cy + 28.0));
                let prg = ui.interact(bar_rect, Id::new("pb-seek"), Sense::click_and_drag());
                let pcy = bar_rect.center().y;
                let track_bar = Rect::from_min_max(pos2(bar_left, pcy - 2.0), pos2(bar_right, pcy + 2.0));
                p.rect_filled(track_bar, CornerRadius::same(2), track_col(&pal));
                let active_seek = prg.clicked() || prg.dragged() || prg.drag_stopped();
                let nf = if active_seek {
                    ctx.input(|i| i.pointer.interact_pos()).map(|m| ((m.x - bar_left) / (bar_right - bar_left)).clamp(0.0, 1.0)).unwrap_or(frac)
                } else {
                    frac
                };
                if nf > 0.001 {
                    p.rect_filled(Rect::from_min_max(track_bar.min, pos2(bar_left + (bar_right - bar_left) * nf, track_bar.bottom())), CornerRadius::same(2), pal.accent);
                }
                if prg.hovered() || prg.dragged() || prg.drag_stopped() {
                    p.circle_filled(pos2(bar_left + (bar_right - bar_left) * nf, pcy), 5.0, pal.text);
                }
                if prg.drag_stopped() || prg.clicked() {
                    if dur > 0.0 {
                        seek_to = Some(nf as f64 * dur);
                    }
                }
                let shown_pos = if prg.dragged() && dur > 0.0 { nf as f64 * dur } else { self.play.pos };
                p.text(pos2(bar_left - 10.0, pcy), Align2::RIGHT_CENTER, fmt_time(shown_pos), f_sb(11.0), text3(&pal));
                p.text(pos2(bar_right + 10.0, pcy), Align2::LEFT_CENTER, fmt_time(dur), f_sb(11.0), text3(&pal));
                if let Some(t) = seek_to {
                    self.audio.send(AudioCmd::Seek(t));
                }

                // ---------------- справа: громкость и разворачивание на весь экран
                let mut rx = rect.right() - 22.0;
                rx -= 34.0;
                if icon_button(ui, Id::new("pb-full"), Rect::from_min_size(pos2(rx, cy - 17.0), vec2(34.0, 34.0)), IC_FULLSCREEN, 15.5, &pal, false, true).clicked() {
                    self.now_playing = true;
                }
                // громкость
                let vol_w = 84.0_f32.min((rx - (cx + half + 12.0) - 84.0).max(36.0));
                let vol_r = Rect::from_min_size(pos2(rx - 8.0 - vol_w, cy - 14.0), vec2(vol_w, 28.0));
                let (vresp, nvf) = draw_slider(ui, &pal, Id::new("pb-vol"), vol_r, if self.store.state.muted { 0.0 } else { self.store.state.volume }, true);
                if vresp.dragged() || vresp.clicked() {
                    self.store.state.volume = nvf;
                    self.store.state.muted = false;
                    self.audio.send(AudioCmd::SetVolume(nvf));
                }
                if vresp.drag_stopped() || vresp.clicked() {
                    self.store.save();
                }
                rx -= 8.0 + vol_w + 2.0;
                rx -= 34.0;
                let muted = self.store.state.muted || self.store.state.volume <= 0.001;
                if icon_button(ui, Id::new("pb-mute"), Rect::from_min_size(pos2(rx, cy - 17.0), vec2(34.0, 34.0)), if muted { IC_MUTE } else { IC_VOLUME }, 16.0, &pal, false, true).clicked() {
                    self.store.state.muted = !self.store.state.muted;
                    let v = if self.store.state.muted { 0.0 } else { self.store.state.volume };
                    self.audio.send(AudioCmd::SetVolume(v));
                    self.store.save();
                }
            });
    }

    fn update_download(&mut self, info: &api::UpdateInfo) {
        self.update.downloading = true;
        self.update.download_error = None;
        self.update_progress.store(0, Ordering::Relaxed);
        let tx = self.tx.clone();
        let progress = self.update_progress.clone();
        let dest = update_dir().join("Tishora.exe");
        let info = info.clone();
        thread::spawn(move || {
            let res = api::download_update(&info, &dest, &progress);
            let _ = tx.send(Msg::UpdateDownloaded(res.map(|_| dest)));
        });
    }

    fn update_dialog_ui(&mut self, ctx: &egui::Context) {
        if !self.update_dialog {
            return;
        }
        let Some(info) = self.update.info.clone() else {
            self.update_dialog = false;
            return;
        };
        let pal = self.pal;
        let mut close = false;
        let mut start = false;
        let mut reopen_external = false;
        egui::Window::new("Обновление Tishora")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .min_width(540.0)
            .max_width(540.0)
            .frame(
                Frame::new()
                    .fill(mix(pal.surface2, pal.bg, 0.25))
                    .corner_radius(CornerRadius::same(16))
                    .inner_margin(Margin::same(22))
                    .stroke(Stroke::new(1.0_f32, pal.border)),
            )
            .show(ctx, |ui| {
                ui.label(RichText::new(format!("Доступна версия {}", info.version)).font(f_bold(20.0)).color(pal.text));
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!(
                        "Сейчас установлена {}. Обновление скачается с GitHub, проверится по размеру и sha256 и применится автоматически.",
                        APP_VERSION
                    ))
                    .font(f_rg(13.0))
                    .color(pal.text2),
                );
                ui.add_space(10.0);
                Frame::new()
                    .fill(mix(pal.bg, pal.surface2, 0.5))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        ScrollArea::vertical().max_height(240.0).auto_shrink([false, true]).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let notes = info.notes.trim();
                            ui.label(RichText::new(if notes.is_empty() { "Список изменений не указан." } else { notes }).font(f_rg(13.0)).color(pal.text2));
                        });
                    });
                ui.add_space(12.0);
                if self.update.downloading {
                    let prog = self.update_progress.load(Ordering::Relaxed);
                    let frac = if info.size > 0 { (prog as f32 / info.size as f32).clamp(0.0, 1.0) } else { 0.0 };
                    ui.add(
                        ProgressBar::new(frac)
                            .desired_width(ui.available_width())
                            .fill(pal.accent)
                            .text(format!("Загрузка… {}%", (frac * 100.0).round() as u32)),
                    );
                } else if let Some(err) = self.update.download_error.clone() {
                    ui.label(RichText::new(err).font(f_rg(13.0)).color(hex_red(&pal)));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if inline_btn(ui, &pal, Id::new("upd-retry"), "Повторить", None, BK::Primary, true) {
                            start = true;
                        }
                        if inline_btn(ui, &pal, Id::new("upd-later1"), "Позже", None, BK::Ghost, true) {
                            close = true;
                        }
                        if inline_btn(ui, &pal, Id::new("upd-manual"), "Скачать вручную", None, BK::Ghost, true) {
                            reopen_external = true;
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        if inline_btn(ui, &pal, Id::new("upd-start"), &format!("Обновить до {}", info.version), Some(IC_DOWNLOAD), BK::Primary, true) {
                            start = true;
                        }
                        if inline_btn(ui, &pal, Id::new("upd-later2"), "Позже", None, BK::Ghost, true) {
                            close = true;
                        }
                        if inline_btn(ui, &pal, Id::new("upd-page"), "Страница выпуска", None, BK::Ghost, true) {
                            reopen_external = true;
                        }
                    });
                }
            });
        if reopen_external {
            let _ = webbrowser::open(&info.page_url);
        }
        if start {
            self.update_download(&info);
        }
        if close {
            self.update_dialog = false;
            if !self.update.downloading {
                self.update.download_error = None;
            }
        }
    }

    fn toast_ui(&mut self, ctx: &egui::Context) {
        let Some((msg, _)) = self.toast.clone() else { return };
        let pal = self.pal;
        egui::Area::new(Id::new("toast"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, [0.0, -(PLAYER_H + 18.0)])
            .interactable(false)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(mix(pal.surface2, pal.bg, 0.2))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(16, 10))
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .show(ui, |ui| {
                        ui.set_max_width(520.0);
                        ui.label(RichText::new(msg).font(f_rg(13.0)).color(pal.text));
                    });
            });
    }
}

// ------------------------------------------------------------------ экраны: главная, история, плейлист

fn prov_fg(pal: &Palette, id: &str) -> Color32 {
    if pal.mono {
        return hex(0xf2f2f2);
    }
    match id {
        "yandex" => hex(0xdcc35a),
        "vk" => hex(0x7aa7f0),
        "spotify" => hex(0x73c08c),
        _ => hex(0x9ad1c3),
    }
}

fn prov_bg(pal: &Palette, id: &str) -> Color32 {
    if pal.mono {
        return hex(match id {
            "yandex" => 0x222222,
            "vk" => 0x1c1c1c,
            "spotify" => 0x181818,
            _ => 0x1e1e1e,
        });
    }
    match id {
        "yandex" => hex(0x242014),
        "vk" => hex(0x1b2740),
        "spotify" => hex(0x16231b),
        _ => hex(0x1a2226),
    }
}

impl TishoraApp {
    /// Логотип сервиса: в цветных темах — фирменный, в монохромных — чёрно-белый.
    fn logo_tex(&self, id: &str) -> Option<&TextureHandle> {
        if self.pal.mono {
            self.logos_bw.get(id)
        } else {
            self.logos.get(id)
        }
    }

    /// Плитка с логотипом сервиса: фирменный тёмный фон и белый знак по центру.
    fn logo_tile(&self, p: &egui::Painter, rect: Rect, id: &str, rad: u8, pad: f32) {
        rrect(p, rect, rad, prov_bg(&self.pal, id), Color32::TRANSPARENT);
        let s = rect.width().min(rect.height()) * (1.0 - 2.0 * pad);
        let lr = Rect::from_center_size(rect.center(), vec2(s, s));
        if let Some(tex) = self.logo_tex(id) {
            paint_tex(p, tex, lr);
        } else {
            icon(p, rect.center(), s * 0.7, IC_NOTE, prov_fg(&self.pal, id));
        }
    }

    fn empty_note(&self, ui: &mut Ui, text: &str) {
        let pal = self.pal;
        let w = ui.available_width();
        Frame::new()
            .fill(pal.surface)
            .corner_radius(CornerRadius::same(12))
            .stroke(Stroke::new(1.0_f32, pal.border))
            .shadow(glass_shadow(&pal))
            .inner_margin(Margin::same(18))
            .show(ui, |ui| {
                ui.set_width((w - 36.0).max(100.0));
                ui.add(Label::new(RichText::new(text).font(f_rg(13.0)).color(pal.text2)).wrap());
            });
    }

    fn track_list(&mut self, ui: &mut Ui, tracks: &[Track], key: &str) {
        let pal = self.pal;
        let w = ui.available_width();
        for (i, t) in tracks.iter().enumerate() {
            let id = ui.make_persistent_id((key, i, &t.id));
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 50.0), Sense::click());
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let current = self.current_id.as_deref() == Some(t.id.as_str());
            let liked = self.store.is_liked(&t.id);
            let heart_r = Rect::from_center_size(pos2(rect.right() - 23.0, rect.center().y), vec2(30.0, 30.0));
            let hr = ui.interact(heart_r, id.with("like"), Sense::click());
            let p = ui.painter().clone();
            let fill = if current {
                alpha(pal.accent, 0.045)
            } else if resp.hovered() || hr.hovered() {
                if pal.dark { alpha(pal.text, 0.018) } else { alpha(pal.text, 0.045) }
            } else {
                Color32::TRANSPARENT
            };
            if fill != Color32::TRANSPARENT {
                p.rect_filled(rect, CornerRadius::same(7), fill);
            }
            let cy = rect.center().y;
            // Номер или живой эквалайзер у текущего трека
            let ix = rect.left() + 8.0 + 16.0;
            if current {
                let t = ui.ctx().input(|i| i.time);
                let active = self.play.state == PlayState::Playing;
                draw_eq_bars(&p, pos2(ix, cy), t, active, pal.accent, 17.0, 15.0);
            } else {
                p.text(pos2(ix, cy), Align2::CENTER_CENTER, format!("{}", i + 1), f_sb(12.0), text3(&pal));
            }
            let cover_r = Rect::from_min_size(pos2(rect.left() + 50.0, cy - 20.0), vec2(40.0, 40.0));
            self.draw_cover(&p, cover_r, 6, &t.cover, prov_tint(&pal, &t.provider), &first_letter(&t.title), pal.bg);
            let tx = cover_r.right() + 10.0;
            let dur_r = heart_r.left() - 10.0;
            let show_album = w >= 760.0;
            let album_w = if show_album { (w * 0.2).clamp(110.0, 220.0) } else { 0.0 };
            let title_right = dur_r - 46.0 - if show_album { album_w + 16.0 } else { 0.0 } - 8.0;
            let title_max = (title_right - tx).max(40.0);
            let title_font = f_sb(13.0);
            let title_fit = ellipsize(ui, &t.title, &title_font, title_max);
            let title_col = if current { mix(pal.accent, pal.text, 0.15) } else { pal.text };
            p.text(pos2(tx, cy - 8.5), Align2::LEFT_CENTER, title_fit, title_font, title_col);
            let artist_fit = ellipsize(ui, &t.artist, &f_rg(11.5), title_max);
            p.text(pos2(tx, cy + 9.0), Align2::LEFT_CENTER, artist_fit, f_rg(11.5), pal.text2);
            if show_album {
                let ax = title_right + 8.0;
                let album = if t.album.trim().is_empty() { prov_name(&t.provider).to_string() } else { t.album.clone() };
                let album_fit = ellipsize(ui, &album, &f_rg(11.5), album_w);
                p.text(pos2(ax, cy), Align2::LEFT_CENTER, album_fit, f_rg(11.5), text3(&pal));
            }
            let dur_s = if t.duration > 0.0 { fmt_time(t.duration) } else { "—:—".to_string() };
            p.text(pos2(dur_r, cy), Align2::RIGHT_CENTER, dur_s, f_rg(11.5), text3(&pal));
            let hov = hr.hovered();
            if hov {
                p.rect_filled(heart_r, CornerRadius::same(7), pal.surface2);
            }
            let hcol = if liked { heart_col(&pal) } else if hov { pal.text } else { text3(&pal) };
            icon(&p, heart_r.center(), 15.5, if liked { IC_HEART } else { IC_HEART_O }, hcol);
            if hov {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if hr.clicked() {
                self.toggle_like(&t.id);
            } else if resp.clicked() {
                let list: Vec<Track> = tracks.to_vec();
                self.play_context(&list, i);
            } else if resp.hovered() && !hr.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            ui.add_space(2.0);
        }
    }

    fn tile_row(&mut self, ui: &mut Ui, tracks: &[Track], key: &str) -> Option<usize> {
        let pal = self.pal;
        let mut clicked = None;
        ScrollArea::horizontal()
            .id_salt(key)
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = vec2(18.0, 0.0);
                    for (i, t) in tracks.iter().enumerate() {
                        let (rect, resp) = ui.allocate_exact_size(vec2(156.0, 204.0), Sense::click());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let art = Rect::from_min_size(rect.min, vec2(156.0, 156.0));
                        let p = ui.painter().clone();
                        self.draw_cover(&p, art, 10, &t.cover, prov_tint(&pal, &t.provider), &first_letter(&t.title), pal.bg);
                        let br = Rect::from_center_size(pos2(art.right() - 8.0 - 17.0, art.bottom() - 8.0 - 17.0), vec2(34.0, 34.0));
                        if resp.hovered() {
                            if !t.cover.is_empty() {
                                p.rect_filled(art, CornerRadius::same(10), alpha(Color32::BLACK, 0.16));
                            }
                            p.circle_filled(br.center(), 17.0, pal.text);
                            icon(&p, br.center(), 14.0, IC_PLAY, opaque(pal.bg));
                        }
                        let tf = f_sb(13.0);
                        p.text(
                            pos2(rect.left(), art.bottom() + 18.0),
                            Align2::LEFT_CENTER,
                            ellipsize(ui, &t.title, &tf, 152.0),
                            tf,
                            pal.text,
                        );
                        let sf = f_rg(12.0);
                        p.text(
                            pos2(rect.left(), art.bottom() + 37.0),
                            Align2::LEFT_CENTER,
                            ellipsize(ui, &t.artist, &sf, 152.0),
                            sf,
                            pal.text2,
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            clicked = Some(i);
                        }
                    }
                });
            });
        clicked
    }

    fn playlist_grid(&mut self, ui: &mut Ui, playlists: &[Playlist], key: &str) {
        let pal = self.pal;
        let avail = ui.available_width();
        let cols = grid_cols(avail, 158.0, 18.0);
        let gap = 18.0;
        let card_w = ((avail - gap * (cols as f32 - 1.0)) / cols as f32).max(120.0);
        let card_h = card_w + 48.0;
        for (row_i, chunk) in playlists.chunks(cols).enumerate() {
            let (row_rect, _) = ui.allocate_exact_size(vec2(avail, card_h), Sense::hover());
            for (ci, pl) in chunk.iter().enumerate() {
                let rect = Rect::from_min_size(
                    pos2(row_rect.left() + ci as f32 * (card_w + gap), row_rect.top()),
                    vec2(card_w, card_h),
                );
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let cid = ui.make_persistent_id((key, row_i, ci, &pl.id));
                let resp = ui.interact(rect, cid, Sense::click());
                let art = Rect::from_min_size(rect.min, vec2(card_w, card_w));
                let p = ui.painter().clone();
                let cov = pl.cover.clone().unwrap_or_default();
                let label = format!("@pl:{}", pl.provider);
                self.draw_cover(&p, art, 10, &cov, prov_tint(&pal, &pl.provider), &label, pal.bg);
                let play_r = Rect::from_min_size(pos2(art.right() - 8.0 - 34.0, art.bottom() - 8.0 - 34.0), vec2(34.0, 34.0));
                let play_resp = ui.interact(play_r, cid.with("play"), Sense::click());
                if resp.hovered() || play_resp.hovered() {
                    if !cov.is_empty() {
                        p.rect_filled(art, CornerRadius::same(10), alpha(Color32::BLACK, 0.18));
                    }
                    p.circle_filled(play_r.center(), 17.0, pal.text);
                    icon(&p, play_r.center(), 14.0, IC_PLAY, opaque(pal.bg));
                }
                let tag = if pl.provider.is_empty() { "Плейлист" } else { prov_short_name(&pl.provider) };
                let tag_font = f_sb(10.5);
                let tw = text_w(ui, tag, tag_font.clone());
                let tag_r = Rect::from_min_size(pos2(art.left() + 8.0, art.top() + 8.0), vec2(tw + 14.0, 19.0));
                p.rect_filled(tag_r, CornerRadius::same(5), alpha(Color32::BLACK, 0.5));
                p.text(tag_r.center(), Align2::CENTER_CENTER, tag, tag_font, Color32::from_white_alpha(235));
                let tf = f_sb(13.0);
                let title = ellipsize(ui, &pl.title, &tf, (card_w - 2.0).max(40.0));
                p.text(pos2(rect.left(), art.bottom() + 17.0), Align2::LEFT_CENTER, title, tf, pal.text);
                let n = pl.track_ids.len().max(pl.count.unwrap_or(0) as usize);
                let sub = if n > 0 {
                    tracks_word(n)
                } else if !pl.description.trim().is_empty() {
                    ellipsize(ui, pl.description.trim(), &f_rg(12.0), (card_w - 2.0).max(40.0))
                } else {
                    "Пустой плейлист".to_string()
                };
                p.text(pos2(rect.left(), art.bottom() + 36.0), Align2::LEFT_CENTER, sub, f_rg(12.0), pal.text2);
                if resp.hovered() || play_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if play_resp.clicked() || (play_resp.hovered() && resp.clicked()) {
                    let tracks = self.store.playlist_tracks(pl);
                    if tracks.is_empty() {
                        self.toast("В плейлисте пока нет загруженных треков. Синхронизируйте сервис ещё раз.");
                    } else {
                        self.play_context(&tracks, 0);
                    }
                } else if resp.clicked() {
                    self.open_playlist_nav(pl.clone());
                }
            }
            ui.add_space(18.0);
        }
    }

    fn svc_tiles(&mut self, ui: &mut Ui) -> bool {
        let pal = self.pal;
        let w = ui.available_width();
        let gap = 10.0;
        let cols = if w >= 700.0 { 3 } else { 1 };
        let tile_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
        let h = 66.0;
        let mut clicked = false;
        let connected: Vec<&'static str> = self.store.connected_ids();
        for chunk in PROV_IDS.chunks(cols) {
            let (row, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            for (ci, id) in chunk.iter().enumerate() {
                let r = Rect::from_min_size(pos2(row.left() + ci as f32 * (tile_w + gap), row.top()), vec2(tile_w, h));
                let resp = ui.interact(r, Id::new(("svc-tile", *id)), Sense::click());
                let on = connected.contains(id);
                let p = ui.painter().clone();
                let fill = if resp.hovered() { mix(pal.surface, pal.text, 0.035) } else { pal.surface };
                let stroke = if resp.hovered() { pal.border_strong } else if on { alpha(pal.accent, 0.30) } else { pal.border };
                rrect(&p, r, 12, fill, stroke);
                let lr = Rect::from_min_size(pos2(r.left() + 13.0, r.center().y - 19.0), vec2(38.0, 38.0));
                self.logo_tile(&p, lr, id, 9, 0.20);
                let state_label = if on { "Подключён" } else { "Подключить" };
                let sfont = f_sb(11.0);
                let sw = text_w(ui, state_label, sfont.clone()) + 14.0 + 16.0;
                let sr = Rect::from_center_size(pos2(r.right() - 12.0 - sw * 0.5, r.center().y), vec2(sw, 24.0));
                let (sfill, scol) = if on { (alpha(green_on(&pal), 0.13), green_on(&pal)) } else { (pal.surface2, pal.text2) };
                p.rect_filled(sr, CornerRadius::same(6), sfill);
                icon(&p, pos2(sr.left() + 8.0, sr.center().y), 11.0, if on { IC_CHECK } else { IC_PLUG }, scol);
                p.text(pos2(sr.left() + 17.0, sr.center().y), Align2::LEFT_CENTER, state_label, sfont, scol);
                let tx = lr.right() + 11.0;
                let max_tx = (sr.left() - 8.0 - tx).max(30.0);
                let nf = f_sb(13.0);
                p.text(pos2(tx, r.center().y - 9.0), Align2::LEFT_CENTER, ellipsize(ui, prov_name(id), &nf, max_tx), nf, pal.text);
                let tf = f_rg(11.5);
                p.text(pos2(tx, r.center().y + 9.0), Align2::LEFT_CENTER, ellipsize(ui, prov_tag(id), &tf, max_tx), tf, text3(&pal));
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    clicked = true;
                }
            }
            ui.add_space(gap);
        }
        clicked
    }

    // -------------------------------------------------------------- экран подключения

    fn view_gate(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let w = ui.available_width();
        let top = ((ui.available_height() - 560.0) * 0.36).clamp(10.0, 96.0);
        ui.add_space(top);
        let conn = self.store.connected_ids().len();
        let mut go_services = false;

        // Бренд
        let (r, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
        let brand_font = f_bold(19.0);
        let tw = text_w(ui, "Tishora", brand_font.clone());
        let total = 28.0 + 9.0 + tw;
        let x0 = r.center().x - total / 2.0;
        {
            let p = ui.painter();
            draw_logo(p, &self.logo_mark, Rect::from_min_size(pos2(x0, r.center().y - 14.0), vec2(28.0, 28.0)), pal.text);
            p.text(pos2(x0 + 37.0, r.center().y), Align2::LEFT_CENTER, "Tishora", brand_font, pal.text);
        }
        ui.add_space(36.0);

        // Надзаголовок
        let (r, _) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
        ui.painter().text(r.center(), Align2::CENTER_CENTER, "Первый шаг", f_sb(12.5), pal.text2);
        ui.add_space(8.0);

        // Заголовок в две строки
        let (r, _) = ui.allocate_exact_size(vec2(w, 102.0), Sense::hover());
        {
            let p = ui.painter();
            p.text(pos2(r.center().x, r.top() + 23.0), Align2::CENTER_CENTER, "Подключите сервис,", f_bold(42.0), pal.text);
            p.text(pos2(r.center().x, r.top() + 75.0), Align2::CENTER_CENTER, "чтобы слушать музыку", f_bold(42.0), pal.text);
        }
        ui.add_space(4.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            "Подключите любой сервис — после этого плеер откроется.",
            f_rg(14.0),
            pal.text2,
        );
        ui.add_space(32.0);

        // Карточки сервисов
        let gw = w.min(720.0);
        let gap = 14.0;
        let card_w = (gw - gap) / 2.0;
        let x_start = (w - gw) / 2.0;
        for chunk in PROV_IDS.chunks(2) {
            let (row_r, _) = ui.allocate_exact_size(vec2(w, 76.0), Sense::hover());
            for (ci, id) in chunk.iter().enumerate() {
                let cr = Rect::from_min_size(
                    pos2(row_r.left() + x_start + ci as f32 * (card_w + gap), row_r.top()),
                    vec2(card_w, 76.0),
                );
                let resp = ui.interact(cr, Id::new(("gate-card", *id)), Sense::click());
                let on = self.has_service(id);
                let p = ui.painter().clone();
                let fill = if resp.hovered() { mix(pal.surface, pal.text, 0.04) } else { pal.surface };
                let stroke = if resp.hovered() { pal.border_strong } else { pal.border };
                p.rect(cr, CornerRadius::same(14), fill, Stroke::new(1.0_f32, stroke), StrokeKind::Inside);
                let lr = Rect::from_min_size(pos2(cr.left() + 16.0, cr.center().y - 21.0), vec2(42.0, 42.0));
                self.logo_tile(&p, lr, id, 10, 0.20);
                p.text(pos2(lr.right() + 14.0, cr.center().y - 10.0), Align2::LEFT_CENTER, prov_name(id), f_sb(13.5), pal.text);
                p.text(
                    pos2(lr.right() + 14.0, cr.center().y + 9.0),
                    Align2::LEFT_CENTER,
                    if on { "Подключён" } else { prov_tag(id) },
                    f_rg(11.5),
                    text3(&pal),
                );
                if on {
                    icon(&p, pos2(cr.right() - 22.0, cr.center().y), 14.0, IC_CHECK, green_on(&pal));
                } else {
                    icon(&p, pos2(cr.right() - 22.0, cr.center().y), 12.0, IC_CHEV_R, text3(&pal));
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    go_services = true;
                }
            }
            ui.add_space(gap);
        }
        ui.add_space(8.0);

        // Разделитель и сноска
        let (r, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
        {
            let p = ui.painter();
            p.line_segment(
                [pos2(r.center().x - gw / 2.0, r.center().y), pos2(r.center().x + gw / 2.0, r.center().y)],
                Stroke::new(1.0_f32, pal.border),
            );
        }
        ui.add_space(18.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
        let pill_font = f_sb(11.5);
        let pill_text = format!("{} из 3", conn);
        let pw = text_w(ui, &pill_text, pill_font.clone()) + 18.0;
        let foot_font = f_rg(11.5);
        let foot = "Tishora не хранит пароли и играет только вашу музыку: из сервисов и локальных файлов.";
        let fw = text_w(ui, foot, foot_font.clone());
        let x0 = r.center().x - (pw + 14.0 + fw) / 2.0;
        let pr = Rect::from_center_size(pos2(x0 + pw / 2.0, r.center().y), vec2(pw, 22.0));
        {
            let p = ui.painter();
            p.rect_filled(pr, CornerRadius::same(6), pal.surface2);
            p.text(pr.center(), Align2::CENTER_CENTER, &pill_text, pill_font, pal.text2);
            p.text(pos2(pr.right() + 14.0, r.center().y), Align2::LEFT_CENTER, foot, foot_font, text3(&pal));
        }

        if go_services {
            self.open_settings(SettingsTab::Integrations);
        }
    }

    // -------------------------------------------------------------- главная

    fn view_wave(&mut self, ui: &mut Ui) {
        let tracks_len = self.store.all_tracks().len();
        self.ensure_wave(tracks_len);
        page_head(ui, &self.pal, "Персональная подборка", "Моя волна", "Rotor Яндекса, ВК Микс, волна Spotify и офлайн-подбор по лайкам и истории");
        if self.wave_loading.len() > 0 {
            self.muted_line(ui, "Загружаем рекомендации подключённых сервисов…");
            ui.add_space(8.0);
        }
        for (provider, error) in self.wave_errors.clone() {
            self.muted_line(ui, &format!("{}: {}", prov_name(provider), error));
            ui.add_space(4.0);
        }
        self.home_wave(ui);
    }

    /// Пересобирает офлайн-fallback при изменении настроек, вкусов или каталога.
    fn ensure_wave(&mut self, tracks_len: usize) {
        let provider = self.active_wave_provider();
        let genre_id = if provider == "vk" {
            self.store.state.wave_vk_genre.clone()
        } else {
            self.store.state.wave_yandex_genre.clone()
        };
        let mood_id = if self.store.state.wave_mood.is_empty() {
            "auto".to_string()
        } else {
            self.store.state.wave_mood.clone()
        };
        let key_prefix = format!(
            "{}|{}|{}|{}|{}|{}|{}|",
            provider,
            mood_id,
            self.store.state.wave_diversity,
            self.store.state.wave_language,
            genre_id,
            self.wave_seed,
            tracks_len
        );
        if self.wave.is_some() && self.wave_key.starts_with(&key_prefix) {
            return;
        }
        let mut fingerprint = 0xcbf2_9ce4_8422_2325u64;
        for track in self.store.providers.yandex_lib.tracks.iter()
            .chain(self.store.providers.vk_lib.tracks.iter())
            .chain(self.store.providers.spotify_lib.tracks.iter())
            .chain(self.store.spotify_links.iter())
            .chain(self.store.local.iter())
            .chain(self.store.extras.iter())
        {
            for part in [
                track.id.as_str(),
                track.title.as_str(),
                track.artist.as_str(),
                track.album.as_str(),
                track.provider.as_str(),
                track.genre.as_deref().unwrap_or(""),
                track.src.as_deref().unwrap_or(""),
                track.path.as_deref().unwrap_or(""),
                track.cover.as_str(),
            ] {
                for byte in part.bytes().chain(std::iter::once(0)) {
                    fingerprint ^= byte as u64;
                    fingerprint = fingerprint.wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
            for byte in track.duration.to_bits().to_le_bytes()
                .into_iter()
                .chain([track.playable.map(|v| if v { 2 } else { 1 }).unwrap_or(0)])
            {
                fingerprint ^= byte as u64;
                fingerprint = fingerprint.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        for id in &self.store.state.liked {
            for byte in id.bytes().chain(std::iter::once(0xff)) {
                fingerprint ^= byte as u64;
                fingerprint = fingerprint.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        for entry in &self.store.state.history {
            let id = entry.get("id").and_then(|v| v.as_str()).unwrap_or("");
            for byte in id.bytes().chain(std::iter::once(0xfe)) {
                fingerprint ^= byte as u64;
                fingerprint = fingerprint.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        for playlist in self.store.providers.yandex_lib.playlists.iter()
            .chain(self.store.providers.vk_lib.playlists.iter())
            .chain(self.store.providers.spotify_lib.playlists.iter())
        {
            for byte in playlist.id.bytes()
                .chain(std::iter::once(0xfd))
                .chain(playlist.track_ids.iter().flat_map(|id| id.bytes().chain(std::iter::once(0xfc))))
            {
                fingerprint ^= byte as u64;
                fingerprint = fingerprint.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        for tracks in self.remote_wave.values() {
            for track in tracks {
                for byte in track.id.bytes().chain(std::iter::once(0xfb)) {
                    fingerprint ^= byte as u64;
                    fingerprint = fingerprint.wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
        }
        let key = format!(
            "{}|{}|{}|{}|{}|{}|{}|{}",
            provider,
            mood_id,
            self.store.state.wave_diversity,
            self.store.state.wave_language,
            genre_id,
            self.wave_seed,
            tracks_len,
            fingerprint,
        );
        if self.wave.is_none() || self.wave_key != key {
            let settings = wave::WaveSettings {
                preset: mood_id.clone(),
                diversity: self.store.state.wave_diversity.clone(),
                language: self.store.state.wave_language.clone(),
                genre: genre_id,
                seed: self.wave_seed,
            };
            if let Some(tracks) = self.remote_wave.get(provider).filter(|v| !v.is_empty()) {
                self.wave = Some(wave::WaveResult {
                    tracks: tracks.clone(),
                    genres: Vec::new(),
                    pool_size: tracks.len(),
                    library_size: tracks.len(),
                });
            } else {
                self.wave = Some(wave::build_wave(&self.store, &settings, &[]));
            }
            self.wave_key = key;
        }
    }

    /// Карточка активной волны: Rotor «Моя волна» или отдельный «ВК Микс».
    fn home_wave(&mut self, ui: &mut Ui) {
        let current_source = self.active_wave_provider();
        let source_options = [
            ("yandex", "Яндекс · Моя волна", self.has_service("yandex")),
            ("vk", "ВК · ВК Микс", self.has_service("vk")),
            ("spotify", "Spotify · Волна", self.has_service("spotify")),
        ];
        let pal = self.pal;
        let mut source_pick = None;
        {
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            let p = ui.painter().clone();
            let mut x = row.left() + 2.0;
            let lbl_font = f_rg(12.0);
            let lbl_w = text_w(ui, "Источник", lbl_font.clone());
            p.text(pos2(x, row.center().y), Align2::LEFT_CENTER, "Источник", lbl_font, text3(&pal));
            x += lbl_w + 16.0;
            let font = f_sb(12.5);
            for (provider, label, connected) in source_options {
                let lw = text_w(ui, label, font.clone());
                let r = Rect::from_min_size(pos2(x, row.top() + 4.0), vec2(lw + 16.0, 28.0));
                let resp = ui.interact(
                    r,
                    Id::new(("wave-source", provider)),
                    if connected { Sense::click() } else { Sense::hover() },
                );
                let hov = if connected {
                    ui.ctx()
                        .animate_bool_with_time(Id::new(("wave-source-hv", provider)), resp.hovered(), 0.14)
                } else {
                    0.0
                };
                let sel = current_source == provider;
                let col = if !connected {
                    alpha(pal.text, 0.11)
                } else if sel {
                    pal.text
                } else {
                    mix(pal.text2, pal.text, hov)
                };
                p.text(r.center(), Align2::CENTER_CENTER, label, font.clone(), col);
                if sel && connected {
                    let ur = Rect::from_center_size(pos2(r.center().x, r.bottom() - 1.0), vec2(lw, 2.0));
                    p.rect_filled(ur, CornerRadius::same(1), pal.accent);
                }
                if resp.hovered() && connected {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() && connected {
                    source_pick = Some(provider);
                }
                x += lw + 16.0 + 8.0;
            }
        }
        if let Some(provider) = source_pick {
            self.store.state.wave_provider = provider.to_string();
            self.store.save();
            self.restart_wave_provider();
        }
        let w = ui.available_width();
        let time = ui.ctx().input(|i| i.time);
        let (tracks, genres, library_size) = {
            let Some(wr) = self.wave.as_ref() else { return };
            (
                wr.tracks.clone(),
                wr.genres.clone(),
                wr.library_size,
            )
        };
        let current_preset = wave::preset(&self.store.state.wave_mood);
        let cur_id = self.current_id.clone();
        let playing = self.play.state == PlayState::Playing;
        let pad = 22.0;
        let inner_w = (w - pad * 2.0).max(200.0);
        let narrow = inner_w < 660.0;
        let current_mix = vk_mix_id_or_default(&self.store.state.wave_vk_mix_id);
        let vk_loading = self.wave_loading.contains("vk") && current_source == "vk";
        let vk_error = self.wave_errors.get("vk").cloned().filter(|_| current_source == "vk");
        let spotify_loading = self.wave_loading.contains("spotify") && current_source == "spotify";
        let spotify_error = self.wave_errors.get("spotify").cloned().filter(|_| current_source == "spotify");

        // Превью подборки: до 6 треков в одну-две колонки.
        let cols = if inner_w >= 680.0 { 2 } else { 1 };
        let prev_gap = 18.0;
        let cell_w = ((inner_w - prev_gap * (cols - 1) as f32) / cols as f32).max(120.0);
        let shown = tracks.len().min(cols * 3);
        let prow_count = if shown == 0 { 0 } else { shown.div_ceil(cols) };
        let prow_h = 42.0;
        let prow_gap = 4.0;
        let preview_h = if shown == 0 {
            44.0
        } else {
            prow_count as f32 * prow_h + (prow_count.saturating_sub(1)) as f32 * prow_gap
        };

        // Настройки волны и VK-микса открываются кнопками «Изменить Волну» / «Настрой Микс»
        // в отдельном окне поверх приложения; в карточке остаётся только подпись Spotify.
        let settings_open = self.wave_settings_open;
        let header_h = if narrow { 56.0 + 10.0 + 40.0 } else { 56.0 };
        let hero_gap_top = 2.0;
        let hero_wave_h = if narrow { 92.0 } else { 118.0 };
        let hero_gap_bottom = 12.0;
        let spotify_note_h = if current_source == "spotify" { 26.0 } else { 0.0 };
        let card_h = pad
            + header_h
            + hero_gap_top
            + hero_wave_h
            + hero_gap_bottom
            + spotify_note_h
            + 18.0
            + 10.0
            + preview_h
            + pad;

        let (rect, _) = ui.allocate_exact_size(vec2(w, card_h), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let p = ui.painter().clone();
        let x0 = rect.left() + pad;
        let y0 = rect.top() + pad;
        let energy = if current_source == "vk" { 0.55 } else { current_preset.energy };
        let (glow_a, glow_b, glow_c) = wave_glow_colors(&pal);
        // Фон карточки: спокойная поверхность, поверх неё — мягкое цветное
        // свечение, как у «Моей волны» в Яндекс Музыке. Пятна медленно дрейфуют
        // под контентом, а тонкая рамка рисуется последней.
        glass_surface(&p, &pal, rect, 14, 0.0);
        {
            let tt = time as f32;
            let drift = 0.04;
            let pulse = 0.86 + 0.14 * energy.clamp(0.0, 1.0);
            let blobs = [
                (
                    0.13 + drift * (tt * 0.21).sin(),
                    0.15 + drift * 0.8 * (tt * 0.27 + 1.1).cos(),
                    0.60,
                    alpha(glow_a, 0.62 * pulse),
                ),
                (
                    0.87 + drift * (tt * 0.18 + 2.0).sin(),
                    0.14 + drift * 0.8 * (tt * 0.24 + 0.4).cos(),
                    0.56,
                    alpha(glow_b, 0.54 * pulse),
                ),
                (
                    0.50 + drift * 1.2 * (tt * 0.16 + 4.0).sin(),
                    0.25 + drift * 0.5 * (tt * 0.23 + 2.2).cos(),
                    0.46,
                    alpha(glow_c, 0.40 * pulse),
                ),
                (
                    0.50 + drift * 1.4 * (tt * 0.15 + 1.4).sin(),
                    0.95,
                    0.58,
                    alpha(glow_c, 0.22 * pulse),
                ),
            ];
            paint_card_glow(&p, rect, &blobs);
        }
        p.rect(
            rect,
            CornerRadius::same(14),
            Color32::TRANSPARENT,
            Stroke::new(1.0_f32, pal.border),
            StrokeKind::Inside,
        );

        // ---------- Шапка
        // Значок волны — только полоски эквалайзера, без цветной плитки-квадрата:
        // в минималистичной теме иконки рисуются без фоновых плашек.
        let badge_center = pos2(x0 + 21.0, y0 + 25.0);
        draw_eq_bars(&p, badge_center, time, true, pal.text, 22.0, 18.0);

        let refresh_label = "Другая волна";
        let play_label = "Слушать волну";
        let settings_label = match current_source {
            "vk" => Some("Настрой Микс"),
            "yandex" => Some("Изменить Волну"),
            _ => None,
        };
        let bfont = f_sb(13.0);
        let btn_pad = 16.0;
        let edit_w = settings_label
            .map(|l| btn_pad + 15.0 + 7.0 + text_w(ui, l, bfont.clone()) + btn_pad)
            .unwrap_or(0.0);
        let bw_ref = btn_pad + 15.0 + 7.0 + text_w(ui, refresh_label, bfont.clone()) + btn_pad;
        let bw_play = btn_pad + 15.0 + 7.0 + text_w(ui, play_label, bfont.clone()) + btn_pad;
        let btn_gap = 8.0;
        let edit_slot = if settings_label.is_some() { edit_w + btn_gap } else { 0.0 };
        let btns_w = edit_slot + bw_ref + btn_gap + bw_play;
        let (bx0, by0) = if narrow {
            (x0, y0 + 56.0 + 10.0)
        } else {
            (rect.right() - pad - btns_w, y0 + 6.0)
        };
        let hint_max = if narrow {
            (inner_w - 44.0).max(120.0)
        } else {
            (inner_w - 44.0 - btns_w - 20.0).max(140.0)
        };
        let tx = x0 + 44.0;
        let wave_title = match current_source {
            "vk" => "ВК Микс",
            "spotify" => "Волна Spotify",
            _ => "Моя волна",
        };
        p.text(pos2(tx, y0 + 18.0), Align2::LEFT_CENTER, wave_title, f_bold(24.0), pal.text);
        let hint = match current_source {
            "vk" if current_mix == api::VK_MIX_MY_MUSIC => {
                "Любимые треки из вашей коллекции ВКонтакте".to_string()
            }
            "vk" => "Персональные рекомендации ВКонтакте — бесконечный поток".to_string(),
            "spotify" => "Любимые исполнители и жанры из ваших топ-треков, недавних прослушиваний и новинок Spotify".to_string(),
            _ => format!("{}: {}", current_preset.label, current_preset.hint),
        };
        let hint_fit = ellipsize(ui, &hint, &f_rg(12.5), hint_max);
        p.text(
            pos2(tx, y0 + 41.0),
            Align2::LEFT_CENTER,
            hint_fit,
            f_rg(12.5),
            mix(pal.text2, pal.text, 0.25),
        );

        let mut refresh = false;
        let mut play_idx: Option<usize> = None;
        let mut edit_x = bx0;
        if let Some(label) = settings_label {
            if paint_btn(
                ui,
                &pal,
                Id::new(("wave-settings-toggle", current_source)),
                Rect::from_min_size(pos2(edit_x, by0), vec2(edit_w, 40.0)),
                label,
                Some(IC_SETTINGS),
                if settings_open { BK::Soft } else { BK::Glass },
                true,
                13.0,
                20,
            )
            .clicked()
            {
                self.wave_settings_open = !self.wave_settings_open;
            }
            edit_x += edit_w + btn_gap;
        }
        if paint_btn(
            ui,
            &pal,
            Id::new("wave-refresh"),
            Rect::from_min_size(pos2(edit_x, by0), vec2(bw_ref, 40.0)),
            refresh_label,
            Some(IC_SHUFFLE),
            BK::Glass,
            true,
            13.0,
            20,
        )
        .clicked()
        {
            refresh = true;
        }
        if paint_btn(
            ui,
            &pal,
            Id::new("wave-play"),
            Rect::from_min_size(pos2(edit_x + bw_ref + btn_gap, by0), vec2(bw_play, 40.0)),
            play_label,
            Some(IC_PLAY),
            BK::Primary,
            !tracks.is_empty(),
            13.0,
            20,
        )
        .clicked()
            && !tracks.is_empty()
        {
            play_idx = Some(0);
        }

        // ---------- Анимированная волна
        let mut cy = y0 + header_h + hero_gap_top;
        let hero = Rect::from_min_size(pos2(x0, cy), vec2(inner_w, hero_wave_h));
        draw_wave_ribbons(&p, hero, &pal, time, energy, (glow_a, glow_b, glow_c));
        cy += hero_wave_h + hero_gap_bottom;
        p.line_segment(
            [pos2(x0, cy - 6.0), pos2(x0 + inner_w, cy - 6.0)],
            Stroke::new(1.0_f32, alpha(pal.text, 0.045)),
        );

        if current_source == "spotify" {
            // Spotify: у волны нет собственных настроек — только подборка по вкусам.
            let note_font = f_rg(12.5);
            let note = ellipsize(
                ui,
                "Волна Spotify: топ-треки, недавние прослушивания, любимые исполнители и жанры. Играют 30-секундные превью.",
                &note_font,
                (inner_w - 4.0).max(80.0),
            );
            p.text(pos2(x0 + 2.0, cy + 8.0), Align2::LEFT_CENTER, note, note_font, pal.text2);
            cy += spotify_note_h;
        }
        let mut meta = format!(
            "{} из {} · {}",
            tracks_word(tracks.len()),
            library_size,
            match current_source {
                "vk" => format!("ВК Микс · {}", vk_mix_label(current_mix)),
                "spotify" => "Волна Spotify".to_string(),
                _ => current_preset.label.to_string(),
            }
        );
        if !genres.is_empty() {
            let g: Vec<&str> = genres.iter().take(3).map(|(n, _)| n.as_str()).collect();
            meta.push_str(&format!(" · жанр: {}", g.join(", ")));
        }
        match current_source {
            "vk" => meta.push_str(&format!(
                " · приоритет: {}",
                wave::genre(&self.store.state.wave_vk_genre).label
            )),
            "yandex" => meta.push_str(&format!(
                " · {} · {} · {}",
                wave::diversity(&self.store.state.wave_diversity).label,
                wave::language(&self.store.state.wave_language).label,
                wave::genre(&self.store.state.wave_yandex_genre).label
            )),
            _ => {}
        }
        p.circle_filled(pos2(x0 + 4.0, cy + 9.0), 2.5, pal.accent);
        let meta_fit = ellipsize(ui, &meta, &f_rg(12.0), (inner_w - 14.0).max(80.0));
        p.text(pos2(x0 + 13.0, cy + 9.0), Align2::LEFT_CENTER, meta_fit, f_rg(12.0), pal.text2);

        // ---------- Превью подборки
        cy += 18.0 + 10.0;
        if tracks.is_empty() {
            let empty_msg = match current_source {
                "vk" if vk_loading => "VK Микс запускается…".to_string(),
                "vk" => {
                    if let Some(err) = &vk_error {
                        format!("VK Микс не запустился: {}", err)
                    } else {
                        "VK Микс пока не вернул треки. Попробуйте «Другую волну» или смените настройки.".to_string()
                    }
                }
                "spotify" if spotify_loading => "Собираем волну Spotify…".to_string(),
                "spotify" => {
                    if let Some(err) = &spotify_error {
                        format!("Волна Spotify не собралась: {}", err)
                    } else {
                        "Spotify пока не вернул треки. Послушайте и сохраните несколько треков в Spotify и нажмите «Другая волна».".to_string()
                    }
                }
                _ => "Пока нет лайков или прослушиваний для персонального подбора. Подключите Яндекс Музыку или послушайте несколько треков.".to_string(),
            };
            let empty_fit = ellipsize(ui, &empty_msg, &f_rg(13.0), (inner_w - 4.0).max(80.0));
            p.text(pos2(x0 + 2.0, cy + 20.0), Align2::LEFT_CENTER, empty_fit, f_rg(13.0), pal.text2);
        } else {
            for (i, t) in tracks.iter().take(shown).enumerate() {
                let col_i = i % cols;
                let row_i = i / cols;
                let cx = x0 + col_i as f32 * (cell_w + prev_gap);
                let cyy = cy + row_i as f32 * (prow_h + prow_gap);
                let r = Rect::from_min_size(pos2(cx, cyy), vec2(cell_w, prow_h));
                let resp = ui.interact(r, Id::new(("wave-track", i, &t.id)), Sense::click());
                let hov = ui.ctx().animate_bool_with_time(Id::new(("wave-track-hv", i, &t.id)), resp.hovered(), 0.14);
                let is_cur = cur_id.as_deref() == Some(t.id.as_str());
                let base_fill = mix(pal.surface2, pal.bg, 0.15);
                let fill = if is_cur {
                    mix(base_fill, pal.accent, 0.14)
                } else {
                    mix(base_fill, pal.accent, 0.10 * hov)
                };
                p.rect_filled(r, CornerRadius::same(9), fill);
                if hov > 0.01 || is_cur {
                    let sa = 0.30 * hov + if is_cur { 0.20 } else { 0.0 };
                    p.rect(
                        r,
                        CornerRadius::same(9),
                        Color32::TRANSPARENT,
                        Stroke::new(1.0_f32, alpha(pal.accent, sa)),
                        StrokeKind::Inside,
                    );
                }
                let cover_r = Rect::from_min_size(pos2(r.left() + 5.0, r.center().y - 16.0), vec2(32.0, 32.0));
                self.draw_cover(&p, cover_r, 6, &t.cover, prov_tint(&pal, &t.provider), &first_letter(&t.title), base_fill);
                if hov > 0.05 {
                    p.rect_filled(cover_r, CornerRadius::same(6), alpha(Color32::BLACK, 0.34 * hov));
                    icon(&p, cover_r.center(), 13.0, IC_PLAY, alpha(Color32::WHITE, hov));
                }
                let tx2 = cover_r.right() + 9.0;
                let dur_w = 44.0;
                let max_w = (r.right() - 8.0 - dur_w - tx2).max(40.0);
                let tfont = f_sb(12.5);
                let title_col = if is_cur { mix(pal.accent, pal.text, 0.12) } else { pal.text };
                p.text(
                    pos2(tx2, r.center().y - 8.0),
                    Align2::LEFT_CENTER,
                    ellipsize(ui, &t.title, &tfont, max_w),
                    tfont,
                    title_col,
                );
                let genre = wave::genre_of(t).unwrap_or_else(|| prov_short_name(&t.provider));
                let sub = if t.artist.trim().is_empty() {
                    genre.to_string()
                } else {
                    format!("{} · {}", t.artist.trim(), genre)
                };
                let sfont = f_rg(11.0);
                p.text(
                    pos2(tx2, r.center().y + 8.5),
                    Align2::LEFT_CENTER,
                    ellipsize(ui, &sub, &sfont, max_w),
                    sfont,
                    pal.text2,
                );
                if is_cur {
                    let tnow = ui.ctx().input(|i| i.time);
                    draw_eq_bars(&p, pos2(r.right() - 17.0, r.center().y), tnow, playing, pal.accent, 14.0, 13.0);
                } else {
                    p.text(
                        pos2(r.right() - 9.0, r.center().y),
                        Align2::RIGHT_CENTER,
                        if t.duration > 0.0 { fmt_time(t.duration) } else { "—:—".to_string() },
                        f_rg(11.0),
                        text3(&pal),
                    );
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.secondary_clicked() && self.rotor_seen.contains(&t.id) {
                    self.rotor_feedback("dislike", Some(t.provider_id.clone()), Some(0.0));
                    self.toast("Rotor учтёт, что этот трек вам не понравился");
                }
                if resp.clicked() {
                    play_idx = Some(i);
                }
            }
        }

        // ---------- Действия
        if refresh {
            self.wave_seed = self
                .wave_seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407)
                ^ (now_ms() as u64);
            self.wave = None;
            if current_source == "vk" {
                // Новый поток с теми же настройками; если волна играет — сразу слышно.
                self.restart_vk_mix(true);
            } else {
                self.restart_wave_provider();
            }
        }
        if let Some(i) = play_idx {
            if let Some(t) = tracks.get(i) {
                let id = t.id.clone();
                self.pulse_play = Some(Instant::now());
                let _ = id;
                self.play_context(&tracks, i);
            }
        }
    }

    /// Окно настроек «Моей волны» / «ВК Микса»: открывается поверх приложения
    /// по кнопке «Изменить Волну» / «Настрой Микс» и закрывается крестиком,
    /// кликом по затемнению или Esc.
    fn wave_settings_window(&mut self, ctx: &egui::Context) {
        if !self.wave_settings_open {
            return;
        }
        let current_source = self.active_wave_provider();
        let on_wave_page = !self.now_playing
            && self.open_playlist.is_none()
            && matches!(self.view, View::Home | View::Wave)
            && (self.store.has_connected() || !self.store.local.is_empty());
        if !on_wave_page || current_source == "spotify" {
            self.wave_settings_open = false;
            return;
        }
        let pal = self.pal;
        let dark = pal.dark;
        let screen = ctx.screen_rect();
        let mut close = false;

        // Затемнение фона: клик мимо окна закрывает настройки.
        let mut backdrop_click = false;
        egui::Area::new(Id::new("wave-settings-backdrop"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let hit = ui.interact(screen, Id::new("wave-settings-backdrop-hit"), Sense::click());
                let dim: f32 = if dark { 0.50 } else { 0.22 };
                ui.painter().rect_filled(
                    screen,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha((dim * 255.0).round() as u8),
                );
                if hit.clicked() {
                    backdrop_click = true;
                }
            });
        if backdrop_click || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.wave_settings_open = false;
            return;
        }

        let win_w = (screen.width() - 48.0).clamp(340.0, 580.0);
        let pad = 22.0;
        // Внутренняя ширина: минус поля и hairline-рамка окна (1 px с каждой стороны).
        let inner_w = win_w - pad * 2.0 - 2.0;
        let max_scroll_h = (screen.height() - 210.0).clamp(220.0, 600.0);
        let gap = 8.0;
        let win_title = if current_source == "vk" {
            "Настройки ВК Микса"
        } else {
            "Настройки волны"
        };
        let win_sub = if current_source == "vk" {
            "Тип микса, интересы и жанровый приоритет"
        } else {
            "Настроение, жанр, характер и язык подборки"
        };
        let current_mix = vk_mix_id_or_default(&self.store.state.wave_vk_mix_id);
        let vk_settings = self.vk_mix_settings.clone();
        let vk_error = self.wave_errors.get("vk").cloned().filter(|_| current_source == "vk");
        let vk_loading = self.wave_loading.contains("vk") && current_source == "vk";
        let vk_saved_options = if current_mix == api::VK_MIX_MY_MUSIC {
            self.store.state.wave_vk_my_music_options.clone()
        } else {
            self.store.state.wave_vk_options.clone()
        };
        let vk_note_text: Option<String> = if vk_settings.is_empty() {
            if vk_loading {
                Some("Загружаем настройки VK Микса…".to_string())
            } else if vk_error.is_none() {
                Some(if current_mix == api::VK_MIX_MY_MUSIC {
                    "У «Моих треков» нет настроек — VK играет вашу коллекцию.".to_string()
                } else {
                    "VK не предложил настроек для этого микса.".to_string()
                })
            } else {
                None
            }
        } else {
            None
        };
        let mood_sel = wave::preset(&self.store.state.wave_mood).id.to_string();
        let div_sel = wave::diversity(&self.store.state.wave_diversity).id.to_string();
        let lang_sel = wave::language(&self.store.state.wave_language).id.to_string();
        let ygenre_sel = wave::genre(&self.store.state.wave_yandex_genre).id.to_string();
        let vkgenre_sel = wave::genre(&self.store.state.wave_vk_genre).id.to_string();

        let mut mood_pick: Option<String> = None;
        let mut genre_pick: Option<String> = None;
        let mut diversity_pick: Option<String> = None;
        let mut language_pick: Option<String> = None;
        let mut vk_option_toggle: Option<(String, String)> = None;
        let mut vk_mix_pick: Option<String> = None;
        let mut vk_reset = false;

        egui::Window::new("wave-settings")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .min_width(win_w)
            .max_width(win_w)
            // Стартовый размер с запасом по высоте: окно само сожмётся под контент,
            // а ScrollArea внутри получит достаточно места для измерения.
            .default_size(vec2(win_w, (screen.height() - 80.0).max(240.0)))
            .frame(
                Frame::new()
                    .fill(mix(pal.surface2, pal.bg, 0.12))
                    .corner_radius(CornerRadius::same(18))
                    .inner_margin(Margin::same(22))
                    .stroke(Stroke::new(1.0_f32, pal.border_strong)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                // Прокручиваемая часть не должна залезать под шапку окна.
                ui.visuals_mut().clip_rect_margin = 0.0;
                ui.set_width(inner_w);
                let p = ui.painter().clone();

                // ---------- Шапка окна
                let (head, _) = ui.allocate_exact_size(vec2(inner_w, 50.0), Sense::hover());
                let hx = head.left();
                let hy = head.top();
                p.text(pos2(hx, hy + 12.0), Align2::LEFT_CENTER, win_title, f_bold(19.0), pal.text);
                p.text(pos2(hx, hy + 33.0), Align2::LEFT_CENTER, win_sub, f_rg(12.5), pal.text2);
                let close_r = Rect::from_min_size(pos2(head.right() - 32.0, hy + 2.0), vec2(32.0, 32.0));
                let close_resp = ui.interact(close_r, Id::new("wave-settings-close"), Sense::click());
                let chov = ctx.animate_bool_with_time(Id::new("wave-settings-close-hv"), close_resp.hovered(), 0.12);
                if chov > 0.01 {
                    p.rect_filled(close_r, CornerRadius::same(16), alpha(pal.text, 0.04 * chov));
                }
                icon(&p, close_r.center(), 15.0, IC_CLOSE, mix(pal.text2, pal.text, chov));
                if close_resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if close_resp.clicked() {
                    close = true;
                }
                let div_y = hy + 50.0;
                p.line_segment(
                    [pos2(hx, div_y), pos2(head.right(), div_y)],
                    Stroke::new(1.0_f32, alpha(pal.text, 0.05)),
                );

                if current_source == "yandex" {
                    let mood_font = f_sb(12.5);
                    let chip_font = f_sb(12.0);
                    let mood_labels: Vec<&'static str> = wave::PRESETS.iter().map(|m| m.label).collect();
                    let mood_ws: Vec<f32> = mood_labels
                        .iter()
                        .map(|l| text_w(ui, l, mood_font.clone()) + 28.0)
                        .collect();
                    let mood_rows = flow_rows(&mood_ws, inner_w, gap);
                    let div_labels: Vec<&str> = wave::DIVERSITY.iter().map(|o| o.label).collect();
                    let div_ws: Vec<f32> = div_labels
                        .iter()
                        .map(|l| text_w(ui, l, chip_font.clone()) + 26.0)
                        .collect();
                    let div_rows = flow_rows(&div_ws, inner_w, gap);
                    let lang_ws: Vec<f32> = wave::LANGUAGES
                        .iter()
                        .map(|o| text_w(ui, o.label, chip_font.clone()) + 26.0)
                        .collect();
                    let lang_rows = flow_rows(&lang_ws, inner_w, gap);
                    let genre_ws: Vec<f32> = wave::GENRES
                        .iter()
                        .map(|g| text_w(ui, g.label, chip_font.clone()) + 26.0)
                        .collect();
                    let genre_rows = flow_rows(&genre_ws, inner_w, gap);
                    let rows_h = |rows: &Vec<Vec<(usize, f32)>>, h: f32| -> f32 {
                        rows.len() as f32 * h + rows.len().saturating_sub(1) as f32 * gap
                    };
                    let mood_h = rows_h(&mood_rows, 32.0);
                    let genre_h = rows_h(&genre_rows, 30.0);
                    let div_h = rows_h(&div_rows, 30.0);
                    let lang_h = rows_h(&lang_rows, 30.0);
                    let content_h = 20.0 + 6.0 + mood_h + 16.0
                        + 20.0 + 6.0 + genre_h + 16.0
                        + 20.0 + 6.0 + div_h + 12.0
                        + 20.0 + 6.0 + lang_h + 6.0;
                    ScrollArea::vertical()
                        .id_salt("wave-settings-scroll-yandex")
                        .max_height(max_scroll_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_width(inner_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            ui.add_space(14.0);
                            let (body, _) = ui.allocate_exact_size(vec2(inner_w, content_h), Sense::hover());
                            let p = ui.painter().clone();
                            let bx = body.left();
                            let by = body.top();
                            let mut wy = by;

                            // Настроение
                            p.text(pos2(bx + 2.0, wy + 8.0), Align2::LEFT_CENTER, "Настроение", f_sb(11.5), pal.text2);
                            wy += 26.0;
                            for (ri, row) in mood_rows.iter().enumerate() {
                                let mut rx = bx;
                                let ry = wy + ri as f32 * (32.0 + gap);
                                for (idx, cw) in row {
                                    let m = &wave::PRESETS[*idx];
                                    let r = Rect::from_min_size(pos2(rx, ry), vec2(*cw, 32.0));
                                    let resp = ui.interact(r, Id::new(("wave-mood", *idx)), Sense::click());
                                    let hov = ui.ctx().animate_bool_with_time(Id::new(("wave-mood-hv", *idx)), resp.hovered(), 0.15);
                                    let sel = m.id == mood_sel;
                                    chip(&p, &pal, r, mood_labels[*idx], mood_font.clone(), sel, hov);
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if resp.clicked() && !sel {
                                        mood_pick = Some(m.id.to_string());
                                    }
                                    rx += cw + gap;
                                }
                            }
                            wy += mood_h + 16.0;

                            // Жанр
                            p.text(pos2(bx + 2.0, wy + 8.0), Align2::LEFT_CENTER, "Жанр", f_sb(11.5), pal.text2);
                            wy += 26.0;
                            for (ri, row) in genre_rows.iter().enumerate() {
                                let mut rx = bx;
                                let ry = wy + ri as f32 * (30.0 + gap);
                                for (idx, width) in row {
                                    let option = &wave::GENRES[*idx];
                                    let r = Rect::from_min_size(pos2(rx, ry), vec2(*width, 30.0));
                                    let selected = option.id == ygenre_sel;
                                    let resp = ui.interact(r, Id::new(("wave-yandex-genre", *idx)), Sense::click());
                                    let hov = ui.ctx().animate_bool_with_time(Id::new(("wave-yandex-genre-hv", *idx)), resp.hovered(), 0.15);
                                    chip(&p, &pal, r, option.label, chip_font.clone(), selected, hov);
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if resp.clicked() && !selected {
                                        genre_pick = Some(option.id.to_string());
                                    }
                                    rx += width + gap;
                                }
                            }
                            wy += genre_h + 16.0;

                            // Характер
                            p.text(pos2(bx + 2.0, wy + 8.0), Align2::LEFT_CENTER, "Характер", f_sb(11.5), pal.text2);
                            wy += 26.0;
                            for (ri, row) in div_rows.iter().enumerate() {
                                let mut rx = bx;
                                let ry = wy + ri as f32 * (30.0 + gap);
                                for (idx, pw) in row {
                                    let option = &wave::DIVERSITY[*idx];
                                    let sel = option.id == div_sel;
                                    let r = Rect::from_min_size(pos2(rx, ry), vec2(*pw, 30.0));
                                    let resp = ui.interact(r, Id::new(("wave-diversity", *idx)), Sense::click());
                                    let hov = ui.ctx().animate_bool_with_time(Id::new(("wave-diversity-hv", *idx)), resp.hovered(), 0.15);
                                    chip_accent(&p, &pal, r, option.label, chip_font.clone(), sel, hov, pal.accent2);
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if resp.clicked() && !sel {
                                        diversity_pick = Some(option.id.to_string());
                                    }
                                    rx += pw + gap;
                                }
                            }
                            wy += div_h + 12.0;

                            // Язык
                            p.text(pos2(bx + 2.0, wy + 8.0), Align2::LEFT_CENTER, "Язык", f_sb(11.5), pal.text2);
                            wy += 26.0;
                            for (ri, row) in lang_rows.iter().enumerate() {
                                let mut rx = bx;
                                let ry = wy + ri as f32 * (30.0 + gap);
                                for (idx, pw) in row {
                                    let option = &wave::LANGUAGES[*idx];
                                    let sel = option.id == lang_sel;
                                    let r = Rect::from_min_size(pos2(rx, ry), vec2(*pw, 30.0));
                                    let resp = ui.interact(r, Id::new(("wave-language", *idx)), Sense::click());
                                    let hov = ui.ctx().animate_bool_with_time(Id::new(("wave-language-hv", *idx)), resp.hovered(), 0.15);
                                    chip_accent(&p, &pal, r, option.label, chip_font.clone(), sel, hov, pal.accent2);
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if resp.clicked() && !sel {
                                        language_pick = Some(option.id.to_string());
                                    }
                                    rx += pw + gap;
                                }
                            }
                            let _ = wy;
                        });
                } else if current_source == "vk" {
                    let chip_font = f_sb(12.0);
                    let mix_font = f_sb(12.5);
                    let mix_labels = ["Для вас", "Мои треки"];
                    let mix_ids = [api::VK_MIX_FOR_YOU, api::VK_MIX_MY_MUSIC];
                    let mix_ws: Vec<f32> = mix_labels
                        .iter()
                        .map(|l| text_w(ui, l, mix_font.clone()) + 30.0)
                        .collect();
                    let genre_ws: Vec<f32> = wave::GENRES
                        .iter()
                        .map(|g| text_w(ui, g.label, chip_font.clone()) + 26.0)
                        .collect();
                    let genre_rows = flow_rows(&genre_ws, inner_w, gap);
                    let vk_option_rows: Vec<Vec<Vec<(usize, f32)>>> = vk_settings
                        .iter()
                        .map(|category| {
                            let widths: Vec<f32> = category
                                .options
                                .iter()
                                .map(|option| text_w(ui, &option.title, chip_font.clone()) + 26.0)
                                .collect();
                            flow_rows(&widths, inner_w, gap)
                        })
                        .collect();
                    let vk_genre_h = genre_rows.len() as f32 * 30.0
                        + genre_rows.len().saturating_sub(1) as f32 * gap;
                    let vk_cats_h: f32 = vk_option_rows
                        .iter()
                        .map(|rows| {
                            20.0 + rows.len() as f32 * 30.0 + rows.len().saturating_sub(1) as f32 * gap + 12.0
                        })
                        .sum();
                    let hint_text = "Треки выбранного жанра звучат первыми, остальные остаются в потоке.";
                    let hint_font = f_rg(12.0);
                    let hint_h = measure_h(ui, hint_text, hint_font.clone(), (inner_w - 4.0).max(80.0));
                    let err_text_h = vk_error
                        .as_deref()
                        .map(|err| measure_h(ui, err, f_rg(12.0), (inner_w - 4.0).max(80.0)))
                        .unwrap_or(0.0);
                    let body_mid_h = if vk_settings.is_empty() {
                        if vk_note_text.is_some() { 36.0 } else { 0.0 }
                    } else {
                        24.0 + vk_cats_h + 2.0
                    };
                    let content_h = 20.0 + 6.0 + 32.0 + 16.0
                        + body_mid_h
                        + 20.0 + 6.0 + vk_genre_h + 8.0
                        + hint_h
                        + 6.0
                        + if vk_error.is_some() { 8.0 + err_text_h + 4.0 } else { 0.0 };
                    ScrollArea::vertical()
                        .id_salt("wave-settings-scroll-vk")
                        .max_height(max_scroll_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_width(inner_w);
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            ui.add_space(14.0);
                            let (body, _) = ui.allocate_exact_size(vec2(inner_w, content_h), Sense::hover());
                            let p = ui.painter().clone();
                            let bx = body.left();
                            let by = body.top();
                            let mut wy = by;

                            // Тип микса
                            p.text(pos2(bx + 2.0, wy + 8.0), Align2::LEFT_CENTER, "Микс VK", f_sb(11.5), pal.text2);
                            wy += 26.0;
                            let mut mix_x = bx;
                            for (idx, label) in mix_labels.iter().enumerate() {
                                let mw = mix_ws[idx];
                                let r = Rect::from_min_size(pos2(mix_x, wy), vec2(mw, 32.0));
                                let resp = ui.interact(r, Id::new(("wave-vk-mix", idx)), Sense::click());
                                let hov = ui.ctx().animate_bool_with_time(Id::new(("wave-vk-mix-hv", idx)), resp.hovered(), 0.15);
                                let sel = current_mix == mix_ids[idx];
                                chip(&p, &pal, r, label, mix_font.clone(), sel, hov);
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                }
                                if resp.clicked() && !sel {
                                    vk_mix_pick = Some(mix_ids[idx].to_string());
                                }
                                mix_x += mw + gap;
                            }
                            wy += 32.0 + 16.0;

                            if !vk_settings.is_empty() {
                                p.text(pos2(bx + 2.0, wy + 8.0), Align2::LEFT_CENTER, "Интересы", f_sb(11.5), pal.text2);
                                if !vk_saved_options.is_empty() {
                                    let reset_label = "Сбросить";
                                    let rf = f_sb(11.5);
                                    let rw = text_w(ui, reset_label, rf.clone()) + 20.0;
                                    let rr = Rect::from_min_size(pos2(bx + inner_w - rw, wy + 1.0), vec2(rw, 22.0));
                                    let rresp = ui.interact(rr, Id::new("wave-vk-reset"), Sense::click());
                                    let rhov = ui.ctx().animate_bool_with_time(Id::new("wave-vk-reset-hv"), rresp.hovered(), 0.12);
                                    if rhov > 0.01 {
                                        p.rect_filled(rr, CornerRadius::same(7), alpha(pal.text, 0.035 * rhov));
                                    }
                                    p.text(
                                        rr.center(),
                                        Align2::CENTER_CENTER,
                                        reset_label,
                                        rf,
                                        if rresp.hovered() { pal.text } else { pal.text2 },
                                    );
                                    if rresp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if rresp.clicked() {
                                        vk_reset = true;
                                    }
                                }
                                wy += 24.0;
                                for (category_index, category) in vk_settings.iter().enumerate() {
                                    let rows = &vk_option_rows[category_index];
                                    p.text(pos2(bx + 2.0, wy + 8.0), Align2::LEFT_CENTER, &category.title, f_sb(11.5), text3(&pal));
                                    wy += 20.0;
                                    for (ri, row) in rows.iter().enumerate() {
                                        let mut rx = bx;
                                        let ry = wy + ri as f32 * (30.0 + gap);
                                        for (option_index, width) in row {
                                            let option = &category.options[*option_index];
                                            let selected = vk_saved_options
                                                .get(&category.id)
                                                .is_some_and(|ids| ids.contains(&option.id));
                                            let r = Rect::from_min_size(pos2(rx, ry), vec2(*width, 30.0));
                                            let resp = ui.interact(
                                                r,
                                                Id::new(("wave-vk-option", &category.id, &option.id)),
                                                Sense::click(),
                                            );
                                            let hov = ui.ctx().animate_bool_with_time(
                                                Id::new(("wave-vk-option-hv", &category.id, &option.id)),
                                                resp.hovered(),
                                                0.15,
                                            );
                                            chip_accent(&p, &pal, r, &option.title, chip_font.clone(), selected, hov, pal.accent2);
                                            if resp.hovered() {
                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                            }
                                            if resp.clicked() {
                                                vk_option_toggle = Some((category.id.clone(), option.id.clone()));
                                            }
                                            rx += width + gap;
                                        }
                                    }
                                    wy += rows.len() as f32 * 30.0
                                        + rows.len().saturating_sub(1) as f32 * gap
                                        + 12.0;
                                }
                                wy += 2.0;
                            } else if let Some(note) = &vk_note_text {
                                let nf = f_rg(12.5);
                                p.text(
                                    pos2(bx + 2.0, wy + 8.0),
                                    Align2::LEFT_CENTER,
                                    ellipsize(ui, note, &nf, (inner_w - 4.0).max(80.0)),
                                    nf,
                                    pal.text2,
                                );
                                wy += 36.0;
                            }

                            // Жанр
                            p.text(
                                pos2(bx + 2.0, wy + 8.0),
                                Align2::LEFT_CENTER,
                                "Жанр · приоритет в потоке",
                                f_sb(11.5),
                                pal.text2,
                            );
                            wy += 26.0;
                            for (ri, row) in genre_rows.iter().enumerate() {
                                let mut rx = bx;
                                let ry = wy + ri as f32 * (30.0 + gap);
                                for (idx, width) in row {
                                    let option = &wave::GENRES[*idx];
                                    let r = Rect::from_min_size(pos2(rx, ry), vec2(*width, 30.0));
                                    let selected = option.id == vkgenre_sel;
                                    let resp = ui.interact(r, Id::new(("wave-vk-genre", *idx)), Sense::click());
                                    let hov = ui.ctx().animate_bool_with_time(
                                        Id::new(("wave-vk-genre-hv", *idx)),
                                        resp.hovered(),
                                        0.15,
                                    );
                                    chip_accent(&p, &pal, r, option.label, chip_font.clone(), selected, hov, pal.accent2);
                                    if resp.hovered() {
                                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                    }
                                    if resp.clicked() && !selected {
                                        genre_pick = Some(option.id.to_string());
                                    }
                                    rx += width + gap;
                                }
                            }
                            wy += vk_genre_h + 8.0;
                            wy += paragraph(ui, pos2(bx + 2.0, wy), inner_w - 4.0, hint_text, hint_font.clone(), text3(&pal));
                            wy += 6.0;
                            if let Some(err) = &vk_error {
                                wy += 8.0;
                                wy += paragraph(ui, pos2(bx + 2.0, wy), inner_w - 4.0, err, f_rg(12.0), hex_red(&pal));
                                wy += 4.0;
                            }
                            let _ = wy;
                        });
                }
            });

        if close {
            self.wave_settings_open = false;
        }
        if let Some(m) = mood_pick {
            self.store.state.wave_mood = m;
            self.store.save();
            self.restart_wave_provider();
        }
        if let Some(diversity) = diversity_pick {
            self.store.state.wave_diversity = diversity;
            self.store.save();
            self.restart_wave_provider();
        }
        if let Some(language) = language_pick {
            self.store.state.wave_language = language;
            self.store.save();
            self.restart_rotor_wave();
        }
        if let Some(genre_id) = genre_pick {
            if current_source == "vk" {
                if self.store.state.wave_vk_genre != genre_id {
                    self.store.state.wave_vk_genre = genre_id;
                    self.store.save();
                    self.restart_vk_mix(true);
                }
            } else {
                self.store.state.wave_yandex_genre = genre_id;
                self.store.save();
                self.restart_wave_provider();
            }
        }
        if let Some(mid) = vk_mix_pick {
            let target = vk_mix_id_or_default(&mid);
            if target != current_mix {
                self.store.state.wave_vk_mix_id = target.to_string();
                self.store.save();
                // У другого микса свои категории и свой сохранённый выбор.
                self.vk_mix_settings.clear();
                self.restart_vk_mix(true);
            }
        }
        if vk_reset {
            let map = if current_mix == api::VK_MIX_MY_MUSIC {
                &mut self.store.state.wave_vk_my_music_options
            } else {
                &mut self.store.state.wave_vk_options
            };
            map.clear();
            self.store.save();
            self.restart_vk_mix(true);
        }
        if let Some((category, option)) = vk_option_toggle {
            let map = if current_mix == api::VK_MIX_MY_MUSIC {
                &mut self.store.state.wave_vk_my_music_options
            } else {
                &mut self.store.state.wave_vk_options
            };
            let options = map.entry(category.clone()).or_default();
            if let Some(index) = options.iter().position(|id| id == &option) {
                options.remove(index);
            } else {
                options.push(option);
            }
            if options.is_empty() {
                // Все опции категории сняты — VK применит выбор по умолчанию.
                map.remove(&category);
            }
            self.store.save();
            self.restart_vk_mix(true);
        }
    }

    fn view_home(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let w = ui.available_width();
        let track_count = self.store.providers.yandex_lib.tracks.len()
            + self.store.providers.vk_lib.tracks.len()
            + self.store.providers.spotify_lib.tracks.len()
            + self.store.spotify_links.len()
            + self.store.local.len();
        let playlists = self.store.all_playlists();
        let recent = recent_tracks(&self.store);
        let link_tracks = self.store.spotify_links.clone();
        let conn = self.store.connected_ids().len();
        let cur = self.now_track();
        let mut go: Option<View> = None;
        let mut settings_pick: Option<SettingsTab> = None;
        let mut play_all = false;
        let mut play_pick: Option<(Vec<Track>, usize)> = None;
        self.ensure_wave(track_count);
        let t_enter = self.home_enter.elapsed().as_secs_f32();
        let enter = |delay: f32| ease_out_cubic(((t_enter - delay) / 0.45).clamp(0.0, 1.0));

        // ---------------- Шапка: приветствие, заголовок и действия — без тяжёлой hero-панели
        ui.add_space(22.0);
        ui.set_opacity(enter(0.0));
        let p = ui.painter().clone();
        let head_h = 158.0;
        let (head_r, _) = ui.allocate_exact_size(vec2(w, head_h), Sense::hover());
        let hx = head_r.left() + 2.0;
        p.text(pos2(hx, head_r.top() + 8.0), Align2::LEFT_CENTER, greeting_date_line(), f_rg(12.5), text3(&pal));
        p.text(pos2(hx, head_r.top() + 38.0), Align2::LEFT_CENTER, "Твоя музыка", f_bold(30.0), pal.text);
        p.text(
            pos2(hx, head_r.top() + 68.0),
            Align2::LEFT_CENTER,
            "Яндекс Музыка, VK Музыка, Spotify и локальные файлы — в одном плеере.",
            f_rg(13.5),
            pal.text2,
        );
        let btn_y = head_r.top() + 92.0;
        let bh = 38.0;
        let mut bx = hx;
        {
            let specs: [(&str, &str, BK, bool, u8); 3] = [
                ("Слушать музыку", IC_PLAY, BK::Primary, track_count > 0, 0),
                ("Сервисы", IC_PLUG, BK::Glass, true, 1),
                ("Что нового", IC_SPARKLES, BK::Ghost, true, 2),
            ];
            let btn_fs = 13.0;
            for (label, glyph, kind, en, tag) in specs {
                let bw = 14.0 + 7.0 + text_w(ui, label, f_sb(btn_fs)) + 32.0;
                let br = Rect::from_min_size(pos2(bx, btn_y), vec2(bw, bh));
                if paint_btn(ui, &pal, Id::new(("hero-btn", tag)), br, label, Some(glyph), kind, en, btn_fs, 9).clicked() {
                    match tag {
                        0 => play_all = true,
                        1 => settings_pick = Some(SettingsTab::Integrations),
                        _ => settings_pick = Some(SettingsTab::Updates),
                    }
                }
                bx += bw + 8.0;
            }
        }
        let stats_y = btn_y + bh + 20.0;
        let stats_line = format!(
            "{} · {} из 3 сервисов · {} тем · 8 EQ-пресетов",
            tracks_word(track_count),
            conn,
            THEMES.len()
        );
        p.text(
            pos2(hx, stats_y),
            Align2::LEFT_CENTER,
            ellipsize(ui, &stats_line, &f_rg(12.0), (w - 8.0).max(80.0)),
            f_rg(12.0),
            text3(&pal),
        );
        // Тихая подпись о текущем треке справа — только если трек уже выбран.
        if let Some(t) = &cur {
            let label = format!("Сейчас: {} — {}", t.title, t.artist);
            let fit = ellipsize(ui, &label, &f_rg(12.0), (w * 0.4).max(120.0));
            p.text(pos2(head_r.right() - 2.0, head_r.top() + 68.0), Align2::RIGHT_CENTER, fit, f_rg(12.0), pal.text2);
        }
        ui.set_opacity(1.0);

        // ---------------- Моя волна
        ui.add_space(6.0);
        ui.set_opacity(enter(0.08));
        self.home_wave(ui);
        ui.set_opacity(1.0);

        // ---------------- Продолжить
        if !recent.is_empty() {
            ui.set_opacity(enter(0.16));
            if section_head(ui, &pal, "Продолжить", Some("Вы недавно слушали"), Some("История")) {
                go = Some(View::Recent);
            }
            if let Some(i) = self.tile_row(ui, &recent, "home-recent") {
                play_pick = Some((recent.clone(), i));
            }
            ui.set_opacity(1.0);
        }

        // ---------------- Spotify по ссылке
        if !link_tracks.is_empty() {
            ui.set_opacity(enter(0.20));
            if section_head(
                ui,
                &pal,
                "Spotify по ссылке",
                Some("30-секундные превью без входа и Premium"),
                Some("Добавить ссылку"),
            ) {
                settings_pick = Some(SettingsTab::Integrations);
            }
            if let Some(i) = self.tile_row(ui, &link_tracks, "home-spotify-links") {
                play_pick = Some((link_tracks.clone(), i));
            }
            ui.set_opacity(1.0);
        }

        // ---------------- Плейлисты из сервисов
        if !playlists.is_empty() {
            ui.set_opacity(enter(0.22));
            let provider_pls = playlists.iter().filter(|p| !p.provider.is_empty()).count();
            let title = if provider_pls > 0 { "Плейлисты из сервисов" } else { "Мои плейлисты" };
            let sub = if provider_pls > 0 { "Импортированы при синхронизации" } else { "Собраны вручную" };
            if section_head(ui, &pal, title, Some(sub), Some("Все плейлисты")) {
                go = Some(View::Library);
            }
            let shown: Vec<Playlist> = playlists.iter().take(12).cloned().collect();
            self.playlist_grid(ui, &shown, "home-pls");
            ui.set_opacity(1.0);
        }

        // ---------------- Сервисы (пока подключены не все)
        if conn < 3 {
            ui.add_space(10.0);
            ui.set_opacity(enter(0.28));
            let svc_title = if conn > 0 {
                "Ваши сервисы"
            } else if track_count > 0 {
                "Сервисы"
            } else {
                "С чего начать"
            };
            let svc_sub = if conn > 0 || track_count > 0 {
                "Нажмите на сервис, чтобы открыть настройки"
            } else {
                "Подключите любой сервис — и плеер откроется"
            };
            section_head(ui, &pal, svc_title, Some(svc_sub), None);
            if self.svc_tiles(ui) {
                settings_pick = Some(SettingsTab::Integrations);
            }
            ui.set_opacity(1.0);
        }

        // ---------------- Действия после отрисовки
        ui.set_opacity(1.0);
        if let Some((list, idx)) = play_pick {
            self.play_context(&list, idx);
        }
        if play_all {
            let all_tracks = self.store.all_tracks();
            if all_tracks.is_empty() {
                self.toast("Треков пока нет. Подключите сервис или добавьте локальные файлы.");
            } else if self.store.state.shuffle && all_tracks.len() > 1 {
                let mut list = all_tracks.clone();
                let n = list.len();
                list.rotate_left(rand::random::<usize>() % n);
                self.play_context(&list, 0);
            } else {
                self.play_context(&all_tracks, 0);
            }
        }
        if let Some(v) = go {
            self.go(v);
        }
        if let Some(tab) = settings_pick {
            self.open_settings(tab);
        }
    }

    // -------------------------------------------------------------- история

    fn view_recent(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let tracks = recent_tracks(&self.store);
        let mut play_all = false;
        page_head(ui, &pal, "История", "Вы недавно слушали", "Треки, которые вы включали последними.");
        self.library_tabs(ui, 2);
        ui.horizontal(|ui| {
            if inline_btn(ui, &pal, Id::new("recent-play"), "Слушать всё", Some(IC_PLAY), BK::Primary, !tracks.is_empty()) {
                play_all = true;
            }
            ui.add_space(4.0);
            ui.label(RichText::new(tracks_word(tracks.len())).font(f_rg(12.5)).color(text3(&pal)));
        });
        ui.add_space(14.0);
        if tracks.is_empty() {
            self.empty_note(ui, "Пока нет истории прослушиваний. Включите любой трек — он появится здесь.");
        } else {
            self.track_list(ui, &tracks, "recent");
        }
        if play_all {
            let list = tracks.clone();
            self.play_context(&list, 0);
        }
    }

    // -------------------------------------------------------------- плейлист

    fn view_playlist(&mut self, ui: &mut Ui, pl: &Playlist) {
        let pal = self.pal;
        let tracks = self.store.playlist_tracks(pl);
        let w = ui.available_width();
        let mut play = false;
        let mut play_shuffled = false;
        let mut open_ext = false;
        ui.add_space(8.0);

        let head_h = 206.0;
        let (head, _) = ui.allocate_exact_size(vec2(w, head_h), Sense::hover());
        let p = ui.painter().clone();
        let art_sz = 188.0_f32;
        let art_r = Rect::from_min_size(pos2(head.left(), head.top() + 4.0), vec2(art_sz, art_sz));
        let cov = pl.cover.clone().unwrap_or_default();
        let label = format!("@pl:{}", pl.provider);
        self.draw_cover(&p, art_r, 14, &cov, prov_tint(&pal, &pl.provider), &label, pal.bg);
        let tx = art_r.right() + 26.0;
        let tw_max = (head.right() - tx).max(120.0);
        p.text(pos2(tx, head.top() + 16.0), Align2::LEFT_CENTER, format!("Плейлист · {}", prov_name(&pl.provider)), f_sb(12.5), pal.text2);
        let tf = f_bold(32.0);
        p.text(pos2(tx, head.top() + 48.0), Align2::LEFT_CENTER, ellipsize(ui, &pl.title, &tf, tw_max), tf, pal.text);
        let desc = pl.description.trim().to_string();
        let meta_y = if !desc.is_empty() {
            let df = f_rg(13.0);
            p.text(pos2(tx, head.top() + 78.0), Align2::LEFT_CENTER, ellipsize(ui, &desc, &df, tw_max.min(560.0)), df, pal.text2);
            head.top() + 104.0
        } else {
            head.top() + 88.0
        };
        let meta = format!("{} · {}", tracks_word(tracks.len()), duration_text(total_duration(&tracks)));
        p.text(pos2(tx, meta_y), Align2::LEFT_CENTER, meta, f_sb(12.0), text3(&pal));
        let btn_y = meta_y + 16.0;
        let specs: [(&str, &str, BK, bool, u8); 3] = [
            ("Слушать плейлист", IC_PLAY, BK::Primary, !tracks.is_empty(), 0),
            ("Перемешать", IC_SHUFFLE, BK::Glass, !tracks.is_empty(), 1),
            ("Открыть в сервисе", IC_EXTERNAL, BK::Ghost, pl.external_url.is_some(), 2),
        ];
        let mut bx = tx;
        for (label, glyph, kind, en, tag) in specs {
            if tag == 2 && !en {
                continue;
            }
            let bw = 15.0 + 7.0 + text_w(ui, label, f_sb(13.5)) + 40.0;
            let br = Rect::from_min_size(pos2(bx, btn_y), vec2(bw, 42.0));
            if paint_btn(ui, &pal, Id::new(("pl-btn", tag)), br, label, Some(glyph), kind, en, 13.5, 9).clicked() {
                match tag {
                    0 => play = true,
                    1 => play_shuffled = true,
                    _ => open_ext = true,
                }
            }
            bx += bw + 8.0;
        }

        ui.add_space(8.0);
        section_head(ui, &pal, "Треки", Some(&format!("{} в этом плейлисте", tracks_word(tracks.len()))), None);
        if tracks.is_empty() {
            self.empty_note(ui, "В этом плейлисте пока нет загруженных треков. Нажмите «Синхронизировать» в карточке сервиса.");
        } else {
            let key = format!("playlist-{}", pl.id);
            self.track_list(ui, &tracks, &key);
        }

        if play {
            let list = tracks.clone();
            self.play_context(&list, 0);
        } else if play_shuffled {
            let mut list = tracks.clone();
            if list.len() > 1 {
                let n = list.len();
                list.rotate_left(rand::random::<usize>() % n);
            }
            self.store.state.shuffle = true;
            self.store.save();
            self.play_context(&list, 0);
        }
        if open_ext {
            if let Some(url) = pl.external_url.clone() {
                let _ = webbrowser::open(&url);
            }
        }
    }
}

// ------------------------------------------------------------------ экраны: поиск, библиотека, лайки, локальные, сервисы, версии, настройки

impl TishoraApp {
    fn muted_line(&self, ui: &mut Ui, text: &str) {
        ui.add(Label::new(RichText::new(text).font(f_rg(13.0)).color(self.pal.text2)).wrap());
    }

    fn view_search(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        page_head(
            ui,
            &pal,
            "Поиск",
            "Найдём что-нибудь?",
            "Треки, исполнители и альбомы в подключённых сервисах",
        );
        if !self.store.has_connected() {
            self.empty_note(ui, "Пока не подключён ни один сервис — поиску негде искать.");
            ui.add_space(12.0);
            if inline_btn(ui, &pal, Id::new("search-connect"), "Подключить сервис", Some(IC_PLUG), BK::Primary, true) {
                self.open_settings(SettingsTab::Integrations);
            }
            return;
        }

        // Крупное поле поиска
        let sw = ui.available_width().min(620.0);
        let (sr, _) = ui.allocate_exact_size(vec2(sw, 44.0), Sense::hover());
        let p = ui.painter().clone();
        rrect(&p, sr, 10, pal.surface, pal.border);
        icon(&p, pos2(sr.left() + 18.0, sr.center().y), 15.0, IC_SEARCH, text3(&pal));
        let er = Rect::from_min_max(pos2(sr.left() + 38.0, sr.top() + 1.0), pos2(sr.right() - 12.0, sr.bottom() - 1.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(er));
        let mut focused = false;
        child.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let resp = ui.add(
                TextEdit::singleline(&mut self.query)
                    .id(Id::new("search-big"))
                    .frame(false)
                    .hint_text(RichText::new("Что послушаем? Например, название трека или исполнитель").color(text3(&pal)))
                    .font(f_rg(14.0))
                    .desired_width(er.width())
                    .vertical_align(Align::Center)
                    .margin(Margin::symmetric(0, 10)),
            );
            focused = resp.has_focus();
            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                self.last_query = String::new();
            }
        });
        if focused {
            p.rect(sr, CornerRadius::same(10), Color32::TRANSPARENT, Stroke::new(1.0_f32, alpha(pal.accent, 0.55)), StrokeKind::Inside);
        }
        ui.add_space(16.0);

        let qlen = self.query.trim().chars().count();
        if qlen < 2 {
            self.muted_line(ui, "Введите хотя бы два символа — поиск идёт по всем подключённым сервисам сразу.");
            return;
        }
        if self.search.in_flight > 0 && self.search.groups.is_empty() && self.search.errors.is_empty() {
            ui.horizontal(|ui| {
                p.circle_filled(pos2(ui.cursor().left() + 6.0, ui.cursor().top() + 10.0), 3.5, pal.accent);
                ui.add_space(14.0);
                ui.label(RichText::new("Ищем…").font(f_rg(13.0)).color(pal.text2));
            });
            return;
        }
        if self.search.finished && self.search.groups.is_empty() && self.search.errors.is_empty() {
            self.muted_line(ui, "Ничего не нашлось. Попробуйте другой запрос.");
        }
        for (prov, err) in self.search.errors.clone() {
            ui.add(
                Label::new(RichText::new(format!("{}: {}", prov_name(prov), err)).font(f_rg(13.0)).color(hex_red(&pal))).wrap(),
            );
            ui.add_space(6.0);
        }
        if self.search.in_flight > 0 && (!self.search.groups.is_empty() || !self.search.errors.is_empty()) {
            self.muted_line(ui, "Ищем в остальных сервисах…");
            ui.add_space(6.0);
        }
        let groups = self.search.groups.clone();
        for (prov, catalog) in groups {
            let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
            let hp = ui.painter().clone();
            let lr = Rect::from_min_size(pos2(hr.left(), hr.top() + 2.0), vec2(28.0, 28.0));
            self.logo_tile(&hp, lr, prov, 8, 0.20);
            hp.text(
                pos2(lr.right() + 10.0, hr.center().y),
                Align2::LEFT_CENTER,
                format!("{} · {}", prov_name(prov), catalog.tracks.len() + catalog.artists.len() + catalog.albums.len() + catalog.playlists.len()),
                f_bold(15.0),
                pal.text,
            );
            if !catalog.tracks.is_empty() {
                ui.add_space(4.0);
                section_head(ui, &pal, "Треки", None, None);
                let key = format!("search-{}-tracks", prov);
                self.track_list(ui, &catalog.tracks, &key);
            }
            for (heading, items, _key) in [
                ("Исполнители", catalog.artists, "artists"),
                ("Альбомы", catalog.albums, "albums"),
                ("Плейлисты", catalog.playlists, "playlists"),
            ] {
                if items.is_empty() { continue; }
                section_head(ui, &pal, heading, Some(&format!("{} найдено", items.len())), None);
                for item in &items {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
                    if resp.hovered() { ui.painter().rect_filled(r, CornerRadius::same(7), pal.surface); }
                    let cover_r = Rect::from_min_size(pos2(r.left() + 6.0, r.center().y - 15.0), vec2(30.0, 30.0));
                    let p = ui.painter().clone();
                    self.draw_cover(&p, cover_r, 6, &item.cover, prov_tint(&pal, prov), &first_letter(&item.title), pal.bg);
                    let tx = cover_r.right() + 10.0;
                    let text_w = (r.right() - 10.0 - tx).max(40.0);
                    p.text(pos2(tx, r.center().y - 7.0), Align2::LEFT_CENTER,
                        ellipsize(ui, &item.title, &f_sb(13.0), text_w), f_sb(13.0), pal.text);
                    if !item.subtitle.is_empty() {
                        p.text(pos2(tx, r.center().y + 10.0), Align2::LEFT_CENTER,
                            ellipsize(ui, &item.subtitle, &f_rg(11.0), text_w), f_rg(11.0), text3(&pal));
                    }
                    if resp.clicked() && !item.url.is_empty() { let _ = webbrowser::open(&item.url); }
                    if resp.hovered() { ui.ctx().set_cursor_icon(CursorIcon::PointingHand); }
                }
            }
            ui.add_space(16.0);
        }
    }

    fn view_library(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        page_head(
            ui,
            &pal,
            "Библиотека",
            "Вся ваша музыка",
            "Треки и плейлисты подключённых сервисов",
        );
        self.library_tabs(ui, 0);
        if !self.store.has_connected() && self.store.spotify_links.is_empty() {
            self.empty_note(
                ui,
                "Сервисы не подключены. Подключите сервис, добавьте локальные файлы или вставьте ссылку на трек Spotify в настройках.",
            );
            ui.add_space(12.0);
            if inline_btn(ui, &pal, Id::new("lib-connect"), "Подключить сервис", Some(IC_PLUG), BK::Primary, true) {
                self.open_settings(SettingsTab::Integrations);
            }
            return;
        }
        let sections: Vec<(&'static str, UserInfo, Vec<Track>, usize, usize)> = PROV_IDS
            .iter()
            .filter(|p| self.has_service(p))
            .map(|p| {
                let lib = match *p {
                    "yandex" => &self.store.providers.yandex_lib,
                    "vk" => &self.store.providers.vk_lib,
                    _ => &self.store.providers.spotify_lib,
                };
                (
                    *p,
                    lib.user.clone().unwrap_or_default(),
                    lib.tracks.iter().take(40).cloned().collect(),
                    lib.tracks.len(),
                    lib.playlists.len(),
                )
            })
            .collect();
        for (p_id, user, preview, total, pls) in &sections {
            let w = ui.available_width();
            let (hr, _) = ui.allocate_exact_size(vec2(w, 46.0), Sense::hover());
            let hp = ui.painter().clone();
            let lr = Rect::from_min_size(pos2(hr.left(), hr.center().y - 19.0), vec2(38.0, 38.0));
            self.logo_tile(&hp, lr, p_id, 10, 0.20);
            let tx = lr.right() + 12.0;
            let busy = self.syncing.contains(p_id);
            let btn_label = if busy { "Синхронизация…" } else { "Синхронизировать" };
            let bw = 14.0 + 6.0 + text_w(ui, btn_label, f_sb(12.5)) + 28.0;
            let br = Rect::from_min_size(pos2(hr.right() - bw, hr.center().y - 17.0), vec2(bw, 34.0));
            let text_max = (br.left() - 12.0 - tx).max(60.0);
            let name = if user.name.is_empty() { prov_name(p_id).to_string() } else { user.name.clone() };
            let nf = f_bold(16.0);
            hp.text(pos2(tx, hr.center().y - 9.0), Align2::LEFT_CENTER, ellipsize(ui, &name, &nf, text_max), nf, pal.text);
            let mut meta = String::new();
            if !user.login.is_empty() {
                meta.push_str(&format!("@{} · ", user.login));
            }
            meta.push_str(&format!(
                "{} · {}",
                tracks_word(*total),
                plural_ru(*pls, "плейлист", "плейлиста", "плейлистов")
            ));
            let mf = f_rg(11.5);
            hp.text(pos2(tx, hr.center().y + 9.0), Align2::LEFT_CENTER, ellipsize(ui, &meta, &mf, text_max), mf, text3(&pal));
            if paint_btn(ui, &pal, Id::new(("lib-sync", *p_id)), br, btn_label, Some(IC_SYNC), BK::Glass, !busy, 12.5, 8).clicked() {
                self.start_sync(p_id);
            }
            ui.add_space(4.0);
            if preview.is_empty() {
                self.muted_line(ui, "Треков пока нет — нажмите «Синхронизировать».");
            } else {
                let key = format!("lib-{}", p_id);
                self.track_list(ui, preview, &key);
                if *total > preview.len() {
                    self.muted_line(
                        ui,
                        &format!("Показаны первые {} из {}. Остальные доступны в плейлистах и поиске.", preview.len(), total),
                    );
                }
            }
            ui.add_space(16.0);
            let (dr, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
            ui.painter().line_segment([dr.left_top(), dr.right_top()], Stroke::new(1.0_f32, pal.border));
            ui.add_space(16.0);
        }
        let playlists = self.store.all_playlists();
        if !playlists.is_empty() {
            section_head(ui, &pal, "Плейлисты", Some("Импортированы из подключённых сервисов"), None);
            self.playlist_grid(ui, &playlists, "lib-pls");
        }
        let links = self.store.spotify_links.clone();
        if !links.is_empty() {
            section_head(
                ui,
                &pal,
                "Spotify по ссылке",
                Some("30-секундные превью без входа и Premium; полный трек открывается в Spotify"),
                None,
            );
            self.track_list(ui, &links, "lib-spotify-links");
            ui.add_space(10.0);
            if inline_btn(
                ui,
                &pal,
                Id::new("lib-add-spotify-link"),
                "Добавить ссылку Spotify",
                Some(IC_PLUS),
                BK::Glass,
                true,
            ) {
                self.open_settings(SettingsTab::Integrations);
            }
        }
    }

    fn view_liked(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        // Старые лайки из поиска/волны могли сохраниться только как id — догружаем метаданные.
        self.recover_missing_likes();
        let tracks = self.store.liked_tracks();
        let liked_total = self.store.state.liked.len();
        let missing = liked_total.saturating_sub(tracks.len());
        let mut play_all = false;
        page_head(ui, &pal, "Мне нравится", "Любимые треки", "Треки, которые вы отметили сердечком");
        self.library_tabs(ui, 1);
        ui.horizontal(|ui| {
            if inline_btn(ui, &pal, Id::new("liked-play"), "Слушать всё", Some(IC_PLAY), BK::Primary, !tracks.is_empty()) {
                play_all = true;
            }
            ui.add_space(4.0);
            ui.label(RichText::new(tracks_word(tracks.len())).font(f_rg(12.5)).color(text3(&pal)));
        });
        ui.add_space(14.0);
        if tracks.is_empty() {
            if liked_total == 0 {
                self.empty_note(ui, "Пока ничего не отмечено. Нажмите на сердечко рядом с треком — он появится здесь.");
            } else if self.liked_recovery_pending > 0 {
                self.empty_note(ui, "Загружаем отмеченные треки…");
            } else if let Some(err) = self.liked_recovery_error.clone() {
                self.empty_note(ui, &format!("Не удалось загрузить отмеченные треки: {}", err));
                ui.add_space(10.0);
                if inline_btn(ui, &pal, Id::new("liked-retry"), "Повторить", None, BK::Glass, true) {
                    self.liked_recovery_tried.clear();
                    self.liked_recovery_error = None;
                    self.recover_missing_likes();
                }
            } else {
                self.empty_note(ui, "Отмеченные треки не найдены: возможно, они удалены в сервисе или сервис не подключён.");
            }
        } else {
            self.track_list(ui, &tracks, "liked");
            if missing > 0 {
                ui.add_space(10.0);
                if self.liked_recovery_pending > 0 {
                    self.muted_line(ui, "Загружаем ещё отмеченные треки…");
                } else if let Some(err) = self.liked_recovery_error.clone() {
                    self.muted_line(ui, &format!("Не удалось загрузить ещё {}: {}", tracks_word(missing), err));
                    ui.add_space(8.0);
                    if inline_btn(ui, &pal, Id::new("liked-retry"), "Повторить", None, BK::Glass, true) {
                        self.liked_recovery_tried.clear();
                        self.liked_recovery_error = None;
                        self.recover_missing_likes();
                    }
                } else {
                    self.muted_line(
                        ui,
                        &format!(
                            "Недоступно отмеченных треков: {}. Возможно, они удалены в сервисе или сервис не подключён.",
                            missing
                        ),
                    );
                }
            }
        }
        if play_all {
            let list = tracks.clone();
            self.play_context(&list, 0);
        }
    }

    fn view_local(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let local = self.store.local.clone();
        let mut add = false;
        let mut play_all = false;
        page_head(
            ui,
            &pal,
            "Локальные файлы",
            "Музыка с компьютера",
            "MP3, WAV, FLAC, OGG, M4A и AAC с вашего компьютера — без загрузки в интернет",
        );
        self.library_tabs(ui, 3);
        ui.horizontal(|ui| {
            if inline_btn(ui, &pal, Id::new("local-add"), "Добавить файлы", Some(IC_PLUS), BK::Primary, true) {
                add = true;
            }
            if inline_btn(ui, &pal, Id::new("local-play"), "Слушать всё", Some(IC_PLAY), BK::Glass, !local.is_empty()) {
                play_all = true;
            }
            ui.add_space(4.0);
            let n = if local.is_empty() { "Пока пусто".to_string() } else { plural_ru(local.len(), "файл", "файла", "файлов") };
            ui.label(RichText::new(n).font(f_rg(12.5)).color(text3(&pal)));
        });
        ui.add_space(14.0);
        if local.is_empty() {
            self.empty_note(
                ui,
                "Здесь пока пусто. Нажмите «Добавить файлы» и выберите музыку на диске — названия и исполнители подхватятся из имён файлов вида «Исполнитель - Название».",
            );
        } else {
            self.track_list(ui, &local, "local");
        }
        if add {
            self.add_local_files();
        }
        if play_all {
            let list = local.clone();
            self.play_context(&list, 0);
        }
    }

    fn settings_integrations(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let conn = self.store.connected_ids().len();
        ui.horizontal_wrapped(|ui| {
            inline_pill(ui, &pal, &format!("Подключено {} из 3 сервисов", conn), conn > 0, Some(IC_PLUG));
            ui.add_space(2.0);
            ui.label(
                RichText::new("Токены хранятся только на этом компьютере")
                    .font(f_rg(12.0))
                    .color(text3(&pal)),
            );
        });
        ui.add_space(14.0);
        for id in PROV_IDS {
            self.service_card(ui, id);
            ui.add_space(14.0);
        }
        self.muted_line(
            ui,
            "Токены и настройки хранятся только на вашем компьютере и отправляются только в API самих сервисов. Локальные файлы добавляются в разделе «Библиотека → Локальные файлы».",
        );
    }

    fn service_card(&mut self, ui: &mut Ui, id: &'static str) {
        let pal = self.pal;
        if id == "spotify" {
            let cur = self.spotify_input.trim().to_string();
            if cur != self.store.providers.spotify.client_id {
                self.store.providers.spotify.client_id = cur;
                self.store.save();
            }
        }
        let connected = self.has_service(id);
        let syncing = self.syncing.contains(id);
        let spotify_logging = self.spotify_logging;
        let status_line: Option<String> = if connected {
            match id {
                "yandex" => {
                    let lib = &self.store.providers.yandex_lib;
                    let who = lib
                        .user
                        .as_ref()
                        .map(|u| if u.name.is_empty() { u.login.clone() } else { u.name.clone() })
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "аккаунт Яндекса".into());
                    Some(format!(
                        "{} · {} · {}",
                        who,
                        tracks_word(lib.tracks.len()),
                        plural_ru(lib.playlists.len(), "плейлист", "плейлиста", "плейлистов")
                    ))
                }
                "vk" => {
                    let lib = &self.store.providers.vk_lib;
                    let who = lib
                        .user
                        .as_ref()
                        .map(|u| u.name.clone())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "аккаунт VK".into());
                    Some(format!(
                        "{} · {} · {}",
                        who,
                        tracks_word(lib.tracks.len()),
                        plural_ru(lib.playlists.len(), "плейлист", "плейлиста", "плейлистов")
                    ))
                }
                _ => {
                    let lib = &self.store.providers.spotify_lib;
                    let who = lib
                        .user
                        .as_ref()
                        .map(|u| u.name.clone())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "аккаунт Spotify".into());
                    Some(format!(
                        "{} · {} · {}",
                        who,
                        tracks_word(lib.tracks.len()),
                        plural_ru(lib.playlists.len(), "плейлист", "плейлиста", "плейлистов"),
                    ))
                }
            }
        } else {
            None
        };
        let spotify_builtin = api::spotify_has_builtin_client();
        let desc = prov_desc(id);
        // Старый токен мог быть выдан без доступов user-top-read / user-read-recently-played,
        // нужных «Волне Spotify»: подсказываем войти заново.
        let spotify_scope_stale = id == "spotify"
            && connected
            && !self.spotify_logging
            && !api::spotify_has_wave_scopes(&self.store.providers.spotify.scope);
        let spotify_adv_open = self.spotify_advanced_open;
        let yandex_login_ui = self.yandex_login.as_ref().map(|y| (y.user_code.clone(), y.url.clone()));
        let last_msg = self.last_sync_msg.get(id).cloned();

        let mut do_sync = false;
        let mut do_logout = false;
        let mut do_login = false;
        let mut spotify_relogin = false;
        let mut toggle_spotify_adv = false;
        let mut do_vk_connect = false;
        let mut do_vk_open = false;
        let mut yandex_cancel = false;
        let mut yandex_reopen = false;
        let mut spotify_cancel = false;
        let mut spotify_open_dev = false;
        let mut spotify_copy_redirect = false;
        let mut spotify_link_submit = false;
        let mut spotify_link_play: Option<usize> = None;
        let mut spotify_link_open: Option<String> = None;
        let mut spotify_link_remove: Option<String> = None;

        glass_card(ui, &pal, 16, if connected { 0.05 } else { 0.0 }, 18, |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                let w = ui.available_width();
                let desc_w = (w - 70.0).max(120.0);
                let desc_h = measure_h(ui, &desc, f_rg(12.5), desc_w);
                let status_h = if status_line.is_some() { 18.0 } else { 0.0 };
                let header_h = 25.0 + desc_h + status_h + 10.0;
                let (hr, _) = ui.allocate_exact_size(vec2(w, header_h), Sense::hover());
                let p = ui.painter().clone();
                let lr = Rect::from_min_size(pos2(hr.left(), hr.top()), vec2(52.0, 52.0));
                self.logo_tile(&p, lr, id, 12, 0.20);
                let tx = lr.right() + 14.0;
                p.text(pos2(tx, hr.top() + 11.0), Align2::LEFT_CENTER, prov_name(id), f_bold(18.0), pal.text);
                let status = if syncing { "Синхронизация…" } else if connected { "Подключён" } else { "Не подключён" };
                let pfont = f_sb(11.0);
                let pill_connected = connected && !syncing;
                let pw = text_w(ui, status, pfont.clone()) + if pill_connected { 31.0 } else { 16.0 };
                let pr = Rect::from_min_size(pos2(hr.right() - pw, hr.top() + 2.0), vec2(pw, 22.0));
                let (pfill, pcol) = if pill_connected {
                    (alpha(green_on(&pal), 0.13), green_on(&pal))
                } else {
                    (pal.surface2, pal.text2)
                };
                p.rect_filled(pr, CornerRadius::same(6), pfill);
                if pill_connected {
                    icon(&p, pos2(pr.left() + 12.0, pr.center().y), 11.0, IC_CHECK, pcol);
                    p.text(pos2(pr.left() + 21.0, pr.center().y), Align2::LEFT_CENTER, status, pfont, pcol);
                } else {
                    p.text(pr.center(), Align2::CENTER_CENTER, status, pfont, pcol);
                }
                paragraph(ui, pos2(tx, hr.top() + 25.0), desc_w, &desc, f_rg(12.5), pal.text2);
                if let Some(line) = &status_line {
                    let lf = f_rg(12.5);
                    p.text(
                        pos2(tx, hr.top() + 25.0 + desc_h + 10.0),
                        Align2::LEFT_CENTER,
                        ellipsize(ui, line, &lf, desc_w),
                        lf,
                        mix(pal.accent, pal.text, 0.35),
                    );
                }

                match id {
                    "yandex" => {
                        if connected {
                            ui.horizontal(|ui| {
                                if inline_btn(
                                    ui,
                                    &pal,
                                    Id::new("ya-sync"),
                                    if syncing { "Синхронизация…" } else { "Синхронизировать" },
                                    Some(IC_SYNC),
                                    BK::Primary,
                                    !syncing,
                                ) {
                                    do_sync = true;
                                }
                                if inline_btn(ui, &pal, Id::new("ya-logout"), "Выйти", None, BK::Ghost, true) {
                                    do_logout = true;
                                }
                            });
                        } else if let Some((code, url)) = &yandex_login_ui {
                            Frame::new()
                                .fill(mix(pal.bg, pal.accent, 0.08))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(Margin::same(14))
                                .stroke(Stroke::new(1.0_f32, alpha(pal.accent, 0.30)))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(RichText::new("Код для входа в Яндекс").font(f_rg(12.5)).color(pal.text2));
                                    ui.add_space(2.0);
                                    ui.label(RichText::new(code).font(f_bold(30.0)).color(mix(pal.accent, pal.text, 0.25)));
                                    ui.add_space(2.0);
                                    ui.add(
                                        Label::new(
                                            RichText::new(format!(
                                                "Откройте {}, введите код и подтвердите вход. Браузер уже открыт — это окно обновится само.",
                                                url
                                            ))
                                            .font(f_rg(12.5))
                                            .color(pal.text2),
                                        )
                                        .wrap(),
                                    );
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        if inline_btn(ui, &pal, Id::new("ya-reopen"), "Открыть страницу ещё раз", None, BK::Glass, true) {
                                            yandex_reopen = true;
                                        }
                                        if inline_btn(ui, &pal, Id::new("ya-cancel"), "Отмена", None, BK::Ghost, true) {
                                            yandex_cancel = true;
                                        }
                                    });
                                });
                        } else {
                            ui.horizontal(|ui| {
                                if inline_btn(ui, &pal, Id::new("ya-login"), "Войти через Яндекс", Some(IC_PLUG), BK::Primary, true) {
                                    do_login = true;
                                }
                                ui.add(
                                    Label::new(
                                        RichText::new("Откроется браузер и страница ya.ru/device")
                                            .font(f_rg(12.5))
                                            .color(pal.text2),
                                    )
                                    .wrap(),
                                );
                            });
                        }
                    }
                    "vk" => {
                        if connected {
                            ui.horizontal(|ui| {
                                if inline_btn(
                                    ui,
                                    &pal,
                                    Id::new("vk-sync"),
                                    if syncing { "Синхронизация…" } else { "Синхронизировать" },
                                    Some(IC_SYNC),
                                    BK::Primary,
                                    !syncing,
                                ) {
                                    do_sync = true;
                                }
                                if inline_btn(ui, &pal, Id::new("vk-logout"), "Выйти", None, BK::Ghost, true) {
                                    do_logout = true;
                                }
                            });
                        } else {
                            ui.horizontal(|ui| {
                                if inline_btn(ui, &pal, Id::new("vk-open"), "Открыть VK для входа", Some(IC_EXTERNAL), BK::VkBlue, true) {
                                    do_vk_open = true;
                                }
                                ui.add(
                                    Label::new(
                                        RichText::new("После входа скопируйте ссылку из адресной строки или токен и вставьте ниже.")
                                            .font(f_rg(12.5))
                                            .color(pal.text2),
                                    )
                                    .wrap(),
                                );
                            });
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                let idw = (w - 220.0).clamp(180.0, 460.0);
                                input_field(ui, &pal, &mut self.vk_input, "Ссылка после входа или токен VK", idw, true);
                                if inline_btn(ui, &pal, Id::new("vk-connect"), "Подключить", Some(IC_CHECK), BK::Primary, true) {
                                    do_vk_connect = true;
                                }
                            });
                        }
                    }
                    _ => {
                        // Сборка без встроенного Client ID: без пошаговой инструкции
                        // непонятно, где взять Client ID и куда вписать Redirect URI.
                        let spotify_onboarding = !connected && !spotify_builtin && !spotify_logging;
                        if spotify_onboarding {
                            Frame::new()
                                .fill(mix(pal.bg, pal.accent, 0.06))
                                .corner_radius(CornerRadius::same(12))
                                .inner_margin(Margin::same(14))
                                .stroke(Stroke::new(1.0_f32, alpha(pal.accent, 0.22)))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                                    ui.add(
                                        Label::new(RichText::new("Как подключить Spotify").font(f_sb(13.5)).color(pal.text))
                                            .wrap(),
                                    );
                                    for (n, text) in [
                                        "Откройте Spotify Developer Dashboard и нажмите Create app: название и описание любые, тип — Web API.",
                                        "В настройках приложения (Settings → Redirect URIs) добавьте Redirect URI из поля ниже.",
                                        "Скопируйте Client ID со страницы приложения, вставьте его в поле ниже и нажмите «Войти через Spotify» — откроется браузер, после согласия Tishora сама получит токен и загрузит библиотеку.",
                                    ]
                                    .iter()
                                    .enumerate()
                                    {
                                        ui.add(
                                            Label::new(
                                                RichText::new(format!("{}. {}", n + 1, text))
                                                    .font(f_rg(12.5))
                                                    .color(pal.text2),
                                            )
                                            .wrap(),
                                        );
                                    }
                                    ui.add(
                                        Label::new(
                                            RichText::new("Тариф Spotify Developer Personal открывает Web API только владельцу приложения с Premium и аккаунтам из User Management (до 5). Остальным вход доступен, но библиотека, поиск и волна ответят 403. Играют 30-секундные превью, полный трек открывается в Spotify. Если Premium нет — вставьте ссылку на трек в блок «Spotify по ссылке» ниже: превью сыграет без входа, Client ID и Premium.")
                                                .font(f_rg(11.5))
                                                .color(text3(&pal)),
                                        )
                                        .wrap(),
                                    );
                                    ui.horizontal(|ui| {
                                        if inline_btn(
                                            ui,
                                            &pal,
                                            Id::new("sp-open-dev"),
                                            "Открыть Developer Dashboard",
                                            Some(IC_EXTERNAL),
                                            BK::Glass,
                                            true,
                                        ) {
                                            spotify_open_dev = true;
                                        }
                                    });
                                });
                        }
                        if connected || spotify_logging || spotify_builtin {
                            ui.horizontal(|ui| {
                                if connected {
                                    if inline_btn(
                                        ui,
                                        &pal,
                                        Id::new("sp-sync"),
                                        if syncing { "Синхронизация…" } else { "Синхронизировать" },
                                        Some(IC_SYNC),
                                        BK::Primary,
                                        !syncing,
                                    ) {
                                        do_sync = true;
                                    }
                                    if !spotify_logging
                                        && inline_btn(ui, &pal, Id::new("sp-relogin"), "Войти заново", Some(IC_PLUG), BK::Glass, true)
                                    {
                                        spotify_relogin = true;
                                    }
                                    if inline_btn(ui, &pal, Id::new("sp-logout"), "Выйти", None, BK::Ghost, true) {
                                        do_logout = true;
                                    }
                                } else if !spotify_logging
                                    && inline_btn(ui, &pal, Id::new("sp-login"), "Войти через Spotify", Some(IC_PLUG), BK::SpotifyGreen, true)
                                {
                                    do_login = true;
                                }
                                if spotify_logging && inline_btn(ui, &pal, Id::new("sp-cancel"), "Отмена", None, BK::Ghost, true) {
                                    spotify_cancel = true;
                                }
                            });
                        }
                        if spotify_logging {
                            ui.add(
                                Label::new(
                                    RichText::new("Ожидаем подтверждение в браузере… Разрешите доступ — вход завершится сам.")
                                        .font(f_rg(12.5))
                                        .color(pal.text2),
                                )
                                .wrap(),
                            );
                        } else if !connected && spotify_builtin {
                            ui.add(
                                Label::new(
                                    RichText::new("Один клик: откроется страница Spotify, после согласия Tishora сама получит токен и загрузит библиотеку. Играют 30-секундные превью, полные треки открываются в Spotify.")
                                        .font(f_rg(12.5))
                                        .color(pal.text2),
                                )
                                .wrap(),
                            );
                        }
                        if spotify_scope_stale && !spotify_logging {
                            ui.add(
                                Label::new(
                                    RichText::new("Чтобы «Волна Spotify» учитывала топ-треки, недавние прослушивания и жанры, нажмите «Войти заново» — старый токен выдан без новых доступов.")
                                        .font(f_rg(12.5))
                                        .color(hex_amber(&pal)),
                                )
                                .wrap(),
                            );
                        }
                        // Client ID и Redirect URI — «расширенные настройки»: нужны, только
                        // если в сборке нет встроенного Client ID или пользователь хочет
                        // подключить собственное приложение Spotify.
                        if !spotify_builtin || spotify_adv_open {
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Client ID").font(f_rg(13.0)).color(pal.text2));
                                let idw = (w - 350.0).clamp(160.0, 300.0);
                                input_field(ui, &pal, &mut self.spotify_input, "Client ID приложения из Developer Dashboard", idw, false);
                                if spotify_builtin {
                                    ui.label(RichText::new("пусто — встроенный Client ID Tishora").font(f_rg(11.5)).color(text3(&pal)));
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new("Redirect URI:").font(f_rg(12.5)).color(pal.text2));
                                ui.add(
                                    Label::new(RichText::new(api::SPOTIFY_REDIRECT).monospace().size(12.0).color(pal.accent2))
                                        .selectable(true),
                                );
                                if inline_btn(ui, &pal, Id::new("sp-copy-redirect"), "Скопировать", None, BK::Ghost, true) {
                                    spotify_copy_redirect = true;
                                }
                                ui.label(
                                    RichText::new("— добавьте его в настройках приложения Spotify (Edit settings → Redirect URIs).")
                                        .font(f_rg(12.5))
                                        .color(pal.text2),
                                );
                            });
                            if spotify_builtin {
                                let note = if self.store.providers.spotify.client_id.trim().is_empty() {
                                    "В тарифе Spotify Personal встроенный Client ID работает только для владельца приложения и до 5 аккаунтов из User Management. Для остальных аккаунтов укажите Client ID своего приложения — для всех пользователей Spotify выдаёт Client ID только приложениям Business-тарифа."
                                } else {
                                    "Сейчас используется ваш Client ID. Очистите поле выше, чтобы войти через встроенный Client ID Tishora."
                                };
                                ui.add(
                                    Label::new(RichText::new(note).font(f_rg(11.5)).color(text3(&pal)))
                                        .wrap(),
                                );
                            }
                        }
                        if spotify_onboarding {
                            ui.add_space(2.0);
                            if inline_btn(
                                ui,
                                &pal,
                                Id::new("sp-login"),
                                "Войти через Spotify",
                                Some(IC_PLUG),
                                BK::SpotifyGreen,
                                true,
                            ) {
                                do_login = true;
                            }
                        }
                        if spotify_builtin && !spotify_logging {
                            ui.horizontal(|ui| {
                                if inline_btn(
                                    ui,
                                    &pal,
                                    Id::new("sp-adv-toggle"),
                                    if spotify_adv_open { "Скрыть расширенные настройки" } else { "Расширенные настройки" },
                                    Some(IC_SETTINGS),
                                    BK::Ghost,
                                    true,
                                ) {
                                    toggle_spotify_adv = true;
                                }
                            });
                        }
                        // Spotify по ссылке: 30-секундное превью через публичную
                        // embed-страницу — без входа, Client ID и Premium.
                        ui.add_space(6.0);
                        Frame::new()
                            .fill(pal.surface2)
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                                ui.label(
                                    RichText::new("Spotify по ссылке — без входа и Premium")
                                        .font(f_sb(12.5))
                                        .color(pal.text),
                                );
                                ui.add(
                                    Label::new(
                                        RichText::new("Вставьте ссылку на трек: Tishora сыграет 30-секундное превью, а полный трек откроется в Spotify (подойдёт бесплатный аккаунт).")
                                            .font(f_rg(11.5))
                                            .color(text3(&pal)),
                                    )
                                    .wrap(),
                                );
                                ui.horizontal(|ui| {
                                    let idw = (w - 220.0).clamp(180.0, 460.0);
                                    input_field(
                                        ui,
                                        &pal,
                                        &mut self.spotify_link_input,
                                        "https://open.spotify.com/track/…",
                                        idw,
                                        false,
                                    );
                                    if inline_btn(
                                        ui,
                                        &pal,
                                        Id::new("sp-link-play"),
                                        if self.spotify_link_loading { "Загружаем…" } else { "Слушать превью" },
                                        Some(IC_PLAY),
                                        BK::SpotifyGreen,
                                        !self.spotify_link_loading,
                                    ) {
                                        spotify_link_submit = true;
                                    }
                                });
                                let links = self.store.spotify_links.clone();
                                if !links.is_empty() {
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(format!("Сохранённые ссылки · {}", links.len()))
                                            .font(f_sb(11.5))
                                            .color(text3(&pal)),
                                    );
                                    for (i, t) in links.iter().enumerate() {
                                        let (rect, resp) =
                                            ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                                        let current = self.current_id.as_deref() == Some(t.id.as_str());
                                        let p = ui.painter().clone();
                                        if current || resp.hovered() {
                                            p.rect_filled(
                                                rect,
                                                CornerRadius::same(7),
                                                if current { alpha(pal.accent, 0.08) } else { alpha(pal.text, 0.03) },
                                            );
                                        }
                                        let cover_r = Rect::from_min_size(
                                            pos2(rect.left() + 4.0, rect.center().y - 14.0),
                                            vec2(28.0, 28.0),
                                        );
                                        self.draw_cover(
                                            &p,
                                            cover_r,
                                            5,
                                            &t.cover,
                                            prov_tint(&pal, "spotify"),
                                            &first_letter(&t.title),
                                            pal.surface2,
                                        );
                                        let del_r = Rect::from_center_size(
                                            pos2(rect.right() - 48.0, rect.center().y),
                                            vec2(28.0, 28.0),
                                        );
                                        let ext_r = Rect::from_center_size(
                                            pos2(rect.right() - 18.0, rect.center().y),
                                            vec2(28.0, 28.0),
                                        );
                                        let del_resp = ui.interact(del_r, Id::new(("sp-link-del", i, &t.id)), Sense::click());
                                        let ext_resp = ui.interact(ext_r, Id::new(("sp-link-ext", i, &t.id)), Sense::click());
                                        let tx = cover_r.right() + 9.0;
                                        let tw = (del_r.left() - 6.0 - tx).max(60.0);
                                        let tf = f_sb(12.5);
                                        p.text(
                                            pos2(tx, rect.center().y - 7.0),
                                            Align2::LEFT_CENTER,
                                            ellipsize(ui, &t.title, &tf, tw),
                                            tf,
                                            if current { pal.accent } else { pal.text },
                                        );
                                        let af = f_rg(11.0);
                                        let sub = if t.src.is_some() {
                                            t.artist.clone()
                                        } else {
                                            format!("{} · нет превью", t.artist)
                                        };
                                        p.text(
                                            pos2(tx, rect.center().y + 8.0),
                                            Align2::LEFT_CENTER,
                                            ellipsize(ui, &sub, &af, tw),
                                            af,
                                            text3(&pal),
                                        );
                                        icon(
                                            &p,
                                            ext_r.center(),
                                            14.0,
                                            IC_EXTERNAL,
                                            if ext_resp.hovered() { pal.text } else { text3(&pal) },
                                        );
                                        icon(
                                            &p,
                                            del_r.center(),
                                            12.0,
                                            IC_CLOSE,
                                            if del_resp.hovered() { hex_red(&pal) } else { text3(&pal) },
                                        );
                                        if ext_resp.hovered() || del_resp.hovered() || resp.hovered() {
                                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                        }
                                        if del_resp.clicked() {
                                            spotify_link_remove = Some(t.id.clone());
                                        } else if ext_resp.clicked() {
                                            spotify_link_open = Some(
                                                t.external_url
                                                    .clone()
                                                    .unwrap_or_else(|| format!("https://open.spotify.com/track/{}", t.provider_id)),
                                            );
                                        } else if resp.clicked() {
                                            spotify_link_play = Some(i);
                                        }
                                    }
                                }
                            });
                    }
                }
                if let Some(msg) = &last_msg {
                    ui.add_space(2.0);
                    ui.add(Label::new(RichText::new(msg).font(f_rg(12.5)).color(hex_red(&pal))).wrap());
                }
            });

        if do_sync {
            self.start_sync(id);
        }
        if do_vk_open {
            let _ = webbrowser::open(api::VK_AUTH_URL);
        }
        if spotify_open_dev {
            let _ = webbrowser::open("https://developer.spotify.com/dashboard");
        }
        if spotify_copy_redirect {
            ui.ctx().copy_text(api::SPOTIFY_REDIRECT.to_string());
            self.toast("Redirect URI скопирован в буфер обмена");
        }
        if spotify_link_submit {
            self.start_spotify_link();
        }
        if let Some(i) = spotify_link_play {
            let links = self.store.spotify_links.clone();
            if i < links.len() {
                self.play_context(&links, i);
            }
        }
        if let Some(url) = spotify_link_open {
            let _ = webbrowser::open(&url);
        }
        if let Some(id) = spotify_link_remove {
            self.store.spotify_links.retain(|t| t.id != id);
            self.store.save();
            self.toast("Трек удалён из «Spotify по ссылке»");
        }
        if do_vk_connect {
            let token = api::parse_vk_token(&self.vk_input);
            if token.is_empty() {
                self.toast("Вставьте ссылку после входа или токен VK.");
            } else {
                self.store.providers.vk.token = token;
                self.vk_input.clear();
                self.store.save();
                self.toast("VK Музыка подключена");
                self.start_sync("vk");
            }
        }
        if do_login {
            if id == "yandex" {
                self.start_yandex_login();
            } else {
                self.start_spotify_login();
            }
        }
        if toggle_spotify_adv {
            self.spotify_advanced_open = !self.spotify_advanced_open;
        }
        if spotify_relogin {
            // Сбрасываем старые токены (библиотека останется до новой синхронизации)
            // и сразу запускаем вход — новый токен получит свежие доступы.
            self.store.providers.spotify.access_token.clear();
            self.store.providers.spotify.refresh_token.clear();
            self.store.providers.spotify.expires_at = 0;
            self.store.providers.spotify.connected = false;
            self.store.save();
            self.start_spotify_login();
        }
        if yandex_reopen {
            if let Some(y) = &self.yandex_login {
                let _ = webbrowser::open(&y.url);
            }
        }
        if yandex_cancel {
            self.yandex_stop.store(true, Ordering::Relaxed);
            self.yandex_login = None;
            self.toast("Вход через Яндекс отменён.");
        }
        if spotify_cancel {
            self.spotify_stop.store(true, Ordering::Relaxed);
            self.spotify_logging = false;
            self.toast("Вход через Spotify отменён.");
        }
        if do_logout {
            self.logout(id);
        }
    }

    fn logout(&mut self, id: &'static str) {
        match id {
            "yandex" => {
                self.store.providers.yandex = YandexCfg::default();
                self.store.providers.yandex_lib = ProviderLib::default();
                self.yandex_stop.store(true, Ordering::Relaxed);
                self.yandex_login = None;
            }
            "vk" => {
                self.store.providers.vk = VkCfg::default();
                self.store.providers.vk_lib = ProviderLib::default();
            }
            _ => {
                let keep_id = self.store.providers.spotify.client_id.clone();
                self.store.providers.spotify = SpotifyCfg { client_id: keep_id, ..Default::default() };
                self.store.providers.spotify_lib = ProviderLib::default();
                self.spotify_stop.store(true, Ordering::Relaxed);
                self.spotify_logging = false;
            }
        }
        self.last_sync_msg.remove(id);
        self.store.save();
        self.toast(format!("{} отключён. Данные аккаунта удалены с устройства.", prov_name(id)));
    }

    /// Спокойные underline-вкладки: без капсул и подложек, активная вкладка
    /// подчёркнута акцентной линией. Возвращает индекс вкладки, по которой кликнули.
    fn glass_segments(
        ui: &mut Ui,
        pal: &Palette,
        id_salt: &str,
        labels: &[&str],
        glyphs: Option<&[&str]>,
        active: usize,
        _max_w: f32,
    ) -> Option<usize> {
        if labels.is_empty() {
            return None;
        }
        let (outer, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
        let p = ui.painter().clone();
        p.line_segment(
            [pos2(outer.left(), outer.bottom() - 0.5), pos2(outer.right(), outer.bottom() - 0.5)],
            Stroke::new(1.0_f32, pal.border),
        );
        let n = labels.len();
        let active = active.min(n - 1);
        let font = f_sb(13.0);
        let widths: Vec<f32> = labels
            .iter()
            .enumerate()
            .map(|(i, label)| {
                let iw = if glyphs.and_then(|g| g.get(i)).is_some() { 20.0 } else { 0.0 };
                text_w(ui, label, font.clone()) + iw + 22.0
            })
            .collect();
        let total: f32 = widths.iter().sum::<f32>() + 4.0 * (n as f32 - 1.0);
        let mut x = outer.left() + ((outer.width() - total) * 0.0);
        let mut picked = None;
        for (i, label) in labels.iter().enumerate() {
            let w = widths[i];
            let r = Rect::from_min_size(pos2(x, outer.top()), vec2(w, outer.height() - 1.0));
            let resp = ui.interact(r, Id::new((id_salt, "tab", i)), Sense::click());
            let hv = ui
                .ctx()
                .animate_bool_with_time(Id::new((id_salt, "tab-hv", i)), resp.hovered(), 0.14);
            let sel = i == active;
            let glyph = glyphs.and_then(|g| g.get(i).copied());
            let col = if sel { pal.text } else { mix(pal.text2, pal.text, hv) };
            let left = r.left() + 8.0;
            let mut tx = left;
            if let Some(g) = glyph {
                icon(&p, pos2(tx + 7.0, r.center().y), 13.0, g, if sel { pal.accent } else { col });
                tx += 20.0;
            }
            p.text(pos2(tx, r.center().y), Align2::LEFT_CENTER, *label, font.clone(), col);
            if sel {
                let ur = Rect::from_min_size(pos2(left, r.bottom() - 1.5), vec2(w - 16.0, 2.0));
                p.rect_filled(ur, CornerRadius::same(1), pal.accent);
            }
            if resp.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() && i != active {
                picked = Some(i);
            }
            x += w + 4.0;
        }
        picked
    }

    /// Модальное окно «Сменить стиль»: выбор темы, переключатель Liquid Glass
    /// и настройки мягких панелей. Открывается поверх приложения, закрывается
    /// крестиком, кликом по затемнению или Esc.
    fn style_window(&mut self, ctx: &egui::Context) {
        if !self.style_window {
            return;
        }
        let pal = self.pal;
        let screen = ctx.screen_rect();
        let mut close = false;
        let mut pick_theme: Option<&'static str> = None;
        let mut toggle_glass: Option<bool> = None;
        let mut pick_color: Option<u8> = None;
        let mut set_matte: Option<u8> = None;
        let mut set_blur: Option<u8> = None;

        // Затемнение фона: клик мимо окна закрывает его.
        let mut backdrop_click = false;
        egui::Area::new(Id::new("style-backdrop"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let hit = ui.interact(screen, Id::new("style-backdrop-hit"), Sense::click());
                let dim: f32 = if pal.dark { 0.58 } else { 0.32 };
                ui.painter().rect_filled(
                    screen,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha((dim * 255.0).round() as u8),
                );
                if hit.clicked() {
                    backdrop_click = true;
                }
            });
        if backdrop_click || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.style_window = false;
            return;
        }

        let theme_id = self.store.state.theme.clone();
        let base = theme::palette(&theme_id);
        let glass_on = self.store.state.liquid_glass;
        let mono = base.mono;
        let cur_color = self.store.state.glass_color.min(10);
        let cur_matte = self.store.state.glass_matte.min(100);
        let cur_blur = self.store.state.glass_blur.min(100);

        // Плотные цвета диалога. В Liquid Glass палитра полупрозрачная, а рендерер
        // egui высветляет полупрозрачные светлые заливки, поэтому подложки и рамки
        // окна строятся только из непрозрачных цветов.
        let txt = opaque(pal.text);
        let txt2 = opaque(pal.text2);
        let txt3 = opaque(pal.text3);
        let dlg_bg = mix(opaque(pal.surface2), opaque(pal.bg), 0.12);
        let sec_bg = mix(dlg_bg, txt, 0.032);
        let inset_bg = mix(dlg_bg, txt, 0.055);
        let hair = mix(dlg_bg, txt, 0.11);

        let win_w = (screen.width() - 48.0).clamp(360.0, 680.0);
        let pad = 22.0;
        // Внутренняя ширина: минус поля и hairline-рамка окна (1 px с каждой стороны).
        let inner_w = win_w - pad * 2.0 - 2.0;
        let max_scroll_h = (screen.height() - 128.0).clamp(240.0, 760.0);

        egui::Window::new("style-window")
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .order(Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .min_width(win_w)
            .max_width(win_w)
            // Стартовый размер с запасом по высоте: окно само сожмётся под контент,
            // а ScrollArea внутри получит достаточно места для измерения.
            .default_size(vec2(win_w, (screen.height() - 80.0).max(280.0)))
            .frame(
                Frame::new()
                    .fill(dlg_bg)
                    .corner_radius(CornerRadius::same(18))
                    .inner_margin(Margin::same(22))
                    .stroke(Stroke::new(1.0_f32, pal.border_strong)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                ui.visuals_mut().clip_rect_margin = 0.0;
                ui.set_width(inner_w);
                let p = ui.painter().clone();

                // ---------- Шапка окна
                let (head, _) = ui.allocate_exact_size(vec2(inner_w, 50.0), Sense::hover());
                let hx = head.left();
                let hy = head.top();
                p.text(pos2(hx, hy + 12.0), Align2::LEFT_CENTER, "Сменить стиль", f_bold(19.0), txt);
                p.text(
                    pos2(hx, hy + 33.0),
                    Align2::LEFT_CENTER,
                    "Тема оформления, Liquid Glass и мягкие панели",
                    f_rg(12.5),
                    txt2,
                );
                let close_r = Rect::from_min_size(pos2(head.right() - 32.0, hy + 2.0), vec2(32.0, 32.0));
                let close_resp = ui.interact(close_r, Id::new("style-close"), Sense::click());
                let chov = ctx.animate_bool_with_time(Id::new("style-close-hv"), close_resp.hovered(), 0.12);
                if chov > 0.01 {
                    p.rect_filled(close_r, CornerRadius::same(16), mix(dlg_bg, txt, 0.07 * chov));
                }
                icon(&p, close_r.center(), 15.0, IC_CLOSE, mix(txt2, txt, chov));
                if close_resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if close_resp.clicked() {
                    close = true;
                }
                let div_y = hy + 50.0;
                p.line_segment(
                    [pos2(hx, div_y), pos2(head.right(), div_y)],
                    Stroke::new(1.0_f32, hair),
                );

                // ---------- Содержимое окна
                ScrollArea::vertical()
                    .id_salt("style-window-scroll")
                    .max_height(max_scroll_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.set_width(inner_w);
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        ui.add_space(12.0);

                        // ---- Тема: заголовок раздела и текущий выбор
                        let cur = THEMES
                            .iter()
                            .find(|(id, _, _)| *id == theme_id)
                            .copied()
                            .unwrap_or(THEMES[0]);
                        let (lbl_r, _) = ui.allocate_exact_size(vec2(inner_w, 18.0), Sense::hover());
                        let lp = ui.painter().clone();
                        lp.text(
                            pos2(lbl_r.left() + 2.0, lbl_r.center().y),
                            Align2::LEFT_CENTER,
                            "Тема",
                            f_sb(11.5),
                            txt2,
                        );
                        lp.text(
                            pos2(lbl_r.right() - 2.0, lbl_r.center().y),
                            Align2::RIGHT_CENTER,
                            format!("{} · {}", cur.1, cur.2),
                            f_rg(11.5),
                            txt3,
                        );
                        ui.add_space(6.0);

                        // ---- Сетка карточек тем (3 колонки в широком окне, 2 в узком)
                        let gap = 8.0;
                        let cols: usize = if inner_w >= 500.0 { 3 } else { 2 };
                        let cw = (inner_w - gap * (cols as f32 - 1.0)) / cols as f32;
                        let ch = 88.0;
                        let rows = (THEMES.len() + cols - 1) / cols;
                        let grid_h = rows as f32 * ch + rows.saturating_sub(1) as f32 * gap;
                        let (grid, _) = ui.allocate_exact_size(vec2(inner_w, grid_h), Sense::hover());
                        let gp = ui.painter().clone();
                        for (i, (id, name, _desc)) in THEMES.iter().enumerate() {
                            let col = i % cols;
                            let row = i / cols;
                            let r = Rect::from_min_size(
                                pos2(
                                    grid.left() + col as f32 * (cw + gap),
                                    grid.top() + row as f32 * (ch + gap),
                                ),
                                vec2(cw, ch),
                            );
                            let resp = ui.interact(r, Id::new(("style-card", *id)), Sense::click());
                            let hv = ui
                                .ctx()
                                .animate_bool_with_time(Id::new(("style-card-hv", *id)), resp.hovered(), 0.14);
                            let selected = theme_id == *id;
                            let tp = theme::palette(id);
                            let border = if selected { tp.accent } else { mix(tp.border, tp.border_strong, hv) };
                            let fill = mix(tp.bg, tp.text, 0.035 * hv);
                            gp.rect(
                                r,
                                CornerRadius::same(12),
                                fill,
                                Stroke::new(if selected { 1.8 } else { 1.0_f32 }, border),
                                StrokeKind::Inside,
                            );
                            // Миниатюра окна: шапка, строка заголовка и дорожка плеера.
                            let mw = Rect::from_min_size(
                                pos2(r.left() + 10.0, r.top() + 8.0),
                                vec2(r.width() - 20.0, 40.0),
                            );
                            gp.rect(
                                mw,
                                CornerRadius::same(7),
                                tp.surface,
                                Stroke::new(1.0_f32, tp.border),
                                StrokeKind::Inside,
                            );
                            gp.circle_filled(pos2(mw.left() + 11.0, mw.top() + 10.5), 2.6, tp.accent);
                            gp.rect_filled(
                                Rect::from_min_size(pos2(mw.left() + 18.0, mw.top() + 8.0), vec2(26.0, 5.0)),
                                CornerRadius::same(2),
                                tp.text2,
                            );
                            gp.rect_filled(
                                Rect::from_min_size(
                                    pos2(mw.left() + 10.0, mw.top() + 19.0),
                                    vec2((mw.width() * 0.46).clamp(28.0, 120.0), 6.5),
                                ),
                                CornerRadius::same(3),
                                tp.text,
                            );
                            let track_w = (mw.width() - 20.0).max(10.0);
                            gp.rect_filled(
                                Rect::from_min_size(pos2(mw.left() + 10.0, mw.top() + 31.0), vec2(track_w, 4.0)),
                                CornerRadius::same(2),
                                tp.track,
                            );
                            gp.rect_filled(
                                Rect::from_min_size(
                                    pos2(mw.left() + 10.0, mw.top() + 31.0),
                                    vec2(track_w * 0.58, 4.0),
                                ),
                                CornerRadius::same(2),
                                tp.accent,
                            );
                            // Название и тип темы
                            let name_font = f_sb(13.0);
                            let kind = if tp.dark { "Тёмная" } else { "Светлая" };
                            let name_fit = ellipsize(ui, name, &name_font, (r.width() - 24.0 - 52.0).max(30.0));
                            gp.text(
                                pos2(r.left() + 12.0, r.bottom() - 16.0),
                                Align2::LEFT_CENTER,
                                name_fit,
                                name_font,
                                tp.text,
                            );
                            gp.text(
                                pos2(r.right() - 12.0, r.bottom() - 16.0),
                                Align2::RIGHT_CENTER,
                                kind,
                                f_rg(11.0),
                                tp.text2,
                            );
                            if selected {
                                let c = pos2(r.right() - 16.0, r.top() + 16.0);
                                gp.circle_filled(c, 9.5, tp.surface);
                                gp.circle_filled(c, 7.5, tp.accent);
                                icon(&gp, c, 8.5, IC_CHECK, tp.on_accent);
                            }
                            if resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if resp.clicked() && !selected {
                                pick_theme = Some(id);
                            }
                        }

                        // ---- Liquid Glass и его настройки
                        ui.add_space(12.0);
                        let lg_pad = 14.0;
                        let pw = inner_w - lg_pad * 2.0;
                        Frame::new()
                            .fill(sec_bg)
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::same(14))
                            .stroke(Stroke::new(1.0_f32, hair))
                            .show(ui, |ui| {
                                ui.set_width(pw);
                                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Liquid Glass").font(f_sb(15.0)).color(txt));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let mut on = glass_on;
                                        let clicked = toggle_switch_sized(
                                            ui,
                                            Id::new("style-glass-toggle"),
                                            &pal,
                                            &mut on,
                                            48.0,
                                            26.0,
                                        );
                                        if clicked || on != glass_on {
                                            toggle_glass = Some(on);
                                        }
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new(if glass_on { "Вкл" } else { "Выкл" })
                                                .font(f_sb(12.0))
                                                .color(if glass_on { txt } else { txt2 }),
                                        );
                                    });
                                });
                                ui.add_space(4.0);
                                ui.add(
                                    Label::new(
                                        RichText::new(
                                            "Мягкие полупрозрачные панели, сквозь которые виден фон окна. Сочетаются с картинкой на фоне и работают во всех темах.",
                                        )
                                        .font(f_rg(12.0))
                                        .color(txt2),
                                    )
                                    .wrap(),
                                );

                                if glass_on {
                                    ui.add_space(10.0);
                                    let (sep_r, _) = ui.allocate_exact_size(vec2(pw, 1.0), Sense::hover());
                                    ui.painter().rect_filled(sep_r, CornerRadius::ZERO, hair);
                                    ui.add_space(10.0);

                                    if mono {
                                        // Чёрно-белым темам цветной оттенок стекла не положен.
                                        Frame::new()
                                            .fill(inset_bg)
                                            .corner_radius(CornerRadius::same(10))
                                            .inner_margin(Margin::same(11))
                                            .stroke(Stroke::new(1.0_f32, mix(inset_bg, txt, 0.07)))
                                            .show(ui, |ui| {
                                                ui.set_width(pw - 22.0);
                                                ui.spacing_mut().item_spacing = vec2(0.0, 3.0);
                                                ui.label(
                                                    RichText::new("Чёрно-белое стекло")
                                                        .font(f_sb(12.5))
                                                        .color(txt),
                                                );
                                                ui.add(
                                                    Label::new(
                                                        RichText::new(
                                                            "«Тёмная» и «Светлая» остаются строго чёрно-белыми: стекло получает нейтральные серые панели и чёрно-белый акцент, без цветного оттенка.",
                                                        )
                                                        .font(f_rg(11.5))
                                                        .color(txt2),
                                                    )
                                                    .wrap(),
                                                );
                                            });
                                        ui.add_space(10.0);
                                    } else {
                                        ui.label(
                                            RichText::new("Оттенок стекла").font(f_sb(12.5)).color(txt),
                                        );
                                        ui.add_space(5.0);
                                        let chip_gap = 6.0;
                                        let chip_h = 28.0;
                                        // В широком окне — по шесть оттенков в ряд (6 + 5),
                                        // чтобы «Стандарт» не оставался один на третьей строке.
                                        let chip_cols: f32 = if pw >= 560.0 { 6.0 } else { 5.0 };
                                        let chip_w = ((pw - (chip_cols - 1.0) * chip_gap) / chip_cols)
                                            .clamp(86.0, 116.0);
                                        // Точка «Стандарта» показывает фактический акцент
                                        // при текущей выразительности.
                                        let std_dot = theme::liquid_glass(base, 10, 0, cur_blur).accent;
                                        let swatch = |ui: &mut Ui,
                                                      index: u8,
                                                      name: &str,
                                                      color: Color32,
                                                      selected: bool|
                                         -> bool {
                                            let (rect, response) =
                                                ui.allocate_exact_size(vec2(chip_w, chip_h), Sense::click());
                                            if !ui.is_rect_visible(rect) {
                                                return false;
                                            }
                                            let hv = ui.ctx().animate_bool_with_time(
                                                Id::new(("style-swatch-hv", index)),
                                                response.hovered(),
                                                0.14,
                                            );
                                            let painter = ui.painter().clone();
                                            let strong = if pal.dark {
                                                color
                                            } else {
                                                theme::readable_accent(color, txt)
                                            };
                                            let fill = if selected {
                                                mix(sec_bg, strong, if pal.dark { 0.20 } else { 0.14 })
                                            } else {
                                                mix(sec_bg, txt, 0.05 * hv)
                                            };
                                            painter.rect_filled(rect, CornerRadius::same(8), fill);
                                            let stroke = if selected {
                                                mix(sec_bg, strong, 0.85)
                                            } else {
                                                mix(sec_bg, txt, 0.10 + 0.07 * hv)
                                            };
                                            painter.rect(
                                                rect,
                                                CornerRadius::same(8),
                                                Color32::TRANSPARENT,
                                                Stroke::new(1.0_f32, stroke),
                                                StrokeKind::Inside,
                                            );
                                            painter.circle_filled(
                                                pos2(rect.left() + 14.0, rect.center().y),
                                                5.0,
                                                color,
                                            );
                                            painter.text(
                                                pos2(rect.left() + 25.0, rect.center().y),
                                                Align2::LEFT_CENTER,
                                                name,
                                                f_sb(11.5),
                                                if selected { txt } else { txt2 },
                                            );
                                            if selected {
                                                icon(
                                                    &painter,
                                                    pos2(rect.right() - 12.0, rect.center().y),
                                                    10.0,
                                                    IC_CHECK,
                                                    strong,
                                                );
                                            }
                                            if response.hovered() {
                                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                            }
                                            response.clicked() && !selected
                                        };
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = vec2(chip_gap, 5.0);
                                            for (index, (name, value)) in theme::GLASS_SWATCHES.iter().enumerate() {
                                                let idx = index as u8;
                                                let selected = cur_color == idx;
                                                let color = theme::hex(*value);
                                                if swatch(ui, idx, name, color, selected) {
                                                    pick_color = Some(idx);
                                                }
                                            }
                                            let selected = cur_color >= 10;
                                            if swatch(ui, 10, "Стандарт", std_dot, selected) {
                                                pick_color = Some(10);
                                            }
                                        });
                                        ui.add_space(10.0);
                                    }

                                    // Ползунки: в широком окне — в два столбца, в узком — друг под другом.
                                    // Раскладка ручная: каждый столбец рисуется в своём прямоугольнике
                                    // и не может растянуть окно.
                                    let two_cols = pw >= 360.0;
                                    let col_w = if two_cols { (pw - 14.0) / 2.0 } else { pw };
                                    let row_h = 74.0;
                                    let total_h = if two_cols { row_h } else { row_h * 2.0 + 10.0 };
                                    let (sliders_r, _) =
                                        ui.allocate_exact_size(vec2(pw, total_h), Sense::hover());
                                    let sp = ui.painter().clone();
                                    let draw_slider_col =
                                        |ui: &mut Ui,
                                         col: Rect,
                                         label: &str,
                                         value: u8,
                                         salt: &str,
                                         hint: &str|
                                         -> u8 {
                                            let x0 = col.left();
                                            let w = col.width();
                                            sp.text(
                                                pos2(x0, col.top() + 9.0),
                                                Align2::LEFT_CENTER,
                                                label,
                                                f_sb(12.5),
                                                txt,
                                            );
                                            sp.text(
                                                pos2(x0 + w, col.top() + 9.0),
                                                Align2::RIGHT_CENTER,
                                                format!("{}%", value),
                                                f_sb(12.0),
                                                pal.accent,
                                            );
                                            let srect = Rect::from_min_size(
                                                pos2(x0, col.top() + 22.0),
                                                vec2(w, 22.0),
                                            );
                                            let (resp, frac) = draw_slider(
                                                ui,
                                                &pal,
                                                Id::new(salt),
                                                srect,
                                                value as f32 / 100.0,
                                                true,
                                            );
                                            let mut out = value;
                                            if resp.dragged() || resp.drag_stopped() || resp.clicked() {
                                                out = (frac * 100.0).round().clamp(0.0, 100.0) as u8;
                                            }
                                            let gal = sp.layout(hint.to_string(), f_rg(11.0), txt2, w);
                                            sp.galley(pos2(x0, col.top() + 50.0), gal, txt2);
                                            out
                                        };
                                    let c1 = Rect::from_min_size(sliders_r.left_top(), vec2(col_w, row_h));
                                    let c2 = if two_cols {
                                        Rect::from_min_size(
                                            pos2(sliders_r.left() + col_w + 14.0, sliders_r.top()),
                                            vec2(col_w, row_h),
                                        )
                                    } else {
                                        Rect::from_min_size(
                                            pos2(sliders_r.left(), sliders_r.top() + row_h + 10.0),
                                            vec2(col_w, row_h),
                                        )
                                    };
                                    let m = draw_slider_col(
                                        ui,
                                        c1,
                                        "Матовость",
                                        cur_matte,
                                        "style-glass-matte",
                                        "Плотнее и матовее панели — фон меньше просвечивает.",
                                    );
                                    if m != cur_matte {
                                        set_matte = Some(m);
                                    }
                                    let express_hint = if mono {
                                        "Контрастнее стеклянные панели — без цветного оттенка."
                                    } else {
                                        "Насыщеннее оттенок стекла и акцентов."
                                    };
                                    let b = draw_slider_col(
                                        ui,
                                        c2,
                                        "Выразительность",
                                        cur_blur,
                                        "style-glass-blur",
                                        express_hint,
                                    );
                                    if b != cur_blur {
                                        set_blur = Some(b);
                                    }
                                }
                            });

                        ui.add_space(10.0);
                        let (note_r, _) = ui.allocate_exact_size(vec2(inner_w, 16.0), Sense::hover());
                        ui.painter().text(
                            pos2(note_r.center().x, note_r.center().y),
                            Align2::CENTER_CENTER,
                            "Изменения применяются сразу и сохраняются автоматически",
                            f_rg(11.0),
                            txt3,
                        );
                        ui.add_space(2.0);
                    });
            });

        if close {
            self.style_window = false;
        }
        let mut changed = false;
        if let Some(id) = pick_theme {
            if self.store.state.theme != id {
                self.store.state.theme = id.to_string();
                changed = true;
            }
        }
        if let Some(on) = toggle_glass {
            if self.store.state.liquid_glass != on {
                self.store.state.liquid_glass = on;
                changed = true;
            }
        }
        if let Some(c) = pick_color {
            if self.store.state.glass_color != c {
                self.store.state.glass_color = c;
                changed = true;
            }
        }
        if let Some(m) = set_matte {
            if self.store.state.glass_matte != m {
                self.store.state.glass_matte = m;
                changed = true;
            }
        }
        if let Some(b) = set_blur {
            if self.store.state.glass_blur != b {
                self.store.state.glass_blur = b;
                changed = true;
            }
        }
        if changed {
            self.store.save();
            ctx.request_repaint();
        }
    }


    fn settings_tabs(&mut self, ui: &mut Ui) {
        let labels: Vec<&str> = SettingsTab::ALL.iter().map(|t| t.label()).collect();
        let glyphs: Vec<&str> = SettingsTab::ALL.iter().map(|t| t.glyph()).collect();
        let active = self.settings_tab.index();
        if let Some(i) = Self::glass_segments(ui, &self.pal, "settings-tabs", &labels, Some(&glyphs), active, 780.0) {
            self.settings_tab = SettingsTab::ALL[i];
        }
    }

    fn library_tabs(&mut self, ui: &mut Ui, active: usize) {
        let labels = ["Обзор", "Мне нравится", "Недавние", "Локальные файлы"];
        if let Some(i) = Self::glass_segments(ui, &self.pal, "library-tabs", &labels, None, active, 720.0) {
            let v = [View::Library, View::Liked, View::Recent, View::Local][i];
            self.go(v);
        }
        ui.add_space(4.0);
    }

    fn view_settings(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let sub = match self.settings_tab {
            SettingsTab::Appearance => "Тема оформления, фон окна и Discord Rich Presence",
            SettingsTab::Integrations => "Яндекс Музыка, VK Музыка и Spotify — подключение и синхронизация",
            SettingsTab::Updates => "Проверка обновлений и история версий Tishora",
            SettingsTab::About => "Где хранятся данные, и информация о приложении",
        };
        page_head(ui, &pal, "Настройки", self.settings_tab.label(), sub);
        self.settings_tabs(ui);
        ui.add_space(14.0);
        match self.settings_tab {
            SettingsTab::Appearance => self.settings_appearance(ui),
            SettingsTab::Integrations => self.settings_integrations(ui),
            SettingsTab::Updates => self.settings_updates(ui),
            SettingsTab::About => self.settings_about(ui),
        }
    }

    fn settings_appearance(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let mut bg_changed = false;

        // ---------------- Оформление: сводка текущего стиля и вход в окно «Сменить стиль»
        let theme_id = self.store.state.theme.clone();
        let base = theme::palette(&theme_id);
        let cur = THEMES
            .iter()
            .find(|(id, _, _)| *id == theme_id)
            .copied()
            .unwrap_or(THEMES[0]);
        let style_name = if self.store.state.liquid_glass { "Liquid Glass" } else { "Плотные панели" };
        let heading = format!("{} · {}", cur.1, style_name);
        let detail = if self.store.state.liquid_glass && !base.mono {
            let tint = theme::GLASS_SWATCHES
                .get(self.store.state.glass_color.min(10) as usize)
                .map(|(n, _)| *n)
                .unwrap_or("акцент темы");
            format!("{}. Мягкие полупрозрачные панели, оттенок стекла — {}.", cur.2, tint)
        } else if self.store.state.liquid_glass {
            format!(
                "{}. Мягкие нейтральные панели без цветного оттенка: тема остаётся чёрно-белой.",
                cur.2
            )
        } else {
            format!("{}. Ровные непрозрачные панели без просвечивания фона.", cur.2)
        };
        section_head(
            ui,
            &pal,
            "Тема и панели",
            Some("Текущий стиль и переход к смене темы"),
            None,
        );
        glass_card(ui, &pal, 14, 0.0, 18, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let w = ui.available_width();
            let (row, _) = ui.allocate_exact_size(vec2(w, 62.0), Sense::hover());
            let p = ui.painter().clone();
            // Мини-превью текущей темы: фон, панель, акцент и дорожка.
            let prev = Rect::from_min_size(pos2(row.left(), row.center().y - 27.0), vec2(78.0, 54.0));
            p.rect(
                prev,
                CornerRadius::same(10),
                base.bg,
                Stroke::new(1.0_f32, base.border),
                StrokeKind::Inside,
            );
            let inner = Rect::from_min_size(
                pos2(prev.left() + 8.0, prev.top() + 8.0),
                vec2(prev.width() - 16.0, prev.height() - 16.0),
            );
            p.rect(
                inner,
                CornerRadius::same(6),
                base.surface,
                Stroke::new(1.0_f32, base.border),
                StrokeKind::Inside,
            );
            p.circle_filled(pos2(inner.left() + 9.0, inner.top() + 9.0), 3.0, base.accent);
            p.rect_filled(
                Rect::from_min_size(pos2(inner.left() + 16.0, inner.top() + 6.5), vec2(20.0, 5.0)),
                CornerRadius::same(2),
                base.text2,
            );
            let ptw = (inner.width() - 16.0).max(8.0);
            p.rect_filled(
                Rect::from_min_size(pos2(inner.left() + 8.0, inner.bottom() - 11.0), vec2(ptw, 4.0)),
                CornerRadius::same(2),
                base.track,
            );
            p.rect_filled(
                Rect::from_min_size(pos2(inner.left() + 8.0, inner.bottom() - 11.0), vec2(ptw * 0.55, 4.0)),
                CornerRadius::same(2),
                base.accent,
            );
            // Кнопка открытия окна стилей — справа.
            let bf = f_sb(13.0);
            let bw = text_w(ui, "Сменить стиль", bf) + 22.0 + 32.0;
            let brect = Rect::from_min_size(pos2(row.right() - bw, row.center().y - 17.0), vec2(bw, 34.0));
            if paint_btn(
                ui,
                &pal,
                Id::new("open-style-window"),
                brect,
                "Сменить стиль",
                Some(IC_PALETTE),
                BK::Primary,
                true,
                13.0,
                8,
            )
            .clicked()
            {
                self.style_window = true;
            }
            // Заголовок и пояснение между превью и кнопкой.
            let tx = prev.right() + 16.0;
            let tw = (brect.left() - 16.0 - tx).max(120.0);
            let head_font = f_sb(15.5);
            let head_fit = ellipsize(ui, &heading, &head_font, tw);
            p.text(pos2(tx, row.center().y - 13.0), Align2::LEFT_CENTER, head_fit, head_font, pal.text);
            let dgal = p.layout(detail.clone(), f_rg(12.0), pal.text2, tw);
            let dh = dgal.size().y;
            let dy = (row.center().y + 3.0 - (dh - 16.0) * 0.5).min(row.bottom() - dh - 1.0);
            p.galley(pos2(tx, dy), dgal, pal.text2);
        });
        ui.add_space(14.0);
        // ---------------- Фон окна
        glass_card(ui, &pal, 14, 0.0, 18, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Фон окна").font(f_sb(15.5)).color(pal.text));
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("PNG · JPEG · WebP · BMP · GIF").font(f_rg(11.0)).color(text3(&pal)));
                });
            });
            ui.add(
                Label::new(
                    RichText::new(
                        "Своя картинка на фоне приложения. Панели становятся полупрозрачными, а затемнение помогает тексту оставаться читаемым.",
                    )
                    .font(f_rg(12.5))
                    .color(pal.text2),
                )
                .wrap(),
            );
            ui.add_space(4.0);

            // Превью и путь к файлу
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
            let p = ui.painter().clone();
            let thumb = Rect::from_min_size(row.min, vec2(92.0, 56.0));
            p.rect_filled(thumb, CornerRadius::same(8), mix(pal.surface2, pal.bg, 0.35));
            if let Some(tex) = &self.bg_tex {
                let size = tex.size_vec2();
                let img_aspect = size.x / size.y.max(1.0);
                let box_aspect = thumb.width() / thumb.height();
                let uv = if img_aspect > box_aspect {
                    let w = box_aspect / img_aspect;
                    let m = (1.0 - w) * 0.5;
                    Rect::from_min_max(pos2(m, 0.0), pos2(1.0 - m, 1.0))
                } else {
                    let h = img_aspect / box_aspect;
                    let m = (1.0 - h) * 0.5;
                    Rect::from_min_max(pos2(0.0, m), pos2(1.0, 1.0 - m))
                };
                p.with_clip_rect(thumb).image(tex.id(), thumb, uv, Color32::WHITE);
            } else {
                icon(&p, thumb.center(), 18.0, IC_FOLDER, text3(&pal));
            }
            p.rect(
                thumb,
                CornerRadius::same(8),
                Color32::TRANSPARENT,
                Stroke::new(1.0_f32, pal.border),
                StrokeKind::Inside,
            );
            let path = self.store.state.bg_image.trim();
            let (line1, line2, c1, c2) = if path.is_empty() {
                ("Картинка не выбрана".to_string(), "Нажмите «Выбрать картинку», чтобы добавить свою.".to_string(), pal.text, pal.text2)
            } else {
                let fname = std::path::Path::new(path)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.to_string());
                (fname, path.to_string(), pal.text, pal.text2)
            };
            let tx = thumb.right() + 14.0;
            let tw = (row.right() - tx - 4.0).max(60.0);
            p.text(
                pos2(tx, thumb.center().y - 10.0),
                Align2::LEFT_CENTER,
                ellipsize(ui, &line1, &f_sb(13.0), tw),
                f_sb(13.0),
                c1,
            );
            p.text(
                pos2(tx, thumb.center().y + 10.0),
                Align2::LEFT_CENTER,
                ellipsize(ui, &line2, &f_rg(11.5), tw),
                f_rg(11.5),
                c2,
            );

            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                if inline_btn(
                    ui,
                    &pal,
                    Id::new("bg-pick"),
                    if self.store.state.bg_image.trim().is_empty() { "Выбрать картинку" } else { "Заменить картинку" },
                    Some(IC_FOLDER),
                    BK::Glass,
                    true,
                ) {
                    if let Some(file) = rfd::FileDialog::new()
                        .set_title("Выберите картинку для фона")
                        .add_filter("Изображения", &["png", "jpg", "jpeg", "webp", "bmp", "gif"])
                        .pick_file()
                    {
                        self.store.state.bg_image = file.to_string_lossy().to_string();
                        self.store.save();
                        bg_changed = true;
                    }
                }
                if !self.store.state.bg_image.trim().is_empty()
                    && inline_btn(ui, &pal, Id::new("bg-clear"), "Убрать", Some(IC_TRASH), BK::Ghost, true)
                {
                    self.store.state.bg_image.clear();
                    self.store.save();
                    bg_changed = true;
                }
            });
            if !self.bg_tex_error.is_empty() {
                ui.label(
                    RichText::new(&self.bg_tex_error)
                        .font(f_rg(12.0))
                        .color(hex_red(&pal)),
                );
            }

            // Затемнение фоновой картинки
            let old_dim = self.store.state.bg_dim.min(100);
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Затемнение фона").font(f_sb(12.5)).color(pal.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("{}%", old_dim)).font(f_sb(12.0)).color(pal.accent));
                });
            });
            let slider_rect = ui.allocate_space(vec2(ui.available_width(), 22.0)).1;
            let (resp, frac) = draw_slider(ui, &pal, Id::new("bg-dim-slider"), slider_rect, old_dim as f32 / 100.0, true);
            if resp.dragged() || resp.drag_stopped() || resp.clicked() {
                let new_dim = (frac * 100.0).round().clamp(0.0, 100.0) as u8;
                if new_dim != old_dim {
                    self.store.state.bg_dim = new_dim;
                    self.store.save();
                }
            }
            ui.label(
                RichText::new("0% — картинка яркая, 100% — почти скрыта затемнением.")
                    .font(f_rg(11.5))
                    .color(pal.text2),
            );
        });
        if bg_changed {
            self.sync_bg_image(ui.ctx());
        }
        ui.add_space(14.0);

        // ---------------- Discord RPC: только название и переключатель.
        glass_card(ui, &pal, 14, 0.0, 18, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Discord RPC").font(f_sb(15.5)).color(pal.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut on = self.store.state.discord_rpc;
                    if toggle_switch(ui, Id::new("discord-rpc-toggle"), &pal, &mut on) {
                        self.store.state.discord_rpc = on;
                        self.store.save();
                    }
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(if self.store.state.discord_rpc { "Вкл" } else { "Выкл" })
                            .font(f_rg(12.5))
                            .color(if self.store.state.discord_rpc { pal.text } else { pal.text2 }),
                    );
                });
            });
            if self.store.state.discord_rpc {
                let status = self.discord.status();
                let line = match status {
                    discord::Status::Disabled => "Подключаемся к Discord…".to_string(),
                    _ => status.text_ru(),
                };
                let color = if status.is_problem() {
                    hex_red(&pal)
                } else if status.is_connected() {
                    pal.accent
                } else {
                    pal.text2
                };
                ui.add(Label::new(RichText::new(line).font(f_rg(12.0)).color(color)).wrap());
                ui.ctx().request_repaint_after(Duration::from_millis(700));
            }
        });
    }

    fn settings_updates(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        // Обновления
        glass_card(ui, &pal, 16, 0.0, 18, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            ui.label(RichText::new("Обновления").font(f_sb(16.0)).color(pal.text));
            if cfg!(windows) {
                ui.add(
                    Label::new(
                        RichText::new(format!("Установлена версия {} (Rust, без WebView-движка).", APP_VERSION))
                            .font(f_rg(12.5))
                            .color(pal.text2),
                    )
                    .wrap(),
                );
                let status = if self.update.checking {
                    "Проверяем обновления…".to_string()
                } else if let Some(info) = &self.update.info {
                    format!("Доступна версия {}.", info.version)
                } else if let Some(err) = self.update.error.clone() {
                    err
                } else if self.update.last_checked.is_some() {
                    format!("У вас последняя версия — {}.", APP_VERSION)
                } else {
                    "Проверка обновлений ещё не выполнялась.".to_string()
                };
                ui.label(RichText::new(status).font(f_rg(13.5)).color(pal.text));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let busy = self.update.checking;
                    if inline_btn(
                        ui,
                        &pal,
                        Id::new("set-check-upd"),
                        if busy { "Проверка…" } else { "Проверить обновления" },
                        Some(IC_SYNC),
                        BK::Primary,
                        !busy,
                    ) {
                        self.check_update_async(true);
                    }
                    if let Some(info) = self.update.info.clone() {
                        if inline_btn(
                            ui,
                            &pal,
                            Id::new("set-upd-open"),
                            &format!("Обновить до {}", info.version),
                            Some(IC_DOWNLOAD),
                            BK::Glass,
                            true,
                        ) {
                            self.update_dialog = true;
                        }
                    }
                });
            } else {
                ui.add(
                    Label::new(
                        RichText::new(format!("Установлена версия {} (Rust, egui, без WebView-движка).", APP_VERSION))
                            .font(f_rg(12.5))
                            .color(pal.text2),
                    )
                    .wrap(),
                );
                ui.add(
                    Label::new(
                        RichText::new("В Linux-версии встроенное автообновление отключено: новая версия приходит из pacman-пакета. Обновите Tishora командой «sudo pacman -Syu» или скачайте свежий пакет на странице выпусков.")
                            .font(f_rg(13.0))
                            .color(pal.text),
                    )
                    .wrap(),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if inline_btn(ui, &pal, Id::new("set-linux-pkg"), "Скачать пакет", Some(IC_DOWNLOAD), BK::Primary, true) {
                        let _ = webbrowser::open(UPDATE_RELEASES_URL);
                    }
                    if inline_btn(ui, &pal, Id::new("set-linux-site"), "Сайт Tishora", Some(IC_EXTERNAL), BK::Ghost, true) {
                        let _ = webbrowser::open(SITE_URL);
                    }
                });
            }
        });
        ui.add_space(14.0);

        // Доступное обновление — заметная стеклянная плашка
        if let Some(info) = self.update.info.clone() {
            let mut open_dialog = false;
            glass_card(ui, &pal, 16, 0.10, 16, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("Доступна версия {}", info.version)).font(f_sb(15.0)).color(pal.text));
                        ui.add(
                            Label::new(
                                RichText::new("Нажмите «Обновить» — Tishora скачает, проверит и установит новую версию сама.")
                                    .font(f_rg(12.5))
                                    .color(pal.text2),
                            )
                            .wrap(),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = format!("Обновить до {}", info.version);
                        let bw = 15.0 + 7.0 + text_w(ui, &label, f_sb(13.0)) + 38.0;
                        let (r, _) = ui.allocate_exact_size(vec2(bw, 38.0), Sense::hover());
                        if paint_btn(ui, &pal, Id::new("ver-update"), r, &label, Some(IC_DOWNLOAD), BK::Primary, true, 13.0, 10).clicked() {
                            open_dialog = true;
                        }
                    });
                });
            });
            if open_dialog {
                self.update_dialog = true;
            }
            ui.add_space(14.0);
        }

        // История версий
        section_head(ui, &pal, "История версий", Some("Коротко о том, что изменилось в Tishora"), None);
        for rel in CHANGELOG {
            let current = rel.version == APP_VERSION;
            glass_card(ui, &pal, 16, if current { 0.05 } else { 0.0 }, 18, |ui| {
                let w = ui.available_width();
                ui.spacing_mut().item_spacing = vec2(8.0, 5.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(rel.version).font(f_bold(18.0)).color(pal.text));
                    if current {
                        inline_pill(ui, &pal, "Сейчас", true, Some(IC_CHECK));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(rel.date).font(f_rg(12.5)).color(text3(&pal)));
                    });
                });
                ui.label(RichText::new(rel.title).font(f_sb(15.5)).color(mix(pal.accent, pal.text, 0.45)));
                let sum_h = measure_h(ui, rel.summary, f_rg(13.0), w);
                let (sr, _) = ui.allocate_exact_size(vec2(w, sum_h), Sense::hover());
                paragraph(ui, sr.min, w, rel.summary, f_rg(13.0), pal.text2);
                ui.add_space(3.0);
                for ch in rel.changes {
                    let ch_h = measure_h(ui, ch, f_rg(13.0), (w - 20.0).max(120.0));
                    let (cr, _) = ui.allocate_exact_size(vec2(w, ch_h), Sense::hover());
                    ui.painter().circle_filled(pos2(cr.left() + 5.0, cr.top() + 9.0), 2.5, pal.accent);
                    paragraph(ui, pos2(cr.left() + 18.0, cr.top()), w - 18.0, ch, f_rg(13.0), pal.text2);
                    ui.add_space(2.0);
                }
            });
            ui.add_space(14.0);
        }
    }

    fn settings_about(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        // Данные
        glass_card(ui, &pal, 16, 0.0, 18, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            ui.label(RichText::new("Данные").font(f_sb(16.0)).color(pal.text));
            let data_note = if cfg!(windows) {
                "Настройки, входы и библиотека хранятся локально в tishora.json. При первом запуске данные переносятся из прошлой версии автоматически, а локальные аудиофайлы снова добавляются в разделе «Библиотека → Локальные файлы» — они никуда не загружаются."
            } else {
                "Настройки, входы и библиотека хранятся локально в tishora.json (каталог ~/.config/tishora или $XDG_CONFIG_HOME/tishora). Локальные аудиофайлы добавляются в разделе «Библиотека → Локальные файлы» — они никуда не загружаются."
            };
            ui.add(
                Label::new(RichText::new(data_note).font(f_rg(12.5)).color(pal.text2))
                .wrap(),
            );
            ui.add(Label::new(RichText::new(data_dir_display()).monospace().size(12.0).color(pal.accent2)).selectable(true));
            ui.add_space(4.0);
            if inline_btn(ui, &pal, Id::new("set-open-data"), "Открыть папку с данными", Some(IC_FOLDER), BK::Glass, true) {
                open_folder_in_file_manager(&data_dir_display());
            }
        });
        ui.add_space(14.0);

        // О приложении
        glass_card(ui, &pal, 16, 0.0, 18, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            ui.horizontal(|ui| {
                draw_logo(ui.painter(), &self.logo_mark, Rect::from_min_size(ui.cursor().min, vec2(34.0, 34.0)), pal.text);
                ui.add_space(42.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("Tishora").font(f_bold(18.0)).color(pal.text));
                    ui.label(RichText::new(format!("Версия {} · Лицензия MIT", APP_VERSION)).font(f_rg(11.5)).color(text3(&pal)));
                });
            });
            let about_text = if cfg!(windows) {
                format!(
                    "Tishora {} — нативный музыкальный плеер для Windows (Rust, egui) и Android (Kotlin, Jetpack Compose). Яндекс Музыка, VK Музыка, Spotify и локальные файлы.",
                    APP_VERSION
                )
            } else {
                format!(
                    "Tishora {} — нативный музыкальный плеер для Windows, Linux (Rust, egui) и Android (Kotlin, Jetpack Compose). Яндекс Музыка, VK Музыка, Spotify и локальные файлы. Linux-версия ставится из pacman-пакета и обновляется вместе с системой.",
                    APP_VERSION
                )
            };
            ui.add(
                Label::new(RichText::new(about_text).font(f_rg(12.5)).color(pal.text2))
                .wrap(),
            );
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if inline_btn(ui, &pal, Id::new("set-github"), "GitHub", Some(IC_EXTERNAL), BK::Ghost, true) {
                    let _ = webbrowser::open("https://github.com/qpepmep/Tishora");
                }
                if inline_btn(ui, &pal, Id::new("set-releases"), "Выпуски", Some(IC_DOWNLOAD), BK::Ghost, true) {
                    let _ = webbrowser::open(UPDATE_RELEASES_URL);
                }
                if inline_btn(ui, &pal, Id::new("set-site"), "Сайт", Some(IC_EXTERNAL), BK::Ghost, true) {
                    let _ = webbrowser::open(SITE_URL);
                }
            });
        });
    }
}

/// Открывает каталог в системном файловом менеджере: Проводник на Windows,
/// `xdg-open` (Freedesktop) на Linux и других Unix-системах.
fn open_folder_in_file_manager(path: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}

// ------------------------------------------------------------------ экран «Сейчас играет»

impl TishoraApp {
    fn close_now_playing(&mut self, ctx: &egui::Context) {
        self.now_playing = false;
        self.queue_open = false;
        if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        }
    }

    fn now_playing_ui(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let p = ui.painter().clone();
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        let w = full.width();
        let h = full.height();
        let track = self.now_track();
        let mut close = false;
        let mut go_settings = false;
        let mut open_ext: Option<String> = None;

        // ---------------- верхняя строка: свернуть, плашка, палитра, полный экран
        let top_cy = full.top() + 22.0 + 17.0;
        let collapse_r = Rect::from_min_size(pos2(full.left() + 36.0, top_cy - 17.0), vec2(34.0, 34.0));
        if icon_button(ui, Id::new("np-collapse"), collapse_r, IC_CHEV_D, 16.0, &pal, false, true).clicked() {
            close = true;
        }
        let pill_font = f_sb(12.5);
        let pill_text = "Сейчас играет";
        let pw = 14.0 + 6.0 + 7.0 + text_w(ui, pill_text, pill_font.clone()) + 14.0;
        let pill_r = Rect::from_center_size(pos2(full.center().x, top_cy), vec2(pw, 28.0));
        rrect(&p, pill_r, 8, pal.surface, pal.border);
        p.circle_filled(pos2(pill_r.left() + 17.0, top_cy), 3.0, pal.accent);
        p.text(
            pos2(pill_r.left() + 17.0 + 3.0 + 7.0, top_cy),
            Align2::LEFT_CENTER,
            pill_text,
            pill_font,
            pal.text2,
        );

        let fs_r = Rect::from_min_size(pos2(full.right() - 36.0 - 34.0, top_cy - 17.0), vec2(34.0, 34.0));
        let is_fs = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        if icon_button(ui, Id::new("np-full"), fs_r, IC_FULLSCREEN, 15.5, &pal, is_fs, true).clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!is_fs));
        }
        let pal_r = Rect::from_min_size(pos2(fs_r.left() - 6.0 - 34.0, top_cy - 17.0), vec2(34.0, 34.0));
        if icon_button(ui, Id::new("np-palette"), pal_r, IC_PALETTE, 16.0, &pal, false, true).clicked() {
            go_settings = true;
        }

        // ---------------- геометрия основной области
        let area_top = full.top() + 22.0 + 34.0 + 16.0;
        let area_bot = full.bottom() - 24.0;
        let area_h = (area_bot - area_top).max(200.0);
        let block_w = (w - 72.0).clamp(360.0, 1240.0);
        let bx0 = full.left() + (w - block_w) * 0.5;
        let gap = (block_w * 0.05).clamp(28.0, 76.0);
        let col0_w = (block_w - gap) * 0.45;
        let col1_w = block_w - gap - col0_w;
        let col1_x = bx0 + col0_w + gap;

        // ---------------- левая колонка: обложка и плашки
        let art_sz = (area_h * 0.49).clamp(210.0, 396.0).min(col0_w - 16.0);
        let left_total_h = art_sz + 14.0 + 24.0;
        let left_top = area_top + ((area_h - left_total_h) * 0.5).max(0.0);
        let art_x = bx0 + (col0_w - art_sz) * 0.5;
        let art_r = Rect::from_min_size(pos2(art_x, left_top), vec2(art_sz, art_sz));
        let (cov_url, tint, label, album, prov) = match &track {
            Some(t) => (
                t.cover.clone(),
                prov_tint(&pal, &t.provider),
                first_letter(&t.title),
                t.album.trim().to_string(),
                t.provider.clone(),
            ),
            None => (String::new(), Color32::TRANSPARENT, "@logo".to_string(), String::new(), String::new()),
        };
        self.draw_cover(&p, art_r, 14, &cov_url, tint, &label, pal.bg);
        // плашки под обложкой
        let chip_y = left_top + art_sz + 14.0;
        let chip_font = f_sb(11.5);
        let prov_disp = if prov.is_empty() { "Tishora".to_string() } else { prov_name(&prov).to_string() };
        let pw2 = text_w(ui, &prov_disp, f_rg(11.5));
        let album_disp = if album.is_empty() { "Сингл".to_string() } else { album.clone() };
        let album_fit_w = (col0_w - 30.0 - pw2).clamp(60.0, 260.0);
        let album_text = ellipsize(ui, &album_disp, &chip_font, album_fit_w);
        let aw = text_w(ui, &album_text, chip_font.clone()) + 18.0;
        let total_chips = aw + 12.0 + pw2;
        let mut chx = bx0 + (col0_w - total_chips) * 0.5;
        let ar = Rect::from_min_size(pos2(chx, chip_y), vec2(aw, 24.0));
        rrect(&p, ar, 6, pal.surface, pal.border);
        p.text(ar.center(), Align2::CENTER_CENTER, &album_text, chip_font, pal.text2);
        chx += aw + 12.0;
        p.text(pos2(chx, chip_y + 12.0), Align2::LEFT_CENTER, &prov_disp, f_rg(11.5), text3(&pal));

        // ---------------- правая колонка
        let t_title = track
            .as_ref()
            .map(|t| t.title.clone())
            .unwrap_or_else(|| "Ничего не играет".to_string());
        let t_artist = track
            .as_ref()
            .map(|t| t.artist.clone())
            .unwrap_or_else(|| "Включите трек из библиотеки".to_string());
        let eyebrow = match &track {
            Some(t) => prov_name(&t.provider).to_string(),
            None => "Tishora".to_string(),
        };
        let title_fs = (h * 0.060).clamp(28.0, 46.0);
        let title_font = f_bold(title_fs);
        let title_galley = p.layout(t_title.clone(), title_font, pal.text, col1_w);
        let title_h = title_galley.size().y;

        let info: Option<(&str, String, Option<String>)> = match &track {
            Some(t) => {
                if let Some(url) = t.external_url.clone().filter(|s| !s.trim().is_empty()) {
                    Some((IC_EXTERNAL, "Открыть в сервисе-источнике".to_string(), Some(url)))
                } else if !t.album.trim().is_empty() {
                    Some((IC_ALBUM, t.album.trim().to_string(), None))
                } else if t.provider == "local" || t.provider.is_empty() {
                    Some((IC_NOTE, "Локальный файл".to_string(), None))
                } else {
                    None
                }
            }
            None => None,
        };
        let info_h = if info.is_some() { 20.0 } else { 0.0 };
        let right_h = 18.0 + 8.0 + title_h + 6.0 + 30.0 + 10.0 + info_h + 28.0 + 44.0 + 14.0 + 56.0 + 22.0 + 38.0;
        let mut ry = area_top + ((area_h - right_h) * 0.5).max(0.0);

        // надзаголовок
        let eyebrow_fit = ellipsize(ui, &eyebrow, &f_sb(12.5), col1_w);
        p.text(pos2(col1_x, ry + 9.0), Align2::LEFT_CENTER, eyebrow_fit, f_sb(12.5), pal.text2);
        ry += 18.0 + 8.0;
        p.galley(pos2(col1_x, ry), title_galley, pal.text);
        ry += title_h + 6.0;

        // исполнитель и сердечко
        let artist_font = f_rg((title_fs * 0.36).clamp(14.0, 16.5));
        let artist_max = (col1_w - 46.0).max(60.0);
        let artist_fit = ellipsize(ui, &t_artist, &artist_font, artist_max);
        p.text(pos2(col1_x, ry + 15.0), Align2::LEFT_CENTER, &artist_fit, artist_font.clone(), pal.text2);
        if let Some(t) = &track {
            let aw2 = text_w(ui, &artist_fit, artist_font);
            let hr = Rect::from_center_size(pos2(col1_x + aw2 + 8.0 + 15.0, ry + 15.0), vec2(30.0, 30.0));
            let hresp = ui.interact(hr, Id::new("np-like"), Sense::click());
            let liked = self.store.is_liked(&t.id);
            if hresp.hovered() {
                p.rect_filled(hr, CornerRadius::same(8), pal.surface2);
            }
            icon(
                &p,
                hr.center(),
                17.0,
                if liked { IC_HEART } else { IC_HEART_O },
                if liked {
                    heart_col(&pal)
                } else if hresp.hovered() {
                    pal.text
                } else {
                    pal.text2
                },
            );
            if hresp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            if hresp.clicked() {
                self.toggle_like(&t.id);
            }
        }
        ry += 30.0 + 10.0;

        // строка с альбомом или ссылкой на сервис
        if let Some((glyph, text, url)) = &info {
            let ir = Rect::from_min_size(pos2(col1_x, ry), vec2(col1_w.min(540.0), 20.0));
            let link = url.is_some();
            let resp = ui.interact(ir, Id::new("np-info"), if link { Sense::click() } else { Sense::hover() });
            let col = if link && resp.hovered() { pal.text } else { text3(&pal) };
            icon(&p, pos2(ir.left() + 8.0, ir.center().y), 13.5, glyph, col);
            let tf = f_rg(13.0);
            let fit = ellipsize(ui, text, &tf, (ir.width() - 26.0).max(40.0));
            p.text(pos2(ir.left() + 24.0, ir.center().y), Align2::LEFT_CENTER, fit, tf, col);
            if link {
                if resp.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    open_ext = url.clone();
                }
            }
        }
        ry += info_h + 28.0;

        // прогресс
        let dur = if self.play.duration > 0.0 {
            self.play.duration
        } else {
            track.as_ref().map(|t| t.duration).unwrap_or(0.0)
        };
        let frac = if dur > 0.0 { (self.play.pos / dur).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let bar_r = Rect::from_min_size(pos2(col1_x, ry), vec2(col1_w, 24.0));
        let presp = ui.interact(bar_r, Id::new("np-seek"), Sense::click_and_drag());
        let bcy = bar_r.center().y;
        let track_bar = Rect::from_min_max(pos2(bar_r.left(), bcy - 2.0), pos2(bar_r.right(), bcy + 2.0));
        p.rect_filled(track_bar, CornerRadius::same(2), track_col(&pal));
        let active = presp.clicked() || presp.dragged() || presp.drag_stopped();
        let nf = if active {
            ctx.input(|i| i.pointer.interact_pos())
                .map(|m| ((m.x - bar_r.left()) / bar_r.width()).clamp(0.0, 1.0))
                .unwrap_or(frac)
        } else {
            frac
        };
        if nf > 0.001 {
            let fr = Rect::from_min_max(track_bar.min, pos2(bar_r.left() + bar_r.width() * nf, track_bar.bottom()));
            p.rect_filled(fr, CornerRadius::same(2), pal.accent);
        }
        if presp.hovered() || presp.dragged() {
            p.circle_filled(pos2(bar_r.left() + bar_r.width() * nf, bcy), 5.5, pal.text);
        }
        if (presp.drag_stopped() || presp.clicked()) && dur > 0.0 {
            self.audio.send(AudioCmd::Seek(nf as f64 * dur));
        }
        let shown_pos = if presp.dragged() && dur > 0.0 { nf as f64 * dur } else { self.play.pos };
        p.text(pos2(col1_x, ry + 38.0), Align2::LEFT_CENTER, fmt_time(shown_pos), f_sb(11.5), text3(&pal));
        p.text(pos2(col1_x + col1_w, ry + 38.0), Align2::RIGHT_CENTER, fmt_time(dur), f_sb(11.5), text3(&pal));
        ry += 44.0 + 14.0;

        // управление
        let ccy = ry + 28.0;
        let mut cx = col1_x;
        let shuffle_on = self.store.state.shuffle;
        let repeat_on = self.store.state.repeat != "off";
        if icon_button(
            ui,
            Id::new("np-shuffle"),
            Rect::from_center_size(pos2(cx + 20.0, ccy), vec2(40.0, 40.0)),
            IC_SHUFFLE,
            18.0,
            &pal,
            shuffle_on,
            true,
        )
        .clicked()
        {
            self.store.state.shuffle = !self.store.state.shuffle;
            self.store.save();
        }
        cx += 46.0;
        if transport_button(ui, &pal, Id::new("np-prev"), pos2(cx + 23.0, ccy), 21.0, TKind::Prev, false, false, 0.0, self.pulse_prev).clicked() {
            self.pulse_prev = Some(Instant::now());
            self.prev_track();
        }
        cx += 48.0;
        let np_playing = self.play.state == PlayState::Playing;
        let np_loading = self.pending_play.is_some() || self.play.state == PlayState::Loading;
        if transport_button(ui, &pal, Id::new("np-play"), pos2(cx + 31.0, ccy), 29.0, TKind::Play, np_playing, np_loading, frac, self.pulse_play).clicked() {
            self.pulse_play = Some(Instant::now());
            self.toggle_play();
        }
        cx += 62.0;
        if transport_button(ui, &pal, Id::new("np-next"), pos2(cx + 23.0, ccy), 21.0, TKind::Next, false, false, 0.0, self.pulse_next).clicked() {
            self.pulse_next = Some(Instant::now());
            self.next_track(false);
        }
        cx += 48.0;
        let rep_r = Rect::from_center_size(pos2(cx + 20.0, ccy), vec2(40.0, 40.0));
        if icon_button(ui, Id::new("np-repeat"), rep_r, IC_REPEAT, 18.0, &pal, repeat_on, true).clicked() {
            self.store.state.repeat = match self.store.state.repeat.as_str() {
                "off" => "all".into(),
                "all" => "one".into(),
                _ => "off".into(),
            };
            self.store.save();
        }
        if self.store.state.repeat == "one" {
            let bc = pos2(rep_r.right() - 8.0, rep_r.top() + 8.0);
            p.circle_filled(bc, 6.5, pal.accent);
            p.text(bc, Align2::CENTER_CENTER, "1", f_bold(8.5), pal.on_accent);
        }
        ry += 56.0 + 22.0;

        // громкость и быстрые кнопки
        let bcy2 = ry + 19.0;
        let muted = self.store.state.muted || self.store.state.volume <= 0.001;
        if icon_button(
            ui,
            Id::new("np-mute"),
            Rect::from_center_size(pos2(col1_x + 17.0, bcy2), vec2(34.0, 34.0)),
            if muted { IC_MUTE } else { IC_VOLUME },
            16.5,
            &pal,
            false,
            true,
        )
        .clicked()
        {
            self.store.state.muted = !self.store.state.muted;
            let v = if self.store.state.muted { 0.0 } else { self.store.state.volume };
            self.audio.send(AudioCmd::SetVolume(v));
            self.store.save();
        }
        let vol_w = if col1_w < 540.0 { 96.0 } else { 150.0 };
        let vol_r = Rect::from_min_size(pos2(col1_x + 44.0, bcy2 - 14.0), vec2(vol_w, 28.0));
        let (vresp, nvf) = draw_slider(
            ui,
            &pal,
            Id::new("np-vol"),
            vol_r,
            if self.store.state.muted { 0.0 } else { self.store.state.volume },
            true,
        );
        if vresp.dragged() || vresp.clicked() {
            self.store.state.volume = nvf;
            self.store.state.muted = false;
            self.audio.send(AudioCmd::SetVolume(nvf));
        }
        if vresp.drag_stopped() || vresp.clicked() {
            self.store.save();
        }

        let has_ext = track
            .as_ref()
            .and_then(|t| t.external_url.as_ref())
            .map(|u| !u.trim().is_empty())
            .unwrap_or(false);
        let mut specs: Vec<(&str, &str, &str, bool)> = vec![
            ("queue", IC_QUEUE, "Очередь", self.queue_open),
            ("settings", IC_PALETTE, "Настройки", false),
        ];
        if has_ext {
            specs.push(("ext", IC_EXTERNAL, "В сервисе", false));
        }
        let mut qx = col1_x + col1_w;
        for (tag, glyph, label, is_active) in specs.iter().rev() {
            let bf = f_sb(11.5);
            let bw = 10.0 + 14.0 + 6.0 + text_w(ui, label, bf.clone()) + 10.0;
            qx -= bw;
            let r = Rect::from_min_size(pos2(qx, bcy2 - 15.0), vec2(bw, 30.0));
            let resp = ui.interact(r, Id::new(("np-quick", *tag)), Sense::click());
            let hov = resp.hovered();
            let (fill, stroke, col) = if *is_active {
                (alpha(pal.accent, 0.14), alpha(pal.accent, 0.40), mix(pal.accent, pal.text, 0.25))
            } else if hov {
                (pal.surface2, pal.border_strong, pal.text)
            } else {
                (pal.surface, pal.border, pal.text2)
            };
            rrect(&p, r, 7, fill, stroke);
            icon(&p, pos2(r.left() + 17.0, r.center().y), 13.0, glyph, col);
            p.text(pos2(r.left() + 30.0, r.center().y), Align2::LEFT_CENTER, *label, bf, col);
            if hov {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                match *tag {
                    "queue" => self.queue_open = !self.queue_open,
                    "settings" => go_settings = true,
                    _ => {
                        open_ext = track.as_ref().and_then(|t| t.external_url.clone());
                    }
                }
            }
            qx -= 6.0;
        }

        // ---------------- панель очереди поверх правой колонки
        if self.queue_open {
            let qr = Rect::from_min_size(pos2(col1_x, area_top), vec2(col1_w, area_h));
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(qr)
                    .layout(Layout::top_down(Align::Min)),
            );
            child.set_clip_rect(qr.intersect(ui.clip_rect()));
            let qp = child.painter().clone();
            qp.rect(qr, CornerRadius::same(14), pal.surface, Stroke::new(1.0_f32, pal.border), StrokeKind::Inside);
            let mut inner = child.new_child(
                egui::UiBuilder::new()
                    .max_rect(qr.shrink2(vec2(16.0, 14.0)))
                    .layout(Layout::top_down(Align::Min)),
            );
            inner.spacing_mut().item_spacing = vec2(0.0, 0.0);
            inner.set_width(qr.width() - 32.0);
            let w_in = qr.width() - 32.0;
            let (hrect, _) = inner.allocate_exact_size(vec2(w_in, 34.0), Sense::hover());
            let ip = inner.painter().clone();
            icon(&ip, pos2(hrect.left() + 8.0, hrect.center().y), 16.0, IC_QUEUE, text3(&pal));
            ip.text(pos2(hrect.left() + 24.0, hrect.center().y), Align2::LEFT_CENTER, "Очередь", f_bold(20.0), pal.text);
            let back_label = "К плееру";
            let bf = f_sb(12.0);
            let bw = 12.0 + 6.0 + text_w(&inner, back_label, bf.clone()) + 12.0;
            let br = Rect::from_min_size(pos2(hrect.right() - bw, hrect.center().y - 15.0), vec2(bw, 30.0));
            if paint_btn(&mut inner, &pal, Id::new("np-q-back"), br, back_label, Some(IC_CHEV_R), BK::Ghost, true, 12.0, 8).clicked() {
                self.queue_open = false;
            }
            inner.add_space(2.0);
            let qlen = self.queue.len();
            inner.label(
                RichText::new(format!(
                    "{} · нажмите на трек, чтобы включить",
                    tracks_word(qlen)
                ))
                .font(f_rg(12.0))
                .color(text3(&pal)),
            );
            inner.add_space(8.0);
            let queue_ids = self.queue.clone();
            let mut pick: Option<String> = None;
            ScrollArea::vertical()
                .id_salt("np-queue")
                .auto_shrink([false, false])
                .show(&mut inner, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                    ui.set_width(ui.available_width());
                    if queue_ids.is_empty() {
                        ui.add(
                            Label::new(
                                RichText::new("Очередь пуста. Включите любой трек — следующие треки появятся здесь.")
                                    .font(f_rg(13.0))
                                    .color(pal.text2),
                            )
                            .wrap(),
                        );
                        return;
                    }
                    for (qi, qid) in queue_ids.iter().enumerate() {
                        let Some(t) = self.find_track(qid) else { continue };
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        let rp = ui.painter().clone();
                        let current = self.current_id.as_deref() == Some(t.id.as_str());
                        if current {
                            rp.rect_filled(r, CornerRadius::same(7), alpha(pal.accent, 0.045));
                        } else if resp.hovered() {
                            rp.rect_filled(r, CornerRadius::same(7), alpha(pal.text, 0.02));
                        }
                        rp.text(
                            pos2(r.left() + 10.0, r.center().y),
                            Align2::LEFT_CENTER,
                            format!("{}", qi + 1),
                            f_rg(11.5),
                            text3(&pal),
                        );
                        let tx = r.left() + 32.0;
                        let max_w = (r.right() - tx - 54.0).max(40.0);
                        let tf = f_sb(13.0);
                        rp.text(
                            pos2(tx, r.center().y - 8.5),
                            Align2::LEFT_CENTER,
                            ellipsize(ui, &t.title, &tf, max_w),
                            tf,
                            if current { mix(pal.accent, pal.text, 0.15) } else { pal.text },
                        );
                        let af = f_rg(11.5);
                        rp.text(
                            pos2(tx, r.center().y + 9.0),
                            Align2::LEFT_CENTER,
                            ellipsize(ui, &t.artist, &af, max_w),
                            af,
                            pal.text2,
                        );
                        rp.text(
                            pos2(r.right() - 8.0, r.center().y),
                            Align2::RIGHT_CENTER,
                            if t.duration > 0.0 { fmt_time(t.duration) } else { "—:—".to_string() },
                            f_rg(11.5),
                            text3(&pal),
                        );
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        if resp.clicked() {
                            pick = Some(t.id.clone());
                        }
                    }
                });
            if let Some(id) = pick {
                self.start_play_id(id);
            }
        }

        // ---------------- действия
        if let Some(url) = open_ext {
            let _ = webbrowser::open(&url);
        }
        if go_settings {
            self.close_now_playing(&ctx);
            self.open_settings(SettingsTab::Appearance);
        } else if close {
            self.close_now_playing(&ctx);
        }
    }
}

impl TishoraApp {
    /// Полноэкранная заставка при запуске: знак Tishora, слово-логотип с бегущим
    /// бликом, слоган и тонкая полоса загрузки. Рисуется поверх всего окна и
    /// растворяется в интерфейс только по собственному таймеру.
    fn splash_overlay(&mut self, ctx: &egui::Context, t: f32, mul: f32) {
        let screen = ctx.screen_rect();
        if screen.width() < 2.0 || screen.height() < 2.0 || mul <= 0.001 {
            return;
        }
        let mut drag_started = false;
        let mut toggle_max = false;
        let mut win_action: Option<u8> = None;
        egui::Area::new(Id::new("tishora-splash"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
                if resp.drag_started() {
                    drag_started = true;
                }
                if resp.double_clicked() {
                    toggle_max = true;
                }
                let p = ui.painter().clone();
                self.paint_splash(&p, rect, t, mul);

                // Кнопки окна на время заставки — такие же, как в шапке приложения.
                let btn_a = smoothstep01((t - 0.35) / 0.5);
                if btn_a > 0.01 {
                    let bw = 42.0;
                    let bh = 30.0;
                    let by = rect.top() + 6.0;
                    for (i, kind) in ["min", "max", "close"].iter().enumerate() {
                        let bx = rect.right() - 8.0 - bw * (3.0 - i as f32);
                        let r = Rect::from_min_max(pos2(bx, by), pos2(bx + bw, by + bh));
                        let rr = ui.interact(r, Id::new(("splash-win", i)), Sense::click());
                        let hov = rr.hovered();
                        let mono = self.pal.mono;
                        let dark = self.pal.dark;
                        let base_ink = if mono {
                            if dark { Color32::WHITE } else { Color32::BLACK }
                        } else {
                            Color32::from_rgb(0xdf, 0xe4, 0xff)
                        };
                        if hov {
                            let fill = if *kind == "close" {
                                alpha(if mono { self.pal.accent } else { Color32::from_rgb(0xd6, 0x3a, 0x45) }, 0.92 * mul)
                            } else {
                                alpha(if mono { base_ink } else { Color32::WHITE }, 0.10 * btn_a * mul)
                            };
                            p.rect_filled(r, CornerRadius::same(8), fill);
                        }
                        let col = if hov && *kind == "close" {
                            alpha(if mono { self.pal.on_accent } else { Color32::WHITE }, mul)
                        } else {
                            alpha(base_ink, (if hov { 0.95 } else { 0.55 }) * btn_a * mul)
                        };
                        let c = r.center();
                        match *kind {
                            "min" => {
                                p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], Stroke::new(1.3_f32, col));
                            }
                            "max" => {
                                p.rect(
                                    Rect::from_center_size(c, vec2(9.0, 9.0)),
                                    CornerRadius::same(1),
                                    Color32::TRANSPARENT,
                                    Stroke::new(1.3_f32, col),
                                    StrokeKind::Inside,
                                );
                            }
                            _ => {
                                p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], Stroke::new(1.3_f32, col));
                                p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], Stroke::new(1.3_f32, col));
                            }
                        }
                        if rr.clicked() {
                            win_action = Some(i as u8);
                        }
                        if hov {
                            ctx.set_cursor_icon(CursorIcon::PointingHand);
                        }
                    }
                }
            });
        if drag_started {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if toggle_max {
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
        }
        match win_action {
            Some(0) => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
            Some(1) => {
                let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
            }
            Some(2) => {
                self.store.save();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            _ => {}
        }
    }

    /// Отрисовка заставки: фон, свечение, знак, слово-логотип, слоган и полоса загрузки.
    /// `t` — секунды от запуска, `mul` — общая прозрачность (для растворения).
    fn paint_splash(&self, p: &egui::Painter, rect: Rect, t: f32, mul: f32) {
        let w = rect.width();
        let h = rect.height();
        let cx = rect.center().x;
        let cy = rect.center().y;
        let min_dim = w.min(h);
        let m = |c: Color32, a: f32| alpha(c, a.clamp(0.0, 1.0) * mul);
        // В чёрно-белых темах заставка теряет цвет: в «Тёмной» остаётся белой на чёрном,
        // в «Светлой» — наоборот, чёрной на белом.
        let mono = self.pal.mono;
        let invert = mono && !self.pal.dark;
        let tone = |c: Color32| -> Color32 {
            if !mono {
                return c;
            }
            let l = (0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32)
                .round()
                .clamp(0.0, 255.0) as u8;
            Color32::from_gray(if invert { 255 - l } else { l })
        };
        let paper = tone(Color32::WHITE);

        // --- фон: почти чёрный с глубоким индиго, проявляется из темноты
        let bg_in = smoothstep01(t / 0.5);
        p.rect_filled(rect, CornerRadius::ZERO, m(tone(Color32::from_rgb(5, 6, 12)), 1.0));
        vgradient(
            p,
            rect,
            m(tone(Color32::from_rgb(8, 10, 22)), bg_in),
            m(tone(Color32::from_rgb(15, 19, 42)), bg_in),
        );

        // Мягкие цветные пятна: индиго за знаком, синий и сиреневый по краям.
        let glow_in = smoothstep01((t - 0.05) / 0.9);
        let breathe = 0.86 + 0.14 * (t * 1.7).sin();
        radial_glow(
            p,
            pos2(cx, cy - h * 0.03),
            min_dim * 0.72,
            tone(Color32::from_rgb(0x5d, 0x6b, 0xf2)),
            0.30 * glow_in * breathe * mul,
            0.0,
        );
        radial_glow(
            p,
            pos2(
                cx + w * 0.24 + (t * 0.5).sin() * 26.0,
                cy + h * 0.20 + (t * 0.4).cos() * 18.0,
            ),
            min_dim * 0.48,
            tone(Color32::from_rgb(0x2f, 0x8f, 0xd0)),
            0.13 * glow_in * mul,
            0.0,
        );
        radial_glow(
            p,
            pos2(
                cx - w * 0.23 + (t * 0.42).cos() * 24.0,
                cy - h * 0.17 + (t * 0.5).sin() * 16.0,
            ),
            min_dim * 0.44,
            tone(Color32::from_rgb(0x9a, 0x6b, 0xe6)),
            0.11 * glow_in * mul,
            0.0,
        );

        // Медленно всплывающие искры — как пылинки в луче света.
        let dust_in = smoothstep01((t - 0.25) / 0.8);
        if dust_in > 0.01 {
            for i in 0..26 {
                let fi = i as f32;
                let fx = (fi * 0.6180339 + 0.17).fract();
                let fs = (fi * 0.7548776 + 0.31).fract();
                let travel = h + 60.0;
                let x = rect.left() + fx * w + (t * 0.25 + fi).sin() * 14.0;
                let y = rect.bottom() + 30.0 - ((fs * travel + t * (5.0 + 9.0 * fs)) % travel);
                let tw = 0.35 + 0.65 * (0.5 + 0.5 * (t * (1.1 + fs * 1.8) + fi * 1.7).sin());
                let col = tone(if i % 3 == 0 {
                    Color32::from_rgb(0x9a, 0xd1, 0xc3)
                } else {
                    Color32::from_rgb(0xcf, 0xd6, 0xff)
                });
                p.circle_filled(pos2(x, y), 0.9 + 1.2 * fs, m(col, 0.30 * tw * dust_in));
            }
        }

        // Лёгкая виньетка по краям — взгляд собирается в центре.
        radial_glow(p, rect.center(), w.max(h) * 0.74, tone(Color32::BLACK), 0.0, 0.40 * bg_in * mul);

        // --- композиция: знак, слово-логотип и слоган по центру окна
        let logo_s = (h * 0.20).min(w * 0.24).clamp(84.0, 176.0);
        let word_fs = (h * 0.102).min(w * 0.11).clamp(38.0, 86.0);
        let word_font = f_bold(word_fs);
        let word_h = p
            .layout_no_wrap("Tishora".to_string(), word_font.clone(), Color32::WHITE)
            .size()
            .y;
        let tag_fs = (word_fs * 0.18).clamp(11.5, 16.0);
        let tag_font = f_sb(tag_fs);
        let tag_tracking = tag_fs * 0.34;
        let tagline = "МУЗЫКА В ТВОЁМ СТИЛЕ";
        let tag_w = tracked_width(p, tagline, &tag_font, tag_tracking);
        let tag_h = tag_fs * 1.45;
        let gap1 = logo_s * 0.11;
        let gap2 = (word_fs * 0.42).clamp(24.0, 44.0);
        let block_h = logo_s + gap1 + word_h + gap2 + tag_h;
        let top = cy - block_h * 0.5 - h * 0.012;
        let logo_center = pos2(cx, top + logo_s * 0.5);
        let word_top = top + logo_s + gap1;
        let tag_center_y = word_top + word_h + gap2 + tag_h * 0.5;

        // Орбиты вокруг знака — отсылка к дугам в логотипе.
        let orbit_in = smoothstep01(((t - 0.28) / 0.65).clamp(0.0, 1.0));
        if orbit_in > 0.01 {
            let a1 = orbit_in * 0.50 * (0.80 + 0.20 * (t * 1.3).sin());
            let a2 = orbit_in * 0.34;
            stroke_arc(
                p,
                logo_center,
                logo_s * 0.80,
                -2.2 + t * 0.85,
                1.75,
                Stroke::new(1.6_f32, m(tone(Color32::from_rgb(0x7d, 0x8b, 0xff)), a1)),
            );
            stroke_arc(
                p,
                logo_center,
                logo_s * 0.97,
                1.1 - t * 0.62,
                1.15,
                Stroke::new(1.2_f32, m(tone(Color32::from_rgb(0x9a, 0xd1, 0xc3)), a2)),
            );
            stroke_arc(
                p,
                logo_center,
                logo_s * 0.97,
                3.3 - t * 0.62,
                0.65,
                Stroke::new(1.2_f32, m(tone(Color32::from_rgb(0x9a, 0xd1, 0xc3)), a2 * 0.55)),
            );
        }

        // Расходящееся кольцо-импульс в момент появления знака.
        let ring_k = ((t - 0.42) / 0.8).clamp(0.0, 1.0);
        if ring_k > 0.0 && ring_k < 1.0 {
            let rr = logo_s * (0.48 + 0.62 * ease_out_cubic(ring_k));
            let ra = (1.0 - ring_k).powi(2) * 0.42;
            p.circle_stroke(
                logo_center,
                rr,
                Stroke::new(1.5_f32, m(tone(Color32::from_rgb(0x8e, 0x9b, 0xff)), ra)),
            );
        }

        let logo_in = ((t - 0.12) / 0.72).clamp(0.0, 1.0);
        let logo_k = ease_out_back(logo_in);
        let logo_a = smoothstep01(((t - 0.10) / 0.42).clamp(0.0, 1.0));
        radial_glow(
            p,
            logo_center,
            logo_s * 1.15,
            tone(Color32::from_rgb(0x7a, 0x88, 0xff)),
            0.30 * logo_a * mul,
            0.0,
        );
        if logo_a > 0.005 {
            let ls = logo_s * (0.58 + 0.42 * logo_k).max(0.01);
            draw_logo(
                p,
                &self.logo_mark,
                Rect::from_center_size(logo_center, vec2(ls, ls)),
                m(tone(Color32::from_rgb(0xf3, 0xf5, 0xff)), logo_a),
            );
        }

        // --- слово-логотип: буквы всплывают по очереди, затем по слову проходит блик
        let letters: Vec<char> = "Tishora".chars().collect();
        let tracking = word_fs * 0.028;
        let widths: Vec<f32> = letters
            .iter()
            .map(|ch| {
                p.layout_no_wrap(ch.to_string(), word_font.clone(), Color32::WHITE)
                    .size()
                    .x
            })
            .collect();
        let total_w: f32 =
            widths.iter().sum::<f32>() + tracking * (letters.len().saturating_sub(1)) as f32;
        let mut lx = cx - total_w * 0.5;
        let shimmer_k = ((t - 1.38) / 0.85).clamp(0.0, 1.0);
        let shimmer_x =
            cx - total_w * 0.5 - word_fs * 1.6 + (total_w + word_fs * 3.2) * shimmer_k;
        for (i, ch) in letters.iter().enumerate() {
            let gw = widths[i];
            let delay = 0.56 + i as f32 * 0.075;
            let k = ease_out_cubic(((t - delay) / 0.46).clamp(0.0, 1.0));
            let a_l = smoothstep01(((t - delay) / 0.36).clamp(0.0, 1.0));
            if a_l > 0.005 {
                let dy = (1.0 - k) * word_fs * 0.26;
                let base = mix(
                    tone(Color32::from_rgb(0xf2, 0xf4, 0xff)),
                    tone(Color32::from_rgb(0xc4, 0xcd, 0xff)),
                    (i as f32 / 6.0) * 0.45,
                );
                let d = (lx + gw * 0.5 - shimmer_x) / (word_fs * 0.62);
                let sh = (-d * d).exp();
                let col = mix(base, paper, (sh * 0.95).clamp(0.0, 1.0));
                let gal = p.layout_no_wrap(ch.to_string(), word_font.clone(), m(col, a_l));
                p.galley(pos2(lx, word_top + (word_h - gal.size().y) * 0.5 + dy), gal, col);
            }
            lx += gw + tracking;
        }

        // Тонкая линия под словом: расходится от центра, перетекая из индиго в мяту.
        let line_k = ease_out_cubic(((t - 1.02) / 0.55).clamp(0.0, 1.0));
        if line_k > 0.01 {
            let lw = word_fs * 1.5 * line_k;
            let ly = word_top + word_h + gap2 * 0.28;
            let lr = Rect::from_center_size(pos2(cx, ly), vec2(lw, 2.2));
            let cols = [
                tone(Color32::from_rgb(0x6c, 0x7c, 0xf0)),
                tone(Color32::from_rgb(0x7d, 0x8b, 0xff)),
                tone(Color32::from_rgb(0x9a, 0xd1, 0xc3)),
                tone(Color32::from_rgb(0x9a, 0xd1, 0xc3)),
            ];
            let alphas = [0.0, 0.95, 0.95, 0.0];
            let mut mesh = egui::Mesh::default();
            for i in 0..4 {
                let x = lr.left() + lr.width() * (i as f32 / 3.0);
                let col = m(cols[i], alphas[i]);
                mesh.colored_vertex(pos2(x, lr.top()), col);
                mesh.colored_vertex(pos2(x, lr.bottom()), col);
            }
            for i in 0..3u32 {
                let a = i * 2;
                let b = a + 1;
                let c = a + 2;
                let d = a + 3;
                mesh.add_triangle(a, b, c);
                mesh.add_triangle(b, d, c);
            }
            p.add(egui::Shape::mesh(mesh));
        }

        // Слоган с разрядкой: мягко въезжает снизу после появления слова.
        let tag_k = ease_out_cubic(((t - 1.12) / 0.55).clamp(0.0, 1.0));
        let tag_a = smoothstep01(((t - 1.12) / 0.5).clamp(0.0, 1.0));
        if tag_a > 0.01 {
            let dy = (1.0 - tag_k) * 10.0;
            draw_tracked(
                p,
                cx - tag_w * 0.5,
                tag_center_y + dy,
                tagline,
                &tag_font,
                tag_tracking,
                m(tone(Color32::from_rgb(0x9d, 0xa6, 0xc9)), tag_a * 0.92),
            );
        }

        // --- полоса загрузки внизу: заполняется ровно к началу растворения
        let bar_in = smoothstep01(((t - 0.45) / 0.5).clamp(0.0, 1.0));
        if bar_in > 0.01 {
            let bar_w = (w * 0.20).clamp(190.0, 300.0);
            let bar_h = 3.0;
            let bar_y = rect.bottom() - (h * 0.095).clamp(44.0, 74.0);
            let track = Rect::from_center_size(pos2(cx, bar_y), vec2(bar_w, bar_h));
            p.rect_filled(track, CornerRadius::same(2), m(paper, 0.08 * bar_in));
            let prog = splash_progress(t);
            let fill_w = bar_w * prog;
            if fill_w > 0.5 {
                let fill_col = mix(
                    tone(Color32::from_rgb(0x6c, 0x7c, 0xf0)),
                    tone(Color32::from_rgb(0x9a, 0xd1, 0xc3)),
                    prog,
                );
                let fill =
                    Rect::from_min_size(pos2(track.left(), bar_y - bar_h * 0.5), vec2(fill_w, bar_h));
                p.rect_filled(fill, CornerRadius::same(2), m(fill_col, 0.96 * bar_in));
                let head = pos2(track.left() + fill_w, bar_y);
                radial_glow(p, head, 17.0, fill_col, 0.55 * bar_in * mul, 0.0);
                p.circle_filled(head, 2.6, m(paper, 0.92 * bar_in));
            }
        }

        // Версия в углу — мелкая подпись, как в шапке окна.
        let ver_a = smoothstep01(((t - 0.8) / 0.6).clamp(0.0, 1.0));
        if ver_a > 0.01 {
            p.text(
                pos2(rect.right() - 22.0, rect.bottom() - 18.0),
                Align2::RIGHT_BOTTOM,
                format!("v{}", APP_VERSION),
                f_rg(11.5),
                m(tone(Color32::from_rgb(0xc8, 0xcf, 0xff)), 0.32 * ver_a),
            );
        }
    }

    /// Основной интерфейс приложения: шапка, панели, экран и всплывающие окна.
    fn main_ui(&mut self, ctx: &egui::Context) {
        self.titlebar(ctx);

        let gate = self.open_playlist.is_none()
            && self.view == View::Home
            && !self.store.has_connected()
            && self.store.local.is_empty()
            && self.store.spotify_links.is_empty();

        let center_fill = self.chrome(self.pal.bg, if self.pal.dark { 0.72 } else { 0.76 });
        if self.now_playing {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(center_fill))
                .show(ctx, |ui| {
                    self.now_playing_ui(ui);
                });
        } else if gate {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(center_fill))
                .show(ctx, |ui| {
                    ScrollArea::vertical()
                        .id_salt("gate-scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            self.view_gate(ui);
                            ui.add_space(24.0);
                        });
                });
        } else {
            if self.current_id.is_some() || !self.queue.is_empty() {
                self.player_bar(ctx);
            }
            self.sidebar(ctx);
            egui::CentralPanel::default()
                .frame(Frame::new().fill(center_fill))
                .show(ctx, |ui| {
                    let full = ui.max_rect();
                    let bar = Rect::from_min_size(full.min, vec2(full.width(), TOPBAR_H));
                    self.topbar(ui, bar);
                    let content = Rect::from_min_max(pos2(full.left(), full.top() + TOPBAR_H), full.max);
                    let mut cui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(content)
                            .layout(Layout::top_down(Align::Min)),
                    );
                    let salt = if let Some(pl) = &self.open_playlist {
                        format!("pl-{}", pl.id)
                    } else {
                        format!("{:?}", self.view)
                    };
                    ScrollArea::vertical()
                        .id_salt(salt)
                        .auto_shrink([false, false])
                        .show(&mut cui, |ui| {
                            // Плавное появление нового экрана: лёгкий сдвиг вверх и fade-in.
                            let enter_k = ease_out_cubic(
                                (self.view_enter.elapsed().as_secs_f32() / 0.30).clamp(0.0, 1.0),
                            );
                            Frame::new()
                                .inner_margin(Margin::symmetric(28, 0))
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                                    ui.set_width(ui.available_width());
                                    if enter_k < 1.0 {
                                        ui.set_opacity(0.06 + 0.94 * enter_k);
                                        ui.add_space((1.0 - enter_k) * 16.0);
                                    }
                                    if let Some(pl) = self.open_playlist.clone() {
                                        self.view_playlist(ui, &pl);
                                    } else {
                                        match self.view {
                                            View::Home => self.view_home(ui),
                                            View::Wave => self.view_wave(ui),
                                            View::Search => self.view_search(ui),
                                            View::Library => self.view_library(ui),
                                            View::Liked => self.view_liked(ui),
                                            View::Recent => self.view_recent(ui),
                                            View::Local => self.view_local(ui),
                                            View::Settings => self.view_settings(ui),
                                        }
                                    }
                                    ui.add_space(30.0);
                                });
                        });
                });
        }

        self.wave_settings_window(ctx);
        self.style_window(ctx);
        self.update_dialog_ui(ctx);
        self.toast_ui(ctx);
    }
}

impl eframe::App for TishoraApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Плавная смена палитры: все тона интерфейса перетекают за ~0.4 с.
        let target = palette_for_state(&self.store.state);
        let target_key = palette_key(&self.store.state);
        if self.theme_target != target_key {
            self.theme_target = target_key;
            self.theme_from = self.pal;
            self.theme_start = Some(Instant::now());
        }
        self.pal = match self.theme_start {
            Some(t) => {
                let k = (t.elapsed().as_secs_f32() / 0.38).clamp(0.0, 1.0);
                if k >= 1.0 {
                    self.theme_start = None;
                    target
                } else {
                    Palette::lerp(&self.theme_from, &target, ease_out_cubic(k))
                }
            }
            None => target,
        };
        self.drain_messages(ctx);
        self.poll_audio();
        self.sync_discord();
        self.sync_bg_image(ctx);
        self.apply_style(ctx);
        if let Some(tex) = self.bg_tex.clone() {
            self.paint_bg(ctx, &tex);
        } else if self.store.state.liquid_glass {
            glass_backdrop(ctx, &self.pal);
        }

        if !self.startup_done {
            self.startup_done = true;
            for p in PROV_IDS {
                if self.has_service(p) {
                    self.start_sync(p);
                    self.start_wave_fetch(p);
                }
            }
        }
        if Instant::now() >= self.next_update_check {
            self.check_update_async(false);
        }

        // Заставка при запуске: идёт по собственному таймеру и не обрывается,
        // даже если приложение уже готово. Пока она закрывает окно, ввод и
        // отрисовка основного интерфейса отключены; в фазе растворения
        // интерфейс уже рисуется под ней и плавно проявляется.
        let splash_t = self.launch_at.elapsed().as_secs_f32();
        let splash_active = splash_t < SPLASH_TOTAL;
        let splash_mul = splash_envelope(splash_t);
        if splash_active && splash_t >= SPLASH_FADE_START && !self.splash_revealed {
            self.splash_revealed = true;
            self.view_enter = Instant::now();
            self.home_enter = Instant::now();
        }
        let reveal_ui = !splash_active || self.splash_revealed;

        // Ctrl+K — фокус в строку поиска (когда заставка не блокирует ввод)
        if reveal_ui && ctx.input(|i| i.modifiers.command && i.key_pressed(Key::K)) {
            self.now_playing = false;
            self.queue_open = false;
            if self.view != View::Search {
                self.go(View::Search);
            }
            ctx.memory_mut(|m| m.request_focus(Id::new("top-search")));
        }
        if reveal_ui && self.now_playing && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.close_now_playing(ctx);
        }

        if reveal_ui && self.query.trim() != self.last_query {
            self.last_query = self.query.trim().to_string();
            self.search_pending = Some(Instant::now());
            if self.last_query.chars().count() < 2 {
                self.search = SearchUi::default();
            }
        }
        if let Some(t) = self.search_pending {
            if t.elapsed() > Duration::from_millis(450) {
                self.search_pending = None;
                if self.last_query.chars().count() >= 2 {
                    self.start_search(self.last_query.clone());
                }
            }
        }

        if reveal_ui && !ctx.wants_keyboard_input() {
            let (space, left, right) = ctx.input(|i| {
                (i.key_pressed(Key::Space), i.key_pressed(Key::ArrowLeft), i.key_pressed(Key::ArrowRight))
            });
            if space {
                self.toggle_play();
            }
            if left && self.current_id.is_some() {
                self.audio.send(AudioCmd::Seek((self.play.pos - 5.0).max(0.0)));
            }
            if right && self.current_id.is_some() {
                self.audio.send(AudioCmd::Seek(self.play.pos + 5.0));
            }
        }
        if let Some((_, t)) = &self.toast {
            if t.elapsed() > Duration::from_millis(4600) {
                self.toast = None;
            }
        }

        // Пока заставка полностью закрывает окно, основной интерфейс не рисуется;
        // в фазе растворения он уже под ней и плавно проявляется.
        if reveal_ui {
            self.main_ui(ctx);
        }
        // Linux: невидимые полосы по краям окна для изменения размера.
        #[cfg(target_os = "linux")]
        if reveal_ui {
            linux_resize_handles(ctx);
        }
        if splash_active {
            self.splash_overlay(ctx, splash_t, splash_mul);
            ctx.request_repaint_after(Duration::from_millis(16));
            return;
        }

        let gate = self.open_playlist.is_none()
            && self.view == View::Home
            && !self.store.has_connected()
            && self.store.local.is_empty()
            && self.store.spotify_links.is_empty();

        let playing = self.play.state == PlayState::Playing;
        let busy = matches!(self.play.state, PlayState::Playing | PlayState::Loading)
            || self.update.downloading
            || self.update.checking
            || self.spotify_logging
            || !self.syncing.is_empty()
            || self.yandex_login.is_some()
            || self.pending_play.is_some()
            || self.search.in_flight > 0
            || self.search_pending.is_some()
            || self.liked_recovery_pending > 0
            || self.toast.is_some();
        let anim = |p: Option<Instant>| p.map(|t| t.elapsed() < Duration::from_millis(480)).unwrap_or(false);
        let pulsing = anim(self.pulse_prev) || anim(self.pulse_next) || anim(self.pulse_play);
        let home_anim = !self.now_playing && !gate && self.open_playlist.is_none() && self.view == View::Home;
        // На «Моей волне» мягко перетекают фоновое свечение и линии волны.
        let wave_anim = !self.now_playing && !gate && self.open_playlist.is_none() && self.view == View::Wave;
        let entering = self.home_enter.elapsed() < Duration::from_millis(1500);
        let view_anim = self.view_enter.elapsed() < Duration::from_millis(420);
        let fast = home_anim
            || wave_anim
            || entering
            || view_anim
            || pulsing
            || self.theme_start.is_some()
            || (self.now_playing && playing);
        if busy || fast {
            let ms = if fast { 33 } else if playing { 55 } else { 120 };
            ctx.request_repaint_after(Duration::from_millis(ms));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_app_icon_is_a_valid_png() {
        let img = image::load_from_memory(LOGO_APP).expect("icon.png must be a real PNG image");
        assert!(img.width() >= 256 && img.height() >= 256, "icon.png is too small");
        assert_eq!(img.width(), img.height(), "app icon must be square");
    }

    #[test]
    fn splash_runs_full_length_and_fades_only_at_the_end() {
        // Заставка не должна затухать раньше времени: заметную часть времени
        // она полностью непрозрачна, даже если приложение уже загрузилось.
        assert!(SPLASH_FADE_START >= 2.0);
        let mut prev = 1.0;
        let mut t = 0.0;
        while t < SPLASH_FADE_START {
            assert_eq!(splash_envelope(t), 1.0, "заставка померкла раньше времени при t={}", t);
            t += 0.1;
        }
        let mut x = SPLASH_FADE_START;
        while x <= SPLASH_TOTAL + 0.01 {
            let a = splash_envelope(x);
            assert!(a <= prev + 1e-6, "прозрачность должна убывать монотонно");
            assert!((0.0..=1.0).contains(&a));
            prev = a;
            x += 0.05;
        }
        assert_eq!(splash_envelope(SPLASH_TOTAL), 0.0);
        assert_eq!(splash_envelope(SPLASH_TOTAL + 5.0), 0.0);
        assert!(splash_envelope(SPLASH_TOTAL - SPLASH_FADE * 0.5) > 0.2);
    }

    #[test]
    fn splash_progress_fills_to_full_before_fade() {
        assert_eq!(splash_progress(0.0), 0.0);
        let mut prev = 0.0;
        let mut t = 0.0;
        while t <= SPLASH_FADE_START + 0.01 {
            let p = splash_progress(t);
            assert!(p + 1e-6 >= prev, "прогресс должен расти");
            assert!((0.0..=1.0).contains(&p));
            prev = p;
            t += 0.05;
        }
        assert_eq!(splash_progress(SPLASH_FADE_START), 1.0);
        assert_eq!(splash_progress(SPLASH_TOTAL), 1.0);
        assert!(splash_progress(SPLASH_FADE_START * 0.5) > 0.4);
    }

    #[test]
    fn ease_out_back_starts_at_zero_and_lands_on_one() {
        assert_eq!(ease_out_back(0.0), 0.0);
        assert!((ease_out_back(1.0) - 1.0).abs() < 1e-5);
        assert!(ease_out_back(0.7) > 0.9);
    }
}
