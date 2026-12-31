package com.music.beatwave.desktop

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.isShiftPressed
import androidx.compose.ui.input.pointer.pointerInput
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.sign

/**
 * Smooth vertical mouse-wheel scrolling for Compose Desktop lists and pages.
 */
@Composable
internal fun Modifier.lenisSmoothScroll(
    state: ScrollableState,
    maxStepPx: Float = 220f,
    multiplier: Float = 52f,
    durationMs: Int = 210,
): Modifier {
    val scope = rememberCoroutineScope()
    val pendingDelta = remember { FloatArray(1) }
    val currentJob = remember { arrayOfNulls<Job>(1) }
    val easing = remember { CubicBezierEasing(0.16f, 1.0f, 0.3f, 1.0f) }

    return this.pointerInput(state) {
        awaitPointerEventScope {
            while (true) {
                val event = awaitPointerEvent(PointerEventPass.Main)
                if (event.type != PointerEventType.Scroll) continue
                if (event.keyboardModifiers.isShiftPressed) continue

                val change = event.changes.firstOrNull() ?: continue
                if (change.isConsumed) continue

                val dx = change.scrollDelta.x
                val dy = change.scrollDelta.y
                if (abs(dy) <= 0.001f || abs(dx) > abs(dy)) continue

                val wantsDown = dy > 0f
                if (wantsDown && !state.canScrollForward) continue
                if (!wantsDown && !state.canScrollBackward) continue

                event.changes.forEach { it.consume() }

                val clampedTick = sign(dy) * minOf(abs(dy), 2.5f) * multiplier
                pendingDelta[0] = (pendingDelta[0] + clampedTick).coerceIn(-maxStepPx, maxStepPx)
                val targetDelta = pendingDelta[0]

                currentJob[0]?.cancel()
                currentJob[0] = scope.launch {
                    var consumed = 0f
                    try {
                        state.scroll {
                            val anim = Animatable(0f)
                            var lastValue = 0f
                            anim.animateTo(
                                targetValue = targetDelta,
                                animationSpec = tween(durationMillis = durationMs, easing = easing),
                            ) {
                                val step = value - lastValue
                                lastValue = value
                                val actual = scrollBy(step)
                                consumed += actual
                                if (abs(actual) < abs(step) * 0.1f && abs(step) > 0.5f) {
                                    pendingDelta[0] = 0f
                                }
                            }
                        }
                    } finally {
                        pendingDelta[0] = (pendingDelta[0] - consumed).coerceIn(-maxStepPx, maxStepPx)
                        if (abs(pendingDelta[0]) < 1f) pendingDelta[0] = 0f
                    }
                }
            }
        }
    }
}
