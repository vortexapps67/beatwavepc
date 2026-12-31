package com.music.beatwave.desktop

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.math.PI
import kotlin.math.sin
import kotlin.random.Random

// Measurements adapted from BeatWave's iconic 9-bar mark
private val BAR_X = floatArrayOf(66f, 85f, 106f, 128f, 150f, 172f, 194f, 214f, 234f)
private val BAR_H = floatArrayOf(13f, 28f, 60f, 98f, 142f, 98f, 60f, 30f, 13f)
private const val BAR_RADIUS_REF = 6.6f

private val LOADING_TIPS = listOf(
    "Check the settings once, you won't regret it.",
    "Connect your Spotify and play your saved playlists!",
    "Press Ctrl+K from anywhere to search instantly.",
    "Try Flow, Focus, or Fisheye lyrics animations in Settings.",
    "Scroll away in Lyrics and tap Sync to snap right back.",
    "Stream open-catalog tracks on Audius with zero ads.",
    "Tune into live stations around the world via Live Radio.",
    "Press Esc anytime to close the expanded player.",
    "Zero ads, zero tracking, 100% open source under GPL-3.0.",
    "Play local FLAC, MP3, and WAV files in Local Music.",
    "Open the Audio menu in the bottom dock for EQ and Spatial Audio.",
    "Gapless playback and crossfade are built right in.",
)

/**
 * Compact, reusable looping animated 9-bar BeatWave logo.
 * Supports `darkInk = true` for rendering on light/white glass pills (e.g. Lyrics "Sync").
 */
@Composable
internal fun BeatWaveAnimatedLogo(
    modifier: Modifier = Modifier,
    animated: Boolean = true,
    darkInk: Boolean = false,
) {
    val reduceMotion by DesktopAppearanceSettings.reduceAnimation.collectAsState()
    val active = animated && !reduceMotion
    val infinite = rememberInfiniteTransition(label = "bw_logo_loop")
    val phase by infinite.animateFloat(
        initialValue = 0f,
        targetValue = (2f * PI).toFloat(),
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 2400, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "bw_logo_loop_phase",
    )

    Canvas(modifier = modifier) {
        val scale = minOf(size.width / 195f, size.height / 150f)
        val cx = size.width / 2f
        val cy = size.height / 2f
        val barW = BAR_RADIUS_REF * 2f * scale

        for (i in BAR_X.indices) {
            val x = cx + (BAR_X[i] - 150f) * scale
            val wave = if (active) 1f + sin(phase - i * 0.68f) * 0.16f else 1f
            val h = (BAR_H[i] * scale * wave).coerceAtLeast(barW * 0.9f)
            val top = cy - h / 2f
            val left = x - barW / 2f
            val radius = barW / 2f

            val barColor = if (darkInk) Color(0xFF0D0D0F) else Color.White

            drawRoundRect(
                color = barColor,
                topLeft = Offset(left, top),
                size = Size(barW, h),
                cornerRadius = CornerRadius(radius, radius),
            )
        }
    }
}

/**
 * BeatWave PC startup loading screen.
 * Auto-dismisses reliably within 2.5 seconds (hard timeout guarantees it can never freeze input),
 * and clicking anywhere dismisses it immediately.
 */
@Composable
internal fun BeatWaveSplashScreen(
    onFinished: () -> Unit,
) {
    val totalMs = remember { Random.nextInt(1_100, 1_900) }
    val progress = remember { Animatable(0f) }
    val exitAlpha = remember { Animatable(1f) }
    val reduceMotion by DesktopAppearanceSettings.reduceAnimation.collectAsState()
    var dismissed by remember { mutableStateOf(false) }

    fun finishNow() {
        if (!dismissed) {
            dismissed = true
            onFinished()
        }
    }

    var tipIndex by remember { mutableIntStateOf(Random.nextInt(LOADING_TIPS.size)) }

    LaunchedEffect(Unit) {
        while (!dismissed) {
            delay(1_000L)
            tipIndex = (tipIndex + 1) % LOADING_TIPS.size
        }
    }

    // Hard timeout guarantees the splash screen can NEVER stall or block input on any machine.
    LaunchedEffect(Unit) {
        try {
            withTimeoutOrNull(totalMs.toLong() + 900L) {
                if (reduceMotion) {
                    progress.snapTo(1f)
                    delay(280L)
                } else {
                    progress.animateTo(
                        targetValue = 1f,
                        animationSpec = tween(
                            durationMillis = totalMs,
                            easing = CubicBezierEasing(0.22f, 0.9f, 0.36f, 1f),
                        ),
                    )
                    delay(80L)
                    exitAlpha.animateTo(
                        targetValue = 0f,
                        animationSpec = tween(
                            durationMillis = 280,
                            easing = CubicBezierEasing(0.23f, 1f, 0.32f, 1f),
                        ),
                    )
                }
            }
        } finally {
            finishNow()
        }
    }

    val pct = (progress.value * 100f).toInt().coerceIn(0, 100)

    Box(
        modifier = Modifier
            .fillMaxSize()
            .graphicsLayer { alpha = exitAlpha.value }
            .background(BeatWaveTokens.BgPrimary)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = ::finishNow,
            ),
    ) {
        Column(
            modifier = Modifier
                .align(Alignment.Center)
                .padding(horizontal = 32.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            BeatWaveAnimatedLogo(
                modifier = Modifier.size(width = 220.dp, height = 148.dp),
                animated = true,
            )

            Spacer(Modifier.height(18.dp))

            Text(
                text = "BEATWAVE",
                color = BeatWaveTokens.TextPrimary,
                fontSize = 38.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = 8.sp,
            )

            Spacer(Modifier.height(12.dp))

            AnimatedContent(
                targetState = LOADING_TIPS[tipIndex],
                transitionSpec = { fadeIn(tween(240)) togetherWith fadeOut(tween(180)) },
                label = "splash_tip",
            ) { tip ->
                Text(
                    text = tip,
                    color = BeatWaveTokens.TextSecondary.copy(alpha = 0.6f),
                    fontSize = 14.sp,
                    fontWeight = FontWeight.Normal,
                    textAlign = TextAlign.Center,
                )
            }
        }

        Column(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth(),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 28.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "LOADING  ·  CLICK TO SKIP",
                    color = BeatWaveTokens.TextMuted.copy(alpha = 0.65f),
                    fontSize = 10.sp,
                    fontWeight = FontWeight.SemiBold,
                    letterSpacing = 1.6.sp,
                )
                Text(
                    text = "$pct%",
                    color = BeatWaveTokens.TextPrimary.copy(alpha = 0.78f),
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Medium,
                )
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(2.5.dp)
                    .background(Color.White.copy(alpha = 0.10f)),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(progress.value.coerceIn(0f, 1f))
                        .height(3.dp)
                        .background(BeatWaveTokens.AccentPrimary),
                )
            }
        }
    }
}
