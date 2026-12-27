package com.qpepmep.tishora.net

import com.qpepmep.tishora.BuildConfig
import com.qpepmep.tishora.data.Imported
import com.qpepmep.tishora.data.Playlist
import com.qpepmep.tishora.data.SpotifyCfg
import com.qpepmep.tishora.data.Track
import com.qpepmep.tishora.data.UserInfo
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import java.util.Locale

/** Spotify Web API: PKCE-вход, библиотека, поиск, «Волна Spotify» и 30-секундные превью. */
object SpotifyApi {
    const val SCOPES =
        "user-read-private playlist-read-private playlist-read-collaborative user-library-read " +
            "user-top-read user-read-recently-played"
    const val TOKEN_URL = "https://accounts.spotify.com/api/token"
    private const val API = "https://api.spotify.com"
    private const val TRACK_FALLBACK = "https://open.spotify.com/track/"

    /** Встроенный Client ID Tishora из сборки (BuildConfig.SPOTIFY_CLIENT_ID). Может быть пустым. */
    val builtinClientId: String get() = BuildConfig.SPOTIFY_CLIENT_ID.trim()
    fun hasBuiltinClient(): Boolean = builtinClientId.isNotEmpty()

    /** Свой Client ID пользователя (если указан) или встроенный Client ID сборки. */
    fun effectiveClientId(userClientId: String): String {
        val own = userClientId.trim()
        return if (own.isNotEmpty()) own else builtinClientId
    }

    fun friendlyError(raw: String): String {
        val lower = raw.lowercase(Locale.ROOT)
        return when {
            raw.startsWith("Нет связи") -> "Не удалось связаться со Spotify. Проверьте подключение к интернету."
            lower.contains("invalid_grant") ->
                "Сессия входа Spotify истекла (refresh-токен живёт 6 месяцев). Нажмите «Войти через Spotify» ещё раз."
            lower.contains("invalid_client") || lower.contains("invalid client") ->
                "Spotify не принял Client ID приложения. Проверьте Client ID в настройках Spotify или войдите заново."
            raw.startsWith("HTTP 429") ->
                "Spotify ограничил число запросов приложения (квота Personal-тарифа). Подождите немного и повторите."
            lower.contains("premium subscription required") || lower.contains("active premium") ||
                lower.contains("player check failed") ->
                "Spotify разрешает API только владельцу приложения с активной подпиской Spotify Premium. Оформите Premium на аккаунте, где создано приложение, и нажмите «Синхронизировать» ещё раз."
            lower.contains("not registered") || lower.contains("may not be registered") ->
                "Этот аккаунт Spotify не добавлен в приложение. В тарифе Spotify Personal встроенный Client ID работает для владельца и до 5 аккаунтов из User Management; для остальных нужно приложение Business-тарифа."
            raw.startsWith("HTTP 404") ->
                "Spotify не отдал этот плейлист: плейлисты самого Spotify (редакционные, чарты, подборки) недоступны через Web API."
            raw.startsWith("HTTP 403") ->
                "Spotify запретил доступ (403). Это бывает у редакционных плейлистов Spotify и в приложениях Personal-тарифа, если аккаунт не добавлен в User Management (до 5 пользователей)."
            raw.startsWith("HTTP 400") ->
                "Spotify отклонил запрос (400). Проверьте Client ID и Redirect URI в настройках приложения Spotify."
            raw.startsWith("HTTP 401") ->
                "Spotify не принял токен (401). Нажмите «Войти через Spotify» ещё раз."
            raw.startsWith("HTTP 5") -> "Сервис Spotify временно недоступен. Попробуйте ещё раз чуть позже."
            raw.isBlank() -> "Неизвестная ошибка"
            else -> raw
        }
    }

