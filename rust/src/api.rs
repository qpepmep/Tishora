//! Сетевые интеграции Tishora: Яндекс Музыка, VK Музыка, Spotify, обложки и автообновление.
//! Все функции блокирующие — вызываются из рабочих потоков, не из UI-потока.

use crate::store::*;
use base64::Engine;
use md5::Md5;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
#[cfg(windows)]
use std::io::Write;
use std::path::Path;
#[cfg(windows)]
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::time::Duration;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Tishora/3.0.0";

const YANDEX_MUSIC_CLIENT_ID: &str = "23cabbbdc6cd418abb4b39c32c41195d";
const YANDEX_MUSIC_CLIENT_SECRET: &str = "53bc75238f0c4d08a118e51fe9203300";
const YANDEX_TOKEN: &str = "https://oauth.yandex.ru/token";
const YANDEX_DEVICE_CODE: &str = "https://oauth.yandex.ru/device/code";
const YANDEX_DEVICE_URL: &str = "https://ya.ru/device";
const YANDEX_SIGN_SALT: &str = "XGRlBW9FXlekgbPrRHuSiA";
const YANDEX_API: &str = "https://api.music.yandex.net";

const VK_MOBILE_CLIENT_ID: &str = "6767438";
pub const VK_AUTH_URL: &str = "https://oauth.vk.ru/authorize?client_id=6767438&scope=audio%2Coffline&redirect_uri=https%3A%2F%2Foauth.vk.ru%2Fblank.html&display=page&response_type=token&revoke=1";

pub const SPOTIFY_SCOPES: &str = "user-read-private playlist-read-private playlist-read-collaborative user-library-read user-top-read user-read-recently-played";
const SPOTIFY_TOKEN: &str = "https://accounts.spotify.com/api/token";
const SPOTIFY_API: &str = "https://api.spotify.com";
pub const SPOTIFY_REDIRECT: &str = "http://127.0.0.1:47317/__tishora/spotify/callback";

/// Встроенный Client ID приложения Tishora (public PKCE-клиент, без секрета).
/// Задаётся при сборке переменной окружения `TISHORA_SPOTIFY_CLIENT_ID`
/// (см. `build.rs`). Если он задан, пользователю не нужно создавать своё
/// приложение в Spotify Developer Dashboard и вводить Client ID вручную.
/// Пустая строка — встроенного Client ID нет, используется Client ID из настроек.
pub const SPOTIFY_DEFAULT_CLIENT_ID: &str = match option_env!("TISHORA_SPOTIFY_CLIENT_ID") {
    Some(v) => v,
    None => "",
};

/// Есть ли у сборки встроенный Client ID Spotify.
pub fn spotify_has_builtin_client() -> bool {
    !SPOTIFY_DEFAULT_CLIENT_ID.trim().is_empty()
}

/// Итоговый Client ID: пользовательский (расширенные настройки) важнее встроенного.
pub fn spotify_effective_client_id(user_client_id: &str) -> String {
    let user = user_client_id.trim();
    if user.is_empty() {
        SPOTIFY_DEFAULT_CLIENT_ID.trim().to_string()
    } else {
        user.to_string()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Imported {
    pub user: Option<UserInfo>,
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
}

/// Нестримовые результаты каталожного поиска. Треки остаются `Track`,
/// чтобы ими можно было сразу управлять очередью и плеером.
#[derive(Clone, Debug, Default)]
pub struct CatalogSearch {
    pub tracks: Vec<Track>,
    pub artists: Vec<SearchEntity>,
    pub albums: Vec<SearchEntity>,
    pub playlists: Vec<SearchEntity>,
}

#[derive(Clone, Debug, Default)]
pub struct SearchEntity {
    pub title: String,
    pub subtitle: String,
    pub cover: String,
    pub url: String,
}

// ------------------------------------------------------------------ HTTP-помощники

fn agent(timeout_secs: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(UA)
        .build()
}

fn status_err(code: u16, body: &str) -> String {
    let detail: String = body.chars().take(180).collect();
    if detail.trim().is_empty() { format!("HTTP {}", code) } else { format!("HTTP {}: {}", code, detail) }
}

fn get_json(agent: &ureq::Agent, url: &str, headers: &[(&str, &str)]) -> Result<Value, String> {
    let mut req = agent.get(url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    match req.call() {
        Ok(r) => r.into_json::<Value>().map_err(|e| format!("Некорректный ответ сервера: {}", e)),
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            Err(status_err(code, &body))
        }
        Err(e) => Err(format!("Нет связи: {}", e)),
    }
}

fn get_text(agent: &ureq::Agent, url: &str, headers: &[(&str, &str)]) -> Result<String, String> {
    let mut req = agent.get(url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    match req.call() {
        Ok(r) => r.into_string().map_err(|e| format!("Ошибка чтения ответа: {}", e)),
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            Err(status_err(code, &body))
        }
        Err(e) => Err(format!("Нет связи: {}", e)),
    }
}

fn post_form(agent: &ureq::Agent, url: &str, form: &[(&str, &str)]) -> Result<(u16, Value), String> {
    match agent.post(url).send_form(form) {
        Ok(r) => {
            let st = r.status();
            let v = r.into_json::<Value>().unwrap_or(Value::Null);
            Ok((st, v))
        }
        Err(ureq::Error::Status(code, r)) => {
            let v = r.into_json::<Value>().unwrap_or(Value::Null);
            Ok((code, v))
        }
        Err(e) => Err(format!("Нет связи: {}", e)),
    }
}

fn post_json(
    agent: &ureq::Agent,
    url: &str,
    cfg: &mut YandexCfg,
    body: &Value,
) -> Result<Value, String> {
    yandex_ensure(agent, cfg)?;
    let auth = format!("OAuth {}", cfg.token);
    match agent
        .post(url)
        .set("Authorization", &auth)
        .set("Accept-Language", "ru")
        .set("Content-Type", "application/json")
        .set("X-Yandex-Music-Client", "YandexMusicDesktopAppWindows/5.95.0")
        .set("X-Yandex-Music-Frontend", "new")
        .set("X-Yandex-Music-Without-Invocation-Info", "1")
        .send_json(body.clone())
    {
        Ok(r) => r
            .into_json::<Value>()
            .map_err(|e| format!("Некорректный ответ Rotor: {}", e)),
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            Err(status_err(code, &body))
        }
        Err(e) => Err(format!("Нет связи: {}", e)),
    }
}

pub fn http_bytes(url: &str, timeout_secs: u64) -> Result<Vec<u8>, String> {
    let ag = agent(timeout_secs);
    match ag.get(url).call() {
        Ok(r) => {
            let mut buf = Vec::new();
            r.into_reader().take(80 * 1024 * 1024).read_to_end(&mut buf).map_err(|e| format!("Ошибка загрузки: {}", e))?;
            Ok(buf)
        }
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            Err(status_err(code, &body))
        }
        Err(e) => Err(format!("Нет связи: {}", e)),
    }
}

fn sv(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn field(v: &Value, key: &str) -> String {
    v.get(key).map(sv).unwrap_or_default()
}

/// Нормализует список id треков: убирает префикс провайдера (`yandex:`,
/// `vk:`, `spotify:`), пустые значения и дубли, сохраняя порядок.
fn clean_track_ids(ids: &[String], prefix: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for id in ids {
        let raw = id.trim();
        let raw = raw.strip_prefix(prefix).unwrap_or(raw).trim();
        if !raw.is_empty() && seen.insert(raw.to_string()) {
            out.push(raw.to_string());
        }
    }
    out
}

/// Жанр из ответа API: строка или первый непустой элемент массива.
fn genre_value(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Array(a) => a.iter().filter_map(|x| x.as_str()).map(str::trim).find(|s| !s.is_empty()).map(String::from),
        _ => None,
    }
}

fn md5_hex(input: &str) -> String {
    use sha2::Digest as _;
    let mut h = Md5::new();
    h.update(input.as_bytes());
    h.finalize().iter().map(|b| format!("{:02x}", b)).collect()
}

fn base64url(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

// ================================================================== SPOTIFY

pub fn spotify_friendly_error(raw: &str) -> String {
    let lower = raw.to_lowercase();
    if raw.starts_with("Нет связи") {
        return "Не удалось связаться со Spotify. Проверьте подключение к интернету.".into();
    }
    if lower.contains("invalid_grant") {
        return "Сессия входа Spotify истекла (refresh-токен Spotify действует 6 месяцев). Нажмите «Войти через Spotify» ещё раз.".into();
    }
    if lower.contains("invalid_client") || (lower.contains("client_id") && raw.starts_with("HTTP 400")) {
        return "Spotify не принял Client ID приложения. Проверьте Client ID в расширенных настройках Spotify или войдите заново.".into();
    }
    if raw.starts_with("HTTP 429") {
        return "Слишком много запросов к Spotify (лимит приложения). Подождите минуту и повторите.".into();
    }
    if lower.contains("premium subscription required") || lower.contains("active premium") {
        return "Spotify разрешает API только владельцу приложения с активной подпиской Spotify Premium. Оформите Premium на аккаунте, где создано приложение, и нажмите «Синхронизировать» ещё раз.".into();
    }
    if lower.contains("not registered") || lower.contains("may not be registered") {
        return "Этот аккаунт Spotify не добавлен в приложение. В тарифе Personal Spotify разрешает вход только владельцу и до 5 пользователей из User Management приложения в Spotify Developer Dashboard.".into();
    }
    if raw.starts_with("HTTP 404") {
        return "Spotify не нашёл запрошенный ресурс (404). Плейлисты самого Spotify закрыты для Web API — это нормально, остальные треки продолжают работать.".into();
    }
    if raw.starts_with("HTTP 403") {
        return "Spotify запретил запрос (403). В тарифе Personal API доступен только владельцу приложения и до 5 пользователям из User Management; для остальных нужно приложение Business-тарифа.".into();
    }
    if raw.starts_with("HTTP 400") {
        return "Spotify отклонил запрос. Проверьте Client ID и Redirect URI в настройках приложения Spotify.".into();
    }
    if raw.starts_with("HTTP 401") {
        return "Spotify отклонил запрос. Войдите через Spotify заново.".into();
    }
    if raw.starts_with("HTTP 5") {
        return "Сервис Spotify временно недоступен. Попробуйте ещё раз чуть позже.".into();
    }
    if raw.is_empty() { "Неизвестная ошибка".into() } else { raw.to_string() }
}

fn map_spotify_track(t: &Value) -> Option<Track> {
    if t.is_null()
        || t.get("is_local").and_then(|x| x.as_bool()).unwrap_or(false)
        || t.get("type").and_then(Value::as_str) == Some("episode")
    {
        return None;
    }
    let id = field(t, "id");
    if id.is_empty() {
        return None;
    }
    let album = t.get("album").cloned().unwrap_or(Value::Null);
    let images = album.get("images").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let cover = images.first().and_then(|i| i.get("url")).and_then(|u| u.as_str()).unwrap_or("").to_string();
    let artist = t.get("artists").and_then(|a| a.as_array()).map(|a| {
        a.iter().filter_map(|x| x.get("name").and_then(|n| n.as_str())).collect::<Vec<_>>().join(", ")
    }).unwrap_or_default();
    // С 2026 года Spotify убрал preview_url из Web API: поле больше не приходит,
    // а 30-секундное превью Tishora получает лениво со страницы embed-плеера
    // в момент воспроизведения (см. spotify_preview_url). Если поле всё же
    // пришло (старые ответы, тесты) — используем его сразу.
    let preview = t.get("preview_url").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(String::from);
    let playable = preview.is_some() || t.get("is_playable").and_then(Value::as_bool).unwrap_or(true);
    let external_url = t.get("external_urls").and_then(|e| e.get("spotify")).and_then(|x| x.as_str())
        .map(String::from)
        .unwrap_or_else(|| format!("https://open.spotify.com/track/{}", id));
    Some(Track {
        id: format!("spotify:{}", id),
        provider: "spotify".into(),
        provider_id: id,
        title: field(t, "name"),
        artist: if artist.is_empty() { "Spotify".into() } else { artist },
        album: field(&album, "name"),
        cover,
        duration: t.get("duration_ms").and_then(|x| x.as_f64()).unwrap_or(0.0) / 1000.0,
        playable: Some(playable),
        src: preview,
        external_url: Some(external_url),
        year: album.get("release_date").and_then(|x| x.as_str()).and_then(|s| s.get(..4)).and_then(|s| s.parse::<i64>().ok()),
        genre: genre_value(album.get("genres")),
        ..Default::default()
    })
}

/// Элемент `/playlists/{id}/items`: с 2026 года трек лежит в `item`,
/// а `track` оставлен Spotify как устаревший fallback.
fn spotify_playlist_entry(it: &Value) -> Option<&Value> {
    it.get("item")
        .filter(|v| v.is_object())
        .or_else(|| it.get("track").filter(|v| v.is_object()))
}

/// Достаёт ссылку на 30-секундное mp3-превью из JSON внутри HTML-страницы
/// embed-плеера Spotify (`"audioPreview":{"url":"https://p.scdn.co/..."}`).
/// Возвращает None, если превью у трека нет (`"audioPreview":null`).
pub fn parse_spotify_embed_preview(html: &str) -> Option<String> {
    let key = "\"audioPreview\"";
    let idx = html.find(key)?;
    let after_key = html[idx + key.len()..].trim_start();
    let obj = after_key.strip_prefix(':')?.trim_start().strip_prefix('{')?;
    let url_pos = obj.find("\"url\"")?;
    // Поле url должно идти до закрытия объекта audioPreview — иначе это уже другое поле.
    if obj[..url_pos].contains('}') {
        return None;
    }
    let after_url = obj[url_pos + 5..].trim_start().strip_prefix(':')?.trim_start();
    let after_quote = after_url.strip_prefix('"')?;
    let end = after_quote.find('"')?;
    // В JSON внутри страницы ссылка может быть экранирована: "https:\/\/p.scdn.co\/...".
    let url = after_quote[..end]
        .replace("\\/", "/")
        .replace("\\u0026", "&");
    if !url.starts_with("https://") {
        return None;
    }
    if url.contains("p.scdn.co") || url.contains("spotify") {
        Some(url)
    } else {
        None
    }
}

/// Достаёт ID трека Spotify из ссылки `https://open.spotify.com/track/...`
/// (в том числе с `/intl-xx/` и параметрами `?si=`) или URI `spotify:track:...`.
pub fn spotify_track_id_from_link(link: &str) -> Option<String> {
    let raw = link.trim();
    let rest = if let Some(r) = raw.strip_prefix("spotify:track:") {
        r
    } else {
        let marker = "/track/";
        let idx = raw.find(marker)?;
        &raw[idx + marker.len()..]
    };
    let id: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
    // Все ID треков Spotify состоят из 22 символов base62.
    (id.len() == 22).then_some(id)
}

/// Вытаскивает JSON `__NEXT_DATA__` из HTML embed-страницы Spotify.
fn spotify_embed_entity(html: &str) -> Option<Value> {
    let key = "__NEXT_DATA__";
    let idx = html.find(key)?;
    let gt = html[idx..].find('>')? + idx + 1;
    let end = html[gt..].find("</script>")? + gt;
    let data: Value = serde_json::from_str(html[gt..end].trim()).ok()?;
    data.get("props")?
        .get("pageProps")?
        .get("state")?
        .get("data")?
        .get("entity")
        .cloned()
}

/// Собирает трек из публичной embed-страницы Spotify: название, исполнители,
/// обложка, длительность и 30-секундное превью. Вход в Spotify и Web API не нужны.
pub fn parse_spotify_embed_track(html: &str, id: &str) -> Option<Track> {
    let entity = spotify_embed_entity(html)?;
    let mut title = field(&entity, "name");
    if title.is_empty() {
        title = field(&entity, "title");
    }
    if title.is_empty() {
        return None;
    }
    let artists = match entity.get("artists")? {
        Value::Array(list) => list
            .iter()
            .map(|a| field(a, "name"))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Value::Object(map) => map.get("name").map(sv).unwrap_or_default(),
        _ => String::new(),
    };
    let cover = entity
        .get("visualIdentity")
        .and_then(|v| v.get("image"))
        .and_then(Value::as_array)
        .and_then(|imgs| {
            imgs.iter()
                .filter_map(|img| {
                    let url = img.get("url").and_then(Value::as_str)?;
                    let size = img.get("maxWidth").and_then(Value::as_u64).unwrap_or(0);
                    Some((size, url.to_string()))
                })
                .max_by_key(|(size, _)| *size)
                .map(|(_, url)| url)
        })
        .unwrap_or_default();
    let preview = entity
        .get("audioPreview")
        .and_then(|p| p.get("url"))
        .and_then(Value::as_str)
        .filter(|u| u.starts_with("https://"))
        .map(String::from);
    let duration = entity.get("duration").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
    let year = entity
        .get("releaseDate")
        .and_then(|r| r.get("isoString"))
        .and_then(Value::as_str)
        .and_then(|s| s.get(..4))
        .and_then(|s| s.parse::<i64>().ok());
    Some(Track {
        id: format!("spotify:{}", id),
        provider: "spotify".into(),
        provider_id: id.to_string(),
        title,
        artist: if artists.is_empty() { "Spotify".into() } else { artists },
        cover,
        duration,
        playable: Some(preview.is_some()),
        src: preview,
        external_url: Some(format!("https://open.spotify.com/track/{}", id)),
        year,
        ..Default::default()
    })
}

/// Загружает трек по ID через публичную embed-страницу Spotify. Работает без
/// входа в Spotify, Client ID и Premium; полный трек открывается в Spotify.
pub fn spotify_embed_track(track_id: &str) -> Result<Track, String> {
    let raw = track_id.trim();
    let id = raw.strip_prefix("spotify:").unwrap_or(raw);
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("Spotify: некорректный идентификатор трека.".into());
    }
    let url = format!("https://open.spotify.com/embed/track/{}", id);
    let ag = agent(14);
    let html = get_text(&ag, &url, &[("Accept-Language", "en")]).map_err(|e| {
        if e.starts_with("HTTP 404") {
            "Spotify не нашёл трек по этой ссылке (404).".to_string()
        } else {
            "Не удалось получить трек Spotify. Проверьте ссылку и подключение к интернету.".to_string()
        }
    })?;
    parse_spotify_embed_track(&html, id)
        .ok_or_else(|| "Spotify не отдал данные этого трека. Проверьте ссылку — она должна вести на трек.".to_string())
}

