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
private data class RadioStationDto(
    @SerialName("stationuuid") val uuid: String = "",
    val name: String = "",
    @SerialName("url_resolved") val urlResolved: String = "",
    val url: String = "",
    val favicon: String = "",
    val country: String = "",
    val tags: String = "",
    val codec: String = "",
    val bitrate: Int = 0,
    val lastcheckok: Int = 1,
)

/**
 * Zero-API-key Internet Radio adapter powered by the public Radio Browser directory (from BeatWave PC).
 * Provides live ambient, lo-fi, jazz, classical, synthwave, and world radio streams.
 */
internal object DesktopRadioBrowser {
    private const val API_BASE = "https://de1.api.radio-browser.info/json/stations/search"
    const val TRACK_PREFIX = "radio:"

    private val json = Json {
        ignoreUnknownKeys = true
        isLenient = true
        explicitNulls = false
    }

    private val client by lazy { HttpClient(CIO) }
    private val streamCache = mutableMapOf<String, Pair<String, Int>>()

    suspend fun search(query: String, limit: Int = 25): Result<List<SearchResult>> = runCatching {
        val clean = query.trim()
        if (clean.isEmpty()) return@runCatching emptyList()
        val response = client.get(API_BASE) {
            parameter("name", clean)
            parameter("limit", limit)
            parameter("hidebroken", "true")
            parameter("order", "clickcount")
            parameter("reverse", "true")
            header("Accept", "application/json")
            header("User-Agent", "BeatWavePC/3.0")
        }
        check(response.status == HttpStatusCode.OK) {
            "Radio Browser returned HTTP ${response.status.value}"
        }
        val stations = json.decodeFromString<List<RadioStationDto>>(response.bodyAsText())
        stations
            .filter { it.uuid.isNotBlank() && it.name.isNotBlank() && it.lastcheckok == 1 }
            .mapNotNull { st ->
                val streamUrl = st.urlResolved.ifBlank { st.url }.takeIf { it.startsWith("http") } ?: return@mapNotNull null
                synchronized(streamCache) {
                    streamCache[st.uuid] = streamUrl to st.bitrate.coerceAtLeast(128)
                }
                SearchResult.Track(
                    Song(
                        videoId = "$TRACK_PREFIX${st.uuid}",
                        title = st.name.trim(),
                        artist = listOfNotNull(
                            "Live Radio",
                            st.country.takeIf(String::isNotBlank),
                            if (st.bitrate > 0) "${st.bitrate} kbps" else null,
                        ).joinToString(" · "),
                        thumbnailUrl = st.favicon,
                        durationText = "LIVE",
                        sourceQuality = "LIVE",
                    ),
                )
            }
    }

    suspend fun stream(trackKey: String): Result<DesktopStream?> = runCatching {
        val uuid = trackKey.removePrefix(TRACK_PREFIX).trim()
        val cached = synchronized(streamCache) { streamCache[uuid] }
        if (cached != null) {
            return@runCatching DesktopStream(
                url = cached.first,
                sourceId = "radio",
                format = DesktopStreamFormat(codec = "mp3", kbps = cached.second),
            )
        }
        val response = client.get("https://de1.api.radio-browser.info/json/stations/byuuid/$uuid") {
            header("Accept", "application/json")
            header("User-Agent", "BeatWavePC/3.0")
        }
        val list = json.decodeFromString<List<RadioStationDto>>(response.bodyAsText())
        val first = list.firstOrNull() ?: return@runCatching null
        val url = first.urlResolved.ifBlank { first.url }.takeIf { it.startsWith("http") } ?: return@runCatching null
        DesktopStream(
            url = url,
            sourceId = "radio",
            format = DesktopStreamFormat(codec = "mp3", kbps = first.bitrate.coerceAtLeast(128)),
        )
    }
}
