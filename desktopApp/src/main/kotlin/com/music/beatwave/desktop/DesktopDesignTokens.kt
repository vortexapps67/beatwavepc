package com.music.beatwave.desktop

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/**
 * Simple, flat BeatWave PC themes.
 * No gradients, no rose or pink accents.
 */
internal enum class BeatWaveTheme(
    val label: String,
    val description: String,
    val bgPrimary: Color,
    val bgSecondary: Color,
    val surface: Color,
    val surfaceElevated: Color,
    val accent: Color,
    val hairline: Color,
    val hairlineStrong: Color,
    val dockFill: Color,
    val cardFill: Color,
    val sidebarFill: Color,
) {
    MIDNIGHT(
        label = "Midnight",
        description = "Deep slate with blue accent",
        bgPrimary = Color(0xFF0A0D12),
        bgSecondary = Color(0xFF10151E),
        surface = Color(0xFF161D28),
        surfaceElevated = Color(0xFF1E2736),
        accent = Color(0xFF4F9CF9),
        hairline = Color(0x1FFFFFFF),
        hairlineStrong = Color(0x33FFFFFF),
        dockFill = Color(0xE010151E),
        cardFill = Color(0xB8161D28),
        sidebarFill = Color(0xEB0D1118),
    ),
    GRAPHITE(
        label = "Graphite",
        description = "Neutral dark with silver accent",
        bgPrimary = Color(0xFF0B0B0C),
        bgSecondary = Color(0xFF121214),
        surface = Color(0xFF1A1A1D),
        surfaceElevated = Color(0xFF232327),
        accent = Color(0xFFE5E7EB),
        hairline = Color(0x1CFFFFFF),
        hairlineStrong = Color(0x30FFFFFF),
        dockFill = Color(0xE0121214),
        cardFill = Color(0xB81A1A1D),
        sidebarFill = Color(0xEB0E0E10),
    ),
    FOREST(
        label = "Forest",
        description = "Dark pine with green accent",
        bgPrimary = Color(0xFF0A0F0D),
        bgSecondary = Color(0xFF101815),
        surface = Color(0xFF17221D),
        surfaceElevated = Color(0xFF1F2E27),
        accent = Color(0xFF34C77B),
        hairline = Color(0x1EFFFFFF),
        hairlineStrong = Color(0x32FFFFFF),
        dockFill = Color(0xE0101815),
        cardFill = Color(0xB817221D),
        sidebarFill = Color(0xEB0D1411),
    ),
    OCEAN(
        label = "Ocean",
        description = "Deep navy with teal accent",
        bgPrimary = Color(0xFF080F14),
        bgSecondary = Color(0xFF0E171F),
        surface = Color(0xFF14212C),
        surfaceElevated = Color(0xFF1C2C3A),
        accent = Color(0xFF2CB6B0),
        hairline = Color(0x1EFFFFFF),
        hairlineStrong = Color(0x32FFFFFF),
        dockFill = Color(0xE00E171F),
        cardFill = Color(0xB814212C),
        sidebarFill = Color(0xEB0B1218),
    ),
    AMBER(
        label = "Amber",
        description = "Warm charcoal with gold accent",
        bgPrimary = Color(0xFF0F0D0A),
        bgSecondary = Color(0xFF171410),
        surface = Color(0xFF201B15),
        surfaceElevated = Color(0xFF2A241C),
        accent = Color(0xFFE8A838),
        hairline = Color(0x1EFFFFFF),
        hairlineStrong = Color(0x32FFFFFF),
        dockFill = Color(0xE0171410),
        cardFill = Color(0xB8201B15),
        sidebarFill = Color(0xEB13100D),
    ),
}

internal object BeatWaveThemeSetting {
    private const val KEY = "beatwave_theme"
    private val initial = runCatching {
        BeatWaveTheme.valueOf(DesktopPersistence().string(KEY, BeatWaveTheme.GRAPHITE.name))
    }.getOrDefault(BeatWaveTheme.GRAPHITE)

    private val _current = MutableStateFlow(initial)
    val current: StateFlow<BeatWaveTheme> = _current

    var active by mutableStateOf(initial)
        private set

    fun set(theme: BeatWaveTheme) {
        DesktopPersistence().saveString(KEY, theme.name)
        _current.value = theme
        active = theme
    }
}

/**
 * Reactive design tokens for BeatWave PC.
 * Reading any property inside a composable subscribes to theme changes live.
 */
internal object BeatWaveTokens {
    val BgPrimary: Color get() = BeatWaveThemeSetting.active.bgPrimary
    val BgSecondary: Color get() = BeatWaveThemeSetting.active.bgSecondary
    val Surface: Color get() = BeatWaveThemeSetting.active.surface
    val SurfaceElevated: Color get() = BeatWaveThemeSetting.active.surfaceElevated

    val AccentPrimary: Color get() = BeatWaveThemeSetting.active.accent
    val AccentSubtle: Color get() = BeatWaveThemeSetting.active.accent.copy(alpha = 0.14f)

    val TextPrimary = Color(0xFFF3F4F6)
    val TextSecondary = Color(0xFFA3AAB5)
    val TextMuted = Color(0xFF6B7280)

    val Hairline: Color get() = BeatWaveThemeSetting.active.hairline
    val HairlineStrong: Color get() = BeatWaveThemeSetting.active.hairlineStrong
    val GlassDockFill: Color get() = BeatWaveThemeSetting.active.dockFill
    val GlassCardFill: Color get() = BeatWaveThemeSetting.active.cardFill
    val GlassSidebarFill: Color get() = BeatWaveThemeSetting.active.sidebarFill
}