/// Лениво получает 30-секундное превью трека со страницы embed-плеера Spotify.
/// `track_id` — идентификатор Spotify (можно с префиксом `spotify:`).
pub fn spotify_preview_url(track_id: &str) -> Result<String, String> {
    let raw = track_id.trim();
    let id = raw.strip_prefix("spotify:").unwrap_or(raw);
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("Spotify: некорректный идентификатор трека.".into());
    }
    let url = format!("https://open.spotify.com/embed/track/{}", id);
    let ag = agent(14);
    let html = get_text(&ag, &url, &[("Accept-Language", "en")])?;
    parse_spotify_embed_preview(&html)
        .ok_or_else(|| "Spotify не отдал превью для этого трека — полный трек можно открыть в Spotify.".to_string())
}

fn spotify_refresh(agent: &ureq::Agent, cfg: &mut SpotifyCfg) -> Result<(), String> {
    let now = now_ms();
    if !cfg.access_token.is_empty() && (cfg.expires_at == 0 || now + 60_000 < cfg.expires_at) {
        return Ok(());
    }
    let client_id = spotify_effective_client_id(&cfg.client_id);
    if client_id.is_empty() {
        return Err("Не задан Client ID приложения Spotify. Укажите его в расширенных настройках Spotify.".into());
    }
    if cfg.refresh_token.is_empty() {
        return Err("Сессия входа Spotify истекла — нажмите «Войти через Spotify» ещё раз.".into());
    }
    let form = [
        ("grant_type", "refresh_token"),
        ("refresh_token", cfg.refresh_token.as_str()),
        ("client_id", client_id.as_str()),
    ];
    let (status, d) = post_form(agent, SPOTIFY_TOKEN, &form)?;
    if status == 200 {
        if let Some(at) = d.get("access_token").and_then(|x| x.as_str()) {
            cfg.access_token = at.to_string();
            if let Some(rt) = d.get("refresh_token").and_then(|x| x.as_str()) {
                cfg.refresh_token = rt.to_string();
            }
            if let Some(exp) = d.get("expires_in").and_then(|x| x.as_u64()) {
                cfg.expires_at = now_ms() + exp * 1000;
            }
            return Ok(());
        }
    }
    let msg = d.get("error_description").and_then(|x| x.as_str())
        .or_else(|| d.get("error").and_then(|x| x.as_str()))
        .map(String::from)
        .unwrap_or_else(|| format!("HTTP {}", status));
    Err(msg)
}

fn spotify_get(cfg: &mut SpotifyCfg, path_or_url: &str) -> Result<Value, String> {
    let ag = agent(16);
    let build = |_cfg: &SpotifyCfg| -> String {
        if path_or_url.starts_with("https://") {
            path_or_url.to_string()
        } else {
            format!("{}{}", SPOTIFY_API, path_or_url)
        }
    };
    spotify_refresh(&ag, cfg)?;
    let url = build(cfg);
    let auth = format!("Bearer {}", cfg.access_token);
    match get_json(&ag, &url, &[("Authorization", auth.as_str())]) {
        Ok(v) => Ok(v),
        Err(e) if e.starts_with("HTTP 401") => {
            cfg.access_token.clear();
            spotify_refresh(&ag, cfg)?;
            let auth = format!("Bearer {}", cfg.access_token);
            get_json(&ag, &url, &[("Authorization", auth.as_str())])
        }
        Err(e) => Err(e),
    }
}

pub fn sync_spotify(cfg: &mut SpotifyCfg) -> Result<Imported, String> {
    let run = |cfg: &mut SpotifyCfg| -> Result<Imported, String> {
        let me = spotify_get(cfg, "/me").map_err(|e| spotify_friendly_error(&e))?;
        let images = me.get("images").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let user = UserInfo {
            name: {
                let dn = field(&me, "display_name");
                if dn.is_empty() { field(&me, "id") } else { dn }
            },
            login: field(&me, "id"),
            id: me.get("id").cloned().unwrap_or(Value::Null),
            avatar: images.first().and_then(|i| i.get("url")).and_then(|u| u.as_str()).unwrap_or("").to_string(),
            // Spotify убрал поле product из ответа /me (2026) — тариф из API больше не узнать.
            product: String::new(),
        };
        let mut tracks: Vec<Track> = Vec::new();
        let mut playlists: Vec<Playlist> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut liked_track_ids = Vec::new();
        let mut add = |t: Option<Track>, tracks: &mut Vec<Track>| {
            if let Some(t) = t {
                if seen.insert(t.id.clone()) {
                    tracks.push(t);
                }
            }
        };
        let mut first_err: Option<String> = None;

        // Любимые треки: до 20 страниц по 50 = 1000 треков.
        let mut url = "/me/tracks?limit=50".to_string();
        let mut pages = 0;
        while !url.is_empty() && pages < 20 {
            match spotify_get(cfg, &url) {
                Ok(page) => {
                    if let Some(items) = page.get("items").and_then(|x| x.as_array()) {
                        for it in items {
                            if let Some(t) = it.get("track") {
                                if let Some(mapped) = map_spotify_track(t) {
                                    liked_track_ids.push(mapped.id.clone());
                                    add(Some(mapped), &mut tracks);
                                }
                            }
                        }
                    }
                    url = page.get("next").and_then(|x| x.as_str()).unwrap_or("").to_string();
                }
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                    break;
                }
            }
            pages += 1;
        }

        // Плейлисты: загружаем все страницы списка; содержимое плейлиста читаем
        // постранично с верхним пределом 1000 треков на один запуск синхронизации.
        let mut pls: Vec<Value> = Vec::new();
        let mut url = "/me/playlists?limit=50".to_string();
        let mut pages = 0;
        while !url.is_empty() && pages < 20 && pls.len() < 1000 {
            match spotify_get(cfg, &url) {
                Ok(page) => {
                    if let Some(items) = page.get("items").and_then(|x| x.as_array()) {
                        pls.extend(items.iter().cloned());
                    }
                    url = page.get("next").and_then(|x| x.as_str()).unwrap_or("").to_string();
                }
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                    break;
                }
            }
            pages += 1;
        }
        for pl in &pls {
            let pl_id = field(pl, "id");
            if pl_id.is_empty() {
                continue;
            }
            let mut pl_tracks: Vec<Track> = Vec::new();
            // С 2026 года содержимое плейлиста читается через /playlists/{id}/items
            // (старый /tracks отключён), а элемент трека лежит в items[].item
            // (items[].track оставлен как устаревший fallback).
            let mut url = format!("/playlists/{}/items?limit=100", urlencoding::encode(&pl_id));
            let mut pages = 0;
            let mut ok_any = true;
            while !url.is_empty() && pages < 10 && pl_tracks.len() < 1000 {
                match spotify_get(cfg, &url) {
                    Ok(full) => {
                        if let Some(items) = full.get("items").and_then(|x| x.as_array()) {
                            for it in items {
                                if let Some(t) = spotify_playlist_entry(it) {
                                    if let Some(m) = map_spotify_track(t) {
                                        add(Some(m.clone()), &mut tracks);
                                        pl_tracks.push(m);
                                    }
                                }
                            }
                        }
                        url = full.get("next").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    }
                    Err(e) => {
                        ok_any = false;
                        // Плейлисты самого Spotify (редакционные) закрыты для Web API
                        // и отвечают 404/403 — пропускаем их молча, остальные плейлисты
                        // и лайки продолжают импортироваться.
                        let skipped_editorial = e.starts_with("HTTP 404") || e.starts_with("HTTP 403");
                        if !skipped_editorial && first_err.is_none() {
                            first_err = Some(e);
                        }
                        break;
                    }
                }
                pages += 1;
            }
            if !ok_any && pl_tracks.is_empty() {
                continue;
            }
            let images = pl.get("images").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            playlists.push(Playlist {
                id: format!("spotify:pl:{}", pl_id),
                provider: "spotify".into(),
                title: field(pl, "name"),
                description: field(pl, "description"),
                track_ids: pl_tracks.iter().map(|t| t.id.clone()).collect(),
                cover: images.first().and_then(|i| i.get("url")).and_then(|u| u.as_str()).map(String::from),
                external_url: pl.get("external_urls").and_then(|e| e.get("spotify")).and_then(|x| x.as_str()).map(String::from),
                ..Default::default()
            });
        }
        liked_track_ids.truncate(1000);
        if !liked_track_ids.is_empty() {
            let liked_count = liked_track_ids.len() as i64;
            playlists.push(Playlist {
                id: "spotify:pl:liked".into(),
                provider: "spotify".into(),
                title: "Понравилось".into(),
                description: "Треки, сохранённые в Spotify".into(),
                track_ids: liked_track_ids,
                external_url: Some("https://open.spotify.com/collection/tracks".into()),
                count: Some(liked_count),
                ..Default::default()
            });
        }
        if tracks.is_empty() {
            if let Some(e) = first_err {
                return Err(spotify_friendly_error(&e));
            }
        }
        Ok(Imported { user: Some(user), tracks, playlists })
    };
    run(cfg)
}

