package com.music.beatwave.desktop

import com.music.beatwave.ui.icons.BeatWaveIcons
import kotlin.test.Test
import kotlin.test.assertNotSame
import kotlin.test.assertSame

class DesktopPrimaryNavigationIconsTest {
    @Test
    fun `all primary desktop destinations share exact mobile tab vectors`() {
        assertSame(BeatWaveIcons.Home, DesktopPrimaryNavigationIcons.Home)
        assertSame(BeatWaveIcons.TabExplore, DesktopPrimaryNavigationIcons.New)
        assertSame(BeatWaveIcons.TabSearch, DesktopPrimaryNavigationIcons.Search)
        assertSame(BeatWaveIcons.TabRadio, DesktopPrimaryNavigationIcons.Radio)
        assertSame(BeatWaveIcons.TabLibrary, DesktopPrimaryNavigationIcons.Library)
    }

    @Test
    fun `search and library do not regress to the older stroked icons`() {
        assertNotSame(BeatWaveIcons.Search, DesktopPrimaryNavigationIcons.Search)
        assertNotSame(BeatWaveIcons.Library, DesktopPrimaryNavigationIcons.Library)
    }
}