    private fun genreValue(element: JsonElement?): String? = when (element) {
        is JsonPrimitive -> element.contentOrNull?.trim()?.takeIf { it.isNotEmpty() }
        is JsonArray -> element.filterIsInstance<JsonPrimitive>().mapNotNull { it.contentOrNull?.trim() }
            .firstOrNull { it.isNotEmpty() }
        else -> null
    }

    fun mapTrack(t: JsonObject?): Track? {
        if (t == null) return null
        if (t.bool("is_local") == true) return null
        if (t.str("type").equals("episode", ignoreCase = true)) return null
        val id = t.str("id")
        if (id.isEmpty()) return null
        val album = t.objOrNull("album") ?: JsonObject(emptyMap())
        val cover = album.objList("images").firstOrNull()?.str("url").orEmpty()
        val artist = t.objList("artists").mapNotNull { it.strOrNull("name") }
            .filter { it.isNotEmpty() }.joinToString(", ")
        // preview_url в Spotify Web API 2026 года больше не приходит; если поле
        // всё же есть — используем его, иначе превью достаётся лениво из embed-плеера.
        val preview = t.strOrNull("preview_url")?.takeIf { it.isNotEmpty() }
        val unavailable = t.bool("is_playable") == false
        return Track(
            id = "spotify:$id",
            provider = "spotify",
            providerId = id,
            title = t.str("name"),
            artist = artist.ifEmpty { "Spotify" },
            album = album.str("name"),
            cover = cover,
            duration = (t.double("duration_ms") ?: 0.0) / 1000.0,
            playable = preview != null || !unavailable,
            src = preview,
            externalUrl = t.objOrNull("external_urls")?.strOrNull("spotify")?.takeIf { it.isNotBlank() }
                ?: "$TRACK_FALLBACK$id",
            year = album.str("release_date").take(4).toLongOrNull(),
            genre = genreValue(album["genres"]),
        )
    }

    private fun nowMs(): Long = System.currentTimeMillis()

    private fun refresh(cfg: SpotifyCfg) {
        val now = nowMs()
        if (cfg.accessToken.isNotEmpty() && (cfg.expiresAt == 0L || now + 60_000 < cfg.expiresAt)) return
        if (cfg.refreshToken.isEmpty()) {
            throw ApiException("Сессия входа Spotify истекла — нажмите «Войти через Spotify» ещё раз.")
        }
        val clientId = effectiveClientId(cfg.clientId)
        if (clientId.isEmpty()) {
            throw ApiException("Не задан Client ID приложения Spotify. Укажите его в настройках Spotify.")
        }
        val result = Http.postForm(
            TOKEN_URL,
            listOf(
                "grant_type" to "refresh_token",
                "refresh_token" to cfg.refreshToken,
                "client_id" to clientId,
            ),
        )
        val d = try {
            parseJson(result.body) as? JsonObject
        } catch (_: Exception) {
            null
        }
        val at = d?.strOrNull("access_token")
        if (result.code == 200 && at != null) {
            cfg.accessToken = at
            d.strOrNull("refresh_token")?.let { cfg.refreshToken = it }
            d.long("expires_in")?.let { cfg.expiresAt = nowMs() + it * 1000 }
            return
        }
        val msg = d?.strOrNull("error_description")?.let { it.ifEmpty { null } }
            ?: d?.strOrNull("error")
            ?: "HTTP ${result.code}"
        throw ApiException(friendlyError(if (result.code != 200) "HTTP ${result.code}: $msg" else msg))
    }

    private fun getOnce(cfg: SpotifyCfg, pathOrUrl: String): HttpResult {
        val url = if (pathOrUrl.startsWith("https://")) pathOrUrl else API + pathOrUrl
        return Http.get(url, mapOf("Authorization" to "Bearer ${cfg.accessToken}"))
    }

    private fun get(cfg: SpotifyCfg, pathOrUrl: String): JsonElement {
        refresh(cfg)
        var result = getOnce(cfg, pathOrUrl)
        if (result.code == 401) {
            cfg.accessToken = ""
            refresh(cfg)
            result = getOnce(cfg, pathOrUrl)
        }
        if (!result.ok) throw ApiException(statusErr(result.code, result.body))
        return parseJson(result.body)
    }