/// Поиск по нескольким типам каталога. Пагинация ограничена двумя страницами,
/// чтобы длинные запросы не создавать лишнюю нагрузку на сервисы.
pub fn spotify_catalog_search(cfg: &mut SpotifyCfg, q: &str) -> Result<CatalogSearch, String> {
    let mut out = CatalogSearch::default();
    let mut seen = std::collections::HashSet::new();
    for offset in [0, 10] {
        let path = format!(
            "/search?type=track,artist,album,playlist&limit=10&offset={}&q={}",
            offset,
            urlencoding::encode(q)
        );
        let data = spotify_get(cfg, &path).map_err(|e| spotify_friendly_error(&e))?;
        if let Some(items) = data.get("tracks").and_then(|v| v.get("items")).and_then(Value::as_array) {
            for raw in items {
                if let Some(t) = map_spotify_track(raw) {
                    if seen.insert(t.id.clone()) { out.tracks.push(t); }
                }
            }
        }
        for (key, target) in [
            ("artists", &mut out.artists),
            ("albums", &mut out.albums),
            ("playlists", &mut out.playlists),
        ] {
            if let Some(items) = data.get(key).and_then(|v| v.get("items")).and_then(Value::as_array) {
                for raw in items {
                    let title = field(raw, "name");
                    if title.is_empty() { continue; }
                    let cover = raw.get("images").and_then(Value::as_array)
                        .and_then(|a| a.first()).map(|v| field(v, "url")).unwrap_or_default();
                    let subtitle = if key == "artists" {
                        field(raw, "type")
                    } else if key == "albums" {
                        raw.get("artists").and_then(Value::as_array)
                            .map(|a| a.iter().map(|x| field(x, "name")).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "))
                            .unwrap_or_default()
                    } else {
                        field(raw.get("owner").unwrap_or(&Value::Null), "display_name")
                    };
                    let url = raw.get("external_urls").map(|v| field(v, "spotify")).unwrap_or_default();
                    if !target.iter().any(|e| e.title == title && e.url == url) {
                        target.push(SearchEntity { title, subtitle, cover, url });
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Яндекс отдаёт сразу несколько типов каталога в `/search?type=all`.
pub fn yandex_catalog_search(cfg: &mut YandexCfg, q: &str) -> Result<CatalogSearch, String> {
    let ag = agent(20);
    let mut out = CatalogSearch::default();
    let mut seen = std::collections::HashSet::new();
    for page in 0..2 {
        let path = format!("/search?text={}&type=all&page={}&nocorrect=false", urlencoding::encode(q), page);
        let data = yandex_get(&ag, cfg, &path).map_err(|e| yandex_friendly_error(&e))?;
        let result = data.get("result").unwrap_or(&Value::Null);
        let tracks = result.get("tracks").and_then(|v| v.get("results")).and_then(Value::as_array);
        if let Some(items) = tracks {
            for raw in items {
                if let Some(t) = map_yandex_track(raw) {
                    if seen.insert(t.id.clone()) { out.tracks.push(t); }
                }
            }
        }
        for (key, dest) in [
            ("artists", &mut out.artists),
            ("albums", &mut out.albums),
            ("playlists", &mut out.playlists),
        ] {
            let items = result.get(key).and_then(|v| v.get("results")).and_then(Value::as_array);
            if let Some(items) = items {
                for raw in items {
                    let title = field(raw, "name");
                    let title = if title.is_empty() { field(raw, "title") } else { title };
                    if title.is_empty() { continue; }
                    let cover_uri = field(raw, "coverUri");
                    let cover = if cover_uri.is_empty() { String::new() } else {
                        format!("https://{}", cover_uri.replace("%%", "400x400"))
                    };
                    let subtitle = field(raw, "description");
                    let url = field(raw, "url");
                    if !dest.iter().any(|e| e.title == title && e.url == url) {
                        dest.push(SearchEntity { title, subtitle, cover, url });
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Активная сессия персональной волны. `queue` хранит формат Rotor id:album_id,
/// а tracks — только очищенные от рекламных элементов рекомендации.
#[derive(Clone, Debug, Default)]
pub struct YandexWaveSession {
    pub radio_session_id: String,
    pub batch_id: String,
    pub queue: Vec<String>,
    pub tracks: Vec<Track>,
    pub terminated: bool,
}

#[derive(Clone, Debug, Default)]
pub struct YandexWaveBatch {
    pub batch_id: String,
    pub tracks: Vec<Track>,
    pub queue: Vec<String>,
    pub terminated: bool,
    pub unknown_session: bool,
    pub ads_only: bool,
}

fn rotor_track(raw: &Value) -> Option<(Track, String)> {
    let track = raw.get("track")?;
    let mapped = map_yandex_track(track)?;
    let album_id = track
        .get("albums")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .map(|a| field(a, "id"))
        .filter(|s| !s.is_empty());
    let queue_id = album_id
        .map(|album| format!("{}:{}", mapped.provider_id, album))
        .unwrap_or_else(|| mapped.provider_id.clone());
    Some((mapped, queue_id))
}

fn rotor_sequence(data: &Value) -> (Vec<Track>, Vec<String>, bool) {
    let sequence = data.get("sequence").and_then(Value::as_array);
    let mut tracks = Vec::new();
    let mut queue = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut ads = 0usize;
    let mut non_ads = 0usize;
    if let Some(sequence) = sequence {
        for item in sequence {
            if field(item, "type") != "track" {
                continue;
            }
            if let Some(raw) = item.get("track") {
                if field(raw, "title") == "Промокод Upgrade" {
                    ads += 1;
                    continue;
                }
                non_ads += 1;
            }
            if let Some((track, queue_id)) = rotor_track(item) {
                if seen.insert(track.id.clone()) {
                    tracks.push(track);
                    queue.push(queue_id);
                }
            }
        }
    }
    (tracks, queue, ads > 0 && non_ads == 0)
}

/// Создаёт новую персональную волну Rotor по проверенным сервером сидам.
pub fn rotor_session_new(
    cfg: &mut YandexCfg,
    seeds: &[String],
) -> Result<YandexWaveSession, String> {
    let ag = agent(25);
    let body = serde_json::json!({
        "seeds": seeds,
        "includeTracksInResponse": true,
        "includeWaveModel": false
    });
    let data = post_json(
        &ag,
        &format!("{}/rotor/session/new", YANDEX_API),
        cfg,
        &body,
    )
    .map_err(|e| yandex_friendly_error(&e))?;
    let session_id = field(&data, "radioSessionId");
    if session_id.is_empty() {
        return Err("Яндекс Rotor не создал сессию «Моей волны».".into());
    }
    let (tracks, queue, ads_only) = rotor_sequence(&data);
    if tracks.is_empty() {
        return Err(if ads_only {
            "Rotor вернул только «Промокод Upgrade». Похоже, для этого аккаунта рекомендации временно недоступны."
                .into()
        } else {
            "Яндекс Rotor пока не вернул рекомендации. Попробуйте обновить волну."
                .into()
        });
    }
    Ok(YandexWaveSession {
        radio_session_id: session_id,
        batch_id: field(&data, "batchId"),
        queue,
        tracks,
        terminated: data
            .get("terminated")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

/// Запрашивает следующую порцию сессии. При unknownSession вызывающая сторона
/// создаёт новую сессию с теми же сидами и сохранённой очередью.
pub fn rotor_session_tracks(
    cfg: &mut YandexCfg,
    session: &YandexWaveSession,
) -> Result<YandexWaveBatch, String> {
    let ag = agent(25);
    let data = post_json(
        &ag,
        &format!(
            "{}/rotor/session/{}/tracks",
            YANDEX_API,
            urlencoding::encode(&session.radio_session_id)
        ),
        cfg,
        &serde_json::json!({ "queue": session.queue }),
    )
    .map_err(|e| yandex_friendly_error(&e))?;
    let unknown = data
        .get("unknownSession")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let (tracks, queue, ads_only) = rotor_sequence(&data);
    Ok(YandexWaveBatch {
        batch_id: field(&data, "batchId"),
        tracks,
        queue,
        terminated: data
            .get("terminated")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        unknown_session: unknown,
        ads_only,
    })
}

/// Обратная связь Rotor (это обучает рекомендации и не меняет коллекцию лайков).
pub fn rotor_feedback(
    cfg: &mut YandexCfg,
    session_id: &str,
    batch_id: &str,
    event_type: &str,
    track_id: Option<&str>,
    played_seconds: Option<f64>,
) -> Result<(), String> {
    let ag = agent(15);
    let mut event = serde_json::Map::new();
    event.insert("type".into(), Value::String(event_type.into()));
    event.insert(
        "timestamp".into(),
        Value::String(format_rotor_timestamp(now_ms())),
    );
    if let Some(id) = track_id {
        event.insert("trackId".into(), Value::String(id.into()));
    }
    if let Some(seconds) = played_seconds {
        event.insert("totalPlayedSeconds".into(), serde_json::json!(seconds.max(0.0)));
    }
    let mut body = serde_json::Map::new();
    body.insert("event".into(), Value::Object(event));
    if !batch_id.is_empty() {
        body.insert("batchId".into(), Value::String(batch_id.into()));
    }
    if event_type == "radioStarted" {
        body.insert(
            "from".into(),
            Value::String("radio-mobile-user-onyourwave".into()),
        );
    }
    post_json(
        &ag,
        &format!(
            "{}/rotor/session/{}/feedback",
            YANDEX_API,
            urlencoding::encode(session_id)
        ),
        cfg,
        &Value::Object(body),
    )
    .map(|_| ())
    .map_err(|e| yandex_friendly_error(&e))
}

fn format_rotor_timestamp(ms: u64) -> String {
    // Rotor accepts unix milliseconds too; ISO-8601 is preferred by its API.
    // Avoid a new time dependency by using a Gregorian civil-date conversion.
    let secs = (ms / 1000) as i64;
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    let day_secs = secs.rem_euclid(86_400);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        year,
        month,
        day,
        day_secs / 3600,
        (day_secs / 60) % 60,
        day_secs % 60,
        ms % 1000
    )
}

/// Идентификаторы миксов VK: «Для вас» и «Мои треки».
pub const VK_MIX_FOR_YOU: &str = "common";
pub const VK_MIX_MY_MUSIC: &str = "my_music";

/// Рекомендации VK Audio; API может запрещать метод отдельным типам токена.
#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct VkMixOption {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub selected: bool,
}

#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
pub struct VkMixCategory {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub options: Vec<VkMixOption>,
}

pub type VkMixOptions = std::collections::HashMap<String, Vec<String>>;

pub fn vk_mix_selected_options(categories: &[VkMixCategory]) -> VkMixOptions {
    categories
        .iter()
        .filter_map(|category| {
            if category.id.is_empty() {
                return None;
            }
            let selected: Vec<String> = category
                .options
                .iter()
                .filter(|option| option.selected && !option.id.is_empty())
                .map(|option| option.id.clone())
                .collect();
            (!selected.is_empty()).then(|| (category.id.clone(), selected))
        })
        .collect()
}

/// Смешивает сохранённый выбор пользователя с категориями, которые вернул VK.
/// Так же, как в VK Музыке: выбор хранится только для непустых категорий, а
/// пустая или отсутствующая категория означает «без предпочтения» — тогда
/// подставляется выбор VK по умолчанию. Устаревшие опции отбрасываются,
/// а новые категории получают значения VK.
pub fn vk_mix_merge_options(categories: &[VkMixCategory], saved: &VkMixOptions) -> VkMixOptions {
    let defaults_all = vk_mix_selected_options(categories);
    let mut out = VkMixOptions::new();
    for category in categories {
        if category.id.is_empty() {
            continue;
        }
        let kept: Vec<String> = match saved.get(&category.id) {
            Some(existing) => category
                .options
                .iter()
                .filter(|option| !option.id.is_empty() && existing.iter().any(|id| id == &option.id))
                .map(|option| option.id.clone())
                .collect(),
            None => Vec::new(),
        };
        if !kept.is_empty() {
            out.insert(category.id.clone(), kept);
            continue;
        }
        if let Some(defaults) = defaults_all.get(&category.id) {
            out.insert(category.id.clone(), defaults.clone());
        }
    }
    out
}

/// JSON для параметра `options` метода audio.getStreamMixAudios.
/// Пустые категории не отправляются, ключи отсортированы для стабильности.
pub fn vk_mix_payload(options: &VkMixOptions) -> Option<String> {
    let sorted: std::collections::BTreeMap<&String, &Vec<String>> = options
        .iter()
        .filter(|(key, values)| !key.is_empty() && !values.is_empty())
        .collect();
    if sorted.is_empty() {
        return None;
    }
    serde_json::to_string(&sorted).ok()
}

fn vk_api_post(
    agent: &ureq::Agent,
    token: &str,
    method: &str,
    params: &[(&str, String)],
) -> Result<Value, String> {
    if token.is_empty() {
        return Err("Укажите токен доступа VK".into());
    }
    let mut fields = vec![
        ("v".to_string(), "5.207".to_string()),
        ("access_token".to_string(), token.to_string()),
        ("lang".to_string(), "ru".to_string()),
    ];
    fields.extend(params.iter().map(|(key, value)| ((*key).to_string(), value.clone())));
    let form: Vec<(&str, &str)> = fields
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let url = format!("https://api.vk.ru/method/{}", method);
    let data = match agent.post(&url).send_form(&form) {
        Ok(response) => response.into_json::<Value>().map_err(|e| format!("Некорректный ответ VK: {}", e))?,
        Err(ureq::Error::Status(_, response)) => {
            response.into_json::<Value>().unwrap_or(Value::Null)
        }
        Err(error) => return Err(format!("Нет связи: {}", error)),
    };
    if let Some(err) = data.get("error") {
        let code = err.get("error_code").and_then(Value::as_i64).unwrap_or_default();
        let message = field(err, "error_msg");
        return Err(match code {
            3 => "VK не поддерживает VK Микс для этого токена. Получите новый токен VK Музыки и повторите.".into(),
            5 => "Токен VK не подошёл или истёк. Получите новый токен и вставьте его в карточку VK Музыки.".into(),
            6 => "Слишком много запросов к VK. Подождите минуту и повторите.".into(),
            15 => "VK отказал в доступе к VK Миксу для этого токена.".into(),
            18 => "Страница VK Микса удалена или недоступна для этого аккаунта.".into(),
            _ => format!("VK API: {}", if message.is_empty() { format!("ошибка {}", code) } else { message }),
        });
    }
    Ok(data.get("response").cloned().unwrap_or(data))
}

pub fn vk_mix_settings(cfg: &VkCfg, device_id: &str, mix_id: &str) -> Result<Vec<VkMixCategory>, String> {
    let ag = agent(20);
    let token = parse_vk_token(&cfg.token);
    let response = vk_api_post(
        &ag,
        &token,
        "audio.getStreamMixSettings",
        &[
            ("mix_id", mix_id.to_string()),
            ("device_id", device_id.to_string()),
        ],
    )?;
    let categories = response
        .get("settings")
        .and_then(|settings| settings.get("mix_categories"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    categories
        .into_iter()
        .map(|category| serde_json::from_value(category).map_err(|e| format!("Некорректные настройки VK Микса: {}", e)))
        .collect()
}

/// Запрашивает партию потока VK Микса. `append = false` запускает поток заново
/// с переданными настройками, `append = true` продолжает уже запущенный поток.
/// Возвращает все треки партии без локальной жанровой фильтрации: поток — единая
/// лента рекомендаций, и терять из неё треки нельзя.
pub fn vk_mix_tracks(
    cfg: &VkCfg,
    mix_id: &str,
    device_id: &str,
    append: bool,
    options: &VkMixOptions,
) -> Result<Vec<Track>, String> {
    let ag = agent(20);
    let token = parse_vk_token(&cfg.token);
    let mut params = vec![
        ("mix_id", mix_id.to_string()),
        ("append", if append { "1" } else { "0" }.to_string()),
        ("count", "50".to_string()),
        ("device_id", device_id.to_string()),
    ];
    if let Some(payload) = vk_mix_payload(options) {
        params.push(("options", payload));
    }
    let response = vk_api_post(&ag, &token, "audio.getStreamMixAudios", &params)?;
    let mut seen = std::collections::HashSet::new();
    let tracks: Vec<Track> = vk_pick_items(&response)
        .iter()
        .filter_map(map_vk_track)
        .filter(|track| seen.insert(track.id.clone()))
        .collect();
    Ok(tracks)
}

/// Проверяет, что выданный Spotify токен содержит доступы, нужные «Волне Spotify»
/// (топ-треки и недавние прослушивания). У токенов, выданных до обновления Tishora,
/// этих доступов нет — помогает подсказать пользователю войти заново.
pub fn spotify_has_wave_scopes(scope: &str) -> bool {
    let s = scope.to_lowercase();
    s.contains("user-top-read") && s.contains("user-read-recently-played")
}

fn spotify_note_artist(
    raw_track: &Value,
    artist_counts: &mut std::collections::HashMap<String, (String, usize)>,
    artist_ids: &mut std::collections::HashMap<String, String>,
) {
    let Some(arts) = raw_track.get("artists").and_then(Value::as_array) else { return };
    for a in arts {
        let name = field(a, "name");
        let key = name.trim().to_lowercase();
        if key.is_empty() {
            continue;
        }
        let entry = artist_counts.entry(key.clone()).or_insert_with(|| (name.trim().to_string(), 0));
        entry.1 += 1;
        let id = field(a, "id");
        if !id.is_empty() {
            artist_ids.entry(key).or_insert(id);
        }
    }
}

/// «Волна Spotify» без Recommendations API (он удалён Spotify в 2026 году).
/// Сиды — топ-треки за 4 недели и полгода, недавно прослушанные и сохранённые
/// треки, а также история Tishora. Похожие треки ищутся через `/search` по
/// любимым исполнителям и жанрам (жанры берутся из `/artists?ids=`), затем
/// до 24 новых треков смешиваются с 12 знакомыми и перемешиваются.
pub fn spotify_wave(cfg: &mut SpotifyCfg, seed_ids: &[String]) -> Result<Vec<Track>, String> {
    use std::collections::{HashMap, HashSet};

    let mut known: Vec<Track> = Vec::new();
    let mut known_ids: HashSet<String> = HashSet::new();
    let mut artist_counts: HashMap<String, (String, usize)> = HashMap::new();
    let mut artist_ids: HashMap<String, String> = HashMap::new();
    let mut first_err: Option<String> = None;

    // 1. Сиды из аккаунта Spotify.
    for (path, nested) in [
        ("/me/top/tracks?limit=20&time_range=short_term", false),
        ("/me/top/tracks?limit=20&time_range=medium_term", false),
        ("/me/player/recently-played?limit=30", true),
        ("/me/tracks?limit=30", true),
    ] {
        match spotify_get(cfg, path) {
            Ok(d) => {
                if let Some(items) = d.get("items").and_then(Value::as_array) {
                    for raw in items {
                        let t = if nested { raw.get("track").unwrap_or(&Value::Null) } else { raw };
                        if let Some(m) = map_spotify_track(t) {
                            if m.playable != Some(false) && known_ids.insert(m.id.clone()) {
                                spotify_note_artist(t, &mut artist_counts, &mut artist_ids);
                                known.push(m);
                            }
                        }
                    }
                }
            }
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    }
    // Треки из истории Tishora тоже дают исполнителей для поиска похожих.
    let ids: Vec<String> = seed_ids
        .iter()
        .filter_map(|id| id.strip_prefix("spotify:"))
        .filter(|id| !id.is_empty())
        .take(10)
        .map(String::from)
        .collect();
    if !ids.is_empty() {
        let path = format!("/tracks?ids={}", urlencoding::encode(&ids.join(",")));
        if let Ok(d) = spotify_get(cfg, &path) {
            if let Some(items) = d.get("tracks").and_then(Value::as_array) {
                for t in items {
                    if let Some(m) = map_spotify_track(t) {
                        if m.playable != Some(false) && known_ids.insert(m.id.clone()) {
                            spotify_note_artist(t, &mut artist_counts, &mut artist_ids);
                            known.push(m);
                        }
                    }
                }
            }
        }
    }
    if known.is_empty() && first_err.is_some() {
        return Err(spotify_friendly_error(first_err.as_deref().unwrap_or("")));
    }

    // Топ исполнителей по частоте в сидах.
    let mut top_artists: Vec<(String, usize, String)> = artist_counts
        .into_iter()
        .map(|(k, (name, count))| (name, count, artist_ids.remove(&k).unwrap_or_default()))
        .collect();
    top_artists.sort_by(|a, b| {
        b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });

    // 2. Жанры любимых исполнителей через /artists?ids=.
    let mut genres: Vec<String> = Vec::new();
    let art_ids: Vec<&str> = top_artists
        .iter()
        .filter(|(_, _, id)| !id.is_empty())
        .take(8)
        .map(|(_, _, id)| id.as_str())
        .collect();
    if !art_ids.is_empty() {
        let path = format!("/artists?ids={}", art_ids.join(","));
        if let Ok(d) = spotify_get(cfg, &path) {
            let mut counts: HashMap<String, usize> = HashMap::new();
            if let Some(arts) = d.get("artists").and_then(Value::as_array) {
                for a in arts {
                    if let Some(gs) = a.get("genres").and_then(Value::as_array) {
                        for g in gs {
                            if let Some(name) = g.as_str() {
                                let n = name.trim().to_lowercase();
                                if !n.is_empty() {
                                    *counts.entry(n).or_insert(0) += 1;
                                }
                            }
                        }
                    }
                }
            }
            let mut gv: Vec<(String, usize)> = counts.into_iter().collect();
            gv.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            genres = gv.into_iter().map(|(g, _)| g).take(3).collect();
        }
    }

    // 3. Похожие треки через /search (limit в Spotify не больше 10).
    let mut fresh: Vec<Track> = Vec::new();
    let mut fresh_ids: HashSet<String> = known_ids.clone();
    let mut queries: Vec<String> = Vec::new();
    for (name, _, _) in top_artists.iter().take(3) {
        let clean = name.replace('"', " ").trim().to_string();
        if !clean.is_empty() {
            queries.push(format!("artist:\"{}\"", clean));
        }
    }
    for g in genres.iter().take(2) {
        let clean = g.replace('"', " ").trim().to_string();
        if !clean.is_empty() {
            queries.push(format!("genre:\"{}\"", clean));
        }
    }
    let mut search_ok = 0usize;
    let mut search_err: Option<String> = None;
    for q in &queries {
        let path = format!("/search?type=track&limit=10&q={}", urlencoding::encode(q));
        match spotify_get(cfg, &path) {
            Ok(d) => {
                search_ok += 1;
                if let Some(items) = d.get("tracks").and_then(|t| t.get("items")).and_then(Value::as_array) {
                    for raw in items {
                        if let Some(t) = map_spotify_track(raw) {
                            if t.playable != Some(false) && fresh_ids.insert(t.id.clone()) {
                                fresh.push(t);
                            }
                        }
                    }
                }
            }
            Err(e) => {
                if search_err.is_none() {
                    search_err = Some(e);
                }
            }
        }
    }
    if fresh.is_empty() && known.is_empty() {
        let detail = search_err
            .or(first_err)
            .unwrap_or_else(|| "Spotify не вернул треки для волны.".into());
        return Err(spotify_friendly_error(&detail));
    }
    let _ = search_ok;

    // 4. Смешиваем новинки со знакомыми треками и перемешиваем.
    use rand::seq::SliceRandom;
    let mut rng = rand::thread_rng();
    fresh.shuffle(&mut rng);
    let mut familiar = known;
    familiar.shuffle(&mut rng);
    let mut out: Vec<Track> = fresh.into_iter().take(24).collect();
    out.extend(familiar.into_iter().take(12));
    out.shuffle(&mut rng);
    if out.is_empty() {
        return Err("Spotify не вернул треки для волны. Послушайте несколько треков в Spotify и попробуйте снова.".into());
    }
    Ok(out)
}

/// Загружает метаданные треков Spotify по id через Web API (нужен вход).
/// Используется для восстановления старых лайков, от которых остались только id.
pub fn spotify_tracks_by_ids(cfg: &mut SpotifyCfg, ids: &[String]) -> Result<Vec<Track>, String> {
    let clean = clean_track_ids(ids, "spotify:");
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    let mut out: Vec<Track> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut first_err: Option<String> = None;
    for batch in clean.chunks(50) {
        let path = format!("/tracks?ids={}", urlencoding::encode(&batch.join(",")));
        match spotify_get(cfg, &path) {
            Ok(data) => {
                if let Some(items) = data.get("tracks").and_then(Value::as_array) {
                    for raw in items {
                        if let Some(t) = map_spotify_track(raw) {
                            if seen.insert(t.id.clone()) {
                                out.push(t);
                            }
                        }
                    }
                }
            }
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(spotify_friendly_error(&e));
                }
            }
        }
    }
    if out.is_empty() {
        if let Some(e) = first_err {
            return Err(e);
        }
    }
    Ok(out)
}

/// Вход Spotify (Authorization Code + PKCE): поднимает loopback-сервер, открывает браузер,
/// ждёт код на `/__tishora/spotify/callback` и меняет его на токены.
pub fn spotify_login(client_id: &str, stop: &std::sync::atomic::AtomicBool) -> Result<SpotifyCfg, String> {
    use rand::RngCore;
    // Пустой Client ID допустим, если сборка несёт встроенный Client ID Tishora.
    // В настройках сохраняем именно пользовательский Client ID (или пусто),
    // чтобы встроенный ID можно было обновлять новыми сборками.
    let user_client_id = client_id.trim().to_string();
    let client_id = spotify_effective_client_id(&user_client_id);
    if client_id.is_empty() {
        return Err("Укажите Client ID приложения Spotify в расширенных настройках Spotify — или используйте сборку Tishora со встроенным Client ID.".into());
    }
    let mut verifier_bytes = [0u8; 48];
    rand::thread_rng().fill_bytes(&mut verifier_bytes);
    let verifier = base64url(&verifier_bytes);
    let mut h = Sha256::new();
    h.update(verifier.as_bytes());
    let challenge = base64url(&h.finalize());
    let mut state_bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut state_bytes);
    let state = base64url(&state_bytes);

    // Ищем свободный порт из диапазона 47317..47357 (Spotify разрешает любой порт для 127.0.0.1).
    let mut server = None;
    let mut redirect = String::new();
    for port in 47317u16..47357 {
        let addr = format!("127.0.0.1:{}", port);
        if let Ok(s) = tiny_http::Server::http(&addr) {
            server = Some(s);
            redirect = format!("http://127.0.0.1:{}/__tishora/spotify/callback", port);
            break;
        }
    }
    let server = server.ok_or_else(|| "Не удалось открыть локальный порт для входа Spotify.".to_string())?;
    let auth_url = format!(
        "https://accounts.spotify.com/authorize?client_id={}&response_type=code&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}&scope={}",
        urlencoding::encode(&client_id),
        urlencoding::encode(&redirect),
        urlencoding::encode(&challenge),
        urlencoding::encode(&state),
        urlencoding::encode(SPOTIFY_SCOPES)
    );
    let _ = webbrowser::open(&auth_url);

    let started = std::time::Instant::now();
    let mut result: Option<Result<String, String>> = None;
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err("Вход через Spotify отменён.".into());
        }
        if started.elapsed() > Duration::from_secs(240) {
            return Err("Окно входа Spotify не ответило за 4 минуты. Попробуйте ещё раз.".into());
        }
        match server.recv_timeout(Duration::from_millis(250)) {
            Ok(Some(req)) => {
                let url = req.url().to_string();
                let path = url.split('?').next().unwrap_or("");
                if path == "/__tishora/spotify/callback" {
                    let query = url.split('?').nth(1).unwrap_or("");
                    let mut code = String::new();
                    let mut got_state = String::new();
                    let mut err = String::new();
                    for pair in query.split('&') {
                        let mut it = pair.splitn(2, '=');
                        let k = it.next().unwrap_or("");
                        let v = it.next().unwrap_or("");
                        let v = urlencoding::decode(v).map(|s| s.into_owned()).unwrap_or_else(|_| v.to_string());
                        match k {
                            "code" => code = v,
                            "state" => got_state = v,
                            "error" => err = v,
                            _ => {}
                        }
                    }
                    let html = "<!doctype html><html lang=\"ru\"><head><meta charset=\"utf-8\"><title>Tishora — вход через Spotify</title><style>body{margin:0;min-height:100vh;display:grid;place-items:center;background:#0b0c0e;color:#f1f1ee;font:16px system-ui,Segoe UI,sans-serif}div{max-width:420px;padding:32px;border:1px solid #1f2227;border-radius:16px;background:#101114;text-align:center}b{display:block;font-size:22px;margin-bottom:10px}</style></head><body><div><b>Tishora</b>Вход через Spotify завершён. Это окно можно закрыть и вернуться в приложение.</div></body></html>";
                    let resp = tiny_http::Response::from_string(html).with_header(
                        tiny_http::Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap(),
                    );
                    let _ = req.respond(resp);
                    if !err.is_empty() {
                        result = Some(Err(err));
                    } else if !got_state.is_empty() && got_state != state {
                        result = Some(Err("state_mismatch".into()));
                    } else {
                        result = Some(Ok(code));
                    }
                    break;
                } else {
                    let _ = req.respond(tiny_http::Response::from_string("Not found").with_status_code(404));
                }
            }
            Ok(None) => {}
            Err(_) => break,
        }
    }
    drop(server);
    let code = match result {
        Some(Ok(c)) => c,
        Some(Err(e)) if e == "access_denied" || e == "cancelled" => {
            return Err("Вход через Spotify отменён — можно попробовать снова.".into());
        }
        Some(Err(e)) if e == "invalid_client" => {
            return Err("Spotify не принял Client ID приложения. Проверьте Client ID в расширенных настройках Spotify.".into());
        }
        Some(Err(e)) => return Err(format!("Spotify не завершил вход: {}", e)),
        None => return Err("Вход через Spotify не завершён.".into()),
    };
    let ag = agent(20);
    let form = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", redirect.as_str()),
        ("client_id", client_id.as_str()),
        ("code_verifier", verifier.as_str()),
    ];
    let (status, d) = post_form(&ag, SPOTIFY_TOKEN, &form).map_err(|e| spotify_friendly_error(&e))?;
    if status != 200 || d.get("access_token").and_then(|x| x.as_str()).is_none() {
        let raw = d.get("error_description").and_then(|x| x.as_str())
            .or_else(|| d.get("error").and_then(|x| x.as_str()))
            .map(String::from)
            .unwrap_or_else(|| format!("HTTP {}", status));
        return Err(spotify_friendly_error(&format!("HTTP {}: {}", status, raw)));
    }
    Ok(SpotifyCfg {
        client_id: user_client_id,
        access_token: field(&d, "access_token"),
        refresh_token: field(&d, "refresh_token"),
        expires_at: now_ms() + d.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600) * 1000,
        connected: true,
        scope: {
            let s = field(&d, "scope");
            if s.is_empty() { SPOTIFY_SCOPES.to_string() } else { s }
        },
    })
}

// ================================================================== ЯНДЕКС МУЗЫКА

fn yandex_refresh(agent: &ureq::Agent, cfg: &mut YandexCfg) -> Result<(), String> {
    if cfg.refresh_token.is_empty() {
        return Err("Нет refresh token".into());
    }
    let form = [
        ("grant_type", "refresh_token"),
        ("refresh_token", cfg.refresh_token.as_str()),
        ("client_id", YANDEX_MUSIC_CLIENT_ID),
        ("client_secret", YANDEX_MUSIC_CLIENT_SECRET),
    ];
    let (status, d) = post_form(agent, YANDEX_TOKEN, &form)?;
    if status == 200 {
        if let Some(at) = d.get("access_token").and_then(|x| x.as_str()) {
            cfg.token = at.to_string();
            if let Some(rt) = d.get("refresh_token").and_then(|x| x.as_str()) {
                cfg.refresh_token = rt.to_string();
            }
            cfg.expires_at = d.get("expires_in").and_then(|x| x.as_u64()).map(|s| now_ms() + s * 1000).unwrap_or(0);
            return Ok(());
        }
    }
    Err(d.get("error_description").and_then(|x| x.as_str()).unwrap_or("Не удалось обновить токен").to_string())
}

pub fn yandex_ensure(agent: &ureq::Agent, cfg: &mut YandexCfg) -> Result<(), String> {
    if cfg.token.is_empty() {
        return Err("Войдите через Яндекс или укажите OAuth-токен".into());
    }
    if cfg.expires_at == 0 {
        return Ok(());
    }
    let now = now_ms();
    if !cfg.refresh_token.is_empty() && now + 120_000 > cfg.expires_at {
        if let Err(e) = yandex_refresh(agent, cfg) {
            if now >= cfg.expires_at {
                return Err("Сессия Яндекса истекла — войдите через Яндекс заново".into());
            }
            let _ = e;
        }
    } else if now >= cfg.expires_at {
        return Err("Сессия Яндекса истекла — войдите через Яндекс заново".into());
    }
    Ok(())
}

fn yandex_get(agent: &ureq::Agent, cfg: &mut YandexCfg, path: &str) -> Result<Value, String> {
    yandex_ensure(agent, cfg)?;
    let url = format!("{}{}", YANDEX_API, path);
    let auth = format!("OAuth {}", cfg.token);
    get_json(agent, &url, &[("Authorization", auth.as_str()), ("Accept-Language", "ru")])
}

/// Понятные сообщения об ошибках Яндекса (451/401/403/404 и сеть).
pub fn yandex_friendly_error(raw: &str) -> String {
    if raw.starts_with("Нет связи") {
        return "Не удалось связаться с API Яндекс Музыки. Проверьте подключение к интернету и повторите попытку.".into();
    }
    if raw.starts_with("HTTP 451") {
        return "Яндекс Музыка недоступна из вашей сети (HTTP 451). Если включён VPN, отключите его или выберите российский сервер.".into();
    }
    if raw.starts_with("HTTP 401") {
        return "Яндекс Музыка не приняла токен (HTTP 401). Войдите через Яндекс заново.".into();
    }
    if raw.starts_with("HTTP 403") {
        return "Яндекс не разрешил доступ (HTTP 403). Возможно, трек доступен только с подпиской Яндекс Плюс.".into();
    }
    raw.to_string()
}

fn map_yandex_track(t: &Value) -> Option<Track> {
    if t.is_null() {
        return None;
    }
    let raw_id = t.get("id")?;
    let id_str = sv(raw_id);
    if id_str.is_empty() {
        return None;
    }
    let albums = t.get("albums").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let album0 = albums.first().cloned().unwrap_or(Value::Null);
    let artist = t.get("artists").and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|x| x.get("name").and_then(|n| n.as_str())).collect::<Vec<_>>().join(", "))
        .unwrap_or_default();
    let mut cover = field(t, "coverUri");
    if cover.is_empty() {
        cover = field(&album0, "coverUri");
    }
    if !cover.is_empty() {
        cover = format!("https://{}", cover.replace("%%", "400x400"));
    }
    let album_id = sv(album0.get("id").unwrap_or(&Value::Null));
    Some(Track {
        id: format!("yandex:{}", id_str),
        provider: "yandex".into(),
        provider_id: id_str.clone(),
        title: {
            let v = field(t, "title");
            if v.is_empty() { "Без названия".into() } else { v }
        },
        artist: if artist.is_empty() { "Яндекс Музыка".into() } else { artist },
        album: field(&album0, "title"),
        cover,
        duration: t.get("durationMs").and_then(|x| x.as_f64()).unwrap_or(0.0) / 1000.0,
        external_url: Some(format!("https://music.yandex.ru/album/{}/track/{}", album_id, id_str)),
        year: t.get("year").and_then(|x| x.as_i64()),
        genre: genre_value(t.get("genre")).or_else(|| genre_value(album0.get("genre"))),
        playable: Some(true),
        ..Default::default()
    })
}

pub fn sync_yandex(cfg: &mut YandexCfg) -> Result<Imported, String> {
    let ag = agent(20);
    let status = yandex_get(&ag, cfg, "/account/status").map_err(|e| yandex_friendly_error(&e))?;
    let acc = status.get("result").and_then(|r| r.get("account")).cloned().unwrap_or(Value::Null);
    let uid = sv(acc.get("uid").unwrap_or(&Value::Null));
    if uid.is_empty() {
        return Err("Яндекс не подтвердил вход в Музыку. Нажмите «Войти через Яндекс» и подтвердите новый код.".into());
    }
    let name = {
        let dn = field(&acc, "displayName");
        if dn.is_empty() { field(&acc, "login") } else { dn }
    };
    let user = UserInfo {
        name: if name.is_empty() { "Аккаунт".into() } else { name },
        login: field(&acc, "login"),
        id: if acc.get("uid").map(|x| x.is_number()).unwrap_or(false) {
            acc.get("uid").cloned().unwrap_or(Value::Null)
        } else {
            Value::String(uid.clone())
        },
        avatar: field(&acc, "avatarUrl"),
        product: String::new(),
    };
    let mut tracks: Vec<Track> = Vec::new();
    let mut playlists: Vec<Playlist> = Vec::new();
    let mut seen = std::collections::HashSet::new();

    let list = yandex_get(&ag, cfg, &format!("/users/{}/playlists/list", urlencoding::encode(&uid)))
        .map_err(|e| yandex_friendly_error(&e))?;
    let pls = list.get("result").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    for p in &pls {
        let kind = sv(p.get("kind").unwrap_or(&Value::Null));
        let full = match yandex_get(&ag, cfg, &format!("/users/{}/playlists/{}?rich=false", urlencoding::encode(&uid), urlencoding::encode(&kind))) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let mut ids: Vec<String> = Vec::new();
        if let Some(arr) = full.get("result").and_then(|r| r.get("tracks")).and_then(|x| x.as_array()) {
            for x in arr {
                let t = x.get("track").unwrap_or(x);
                if let Some(m) = map_yandex_track(t) {
                    ids.push(m.id.clone());
                    if seen.insert(m.id.clone()) {
                        tracks.push(m);
                    }
                }
            }
        }
        let cover = p.get("cover").and_then(|c| c.get("uri")).and_then(|u| u.as_str())
            .map(|u| format!("https://{}", u.replace("%%", "400x400")));
        playlists.push(Playlist {
            id: format!("yandex:pl:{}", kind),
            provider: "yandex".into(),
            title: {
                let t = field(p, "title");
                if t.is_empty() { "Плейлист".into() } else { t }
            },
            description: field(p, "description"),
            track_ids: ids,
            cover,
            external_url: Some(format!("https://music.yandex.ru/users/{}/playlists/{}",
                if user.login.is_empty() { uid.as_str() } else { user.login.as_str() }, kind)),
            ..Default::default()
        });
    }
    // У Яндекса «Мне нравится» — отдельная коллекция, а не пользовательский
    // плейлист. Загружаем IDs и метаданные напрямую, чтобы она работала и без
    // предварительного импорта песен из обычных плейлистов.
    if let Ok(likes) = yandex_get(
        &ag,
        cfg,
        &format!("/users/{}/likes/tracks", urlencoding::encode(&uid)),
    ) {
        let like_rows = likes.get("result").and_then(|r| r.get("tracks")).and_then(Value::as_array)
            .cloned().unwrap_or_default();
        let like_keys: Vec<String> = like_rows.iter().filter_map(|row| {
            let id = field(row, "id");
            if id.is_empty() { return None; }
            let album = field(row, "albumId");
            Some(if album.is_empty() { id } else { format!("{}:{}", album, id) })
        }).take(1000).collect();
        if !like_keys.is_empty() {
            let mut liked_tracks = Vec::new();
            for batch in like_keys.chunks(100) {
                let path = format!("/tracks?trackIds={}", urlencoding::encode(&batch.join(",")));
                if let Ok(data) = yandex_get(&ag, cfg, &path) {
                    if let Some(items) = data.get("result").and_then(Value::as_array) {
                        for raw in items {
                            if let Some(track) = map_yandex_track(raw) {
                                if seen.insert(track.id.clone()) { tracks.push(track.clone()); }
                                liked_tracks.push(track);
                            }
                        }
                    }
                }
            }
            playlists.push(Playlist {
                id: "yandex:pl:liked".into(),
                provider: "yandex".into(),
                title: "Понравилось".into(),
                description: "Треки, отмеченные в Яндекс Музыке".into(),
                track_ids: liked_tracks.iter().map(|t| t.id.clone()).collect(),
                external_url: Some(format!("https://music.yandex.ru/users/{}/likes", user.login)),
                count: Some(like_keys.len() as i64),
                ..Default::default()
            });
        }
    }
    Ok(Imported { user: Some(user), tracks, playlists })
}

fn yandex_track_batch(ag: &ureq::Agent, cfg: &mut YandexCfg, ids: &[String]) -> Result<Vec<Track>, String> {
    let path = format!("/tracks?trackIds={}", urlencoding::encode(&ids.join(",")));
    let data = yandex_get(ag, cfg, &path)?;
    Ok(data
        .get("result")
        .and_then(Value::as_array)
        .map(|items| items.iter().filter_map(map_yandex_track).collect())
        .unwrap_or_default())
}

/// Загружает метаданные треков Яндекса по id (для восстановления старых
/// лайков, у которых в хранилище остался только id).
pub fn yandex_tracks_by_ids(cfg: &mut YandexCfg, ids: &[String]) -> Result<Vec<Track>, String> {
    let clean = clean_track_ids(ids, "yandex:");
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    let ag = agent(20);
    let mut out: Vec<Track> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut first_err: Option<String> = None;
    let mut push = |list: Vec<Track>| {
        for t in list {
            if seen.insert(t.id.clone()) {
                out.push(t);
            }
        }
    };
    for batch in clean.chunks(100) {
        match yandex_track_batch(&ag, cfg, batch) {
            Ok(list) => push(list),
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(yandex_friendly_error(&e));
                }
                // Один недоступный id может уронить весь пакет — пробуем по одному.
                if batch.len() > 1 {
                    for id in batch {
                        if let Ok(list) = yandex_track_batch(&ag, cfg, std::slice::from_ref(id)) {
                            push(list);
                        }
                    }
                }
            }
        }
    }
    if out.is_empty() {
        if let Some(e) = first_err {
            return Err(e);
        }
    }
    Ok(out)
}

/// Прямая ссылка на MP3: download-info → подписанный JSON → get-mp3. Возвращает (url, preview).
pub fn resolve_yandex_stream(cfg: &mut YandexCfg, track_id: &str) -> Result<(String, bool), String> {
    let ag = agent(20);
    let mut info = yandex_get(&ag, cfg, &format!("/tracks/{}/download-info", urlencoding::encode(track_id)))
        .map_err(|e| match e.as_str() {
            e if e.starts_with("HTTP 403") => "Яндекс не разрешил воспроизведение (HTTP 403). Возможно, трек доступен только с подпиской Яндекс Плюс.".to_string(),
            e if e.starts_with("HTTP 404") => "Трек не найден в Яндекс Музыке (HTTP 404). Возможно, он удалён или недоступен в вашем регионе.".to_string(),
            other => yandex_friendly_error(other),
        })?;
    if let Some(res) = info.get("result") {
        info = res.clone();
    }
    let list = info.as_array().cloned().unwrap_or_default();
    if list.is_empty() {
        return Err("Яндекс не вернул варианты потока для этого трека".into());
    }
    let score = |x: &Value| -> i64 {
        x.get("bitrateInKbps").and_then(|v| v.as_i64()).unwrap_or(0)
            + if x.get("codec").and_then(|v| v.as_str()) == Some("mp3") { 10_000 } else { 0 }
            + if x.get("preview").and_then(|v| v.as_bool()).unwrap_or(false) { 0 } else { 100_000 }
    };
    let best = list.iter().max_by_key(|x| score(x)).cloned().unwrap_or(Value::Null);
    let preview = best.get("preview").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut info_url = field(&best, "downloadInfoUrl");
    if info_url.is_empty() {
        return Err("Яндекс не вернул ссылку на поток трека".into());
    }
    if let Some(stripped) = info_url.strip_prefix("http://") {
        info_url = format!("https://{}", stripped);
    }
    info_url.push_str(if info_url.contains('?') { "&format=json" } else { "?format=json" });
    let text = get_text(&ag, &info_url, &[]).map_err(|e| yandex_friendly_error(&e))?;
    let mut d: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if let Some(res) = d.get("result") {
        if res.is_object() {
            d = res.clone();
        }
    }
    if d.get("host").and_then(|x| x.as_str()).is_none() {
        // XML-ответ: <host>, <path>, <ts>, <s>
        let tag = |name: &str| -> String {
            let open = format!("<{}>", name);
            let close = format!("</{}>", name);
            text.find(&open).and_then(|a| text[a + open.len()..].find(&close).map(|b| text[a + open.len()..a + open.len() + b].trim().to_string()))
                .unwrap_or_default()
        };
        let host = tag("host");
        let path = tag("path");
        let ts = tag("ts");
        let s = tag("s");
        d = serde_json::json!({"host": host, "path": path, "ts": ts, "s": s});
    }
    let host = field(&d, "host");
    let path = field(&d, "path");
    let ts = field(&d, "ts");
    let s = field(&d, "s");
    if host.is_empty() || path.is_empty() || ts.is_empty() || s.is_empty() {
        return Err("Яндекс вернул некорректную ссылку на поток. Попробуйте ещё раз.".into());
    }
    let path_tail = if path.len() > 1 { &path[1..] } else { "" };
    let sign = md5_hex(&format!("{}{}{}", YANDEX_SIGN_SALT, path_tail, s));
    let direct = format!("https://{}/get-mp3/{}/{}{}", host, sign, ts, path);
    Ok((direct, preview))
}

pub struct DeviceStart {
    pub device_code: String,
    pub user_code: String,
    pub url: String,
    pub interval: u64,
    pub expires_in: u64,
}

pub fn yandex_device_start(device_id: &str) -> Result<DeviceStart, String> {
    let ag = agent(15);
    let form = [
        ("client_id", YANDEX_MUSIC_CLIENT_ID),
        ("device_id", device_id),
        ("device_name", "Tishora"),
    ];
    let (status, d) = post_form(&ag, YANDEX_DEVICE_CODE, &form)
        .map_err(|_| "Не удалось связаться с oauth.yandex.ru. Проверьте подключение к интернету и повторите попытку.".to_string())?;
    let dc = field(&d, "device_code");
    let uc = field(&d, "user_code");
    if status >= 400 || dc.is_empty() || uc.is_empty() {
        let why = {
            let x = field(&d, "error_description");
            if x.is_empty() { format!("HTTP {}", status) } else { x }
        };
        return Err(format!("Яндекс не выдал код устройства: {}", why));
    }
    Ok(DeviceStart {
        device_code: dc,
        user_code: uc,
        url: {
            let u = field(&d, "verification_url");
            if u.is_empty() { YANDEX_DEVICE_URL.to_string() } else { u }
        },
        interval: d.get("interval").and_then(|x| x.as_str()).and_then(|s| s.parse::<u64>().ok())
            .or_else(|| d.get("interval").and_then(|x| x.as_u64())).unwrap_or(5).max(1),
        expires_in: d.get("expires_in").and_then(|x| x.as_str()).and_then(|s| s.parse::<u64>().ok())
            .or_else(|| d.get("expires_in").and_then(|x| x.as_u64())).unwrap_or(300).max(30),
    })
}

pub enum DevicePoll {
    Ok(YandexCfg),
    Pending,
    SlowDown(u64),
    Expired,
    Denied,
    Error(String),
}

pub fn yandex_device_poll(device_code: &str) -> DevicePoll {
    let ag = agent(15);
    let form = [
        ("grant_type", "device_code"),
        ("code", device_code),
        ("client_id", YANDEX_MUSIC_CLIENT_ID),
        ("client_secret", YANDEX_MUSIC_CLIENT_SECRET),
    ];
    let (status, d) = match post_form(&ag, YANDEX_TOKEN, &form) {
        Ok(v) => v,
        Err(_) => return DevicePoll::Error("Не удалось связаться с oauth.yandex.ru. Проверьте подключение к интернету.".into()),
    };
    if let Some(at) = d.get("access_token").and_then(|x| x.as_str()) {
        if status == 200 {
            return DevicePoll::Ok(YandexCfg {
                token: at.to_string(),
                refresh_token: field(&d, "refresh_token"),
                expires_at: d.get("expires_in").and_then(|x| x.as_u64()).map(|s| now_ms() + s * 1000).unwrap_or(0),
                connected: true,
                proxy: String::new(),
                method: "device".into(),
                oauth: true,
            });
        }
    }
    let err = field(&d, "error");
    match err.as_str() {
        "authorization_pending" => DevicePoll::Pending,
        "slow_down" => DevicePoll::SlowDown(
            d.get("interval").and_then(|x| x.as_str()).and_then(|s| s.parse::<u64>().ok())
                .or_else(|| d.get("interval").and_then(|x| x.as_u64())).unwrap_or(6),
        ),
        "expired_token" => DevicePoll::Expired,
        "access_denied" => DevicePoll::Denied,
        _ => {
            let msg = {
                let x = field(&d, "error_description");
                if x.is_empty() { format!("HTTP {}", status) } else { x }
            };
            DevicePoll::Error(msg)
        }
    }
}

// ================================================================== VK МУЗЫКА

#[cfg(test)]
mod rotor_tests {
    use super::{format_rotor_timestamp, rotor_sequence};
    use serde_json::json;

    #[test]
    fn rotor_sequence_maps_tracks_and_filters_promotional_items() {
        let response = json!({
            "sequence": [
                {"type":"track","track":{"id":17,"title":"Song","albums":[{"id":42}],"artists":[{"name":"Artist"}],"durationMs":123000}},
                {"type":"track","track":{"id":18,"title":"Промокод Upgrade","albums":[{"id":43}]}},
                {"type":"ad","track":{"id":19,"title":"Another ad","albums":[{"id":44}]}}
            ]
        });
        let (tracks, queue, ads_only) = rotor_sequence(&response);
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].id, "yandex:17");
        assert_eq!(queue, vec!["17:42"]);
        assert!(!ads_only);
    }

    #[test]
    fn rotor_sequence_flags_batches_containing_only_upgrade_ads() {
        let response = json!({
            "sequence": [
                {"type":"track","track":{"id":18,"title":"Промокод Upgrade","albums":[]}},
                {"type":"track","track":{"id":19,"title":"Промокод Upgrade","albums":[]}}
            ]
        });
        let (tracks, queue, ads_only) = rotor_sequence(&response);
        assert!(tracks.is_empty());
        assert!(queue.is_empty());
        assert!(ads_only);
    }

    #[test]
    fn rotor_timestamp_is_iso8601_utc_with_milliseconds() {
        assert_eq!(format_rotor_timestamp(1_704_067_200_123), "2024-01-01T00:00:00.123Z");
    }
}

#[cfg(test)]
mod vk_token_tests {
    use super::{
        parse_vk_token, vk_mix_merge_options, vk_mix_payload, vk_mix_selected_options, VkMixCategory,
        VkMixOptions, VK_AUTH_URL, VK_MIX_FOR_YOU, VK_MIX_MY_MUSIC,
    };

    #[test]
    fn vk_authorization_uses_current_vk_ru_oauth_domain() {
        assert!(VK_AUTH_URL.starts_with("https://oauth.vk.ru/authorize?"));
        assert!(VK_AUTH_URL.contains("redirect_uri=https%3A%2F%2Foauth.vk.ru%2Fblank.html"));
    }

    #[test]
    fn parses_vk_tokens_from_callback_urls_and_bearer_values() {
        assert_eq!(parse_vk_token("vk1.example"), "vk1.example");
        assert_eq!(parse_vk_token("Bearer vk1.example"), "vk1.example");
        assert_eq!(
            parse_vk_token("https://oauth.vk.ru/blank.html#access_token=vk1.example&expires_in=0"),
            "vk1.example",
        );
    }

    #[test]
    fn does_not_treat_oauth_fragments_without_tokens_as_tokens() {
        assert!(parse_vk_token("https://oauth.vk.ru/blank.html#error=access_denied").is_empty());
        assert!(parse_vk_token("#expires_in=0&user_id=123").is_empty());
    }

    #[test]
    fn vk_mix_settings_preserve_selected_options_by_category() {
        let categories: Vec<VkMixCategory> = serde_json::from_value(serde_json::json!([
            {
                "id": "vibes",
                "title": "Настроение",
                "options": [
                    {"id": "happy", "title": "Радостно", "selected": true},
                    {"id": "calm", "title": "Спокойно", "selected": false}
                ]
            },
            {
                "id": "langs",
                "title": "Язык",
                "options": [
                    {"id": "ru", "title": "Русский", "selected": true}
                ]
            }
        ]))
        .unwrap();
        let selected = vk_mix_selected_options(&categories);
        assert_eq!(selected.get("vibes").unwrap(), &vec!["happy".to_string()]);
        assert_eq!(selected.get("langs").unwrap(), &vec!["ru".to_string()]);
    }

    #[test]
    fn vk_mix_ids_match_stream_api() {
        assert_eq!(VK_MIX_FOR_YOU, "common");
        assert_eq!(VK_MIX_MY_MUSIC, "my_music");
    }

    fn sample_vk_categories() -> Vec<VkMixCategory> {
        serde_json::from_value(serde_json::json!([
            {
                "id": "vibes",
                "title": "Настроение",
                "options": [
                    {"id": "happy", "title": "Радостно", "selected": true},
                    {"id": "calm", "title": "Спокойно", "selected": false},
                    {"id": "dreamy", "title": "Мечтательно", "selected": true}
                ]
            },
            {
                "id": "langs",
                "title": "Язык",
                "options": [
                    {"id": "ru", "title": "Русский", "selected": true},
                    {"id": "en", "title": "Английский", "selected": false}
                ]
            }
        ]))
        .unwrap()
    }

    #[test]
    fn vk_mix_merge_keeps_saved_choice_and_fills_new_categories() {
        let categories = sample_vk_categories();
        let mut saved = VkMixOptions::new();
        saved.insert("vibes".into(), vec!["calm".into(), "gone".into()]);
        let merged = vk_mix_merge_options(&categories, &saved);
        // Пользовательский выбор сохраняется, устаревшие опции отбрасываются.
        assert_eq!(merged.get("vibes").unwrap(), &vec!["calm".to_string()]);
        // Категория без сохранённого выбора получает значения VK по умолчанию.
        assert_eq!(merged.get("langs").unwrap(), &vec!["ru".to_string()]);
    }

    #[test]
    fn vk_mix_merge_falls_back_to_vk_defaults_for_cleared_category() {
        let categories = sample_vk_categories();
        let mut saved = VkMixOptions::new();
        saved.insert("vibes".into(), vec![]);
        saved.insert("removed_category".into(), vec!["x".into()]);
        let merged = vk_mix_merge_options(&categories, &saved);
        // Пустой список — «без предпочтения»: VK применит свой выбор по умолчанию,
        // и панель должна показывать именно его, а не пустоту.
        assert_eq!(merged.get("vibes").unwrap(), &vec!["happy".to_string(), "dreamy".to_string()]);
        assert!(!merged.contains_key("removed_category"));
        assert_eq!(merged.get("langs").unwrap(), &vec!["ru".to_string()]);
    }

    #[test]
    fn vk_mix_merge_skips_empty_category_and_option_ids() {
        let categories: Vec<VkMixCategory> = serde_json::from_value(serde_json::json!([
            {
                "id": "",
                "title": "Без id",
                "options": [{"id": "x", "title": "X", "selected": true}]
            },
            {
                "id": "vibes",
                "title": "Настроение",
                "options": [
                    {"id": "", "title": "Пусто", "selected": true},
                    {"id": "calm", "title": "Спокойно", "selected": true}
                ]
            }
        ]))
        .unwrap();
        let selected = vk_mix_selected_options(&categories);
        assert_eq!(selected.len(), 1);
        assert_eq!(selected.get("vibes").unwrap(), &vec!["calm".to_string()]);
        let merged = vk_mix_merge_options(&categories, &VkMixOptions::new());
        assert_eq!(merged.len(), 1);
        assert_eq!(merged.get("vibes").unwrap(), &vec!["calm".to_string()]);
    }

    #[test]
    fn vk_mix_payload_omits_empty_categories_and_sorts_keys() {
        let mut options = VkMixOptions::new();
        options.insert("vibes".into(), vec!["calm".into(), "dreamy".into()]);
        options.insert("empty".into(), vec![]);
        options.insert("langs".into(), vec!["ru".into()]);
        assert_eq!(
            vk_mix_payload(&options).as_deref(),
            Some(r#"{"langs":["ru"],"vibes":["calm","dreamy"]}"#)
        );
        assert_eq!(vk_mix_payload(&VkMixOptions::new()), None);
        let mut only_empty = VkMixOptions::new();
        only_empty.insert("vibes".into(), vec![]);
        assert_eq!(vk_mix_payload(&only_empty), None);
    }
}

pub fn parse_vk_token(input: &str) -> String {
    let mut text = input.trim().to_string();
    if text.is_empty() {
        return text;
    }
    if let Some(pos) = text.find("access_token=") {
        let tail = &text[pos + "access_token=".len()..];
        let end = tail.find(|c: char| c == '&' || c == '#' || c.is_whitespace()).unwrap_or(tail.len());
        let raw = &tail[..end];
        text = urlencoding::decode(raw).map(|s| s.into_owned()).unwrap_or_else(|_| raw.to_string());
    } else if text.contains("oauth.vk.") || text.starts_with('#') || text.starts_with('?') {
        return String::new();
    }
    let lower = text.to_lowercase();
    if lower.starts_with("bearer ") {
        text = text[7..].trim().to_string();
    }
    text
}

fn vk_api(agent: &ureq::Agent, token: &str, method: &str, params: &[(&str, String)]) -> Result<Value, String> {
    if token.is_empty() {
        return Err("Укажите токен доступа VK".into());
    }
    let modern = token.starts_with("vk1.");
    let ver = if method.starts_with("catalog.") { "5.282" } else { "5.131" };
    let mut qs: Vec<String> = Vec::new();
    let mut add = |k: &str, v: &str| {
        if !v.is_empty() {
            qs.push(format!("{}={}", urlencoding::encode(k), urlencoding::encode(v)));
        }
    };
    add("v", ver);
    add("access_token", token);
    add("lang", "ru");
    if modern {
        add("client_id", VK_MOBILE_CLIENT_ID);
    }
    for (k, v) in params {
        add(k, v);
    }
    let url = format!("https://api.vk.ru/method/{}?{}", method, qs.join("&"));
    let data = match get_json(agent, &url, &[]) {
        Ok(v) => v,
        Err(e) => {
            if e.starts_with("Нет связи") {
                return Err("Не удалось связаться с VK API. Проверьте подключение к интернету и повторите попытку.".into());
            }
            return Err(e);
        }
    };
    if let Some(err) = data.get("error") {
        let code = err.get("error_code").and_then(|x| x.as_i64()).unwrap_or(0);
        let msg = match code {
            5 => "Токен VK не подошёл или истёк. Получите новый токен и вставьте его в карточку VK Музыки.".to_string(),
            15 => "VK запретил доступ к аудио (Access denied). Нужен токен с доступом к VK Музыке — получите новый токен.".to_string(),
            6 => "Слишком много запросов к VK. Подождите минуту и повторите.".to_string(),
            14 => "VK запросил проверку капчей — повторите позже.".to_string(),
            _ => format!("VK API: {}", {
                let m = field(err, "error_msg");
                if m.is_empty() { format!("ошибка {}", code) } else { m }
            }),
        };
        return Err(msg);
    }
    Ok(data.get("response").cloned().unwrap_or(data))
}

fn vk_photo(thumb: &Value) -> Option<String> {
    if let Some(s) = thumb.as_str() {
        return if s.starts_with("http") { Some(s.to_string()) } else { None };
    }
    if let Some(o) = thumb.as_object() {
        for (_, v) in o {
            if let Some(s) = v.as_str() {
                if s.starts_with("http") {
                    return Some(s.to_string());
                }
            }
        }
    }
    None
}

fn vk_usable(url: &str) -> bool {
    url.starts_with("http") && !url.contains("audio_api_unavailable")
}

fn vk_owner_id(raw: &Value) -> Option<i64> {
    raw.get("owner_id").and_then(|x| x.as_i64()).or_else(|| raw.get("ownerId").and_then(|x| x.as_i64()))
}

fn vk_genre(raw: &Value) -> Option<String> {
    let id = raw
        .get("genre_id")
        .or_else(|| raw.get("genreId"))
        .and_then(Value::as_i64)?;
    let value = match id {
        1 => "rock",
        2 => "pop",
        3 => "rap",
        5 => "electronic",
        9 => "jazz",
        16 => "classical",
        17 => "indie",
        _ => return None,
    };
    Some(value.into())
}

fn map_vk_track(raw: &Value) -> Option<Track> {
    let audio_id = raw.get("id").and_then(|x| x.as_i64())?;
    let owner_id = vk_owner_id(raw)?;
    let url = {
        let a = raw.get("url").and_then(|x| x.as_str()).unwrap_or("");
        if !a.is_empty() { a.to_string() } else { raw.get("fileUrl").and_then(|x| x.as_str()).unwrap_or("").to_string() }
    };
    let playable = vk_usable(&url);
    let mut artist = raw.get("artist").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if artist.is_empty() {
        artist = raw.get("main_artists").and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|x| x.get("name").and_then(|n| n.as_str())).collect::<Vec<_>>().join(", "))
            .unwrap_or_default();
    }
    if artist.is_empty() {
        artist = "VK Музыка".into();
    }
    let album = raw.get("album").cloned().unwrap_or(Value::Null);
    let cover = vk_photo(raw.get("thumb").unwrap_or(&Value::Null))
        .or_else(|| vk_photo(album.get("thumb").unwrap_or(&Value::Null)))
        .unwrap_or_default();
    let full_id = format!("{}_{}", owner_id, audio_id);
    let access_key = {
        let k = raw.get("access_key").and_then(|x| x.as_str()).unwrap_or("");
        if !k.is_empty() { k.to_string() } else { album.get("access_key").and_then(|x| x.as_str()).unwrap_or("").to_string() }
    };
    Some(Track {
        id: format!("vk:{}", full_id),
        provider: "vk".into(),
        provider_id: full_id.clone(),
        owner_id: Some(owner_id),
        audio_id: Some(audio_id),
        access_key: Some(access_key),
        title: {
            let t = raw.get("title").and_then(|x| x.as_str()).unwrap_or("");
            if t.is_empty() { "Без названия".into() } else { t.to_string() }
        },
        artist,
        album: album.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        cover,
        duration: raw.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0),
        src: if playable { Some(url.clone()) } else { None },
        external_url: Some(format!("https://vk.com/audio?z=audio_{}", full_id)),
        genre: genre_value(raw.get("genre"))
            .or_else(|| genre_value(album.get("genre")))
            .or_else(|| vk_genre(raw)),
        playable: Some(playable),
        ..Default::default()
    })
}

fn map_vk_playlist(raw: &Value) -> Option<Playlist> {
    let pl_id = raw.get("id").and_then(|x| x.as_i64())?;
    let owner_id = vk_owner_id(raw)?;
    let key = format!("{}_{}", owner_id, pl_id);
    let orig = raw.get("original").cloned().unwrap_or(Value::Null);
    let cover = vk_photo(raw.get("photo").unwrap_or(&Value::Null))
        .or_else(|| raw.get("thumbs").and_then(|t| t.as_array()).and_then(|a| a.first()).and_then(vk_photo));
    let access_key = {
        let k = raw.get("access_key").and_then(|x| x.as_str()).unwrap_or("");
        if !k.is_empty() { k.to_string() } else { orig.get("access_key").and_then(|x| x.as_str()).unwrap_or("").to_string() }
    };
    Some(Playlist {
        id: format!("vk:pl:{}", key),
        provider: "vk".into(),
        title: {
            let t = raw.get("title").and_then(|x| x.as_str()).unwrap_or("");
            if t.is_empty() { "Плейлист".into() } else { t.to_string() }
        },
        description: raw.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        track_ids: Vec::new(),
        cover,
        external_url: Some(format!("https://vk.com/music/playlist/{}", key)),
        pl_id: Some(pl_id),
        pl_owner: Some(owner_id),
        access_key: Some(access_key),
        count: raw.get("count").and_then(|x| x.as_str()).and_then(|s| s.parse::<i64>().ok())
            .or_else(|| raw.get("count").and_then(|x| x.as_i64())),
        ..Default::default()
    })
}

fn vk_pick_items(data: &Value) -> Vec<Value> {
    if let Some(a) = data.as_array() {
        return a.clone();
    }
    for key in ["items", "audios"] {
        if let Some(a) = data.get(key).and_then(|x| x.as_array()) {
            return a.clone();
        }
    }
    Vec::new()
}

fn vk_pick_playlists(data: &Value) -> Vec<Value> {
    if let Some(a) = data.as_array() {
        return a.clone();
    }
    for key in ["items", "playlists"] {
        if let Some(a) = data.get(key).and_then(|x| x.as_array()) {
            return a.clone();
        }
    }
    Vec::new()
}

pub fn sync_vk(cfg: &VkCfg) -> Result<Imported, String> {
    let ag = agent(20);
    let token = parse_vk_token(&cfg.token);
    if token.is_empty() {
        return Err("Укажите токен доступа VK".into());
    }
    let modern = token.starts_with("vk1.");
    let data = vk_api(&ag, &token, "users.get", &[("fields", "photo_100".into())])?;
    let u = if let Some(a) = data.as_array() {
        a.first().cloned().unwrap_or(Value::Null)
    } else {
        vk_pick_items(&data).into_iter().next().unwrap_or(Value::Null)
    };
    let uid = u.get("id").and_then(|x| x.as_i64()).or_else(|| u.get("uid").and_then(|x| x.as_i64())).unwrap_or(0);
    let name = format!("{} {}", field(&u, "first_name"), field(&u, "last_name")).trim().to_string();
    let user = UserInfo {
        name: if name.is_empty() { "Аккаунт VK".into() } else { name },
        login: String::new(),
        id: if uid != 0 { serde_json::json!(uid) } else { Value::Null },
        avatar: field(&u, "photo_100"),
        product: String::new(),
    };
    let mut tracks: Vec<Track> = Vec::new();
    let mut vk_liked_ids = Vec::new();
    let mut playlists_map: std::collections::HashMap<String, Playlist> = std::collections::HashMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let add_playlist = |raw: &Value, map: &mut std::collections::HashMap<String, Playlist>, order: &mut Vec<String>| {
        if let Some(pl) = map_vk_playlist(raw) {
            if !map.contains_key(&pl.id) {
                order.push(pl.id.clone());
                map.insert(pl.id.clone(), pl);
            }
        }
    };
    let mut got_catalog = false;
    if modern {
        if let Ok(home) = vk_api(&ag, &token, "catalog.getAudio", &[("need_blocks", "1".into())]) {
            got_catalog = true;
            if let Some(a) = home.get("audios").and_then(|x| x.as_array()) {
                for raw in a {
                    if let Some(t) = map_vk_track(raw) {
                        if seen.insert(t.id.clone()) { tracks.push(t); }
                    }
                }
            }
            if let Some(a) = home.get("playlists").and_then(|x| x.as_array()) {
                for raw in a { add_playlist(raw, &mut playlists_map, &mut order); }
            }
            let cat = home.get("catalog").cloned().unwrap_or(Value::Null);
            let def_id = field(&cat, "default_section");
            let mut sections: Vec<Value> = cat.get("sections").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            sections.retain(|s| !field(s, "id").is_empty());
            sections.truncate(8);
            sections.sort_by_key(|s| if field(s, "id") == def_id { 0 } else { 1 });
            for sec in &sections {
                let sid = field(sec, "id");
                let pages = if sid == def_id { 3 } else { 1 };
                let mut start_from = String::new();
                for _ in 0..pages {
                    let mut params: Vec<(&str, String)> = vec![("section_id", sid.clone())];
                    if !start_from.is_empty() { params.push(("start_from", start_from.clone())); }
                    let part = match vk_api(&ag, &token, "catalog.getSection", &params) { Ok(v) => v, Err(_) => break };
                    if let Some(a) = part.get("audios").and_then(|x| x.as_array()) {
                        for raw in a {
                            if let Some(t) = map_vk_track(raw) {
                                if seen.insert(t.id.clone()) { tracks.push(t); }
                            }
                        }
                    }
                    if let Some(a) = part.get("playlists").and_then(|x| x.as_array()) {
                        for raw in a { add_playlist(raw, &mut playlists_map, &mut order); }
                    }
                    let next = part.get("section").and_then(|s| s.get("next_from")).and_then(|x| x.as_str()).unwrap_or("").to_string();
                    if next.is_empty() || next == start_from { break; }
                    start_from = next;
                }
            }
        }
    }
    {
        let mut failed = None;
        for page in 0..10 {
            let mut params: Vec<(&str, String)> = vec![("count", "100".into()), ("offset", (page * 100).to_string())];
            if uid != 0 { params.push(("owner_id", uid.to_string())); }
            match vk_api(&ag, &token, "audio.get", &params) {
                Ok(mine) => {
                    let items = vk_pick_items(&mine);
                    let count = items.len();
                    for raw in items {
                        if let Some(t) = map_vk_track(&raw) {
                            vk_liked_ids.push(t.id.clone());
                            if seen.insert(t.id.clone()) { tracks.push(t); }
                        }
                    }
                    if count < 100 { break; }
                }
                Err(e) => { failed = Some(e); break; }
            }
        }
        if tracks.is_empty() && !got_catalog {
            if let Some(e) = failed { return Err(e); }
        }
    }
    if !vk_liked_ids.is_empty() {
        playlists_map.insert("vk:pl:liked".into(), Playlist {
            id: "vk:pl:liked".into(),
            provider: "vk".into(),
            title: "Понравилось".into(),
            description: "Аудиозаписи из вашей коллекции VK".into(),
            track_ids: vk_liked_ids.clone(),
            external_url: Some("https://vk.com/audios".into()),
            count: Some(vk_liked_ids.len() as i64),
            ..Default::default()
        });
        order.insert(0, "vk:pl:liked".into());
    }
    {
        for page in 0..10 {
            let mut params: Vec<(&str, String)> = vec![("count", "50".into()), ("offset", (page * 50).to_string())];
            if uid != 0 { params.push(("owner_id", uid.to_string())); }
            let Ok(pls) = vk_api(&ag, &token, "audio.getPlaylists", &params) else { break };
            let items = vk_pick_playlists(&pls);
            let count = items.len();
            for raw in items {
                add_playlist(&raw, &mut playlists_map, &mut order);
            }
            if count < 50 { break; }
        }
    }
    // Загружаем содержимое каждого найденного плейлиста, а не только первых
    // нескольких элементов списка; серверные смещения ограничены защитным максимумом.
    for key in &order {
        let pl = match playlists_map.get(key) { Some(p) => p.clone(), None => continue };
        let (pid, powner, akey) = (pl.pl_id.unwrap_or(0), pl.pl_owner.unwrap_or(0), pl.access_key.clone().unwrap_or_default());
        let mut raws: Vec<Value> = Vec::new();
        if modern {
            for page in 0..10 {
                let mut params: Vec<(&str, String)> = vec![
                    ("id", pid.to_string()), ("owner_id", powner.to_string()),
                    ("audio_count", "100".into()), ("audio_offset", (page * 100).to_string()),
                    ("need_playlist", "0".into()), ("need_owner", "0".into()),
                ];
                if !akey.is_empty() { params.push(("access_key", akey.clone())); }
                let Ok(d) = vk_api(&ag, &token, "execute.getPlaylist", &params) else { break };
                let part = vk_pick_items(&d);
                let count = part.len();
                raws.extend(part);
                if count < 100 { break; }
            }
        }
        if raws.is_empty() {
            for page in 0..10 {
                let mut params: Vec<(&str, String)> = vec![
                    ("owner_id", powner.to_string()), ("album_id", pid.to_string()),
                    ("count", "100".into()), ("offset", (page * 100).to_string()),
                ];
                if !akey.is_empty() { params.push(("access_key", akey.clone())); }
                let Ok(d) = vk_api(&ag, &token, "audio.get", &params) else { break };
                let part = vk_pick_items(&d);
                let count = part.len();
                raws.extend(part);
                if count < 100 { break; }
            }
        }
        let mut ids = Vec::new();
        for raw in &raws {
            if let Some(t) = map_vk_track(raw) {
                ids.push(t.id.clone());
                if seen.insert(t.id.clone()) { tracks.push(t); }
            }
        }
        if let Some(p) = playlists_map.get_mut(key) {
            if !ids.is_empty() { p.track_ids = ids; }
        }
    }
    let playlists: Vec<Playlist> = order.iter().filter_map(|k| playlists_map.get(k)).cloned()
        .filter(|p| !p.track_ids.is_empty() || p.count.unwrap_or(0) == 0)
        .collect();
    Ok(Imported { user: Some(user), tracks, playlists })
}

pub fn vk_search(cfg: &VkCfg, q: &str) -> Result<Vec<Track>, String> {
    let ag = agent(20);
    let token = parse_vk_token(&cfg.token);
    let params = vec![("q", q.to_string()), ("count", "30".into()), ("offset", "0".into()), ("sort", "0".into()), ("autocomplete", "1".into())];
    let data = vk_api(&ag, &token, "audio.search", &params)?;
    // audio.search часто возвращает метаданные без прямой ссылки; resolve_vk_stream
    // получает актуальный URL по audio.getById при нажатии Play.
    Ok(vk_pick_items(&data).iter().filter_map(map_vk_track).collect())
}

pub fn vk_catalog_search(cfg: &VkCfg, q: &str) -> Result<CatalogSearch, String> {
    let ag = agent(20);
    let token = parse_vk_token(&cfg.token);
    let mut out = CatalogSearch::default();
    // Modern catalog endpoint returns typed blocks. If a token only supports the
    // legacy audio method, keep track search usable and report no fake categories.
    let catalog = vk_api(&ag, &token, "catalog.search", &[
        ("query", q.to_string()), ("q", q.to_string()), ("count", "30".into()),
    ]);
    match catalog {
        Ok(data) => {
            let items = data.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
            for raw in items {
                let kind = field(&raw, "type");
                let object = raw.get("item").or_else(|| raw.get("object")).unwrap_or(&raw);
                match kind.as_str() {
                    "audio" | "track" => if let Some(t) = map_vk_track(object) { out.tracks.push(t); },
                    "artist" => out.artists.push(SearchEntity {
                        title: field(object, "name"),
                        subtitle: "Исполнитель".into(),
                        cover: vk_photo(object.get("photo").unwrap_or(&Value::Null)).unwrap_or_default(),
                        url: field(object, "url"),
                    }),
                    "album" => out.albums.push(SearchEntity {
                        title: field(object, "title"),
                        subtitle: field(object, "artist"),
                        cover: vk_photo(object.get("thumb").unwrap_or(&Value::Null)).unwrap_or_default(),
                        url: field(object, "url"),
                    }),
                    "playlist" => if let Some(pl) = map_vk_playlist(object) {
                        out.playlists.push(SearchEntity { title: pl.title, subtitle: pl.description, cover: pl.cover.unwrap_or_default(), url: pl.external_url.unwrap_or_default() });
                    },
                    _ => {}
                }
            }
        }
        Err(_) => out.tracks = vk_search(cfg, q)?,
    }
    if out.tracks.is_empty() && out.artists.is_empty() && out.albums.is_empty() && out.playlists.is_empty() {
        out.tracks = vk_search(cfg, q)?;
    }
    Ok(out)
}

pub fn resolve_vk_stream(cfg: &VkCfg, track: &Track) -> Result<String, String> {
    let ag = agent(20);
    let token = parse_vk_token(&cfg.token);
    let mut url: Option<String> = None;
    if !token.is_empty() {
        if let (Some(owner), Some(aid)) = (track.owner_id, track.audio_id) {
            let params = vec![("audios", format!("{}_{}", owner, aid))];
            if let Ok(data) = vk_api(&ag, &token, "audio.getById", &params) {
                let raw = vk_pick_items(&data).into_iter().next().unwrap_or(Value::Null);
                let cand = {
                    let u = raw.get("url").and_then(|x| x.as_str()).unwrap_or("");
                    if !u.is_empty() { u.to_string() } else { field(&raw, "fileUrl") }
                };
                if vk_usable(&cand) {
                    url = Some(cand);
                }
            }
        }
    }
    if url.is_none() {
        if let Some(src) = track.src.as_ref() {
            if vk_usable(src) {
                url = Some(src.clone());
            }
        }
    }
    url.ok_or_else(|| "VK не отдал ссылку на этот трек. Возможно, он доступен только в приложении VK Музыка.".to_string())
}

fn vk_track_batch(ag: &ureq::Agent, token: &str, ids: &[String]) -> Result<Vec<Track>, String> {
    let params = vec![("audios", ids.join(","))];
    let data = vk_api(ag, token, "audio.getById", &params)?;
    Ok(vk_pick_items(&data).into_iter().filter_map(|raw| map_vk_track(&raw)).collect())
}

/// Загружает метаданные аудиозаписей VK по id вида `owner_audio` (для
/// восстановления старых лайков, у которых в хранилище остался только id).
pub fn vk_tracks_by_ids(cfg: &VkCfg, ids: &[String]) -> Result<Vec<Track>, String> {
    let token = parse_vk_token(&cfg.token);
    if token.is_empty() {
        return Err("Укажите токен доступа VK".into());
    }
    let clean = clean_track_ids(ids, "vk:");
    if clean.is_empty() {
        return Ok(Vec::new());
    }
    let ag = agent(20);
    let mut out: Vec<Track> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut first_err: Option<String> = None;
    let mut push = |list: Vec<Track>| {
        for t in list {
            if seen.insert(t.id.clone()) {
                out.push(t);
            }
        }
    };
    for batch in clean.chunks(100) {
        match vk_track_batch(&ag, &token, batch) {
            Ok(list) => push(list),
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(e);
                }
                // Если пакет не принят (например, один id неверный) — пробуем по одному.
                if batch.len() > 1 {
                    for id in batch {
                        if let Ok(list) = vk_track_batch(&ag, &token, std::slice::from_ref(id)) {
                            push(list);
                        }
                    }
                }
            }
        }
    }
    if out.is_empty() {
        if let Some(e) = first_err {
            return Err(e);
        }
    }
    Ok(out)
}

