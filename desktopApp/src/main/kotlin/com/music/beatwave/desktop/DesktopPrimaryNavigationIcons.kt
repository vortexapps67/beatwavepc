package com.music.beatwave.desktop

import androidx.compose.ui.graphics.vector.ImageVector
import com.music.beatwave.ui.icons.BeatWaveIcons

/**
 * One mapping for desktop's sidebar and compact navigation, using the exact vectors drawn by
 * BeatWave mobile's bottom tabs. "New" is the desktop name for the mobile Explore destination.
 *
 * Keep legacy BeatWaveIcons.Search/Library for non-tab UI; these tab glyphs are intentionally
 * the filled/cupertino variants, not the older stroked icons.
 */
internal object DesktopPrimaryNavigationIcons {
    val Home: ImageVector get() = BeatWaveIcons.Home
    val New: ImageVector get() = BeatWaveIcons.TabExplore
    val Search: ImageVector get() = BeatWaveIcons.TabSearch
    val Radio: ImageVector get() = BeatWaveIcons.TabRadio
    val Library: ImageVector get() = BeatWaveIcons.TabLibrary
}