    private fun syncInner(cfg: SpotifyCfg): Imported {
        val me = get(cfg, "/me") as? JsonObject ?: throw ApiException("Spotify вернул пустой профиль")
        val image = me.objList("images").firstOrNull()?.str("url").orEmpty()
        val user = UserInfo(
            name = me.str("display_name").ifEmpty { me.str("id") },
            login = me.str("id"),
            id = me.str("id"),
            avatar = image,
            // Поле product удалено из Spotify Web API в 2026 году — больше не запрашиваем.
            product = "",
        )
        val tracks = ArrayList<Track>()
        val playlists = ArrayList<Playlist>()
        val seen = HashSet<String>()
        val likedIds = ArrayList<String>()
        var firstErr: String? = null

        var url = "/me/tracks?limit=50"
        var pages = 0
        while (url.isNotEmpty() && pages < 20) {
            try {
                val page = get(cfg, url) as? JsonObject
                for (it in page?.objList("items").orEmpty()) {
                    val t = mapTrack(it.objOrNull("track")) ?: continue
                    likedIds.add(t.id)
                    if (seen.add(t.id)) tracks.add(t)
                }
                url = page?.str("next").orEmpty()
            } catch (e: ApiException) {
                if (firstErr == null) firstErr = e.raw
                break
            }
            pages++
        }

        val pls = ArrayList<JsonObject>()
        url = "/me/playlists?limit=50"
        pages = 0
        while (url.isNotEmpty() && pages < 20 && pls.size < 1000) {
            try {
                val page = get(cfg, url) as? JsonObject
                pls.addAll(page?.objList("items").orEmpty())
                url = page?.str("next").orEmpty()
            } catch (e: ApiException) {
                if (firstErr == null) firstErr = e.raw
                break
            }
            pages++
        }

        for (pl in pls) {
            val plId = pl.str("id")
            if (plId.isEmpty()) continue
            val plTracks = ArrayList<Track>()
            // С 2026 года элементы плейлиста отдаёт /playlists/{id}/items,
            // трек лежит в items[].item (устаревший items[].track — fallback).
            var plUrl = "/playlists/${enc(plId)}/items?limit=100"
            var plPages = 0
            var okAny = true
            while (plUrl.isNotEmpty() && plPages < 10 && plTracks.size < 1000) {
                try {
                    val full = get(cfg, plUrl) as? JsonObject
                    for (it in full?.objList("items").orEmpty()) {
                        val raw = it.objOrNull("item") ?: it.objOrNull("track") ?: continue
                        val m = mapTrack(raw) ?: continue
                        if (seen.add(m.id)) tracks.add(m)
                        plTracks.add(m)
                    }
                    plUrl = full?.str("next").orEmpty()
                } catch (e: ApiException) {
                    okAny = false
                    // Плейлисты самого Spotify (редакционные, чарты) отдают 403/404 —
                    // это не ошибка входа, просто пропускаем такой плейлист.
                    val ownedBySpotify = e.raw.startsWith("HTTP 404") || e.raw.startsWith("HTTP 403")
                    if (!ownedBySpotify && firstErr == null) firstErr = e.raw
                    break
                }
                plPages++
            }
            if (!okAny && plTracks.isEmpty()) continue
            playlists.add(
                Playlist(
                    id = "spotify:pl:$plId",
                    provider = "spotify",
                    title = pl.str("name"),
                    description = pl.str("description"),
                    trackIds = plTracks.map { it.id },
                    cover = pl.objList("images").firstOrNull()?.str("url"),
                    externalUrl = pl.objOrNull("external_urls")?.strOrNull("spotify"),
                ),
            )
        }

        val liked = likedIds.take(1000)
        if (liked.isNotEmpty()) {
            playlists.add(
                Playlist(
                    id = "spotify:pl:liked",
                    provider = "spotify",
                    title = "Понравилось",
                    description = "Треки, сохранённые в Spotify",
                    trackIds = liked,
                    externalUrl = "https://open.spotify.com/collection/tracks",
                    count = liked.size.toLong(),
                ),
            )
        }
        if (tracks.isEmpty() && firstErr != null) throw ApiException(firstErr)
        return Imported(user = user, tracks = tracks, playlists = playlists)
    }