// ================================================================== ОБНОВЛЕНИЯ
//
// Встроенное автообновление есть только в версии для Windows: она сама скачивает
// новый `Tishora.exe`. В Linux-сборке обновления ставит пакетный менеджер
// (`sudo pacman -Syu`), поэтому проверка всегда отвечает «обновлений нет».

#[derive(Clone, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    pub page_url: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[cfg(windows)]
pub fn parse_version(s: &str) -> Vec<u64> {
    s.trim().trim_start_matches(['v', 'V']).split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty()).filter_map(|p| p.parse::<u64>().ok()).collect()
}

#[cfg(windows)]
fn version_newer(latest: &str, current: &str) -> bool {
    let a = parse_version(latest);
    let b = parse_version(current);
    if a.is_empty() || a.len() < 2 {
        return false;
    }
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

#[cfg(windows)]
pub fn check_update(current: &str) -> Result<Option<UpdateInfo>, String> {
    let ag = agent(15);
    let data = match get_json(&ag, UPDATE_API_URL, &[("Accept", "application/vnd.github+json"), ("X-GitHub-Api-Version", "2022-11-28")]) {
        Ok(v) => v,
        Err(e) => {
            if e.starts_with("Нет связи") {
                return Err("Не удалось связаться с GitHub. Проверьте подключение к интернету.".into());
            }
            if e.starts_with("HTTP 403") || e.starts_with("HTTP 429") {
                return Err("GitHub временно ограничил проверку обновлений. Попробуйте позже.".into());
            }
            if let Some(code) = e.strip_prefix("HTTP ").and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next()).and_then(|s| s.parse::<u16>().ok()) {
                return Err(format!("GitHub ответил ошибкой {}. Попробуйте позже.", code));
            }
            return Err("GitHub вернул неожиданный ответ".into());
        }
    };
    let tag = field(&data, "tag_name");
    if tag.is_empty() {
        return Err("GitHub вернул неожиданный ответ".into());
    }
    // Старые выпуски до перехода на новый порядок версий (v1.x, v2.0.0) — это прошлые бета-версии,
    // они не должны считаться новее текущей 0.x.
    if parse_version(&tag).first().copied().unwrap_or(0) >= 1 {
        return Ok(None);
    }
    if data.get("draft").and_then(|x| x.as_bool()).unwrap_or(false)
        || data.get("prerelease").and_then(|x| x.as_bool()).unwrap_or(false)
        || tag.contains('-')
    {
        return Ok(None);
    }
    if !version_newer(&tag, current) {
        return Ok(None);
    }
    let assets = data.get("assets").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let asset = assets.iter().find(|a| field(a, "name").eq_ignore_ascii_case("Tishora.exe"));
    let Some(asset) = asset else { return Ok(None) };
    let url = field(asset, "browser_download_url");
    if !url.starts_with("https://github.com/") && !url.starts_with("https://objects.githubusercontent.com/")
        && !url.starts_with("https://release-assets.githubusercontent.com/")
    {
        return Ok(None);
    }
    let digest = field(asset, "digest");
    let sha256 = digest.strip_prefix("sha256:").unwrap_or("").to_string();
    Ok(Some(UpdateInfo {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        notes: field(&data, "body"),
        page_url: {
            let u = field(&data, "html_url");
            if u.is_empty() { UPDATE_RELEASES_URL.to_string() } else { u }
        },
        url,
        size: asset.get("size").and_then(|x| x.as_u64()).unwrap_or(0),
        sha256,
    }))
}

