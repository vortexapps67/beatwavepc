package com.music.beatwave.desktop

import java.net.CookieHandler
import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import javafx.animation.Animation
import javafx.animation.KeyFrame
import javafx.animation.Timeline
import javafx.application.Platform
import javafx.concurrent.Worker
import javafx.geometry.Insets
import javafx.scene.Scene
import javafx.scene.control.Button
import javafx.scene.control.Label
import javafx.scene.layout.BorderPane
import javafx.scene.layout.HBox
import javafx.scene.layout.Priority
import javafx.scene.layout.Region
import javafx.scene.web.WebView
import javafx.stage.Stage
import javafx.util.Duration
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.suspendCancellableCoroutine

/**
 * In-app sign-in window for YouTube Music and Spotify using JavaFX WebView.
 *
 * Improvements over the stock implementation:
 * - Uses a modern Chrome desktop User-Agent so Google & Spotify login flows render cleanly.
 * - Polls Spotify's `sp_dc` cookie every 500ms and on URL/load changes so SPA redirects never hang.
 * - Checks YouTube Music cookies across music.youtube.com and www.youtube.com so SAPISID is always caught.
 */
internal object DesktopWebSignIn {

    private const val CHROME_UA =
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"

    enum class Service(val title: String, val startUrl: String, val cookieUrls: List<String>) {
        YOUTUBE_MUSIC(
            "Sign in to YouTube Music — BeatWave PC",
            "https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&passive=true" +
                "&continue=https%3A%2F%2Fmusic.youtube.com%2F",
            listOf("https://music.youtube.com/", "https://www.youtube.com/"),
        ),
        SPOTIFY(
            "Sign in to Spotify — BeatWave PC",
            "https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F",
            listOf("https://open.spotify.com/", "https://accounts.spotify.com/"),
        ),
    }

    /** Whether a sign-in window can be shown at all: it needs the JavaFX toolkit. */
    val available: Boolean get() = DesktopPoTokenWebView.available

    /** The music.youtube.com `Cookie` header, once the listener confirms the profile. */
    suspend fun captureYouTube(): String = capture(Service.YOUTUBE_MUSIC)

    /** The `sp_dc` cookie's value, taken as soon as Spotify sets it. */
    suspend fun captureSpotify(): String = capture(Service.SPOTIFY)

    private suspend fun capture(service: Service): String {
        check(available) { "This desktop cannot show a sign-in window (JavaFX did not start)." }
        return suspendCancellableCoroutine { continuation ->
            Platform.runLater {
                val window = SignInWindow(service) { result ->
                    if (continuation.isActive) continuation.resumeWith(result)
                }
                continuation.invokeOnCancellation { Platform.runLater(window::cancel) }
                window.show()
            }
        }
    }

    private const val SPOTIFY_COOKIE = "sp_dc"

    /** Merged cookies across all relevant origins for [service], deduplicated by cookie name. */
    private fun cookies(service: Service): String = runCatching {
        val merged = linkedMapOf<String, String>()
        for (url in service.cookieUrls) {
            val headers = CookieHandler.getDefault().get(URI(url), emptyMap())["Cookie"].orEmpty()
            for (raw in headers) {
                for (pair in raw.split(';')) {
                    val trimmed = pair.trim()
                    val eq = trimmed.indexOf('=')
                    if (eq > 0) {
                        merged[trimmed.substring(0, eq).trim()] = trimmed.substring(eq + 1).trim()
                    }
                }
            }
        }
        merged.entries.joinToString("; ") { "${it.key}=${it.value}" }
    }.getOrDefault("")

    private fun youtubeSession(): String? =
        cookies(Service.YOUTUBE_MUSIC).takeIf(DesktopBrowserCookies::hasSigningSecret)

    private fun spotifySession(): String? = cookies(Service.SPOTIFY).split(';')
        .map(String::trim)
        .firstOrNull { it.substringBefore('=') == SPOTIFY_COOKIE }
        ?.substringAfter('=')
        ?.takeIf(String::isNotBlank)