    fun sync(cfg: SpotifyCfg): Imported = try {
        syncInner(cfg)
    } catch (e: ApiException) {
        throw ApiException(friendlyError(e.raw))
    }

    fun search(cfg: SpotifyCfg, q: String): List<Track> = try {
        val out = ArrayList<Track>()
        val seen = HashSet<String>()
        var offset = 0
        var page = 0
        // Spotify разрешает не больше 10 треков на страницу поиска — листаем 2 страницы.
        while (page < 2) {
            val data = get(cfg, "/search?type=track&limit=10&offset=$offset&q=${enc(q)}") as? JsonObject
            val tracks = data?.objOrNull("tracks")
            val items = tracks?.objList("items").orEmpty()
            for (it in items) {
                val t = mapTrack(it) ?: continue
                if (seen.add(t.id)) out.add(t)
            }
            val total = tracks?.long("total") ?: 0L
            if (items.size < 10 || (total > 0 && out.size >= total)) break
            offset += 10
            page++
        }
        out
    } catch (e: ApiException) {
        throw ApiException(friendlyError(e.raw))
    }

    // ------------------------------------------------------------------ Ленивое превью из embed-плеера

    private fun skipWs(s: String, from: Int): Int {
        var i = from
        while (i < s.length && s[i].isWhitespace()) i++
        return i
    }

    /**
     * Достаёт ссылку на 30-секундное mp3-превью из JSON внутри HTML embed-плеера Spotify:
     * `"audioPreview":{"url":"https://p.scdn.co/mp3-preview/..."}`. Если у трека превью нет
     * (`"audioPreview":null`), возвращает null.
     */
    fun parseEmbedPreview(html: String): String? {
        val key = "\"audioPreview\""
        val idx = html.indexOf(key)
        if (idx < 0) return null
        var i = skipWs(html, idx + key.length)
        if (i >= html.length || html[i] != ':') return null
        i = skipWs(html, i + 1)
        if (i >= html.length || html[i] != '{') return null
        val objStart = i + 1
        val urlKey = "\"url\""
        val urlIdx = html.indexOf(urlKey, objStart)
        if (urlIdx < 0) return null
        // Поле url должно идти до закрытия объекта audioPreview — иначе это другое поле.
        val objEnd = html.indexOf('}', objStart)
        if (objEnd in 0 until urlIdx) return null
        i = skipWs(html, urlIdx + urlKey.length)
        if (i >= html.length || html[i] != ':') return null
        i = skipWs(html, i + 1)
        if (i >= html.length || html[i] != '"') return null
        i++
        val start = i
        while (i < html.length && html[i] != '"') {
            if (html[i] == '\\') i++
            i++
        }
        if (i >= html.length) return null
        val raw = html.substring(start, i)
            .replace("\\/", "/")
            .replace("\\u0026", "&")
        return if (raw.startsWith("https://") && (raw.contains("p.scdn.co") || raw.contains("spotify"))) raw else null
    }

    /** Лениво получает 30-секундное превью трека со страницы embed-плеера Spotify. */
    fun previewUrl(trackId: String): String {
        val raw = trackId.trim().removePrefix("spotify:")
        if (raw.isEmpty() || !raw.all { (it.isLetterOrDigit() && it.code < 128) }) {
            throw ApiException("Spotify: некорректный идентификатор трека.")
        }
        val result = Http.get(
            "https://open.spotify.com/embed/track/$raw",
            mapOf(
                "Accept" to "text/html,application/xhtml+xml",
                "Accept-Language" to "en",
            ),
        )
        val url = if (result.ok) parseEmbedPreview(result.body) else null
        return url ?: throw ApiException("Spotify не отдал превью для этого трека — полный трек можно открыть в Spotify.")
    }