/// Linux-сборка не обновляет сама себя: новая версия ставится из пакета
/// (`sudo pacman -Syu`), поэтому проверка всегда сообщает, что обновлений нет.
#[cfg(not(windows))]
pub fn check_update(_current: &str) -> Result<Option<UpdateInfo>, String> {
    Ok(None)
}

/// Скачивает новый `Tishora.exe` во временный файл, проверяет размер и sha256.
#[cfg(windows)]
pub fn download_update(info: &UpdateInfo, dest: &Path, progress: &AtomicU64) -> Result<(), String> {
    let ag = agent(300);
    let resp = match ag.get(&info.url).call() {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => return Err(format!("GitHub ответил ошибкой {} при загрузке обновления.", code)),
        Err(_) => return Err("Не удалось скачать обновление. Проверьте подключение к интернету.".into()),
    };
    let part = dest.with_extension("exe.part");
    let mut file = fs::File::create(&part).map_err(|e| format!("Не удалось создать файл обновления: {}", e))?;
    let mut reader = resp.into_reader();
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    let mut hasher = Sha256::new();
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Ошибка загрузки обновления: {}", e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| format!("Ошибка записи обновления: {}", e))?;
        hasher.update(&buf[..n]);
        total += n as u64;
        progress.store(total, Ordering::Relaxed);
        if total > 300 * 1024 * 1024 {
            let _ = fs::remove_file(&part);
            return Err("Файл обновления оказался слишком большим.".into());
        }
    }
    drop(file);
    if info.size > 0 && total != info.size {
        let _ = fs::remove_file(&part);
        return Err("Скачанный файл обновления не совпал по размеру. Попробуйте ещё раз.".into());
    }
    let digest: String = hasher.finalize().iter().map(|b| format!("{:02x}", b)).collect();
    if !info.sha256.is_empty() && !digest.eq_ignore_ascii_case(&info.sha256) {
        let _ = fs::remove_file(&part);
        return Err("Контрольная сумма обновления не совпала. Файл не установлен.".into());
    }
    if !looks_like_exe(&part) {
        let _ = fs::remove_file(&part);
        return Err("Скачанный файл не похож на Tishora.exe.".into());
    }
    fs::rename(&part, dest).map_err(|e| format!("Не удалось сохранить обновление: {}", e))?;
    Ok(())
}

