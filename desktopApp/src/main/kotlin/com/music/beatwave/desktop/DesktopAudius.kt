package com.music.beatwave.desktop

import com.music.beatwave.data.model.SearchResult
import com.music.beatwave.data.model.Song
import io.ktor.client.HttpClient
import io.ktor.client.engine.cio.CIO
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpStatusCode
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

@Serializable
private data class AudiusSearchResponse(val data: List<AudiusTrack> = emptyList())

@Serializable
private data class AudiusTrack(
    val id: String = "",
    val title: String = "",
    val duration: Int = 0,
    val artwork: AudiusArtwork? = null,
    val user: AudiusUser? = null,
    @SerialName("is_streamable") val isStreamable: Boolean = true,
)

@Serializable
private data class AudiusArtwork(
    @SerialName("480x480") val medium: String = "",
    @SerialName("1000x1000") val large: String = "",
    @SerialName("150x150") val small: String = "",
)

@Serializable
private data class AudiusUser(val name: String = "")

/**
 * Zero-API-key Audius public music network streaming adapter (from BeatWave PC).
 * Serves independent & open-catalog tracks directly over HTTPS.
 */
internal object DesktopAudius {
    private const val API_BASE = "https://api.audius.co/v1"
    private const val APP_NAME = "BeatWavePC"
    const val TRACK_PREFIX = "audius:"

    private val json = Json {
        ignoreUnknownKeys = true
        isLenient = true
        explicitNulls = false
    }

    private val client by lazy { HttpClient(CIO) }

    suspend fun search(query: String, limit: Int = 25): Result<List<SearchResult>> = runCatching {
        val clean = query.trim()
        if (clean.isEmpty()) return@runCatching emptyList()
        val response = client.get("$API_BASE/tracks/search") {
            parameter("query", clean)
            parameter("limit", limit)
            parameter("app_name", APP_NAME)
            header("Accept", "application/json")
        }
        check(response.status == HttpStatusCode.OK) {
            "Audius returned HTTP ${response.status.value}"
        }
        val payload = json.decodeFromString<AudiusSearchResponse>(response.bodyAsText())
        payload.data
            .filter { it.id.isNotBlank() && it.title.isNotBlank() && it.isStreamable }
            .take(limit)
            .map { SearchResult.Track(it.toSong()) }
    }

    suspend fun matches(song: Song): List<Song> {
        if (song.title.isBlank() || song.isVideo) return emptyList()
        return search("${song.title} ${song.artist}", limit = 8)
            .getOrDefault(emptyList())
            .mapNotNull { (it as? SearchResult.Track)?.song }
            .let { DesktopTrackMatcher.ranked(it, song) }
    }

    suspend fun stream(trackKey: String): Result<DesktopStream?> = runCatching {
        val id = trackKey.removePrefix(TRACK_PREFIX).trim()
        if (id.isBlank()) return@runCatching null
        val url = "$API_BASE/tracks/$id/stream?app_name=$APP_NAME"
        DesktopStream(
            url = url,
            sourceId = "audius",
            format = DesktopStreamFormat(codec = "mp3", kbps = 320),
        )
    }

    private fun AudiusTrack.toSong(): Song {
        val art = artwork?.large?.ifBlank { artwork.medium }?.ifBlank { artwork.small } ?: ""
        return Song(
            videoId = "$TRACK_PREFIX$id",
            title = title,
            artist = user?.name.orEmpty().ifBlank { "Audius Artist" },
            thumbnailUrl = art,
            durationText = duration.takeIf { it > 0 }?.let { s ->
                "${s / 60}:${(s % 60).toString().padStart(2, '0')}"
            },
            sourceQuality = "OPEN",
        )
    }
}