    // ------------------------------------------------------------------ «Волна Spotify»

    /** Есть ли у токена доступы, нужные «Волне Spotify» (топ-треки и недавние прослушивания). */
    fun hasWaveScopes(scope: String): Boolean {
        val s = scope.lowercase(Locale.ROOT)
        return s.contains("user-top-read") && s.contains("user-read-recently-played")
    }

    private fun noteArtist(
        raw: JsonObject,
        counts: MutableMap<String, Pair<String, Int>>,
        ids: MutableMap<String, String>,
    ) {
        for (a in raw.objList("artists")) {
            val name = a.str("name").trim()
            val key = name.lowercase(Locale.ROOT)
            if (key.isEmpty()) continue
            val prev = counts[key]
            counts[key] = (prev?.first ?: name) to ((prev?.second ?: 0) + 1)
            val id = a.str("id")
            if (id.isNotEmpty()) ids.putIfAbsent(key, id)
        }
    }

    /**
     * «Волна Spotify» без Recommendations API (Spotify удалил его в 2026 году).
     * Сиды — топ-треки за 4 недели и полгода, недавно прослушанные, сохранённые треки
     * и история Tishora. Похожие треки ищутся через /search по любимым исполнителям
     * и жанрам (жанры — из /artists?ids=). Затем до 24 новых треков смешиваются
     * с 12 знакомыми и перемешиваются.
     */
    fun wave(cfg: SpotifyCfg, seedIds: List<String>): List<Track> = try {
        val known = LinkedHashMap<String, Track>()
        val artistCounts = LinkedHashMap<String, Pair<String, Int>>()
        val artistIds = HashMap<String, String>()
        var firstErr: String? = null

        fun collect(items: List<JsonObject>, nested: Boolean) {
            for (raw in items) {
                val t = if (nested) raw.objOrNull("track") ?: continue else raw
                val m = mapTrack(t) ?: continue
                if (m.playable == false) continue
                if (known.putIfAbsent(m.id, m) == null) noteArtist(t, artistCounts, artistIds)
            }
        }

        val sources = listOf(
            "/me/top/tracks?limit=20&time_range=short_term" to false,
            "/me/top/tracks?limit=20&time_range=medium_term" to false,
            "/me/player/recently-played?limit=30" to true,
            "/me/tracks?limit=30" to true,
        )
        for ((path, nested) in sources) {
            try {
                val d = get(cfg, path) as? JsonObject
                collect(d?.objList("items").orEmpty(), nested)
            } catch (e: ApiException) {
                if (firstErr == null) firstErr = e.raw
            }
        }

        val seedIdsClean = seedIds.map { it.trim() }
            .filter { it.startsWith("spotify:") && it.length > "spotify:".length }
            .map { it.removePrefix("spotify:") }
            .distinct()
            .take(10)
        if (seedIdsClean.isNotEmpty()) {
            try {
                val d = get(cfg, "/tracks?ids=${enc(seedIdsClean.joinToString(","))}") as? JsonObject
                collect(d?.objList("tracks").orEmpty(), false)
            } catch (_: ApiException) {
            }
        }
        if (known.isEmpty() && firstErr != null) throw ApiException(firstErr)

        val topArtists = artistCounts.entries
            .sortedWith(
                compareByDescending<Map.Entry<String, Pair<String, Int>>> { it.value.second }
                    .thenBy { it.key },
            )
            .map { (key, v) -> Triple(v.first, v.second, artistIds[key].orEmpty()) }

        // Жанры любимых исполнителей через /artists?ids=.
        val genres = ArrayList<String>()
        val artIds = topArtists.filter { it.third.isNotEmpty() }.take(8).map { it.third }
        if (artIds.isNotEmpty()) {
            try {
                val d = get(cfg, "/artists?ids=${enc(artIds.joinToString(","))}") as? JsonObject
                val counts = HashMap<String, Int>()
                for (a in d?.objList("artists").orEmpty()) {
                    for (g in a.arrOrNull("genres").orEmpty()) {
                        val name = (g as? JsonPrimitive)?.contentOrNull?.trim()?.lowercase(Locale.ROOT).orEmpty()
                        if (name.isNotEmpty()) counts[name] = (counts[name] ?: 0) + 1
                    }
                }
                genres.addAll(
                    counts.entries
                        .sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
                        .map { it.key }
                        .take(3),
                )
            } catch (_: ApiException) {
            }
        }

        // Похожие треки через /search (limit не больше 10).
        val queries = ArrayList<String>()
        for ((name, _, _) in topArtists.take(3)) {
            val clean = name.replace("\"", " ").trim()
            if (clean.isNotEmpty()) queries.add("artist:\"$clean\"")
        }
        for (g in genres.take(2)) {
            val clean = g.replace("\"", " ").trim()
            if (clean.isNotEmpty()) queries.add("genre:\"$clean\"")
        }
        val fresh = ArrayList<Track>()
        val freshIds = HashSet(known.keys)
        var searchErr: String? = null
        for (q in queries) {
            try {
                val d = get(cfg, "/search?type=track&limit=10&q=${enc(q)}") as? JsonObject
                for (raw in d?.objOrNull("tracks")?.objList("items").orEmpty()) {
                    val t = mapTrack(raw) ?: continue
                    if (t.playable == false) continue
                    if (freshIds.add(t.id)) fresh.add(t)
                }
            } catch (e: ApiException) {
                if (searchErr == null) searchErr = e.raw
            }
        }
        if (fresh.isEmpty() && known.isEmpty()) {
            throw ApiException(searchErr ?: firstErr ?: "Spotify не вернул треки для волны.")
        }

        val rng = kotlin.random.Random(System.nanoTime().toInt())
        val mixed = fresh.shuffled(rng).take(24) + known.values.shuffled(rng).take(12)
        if (mixed.isEmpty()) {
            throw ApiException("Spotify не вернул треки для волны. Послушайте несколько треков в Spotify и попробуйте снова.")
        }
        mixed.shuffled(rng)
    } catch (e: ApiException) {
        throw ApiException(friendlyError(e.raw))
    }