/// В Linux-сборке автообновление отключено (см. `check_update`).
#[cfg(not(windows))]
pub fn download_update(_info: &UpdateInfo, _dest: &Path, _progress: &AtomicU64) -> Result<(), String> {
    Err("Автообновление доступно только в версии для Windows. В Linux обновляйте Tishora через пакетный менеджер.".into())
}

#[cfg(windows)]
fn looks_like_exe(path: &Path) -> bool {
    match fs::read(path) {
        Ok(b) => b.len() > 1024 && b.starts_with(b"MZ"),
        Err(_) => false,
    }
}

#[cfg(test)]
mod spotify_tests {
    use super::{
        map_spotify_track, parse_spotify_embed_preview, parse_spotify_embed_track,
        spotify_effective_client_id, spotify_friendly_error, spotify_playlist_entry,
        spotify_track_id_from_link,
    };
    use serde_json::json;

    #[test]
    fn embed_preview_is_extracted_from_page_json() {
        let html = r#"<script>window.__DATA__ = {"entity":{"audioPreview":{"url":"https://p.scdn.co/mp3-preview/abc123?cid=1"}}};</script>"#;
        assert_eq!(
            parse_spotify_embed_preview(html).as_deref(),
            Some("https://p.scdn.co/mp3-preview/abc123?cid=1")
        );
        let escaped = r#"{"audioPreview":{"url":"https:\/\/p.scdn.co\/mp3-preview\/x\u0026y=1"}}"#;
        assert_eq!(
            parse_spotify_embed_preview(escaped).as_deref(),
            Some("https://p.scdn.co/mp3-preview/x&y=1")
        );
    }

