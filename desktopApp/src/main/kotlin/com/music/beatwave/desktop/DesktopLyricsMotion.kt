package com.music.beatwave.desktop

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.Shadow
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.pow

/**
 * BeatWave Lyrics Animation Modes.
 * Switchable live from the Lyrics panel and persisted across restarts.
 */
internal enum class BeatWaveLyricStyle(val label: String, val detail: String) {
    FLOW("Flow", "Smooth left-to-right highlight sweep across each active line"),
    FOCUS("Focus", "Spotlights the exact spoken word while dimming neighbors"),
    FISHEYE("Fisheye", "Convex lens magnification centered on the active line"),
    GLOW("Glow", "Soft luminous lift trailing the singing position"),
    CLASSIC("Classic", "Clean crisp fade with minimal motion"),
}

internal object BeatWaveLyricsStyleSetting {
    private const val KEY = "beatwave_lyric_style"
    private val _current = MutableStateFlow(
        runCatching {
            BeatWaveLyricStyle.valueOf(DesktopPersistence().string(KEY, BeatWaveLyricStyle.FLOW.name))
        }.getOrDefault(BeatWaveLyricStyle.FLOW),
    )
    val current: StateFlow<BeatWaveLyricStyle> = _current

    fun set(style: BeatWaveLyricStyle) {
        DesktopPersistence().saveString(KEY, style.name)
        _current.value = style
    }
}

/**
 * Selector strip for switching BeatWave lyric animation modes live.
 */
@Composable
internal fun BeatWaveLyricsStyleBar(
    modifier: Modifier = Modifier,
) {
    val active by BeatWaveLyricsStyleSetting.current.collectAsState()
    Row(
        modifier = modifier
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 12.dp, vertical = 10.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = "STYLE",
            color = BeatWaveTokens.TextMuted,
            fontSize = 10.sp,
            fontWeight = FontWeight.SemiBold,
            letterSpacing = 1.sp,
            modifier = Modifier.padding(end = 4.dp),
        )
        BeatWaveLyricStyle.entries.forEach { style ->
            val selected = style == active
            val bg by animateColorAsState(
                if (selected) BeatWaveTokens.AccentPrimary else BeatWaveTokens.Surface,
                animationSpec = spring(stiffness = 460f, dampingRatio = 0.85f),
                label = "lyric_style_bg",
            )
            val fg by animateColorAsState(
                if (selected) BeatWaveTokens.BgPrimary else BeatWaveTokens.TextSecondary,
                animationSpec = spring(stiffness = 460f, dampingRatio = 0.85f),
                label = "lyric_style_fg",
            )
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(999.dp))
                    .background(bg)
                    .border(
                        1.dp,
                        if (selected) BeatWaveTokens.AccentPrimary else BeatWaveTokens.HairlineStrong,
                        RoundedCornerShape(999.dp),
                    )
                    .clickable { BeatWaveLyricsStyleSetting.set(style) }
                    .padding(horizontal = 12.dp, vertical = 5.dp),
            ) {
                Text(
                    text = style.label,
                    color = fg,
                    style = MaterialTheme.typography.labelSmall,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                )
            }
        }
    }
}

/**
 * Audio-synced lyrics renderer supporting Flow, Focus, Fisheye, Glow, and Classic animations,
 * plus a floating white Liquid Glass "Sync" pill with a looping black BeatWave logo when scrolled away.
 */