    /** Обменивает код авторизации PKCE на токены. [storedClientId] — тот Client ID, что сохраняем в настройках. */
    fun exchangeCode(
        clientId: String,
        code: String,
        redirectUri: String,
        verifier: String,
        storedClientId: String = clientId,
    ): SpotifyCfg {
        val result = Http.postForm(
            TOKEN_URL,
            listOf(
                "grant_type" to "authorization_code",
                "code" to code,
                "redirect_uri" to redirectUri,
                "client_id" to clientId,
                "code_verifier" to verifier,
            ),
        )
        val d = try {
            parseJson(result.body) as? JsonObject
        } catch (_: Exception) {
            null
        }
        val access = d?.strOrNull("access_token")
        if (result.code != 200 || access == null) {
            val raw = d?.strOrNull("error_description") ?: d?.strOrNull("error") ?: "HTTP ${result.code}"
            val detail = if (result.code != 200) "HTTP ${result.code}: $raw" else raw
            throw ApiException(friendlyError(detail))
        }
        return SpotifyCfg(
            clientId = storedClientId.trim(),
            accessToken = access,
            refreshToken = d.str("refresh_token"),
            expiresAt = nowMs() + (d.long("expires_in") ?: 3600L) * 1000,
            connected = true,
            scope = d.str("scope").ifEmpty { SCOPES },
        )
    }
}