    /** One sign-in: a window that resolves [finish] once, with the session or a cancellation. */
    private class SignInWindow(
        private val service: Service,
        private val finish: (Result<String>) -> Unit,
    ) {
        private val stage = Stage()
        private val root = BorderPane()
        private val confirm = Button("Use this profile")
        private val where = Label().apply { style = "-fx-text-fill: #aaaaaa;" }
        private val guidance = Label().apply {
            text = if (service == Service.YOUTUBE_MUSIC) {
                "Sign in with Google, pick your profile, then click \"Use this profile\". " +
                    "If Google blocks this embedded window, close it and sign in via Chrome/Edge in BeatWave PC."
            } else {
                "Sign in with Spotify. BeatWave PC will detect your session and close this window automatically."
            }
            style = "-fx-text-fill: #d0d4da; -fx-background-color: #16181d; -fx-font-size: 11.5px;"
            isWrapText = true
            maxWidth = Double.MAX_VALUE
            padding = Insets(8.0, 12.0, 8.0, 12.0)
        }
        private var view: WebView? = null
        private var storage: Path? = null
        private var cookiePoller: Timeline? = null
        private var done = false

        init {
            stage.title = service.title
            val startOver = Button("Start over").apply { setOnAction { load() } }
            val bar = HBox(8.0, startOver, Region().also { HBox.setHgrow(it, Priority.ALWAYS) }, where)
            bar.padding = Insets(8.0)
            bar.style = "-fx-background-color: #16181d;"
            root.top = guidance
            if (service == Service.YOUTUBE_MUSIC) {
                confirm.isDefaultButton = true
                confirm.setOnAction {
                    val signedIn = youtubeSession()
                    if (signedIn != null) {
                        complete(Result.success(signedIn))
                    } else {
                        guidance.text = "YouTube Music session is not ready yet. Finish Google sign-in " +
                            "and select your profile, then click \"Use this profile\" again."
                    }
                }
                bar.children += confirm
            }
            root.bottom = bar
            stage.scene = Scene(root, 500.0, 760.0)
            stage.setOnHidden { cancel() }
            load()
        }

        fun show() = stage.show()

        fun cancel() = complete(Result.failure(CancellationException("sign-in window closed")))

        private fun load() {
            discard()
            DesktopWebCookies.reset()
            val folder = Files.createTempDirectory("beatwave-sign-in-").also { storage = it }
            val next = WebView().also { view = it }
            val engine = next.engine
            engine.userAgent = CHROME_UA
            engine.userDataDirectory = folder.toFile()
            engine.locationProperty().addListener { _, _, url ->
                where.text = hostOf(url)
                if (url != null) onPage(url)
            }
            engine.loadWorker.stateProperty().addListener { _, _, state ->
                if (state == Worker.State.SUCCEEDED && view === next) {
                    onPage(engine.location.orEmpty())
                }
            }
            if (service == Service.SPOTIFY) {
                startSpotifyPoller()
            } else {
                confirm.isDisable = true
            }
            root.center = next
            engine.load(service.startUrl)
        }

        private fun startSpotifyPoller() {
            cookiePoller?.stop()
            cookiePoller = Timeline(
                KeyFrame(Duration.millis(500.0), {
                    if (!done && service == Service.SPOTIFY) {
                        spotifySession()?.let { complete(Result.success(it)) }
                    }
                }),
            ).apply {
                cycleCount = Animation.INDEFINITE
                play()
            }
        }

        private fun onPage(url: String) {
            when (service) {
                Service.YOUTUBE_MUSIC -> {
                    val onYouTube = url.contains("youtube.com", ignoreCase = true)
                    val hasSession = youtubeSession() != null
                    confirm.isDisable = !(onYouTube || hasSession)
                    if (hasSession) {
                        guidance.text = "Google session detected! Click \"Use this profile\" to finish signing in."
                    }
                }
                Service.SPOTIFY -> {
                    spotifySession()?.let { complete(Result.success(it)) }
                }
            }
        }

        private fun complete(result: Result<String>) {
            if (done) return
            done = true
            cookiePoller?.stop()
            cookiePoller = null
            if (result.isSuccess) {
                DesktopTrackLog.log("sign-in: ${service.name} session captured in BeatWave PC")
            }
            stage.close()
            discard()
            DesktopWebCookies.reset()
            finish(result)
        }

        private fun hostOf(url: String): String = runCatching { URI(url).host }.getOrNull().orEmpty()

        private fun discard() {
            cookiePoller?.stop()
            cookiePoller = null
            view?.engine?.load("about:blank")
            view = null
            storage?.toFile()?.let { folder ->
                if (!folder.deleteRecursively()) {
                    DesktopTrackLog.log("sign-in: could not delete ${folder.name} yet; removing it at exit")
                    Runtime.getRuntime().addShutdownHook(Thread { folder.deleteRecursively() })
                }
            }
            storage = null
        }
    }
}

/**
 * The cookie jar every JavaFX WebView in the app uses, installed before the first one exists.
 */
internal object DesktopWebCookies : CookieHandler() {
    @Volatile
    private var jar: CookieHandler? = null

    private fun currentJar(): CookieHandler = jar ?: synchronized(this) {
        jar ?: com.sun.webkit.network.CookieManager().also { jar = it }
    }

    fun install() = setDefault(this)

    @Synchronized
    fun reset() { jar = null }

    override fun get(uri: URI, requestHeaders: Map<String, List<String>>): Map<String, List<String>> =
        currentJar().get(uri, requestHeaders)

    override fun put(uri: URI, responseHeaders: Map<String, List<String>>) = currentJar().put(uri, responseHeaders)
}
