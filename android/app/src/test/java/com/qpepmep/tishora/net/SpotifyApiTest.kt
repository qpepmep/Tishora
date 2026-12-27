package com.qpepmep.tishora.net

import com.qpepmep.tishora.data.isPlayable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SpotifyApiTest {

    @Test
    fun mapTrack_readsPreviewAndMetadata() {
        val raw = Json.parseToJsonElement(
            """
            {
              "id": "4uLU6hMCjMI75M1A2tKUQC",
              "name": "Never Gonna Give You Up",
              "duration_ms": 213573,
              "preview_url": "https://p.scdn.co/mp3-preview/abc",
              "is_local": false,
              "artists": [ { "name": "Rick Astley" } ],
              "album": {
                "name": "Whenever You Need Somebody",
                "images": [ { "url": "https://i.scdn.co/image/abc" } ],
                "release_date": "1987-11-12",
                "genres": [ "dance pop" ]
              },
              "external_urls": { "spotify": "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC" }
            }
            """.trimIndent(),
        ).jsonObject

        val track = SpotifyApi.mapTrack(raw)
        assertNotNull(track)
        track!!
        assertEquals("spotify:4uLU6hMCjMI75M1A2tKUQC", track.id)
        assertEquals("spotify", track.provider)
        assertEquals("Never Gonna Give You Up", track.title)
        assertEquals("Rick Astley", track.artist)
        assertEquals("Whenever You Need Somebody", track.album)
        assertEquals("https://i.scdn.co/image/abc", track.cover)
        assertEquals(213.573, track.duration, 0.0001)
        assertEquals("dance pop", track.genre)
        assertEquals(1987L, track.year)
        assertEquals("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC", track.externalUrl)
        assertEquals("https://p.scdn.co/mp3-preview/abc", track.src)
        assertTrue(track.playable!!)
        assertTrue(track.isPlayable())
    }

    @Test
    fun mapTrack_withoutPreviewUrlIsPlayableViaLazyPreview() {
        // Spotify больше не отдаёт preview_url в Web API: трек без превью
        // остаётся играбельным, превью достаётся лениво из embed-плеера.
        val raw = Json.parseToJsonElement(
            """
            {
              "id": "track2",
              "name": "Без preview_url",
              "duration_ms": 100000,
              "is_local": false,
              "artists": [ { "name": "Исполнитель" } ],
              "album": { "name": "Альбом", "images": [] }
            }
            """.trimIndent(),
        ).jsonObject
        val track = SpotifyApi.mapTrack(raw)!!
        assertNull(track.src)
        assertTrue(track.playable!!)
        assertTrue(track.isPlayable())
        assertEquals("https://open.spotify.com/track/track2", track.externalUrl)
        assertNull(track.year)

        val unavailable = Json.parseToJsonElement(
            """
            {
              "id": "track3",
              "name": "Недоступен",
              "is_playable": false,
              "artists": [ { "name": "Исполнитель" } ],
              "album": { "name": "Альбом", "images": [] }
            }
            """.trimIndent(),
        ).jsonObject
        val blocked = SpotifyApi.mapTrack(unavailable)!!
        assertFalse(blocked.playable!!)
        assertFalse(blocked.isPlayable())
    }

    @Test
    fun mapTrack_skipsLocalFilesEpisodesAndMissingIds() {
        assertNull(SpotifyApi.mapTrack(null))
        assertNull(
            SpotifyApi.mapTrack(
                Json.parseToJsonElement("""{"id":"x","name":"Local","is_local":true}""").jsonObject,
            ),
        )
        assertNull(
            SpotifyApi.mapTrack(
                Json.parseToJsonElement("""{"id":"ep","name":"Podcast","type":"episode"}""").jsonObject,
            ),
        )
        assertNull(SpotifyApi.mapTrack(Json.parseToJsonElement("""{"name":"Без id"}""").jsonObject))
    }

    @Test
    fun parseEmbedPreview_readsAudioPreviewUrl() {
        val html = """<script>window.__DATA__ = {"entity":{"audioPreview":{"url":"https://p.scdn.co/mp3-preview/abc123?cid=1"}}};</script>"""
        assertEquals(
            "https://p.scdn.co/mp3-preview/abc123?cid=1",
            SpotifyApi.parseEmbedPreview(html),
        )
        val escaped = """{"audioPreview":{"url":"https:\/\/p.scdn.co\/mp3-preview\/x\u0026y=1"}}"""
        assertEquals(
            "https://p.scdn.co/mp3-preview/x&y=1",
            SpotifyApi.parseEmbedPreview(escaped),
        )
    }

    @Test
    fun parseEmbedPreview_returnsNullWhenNoPreview() {
        assertNull(SpotifyApi.parseEmbedPreview("""{"audioPreview":null,"name":"x"}"""))
        assertNull(
            SpotifyApi.parseEmbedPreview(
                """{"audioPreview":null,"other":{"url":"https://p.scdn.co/x"}}""",
            ),
        )
        assertNull(SpotifyApi.parseEmbedPreview("""{"audioPreview":{"other":"x"},"url":"https://p.scdn.co/x"}"""))
        assertNull(SpotifyApi.parseEmbedPreview("<html></html>"))
    }

    @Test
    fun friendlyError_explainsSpotifyRestrictions() {
        assertTrue(SpotifyApi.friendlyError("HTTP 403: Player check failed: premium subscription required").contains("Premium"))
        assertTrue(SpotifyApi.friendlyError("HTTP 429").contains("запросов"))
        val expired = SpotifyApi.friendlyError("invalid_grant")
        assertTrue(expired.contains("истекла"))
        assertTrue(expired.contains("6 месяцев"))
        assertTrue(SpotifyApi.friendlyError("HTTP 400: invalid_client").contains("Client ID"))
        assertTrue(SpotifyApi.friendlyError("HTTP 403").contains("User Management"))
        assertEquals("Неизвестная ошибка", SpotifyApi.friendlyError(""))
    }

    @Test
    fun effectiveClientId_fallsBackToBuiltin() {
        assertEquals("my-id", SpotifyApi.effectiveClientId("  my-id  "))
        assertEquals(SpotifyApi.builtinClientId, SpotifyApi.effectiveClientId(""))
        assertEquals(SpotifyApi.builtinClientId, SpotifyApi.effectiveClientId("   "))
    }

    @Test
    fun hasWaveScopes_requiresTopAndRecentScopes() {
        assertTrue(SpotifyApi.hasWaveScopes("user-read-private user-top-read user-read-recently-played"))
        assertFalse(SpotifyApi.hasWaveScopes("user-read-private user-library-read"))
        assertFalse(SpotifyApi.hasWaveScopes(""))
        assertTrue(SpotifyApi.SCOPES.contains("user-top-read"))
        assertTrue(SpotifyApi.SCOPES.contains("user-read-recently-played"))
    }
}