@Composable
internal fun BeatWaveAnimatedLyricsList(
    lines: List<Pair<Long, String>>,
    positionMs: Long,
    onSeek: (Long) -> Unit,
    modifier: Modifier = Modifier,
    isPlaying: Boolean = true,
    offsetMs: Long = DesktopPlayerSettings.lyricsOffsetMs.value.toLong(),
) {
    val style by BeatWaveLyricsStyleSetting.current.collectAsState()
    val reduceMotion by DesktopAppearanceSettings.reduceAnimation.collectAsState()
    val liveOffsetMs by DesktopPlayerSettings.lyricsOffsetMs.collectAsState()
    val effectiveOffsetMs = if (offsetMs != 0L) offsetMs else liveOffsetMs.toLong()
    val syncedInputMs = (positionMs + effectiveOffsetMs).coerceAtLeast(0L)
    val listState = rememberLazyListState()
    val scope = rememberCoroutineScope()

    var smoothPosMs by remember { mutableLongStateOf(syncedInputMs) }
    var lastSyncNanos by remember { mutableLongStateOf(System.nanoTime()) }
    var lastReportedMs by remember { mutableLongStateOf(syncedInputMs) }
    LaunchedEffect(syncedInputMs, isPlaying) {
        smoothPosMs = syncedInputMs
        lastReportedMs = syncedInputMs
        lastSyncNanos = System.nanoTime()
    }
    LaunchedEffect(reduceMotion, lines, isPlaying) {
        if (reduceMotion || !isPlaying) return@LaunchedEffect
        while (true) {
            withFrameNanos {
                val deltaMs = (System.nanoTime() - lastSyncNanos) / 1_000_000L
                if (deltaMs in 0L..650L) {
                    smoothPosMs = lastReportedMs + deltaMs
                }
            }
        }
    }

    val activeIdx = lines.indexOfLast { it.first <= smoothPosMs }.coerceAtLeast(0)
    val lineStart = lines.getOrNull(activeIdx)?.first ?: 0L
    val lineEnd = lines.getOrNull(activeIdx + 1)?.first ?: (lineStart + 4_000L)
    val lineDur = (lineEnd - lineStart).coerceAtLeast(400L)
    val lineProgress = ((smoothPosMs - lineStart).toFloat() / lineDur.toFloat()).coerceIn(0f, 1f)

    var autoFollow by remember { mutableStateOf(true) }
    val userIsScrolling by remember { derivedStateOf { listState.isScrollInProgress } }
    val activeOutOfView by remember(activeIdx) {
        derivedStateOf {
            val visible = listState.layoutInfo.visibleItemsInfo.map { it.index }
            visible.isNotEmpty() && activeIdx !in visible
        }
    }

    LaunchedEffect(userIsScrolling) {
        if (userIsScrolling) {
            autoFollow = false
        }
    }

    LaunchedEffect(activeIdx, autoFollow) {
        if (autoFollow && lines.isNotEmpty()) {
            val target = (activeIdx - 2).coerceAtLeast(0)
            if (reduceMotion) listState.scrollToItem(target)
            else listState.animateScrollToItem(target)
        }
    }

    val showSyncButton = !autoFollow || activeOutOfView

    Box(modifier = modifier.fillMaxSize()) {
        LazyColumn(
            state = listState,
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(horizontal = 20.dp, vertical = 48.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            itemsIndexed(lines, key = { idx, pair -> "${pair.first}_$idx" }) { idx, (timeMs, text) ->
                val distance = abs(idx - activeIdx)
                val isActive = idx == activeIdx
                val isPast = idx < activeIdx

                val targetScale = when {
                    reduceMotion -> 1f
                    style == BeatWaveLyricStyle.FISHEYE -> (1.16f - distance * 0.085f).coerceIn(0.8f, 1.16f)
                    style == BeatWaveLyricStyle.FLOW && isActive -> 1.045f
                    style == BeatWaveLyricStyle.FOCUS && isActive -> 1.055f
                    style == BeatWaveLyricStyle.GLOW && isActive -> 1.04f
                    else -> 1f
                }
                val scale by animateFloatAsState(
                    targetValue = targetScale,
                    animationSpec = spring(dampingRatio = 0.8f, stiffness = 240f),
                    label = "lyric_scale_$idx",
                )

                val targetAlpha = when {
                    isActive -> 1f
                    style == BeatWaveLyricStyle.FISHEYE -> (0.86f * 0.62f.pow(distance.toFloat())).coerceIn(0.18f, 0.85f)
                    style == BeatWaveLyricStyle.FOCUS -> (0.34f / (1f + distance * 0.45f)).coerceIn(0.12f, 0.34f)
                    isPast -> 0.42f
                    else -> 0.56f
                }
                val alpha by animateFloatAsState(
                    targetValue = targetAlpha,
                    animationSpec = tween(260, easing = CubicBezierEasing(0.23f, 1f, 0.32f, 1f)),
                    label = "lyric_alpha_$idx",
                )

                val blurDp = if (!reduceMotion && !isActive && style == BeatWaveLyricStyle.FOCUS) {
                    (distance * 1.1f).coerceAtMost(4.5f).dp
                } else {
                    0.dp
                }

                val baseModifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(10.dp))
                    .clickable {
                        autoFollow = true
                        onSeek(timeMs)
                    }
                    .padding(vertical = 4.dp, horizontal = 4.dp)
                    .graphicsLayer {
                        scaleX = scale
                        scaleY = scale
                        transformOrigin = TransformOrigin(0f, 0.5f)
                        this.alpha = alpha
                        if (!reduceMotion && style == BeatWaveLyricStyle.GLOW && isActive) {
                            translationY = -3f
                        }
                    }
                    .then(if (blurDp > 0.2.dp) Modifier.blur(blurDp) else Modifier)

                Box(modifier = baseModifier) {
                    when {
                        isActive && style == BeatWaveLyricStyle.FOCUS -> {
                            val words = text.split(" ")
                            val activeWordIdx = (lineProgress * words.size).toInt().coerceIn(0, (words.size - 1).coerceAtLeast(0))
                            val annotated = buildAnnotatedString {
                                words.forEachIndexed { wIdx, w ->
                                    val col = when {
                                        wIdx == activeWordIdx -> Color.White
                                        wIdx < activeWordIdx -> BeatWaveTokens.AccentPrimary.copy(alpha = 0.85f)
                                        else -> BeatWaveTokens.TextSecondary.copy(alpha = 0.42f)
                                    }
                                    val weight = if (wIdx == activeWordIdx) FontWeight.Bold else FontWeight.SemiBold
                                    withStyle(SpanStyle(color = col, fontWeight = weight)) {
                                        append(w)
                                        if (wIdx != words.lastIndex) append(" ")
                                    }
                                }
                            }
                            Text(text = annotated, fontSize = 23.sp, lineHeight = 31.sp)
                        }

                        isActive && style == BeatWaveLyricStyle.FLOW -> {
                            val lead = lineProgress.coerceIn(0.0f, 1.0f)
                            val feather = 0.14f
                            val startStop = (lead - feather * 0.5f).coerceIn(0.0f, 1.0f)
                            val endStop = (lead + feather).coerceIn(startStop + 0.001f, 1.0f)
                            Box(
                                modifier = Modifier
                                    .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
                                    .drawWithContent {
                                        drawContent()
                                        drawRect(
                                            brush = Brush.horizontalGradient(
                                                colorStops = arrayOf(
                                                    0f to Color.White,
                                                    startStop to Color.White,
                                                    lead.coerceIn(startStop, endStop) to Color.White,
                                                    endStop to Color.White.copy(alpha = 0.24f),
                                                    1f to Color.White.copy(alpha = 0.24f),
                                                ),
                                                startX = 0f,
                                                endX = size.width.coerceAtLeast(1f),
                                            ),
                                            blendMode = BlendMode.SrcIn,
                                        )
                                    },
                            ) {
                                Text(
                                    text = text,
                                    fontSize = 23.sp,
                                    lineHeight = 31.sp,
                                    fontWeight = FontWeight.Bold,
                                    color = Color.White,
                                )
                            }
                        }

                        isActive && style == BeatWaveLyricStyle.GLOW -> {
                            Text(
                                text = text,
                                fontSize = 23.sp,
                                lineHeight = 31.sp,
                                fontWeight = FontWeight.Bold,
                                color = BeatWaveTokens.TextPrimary,
                                style = MaterialTheme.typography.titleLarge.copy(
                                    shadow = Shadow(
                                        color = BeatWaveTokens.AccentPrimary.copy(alpha = 0.55f),
                                        blurRadius = 18f,
                                    ),
                                ),
                            )
                        }

                        else -> {
                            Text(
                                text = text,
                                fontSize = if (isActive) 22.sp else 19.sp,
                                lineHeight = 28.sp,
                                fontWeight = if (isActive) FontWeight.Bold else FontWeight.Medium,
                                color = if (isActive) BeatWaveTokens.TextPrimary else BeatWaveTokens.TextSecondary,
                            )
                        }
                    }
                }
            }
            item { Spacer(Modifier.height(110.dp)) }
        }

        AnimatedVisibility(
            visible = showSyncButton && lines.isNotEmpty(),
            enter = fadeIn(tween(200)) + scaleIn(tween(220), initialScale = 0.92f),
            exit = fadeOut(tween(150)) + scaleOut(tween(150), targetScale = 0.94f),
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = 112.dp),
        ) {
            val pillShape = RoundedCornerShape(999.dp)
            Row(
                modifier = Modifier
                    .shadow(
                        elevation = 16.dp,
                        shape = pillShape,
                        ambientColor = Color.Black.copy(alpha = 0.45f),
                        spotColor = Color.Black.copy(alpha = 0.55f),
                    )
                    .clip(pillShape)
                    .background(
                        Brush.verticalGradient(
                            colors = listOf(
                                Color.White.copy(alpha = 0.95f),
                                Color(0xFFEAEFF4).copy(alpha = 0.88f),
                            ),
                        ),
                    )
                    .border(1.dp, Color.White.copy(alpha = 0.92f), pillShape)
                    .clickable {
                        autoFollow = true
                        scope.launch {
                            val target = (activeIdx - 2).coerceAtLeast(0)
                            if (reduceMotion) listState.scrollToItem(target)
                            else listState.animateScrollToItem(target)
                        }
                    }
                    .padding(horizontal = 16.dp, vertical = 9.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                BeatWaveAnimatedLogo(
                    modifier = Modifier.size(width = 22.dp, height = 16.dp),
                    animated = true,
                    darkInk = true,
                )
                Text(
                    text = "Sync",
                    color = Color(0xFF090B0D),
                    fontSize = 13.sp,
                    fontWeight = FontWeight.SemiBold,
                    letterSpacing = 0.2.sp,
                )
            }
        }
    }
}