    #[test]
    fn embed_without_preview_returns_none() {
        assert_eq!(parse_spotify_embed_preview(r#"{"audioPreview":null,"name":"x"}"#), None);
        assert_eq!(
            parse_spotify_embed_preview(r#"{"audioPreview":null,"other":{"url":"https://p.scdn.co/x"}}"#),
            None
        );
        assert_eq!(parse_spotify_embed_preview("<html></html>"), None);
    }

    #[test]
    fn track_without_preview_url_is_still_playable_via_lazy_preview() {
        let raw = json!({
            "id": "4cOdK2wGLETKBW3PvgPWqT",
            "name": "Never Gonna Give You Up",
            "duration_ms": 213573,
            "is_local": false,
            "artists": [{"name": "Rick Astley", "id": "0gxyHStUsqpMadRV0Di1Qt"}],
            "album": {"name": "Whenever You Need Somebody", "images": [{"url": "https://i.scdn.co/image/abc"}], "release_date": "1987-11-12"},
            "external_urls": {"spotify": "https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT"}
        });
        let t = map_spotify_track(&raw).expect("track");
        assert_eq!(t.id, "spotify:4cOdK2wGLETKBW3PvgPWqT");
        assert_eq!(t.provider_id, "4cOdK2wGLETKBW3PvgPWqT");
        assert_eq!(t.title, "Never Gonna Give You Up");
        assert_eq!(t.artist, "Rick Astley");
        assert_eq!(t.album, "Whenever You Need Somebody");
        assert!(t.src.is_none());
        assert_eq!(t.playable, Some(true));
        assert_eq!(t.external_url.as_deref(), Some("https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT"));
        assert_eq!(t.year, Some(1987));
    }

    #[test]
    fn old_preview_url_is_used_when_present_and_unavailable_is_marked() {
        let with_preview = json!({
            "id": "abc", "name": "Song", "preview_url": "https://p.scdn.co/mp3-preview/xyz",
            "artists": [{"name": "A"}], "album": {"name": "B"}
        });
        let t = map_spotify_track(&with_preview).unwrap();
        assert_eq!(t.src.as_deref(), Some("https://p.scdn.co/mp3-preview/xyz"));
        assert_eq!(t.playable, Some(true));

        let unavailable = json!({
            "id": "def", "name": "Song", "is_playable": false,
            "artists": [{"name": "A"}], "album": {"name": "B"}
        });
        let t = map_spotify_track(&unavailable).unwrap();
        assert_eq!(t.playable, Some(false));
        assert_eq!(t.external_url.as_deref(), Some("https://open.spotify.com/track/def"));
    }

    #[test]
    fn episodes_and_local_files_are_skipped() {
        assert!(map_spotify_track(&json!({"id": "e1", "type": "episode", "name": "Ep"})).is_none());
        assert!(map_spotify_track(&json!({"id": "l1", "is_local": true, "name": "Local"})).is_none());
        assert!(map_spotify_track(&json!(null)).is_none());
    }

    #[test]
    fn playlist_entry_prefers_new_item_and_falls_back_to_track() {
        let new_format = json!({"item": {"id": "new", "name": "New"}, "track": {"id": "old"}});
        assert_eq!(spotify_playlist_entry(&new_format).unwrap()["id"], "new");
        let legacy = json!({"item": null, "track": {"id": "old"}});
        assert_eq!(spotify_playlist_entry(&legacy).unwrap()["id"], "old");
        let removed = json!({"item": null, "track": null});
        assert!(spotify_playlist_entry(&removed).is_none());
    }

    #[test]
    fn friendly_error_explains_expired_session() {
        let msg = spotify_friendly_error("invalid_grant: Refresh token revoked");
        assert!(msg.contains("ещё раз"));
        assert!(msg.contains("6 месяцев"));
    }

    #[test]
    fn effective_client_id_prefers_user_value() {
        assert_eq!(spotify_effective_client_id("  my-id  "), "my-id");
        let builtin = super::SPOTIFY_DEFAULT_CLIENT_ID.trim();
        assert_eq!(spotify_effective_client_id(""), builtin);
    }

    #[test]
    fn clean_track_ids_strips_prefix_skips_empty_and_duplicates() {
        let ids = vec![
            " yandex:1 ".to_string(),
            "2".to_string(),
            "yandex:1".to_string(),
            "".to_string(),
            "yandex:".to_string(),
        ];
        assert_eq!(super::clean_track_ids(&ids, "yandex:"), vec!["1".to_string(), "2".to_string()]);
        let vk = vec!["vk:757720474_456239298".to_string(), "1_2".to_string()];
        assert_eq!(
            super::clean_track_ids(&vk, "vk:"),
            vec!["757720474_456239298".to_string(), "1_2".to_string()]
        );
    }

    #[test]
    fn track_id_is_parsed_from_spotify_links_and_uris() {
        let id = "4cOdK2wGLETKBW3PvgPWqT";
        assert_eq!(spotify_track_id_from_link(&format!("https://open.spotify.com/track/{}", id)).as_deref(), Some(id));
        assert_eq!(
            spotify_track_id_from_link(&format!("https://open.spotify.com/intl-ru/track/{}?si=abc123", id)).as_deref(),
            Some(id)
        );
        assert_eq!(
            spotify_track_id_from_link(&format!("  https://open.spotify.com/embed/track/{}  ", id)).as_deref(),
            Some(id)
        );
        assert_eq!(spotify_track_id_from_link(&format!("spotify:track:{}", id)).as_deref(), Some(id));
        assert_eq!(spotify_track_id_from_link("https://open.spotify.com/album/4cOdK2wGLETKBW3PvgPWqT"), None);
        assert_eq!(spotify_track_id_from_link("https://open.spotify.com/track/short"), None);
        assert_eq!(spotify_track_id_from_link("просто текст"), None);
    }

    #[test]
    fn embed_page_builds_track_without_login_or_web_api() {
        let entity = json!({
            "type": "track",
            "name": "Never Gonna Give You Up",
            "title": "Never Gonna Give You Up",
            "artists": {"name": "Rick Astley"},
            "releaseDate": {"isoString": "1987-11-12T00:00:00Z"},
            "duration": 213560,
            "audioPreview": {"url": "https://p.scdn.co/mp3-preview/40a7"},
            "visualIdentity": {"image": [
                {"url": "https://image-cdn-ak.spotifycdn.com/image/small", "maxWidth": 64},
                {"url": "https://image-cdn-ak.spotifycdn.com/image/big", "maxWidth": 640},
                {"url": "https://image-cdn-ak.spotifycdn.com/image/mid", "maxWidth": 300}
            ]}
        });
        let next = json!({"props": {"pageProps": {"state": {"data": {"entity": entity}}}}});
        let html = format!(
            r#"<html><body><script id="__NEXT_DATA__" type="application/json">{}</script></body></html>"#,
            next
        );
        let t = parse_spotify_embed_track(&html, "4cOdK2wGLETKBW3PvgPWqT").expect("track");
        assert_eq!(t.id, "spotify:4cOdK2wGLETKBW3PvgPWqT");
        assert_eq!(t.provider, "spotify");
        assert_eq!(t.title, "Never Gonna Give You Up");
        assert_eq!(t.artist, "Rick Astley");
        assert_eq!(t.cover, "https://image-cdn-ak.spotifycdn.com/image/big");
        assert!((t.duration - 213.56).abs() < 0.01);
        assert_eq!(t.year, Some(1987));
        assert_eq!(t.src.as_deref(), Some("https://p.scdn.co/mp3-preview/40a7"));
        assert_eq!(t.external_url.as_deref(), Some("https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT"));
        assert_eq!(t.playable, Some(true));
    }

    #[test]
    fn embed_track_handles_artist_list_and_missing_preview() {
        let entity = json!({
            "name": "Song",
            "artists": [{"name": "A"}, {"name": "B"}],
            "duration": 100000,
            "audioPreview": null
        });
        let next = json!({"props": {"pageProps": {"state": {"data": {"entity": entity}}}}});
        let html = format!(r#"<script id="__NEXT_DATA__">{}</script>"#, next);
        let t = parse_spotify_embed_track(&html, "abc").expect("track");
        assert_eq!(t.artist, "A, B");
        assert!(t.src.is_none());
        assert_eq!(t.playable, Some(false));
        assert!(parse_spotify_embed_track("<html></html>", "abc").is_none());
        assert!(parse_spotify_embed_track(r#"<script id="__NEXT_DATA__">not json</script>"#, "abc").is_none());
    }

    #[test]
    #[ignore = "требует доступ к open.spotify.com"]
    fn live_embed_track_fetches_public_preview_without_login() {
        let t = super::spotify_embed_track("4cOdK2wGLETKBW3PvgPWqT").expect("embed track");
        assert_eq!(t.title, "Never Gonna Give You Up");
        assert_eq!(t.artist, "Rick Astley");
        assert!(t.src.as_deref().is_some_and(|u| u.starts_with("https://p.scdn.co/")));
        assert_eq!(t.external_url.as_deref(), Some("https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT"));
    }
}
