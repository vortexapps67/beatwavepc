package com.music.beatwave.desktop

import com.music.beatwave.data.presence.Presence
import com.music.beatwave.data.presence.PresencePlatform
import com.music.beatwave.desktop.runtime.DesktopResourceOwner
import kotlinx.coroutines.launch
import java.util.UUID
import java.util.prefs.Preferences

/**
 * Counts this PC toward the live open-app figure while the window is showing,
 * minimized included. Closed to the tray, it stops counting, the same as a
 * phone with BeatWave PC in the background.
 */
internal object DesktopPresence {
    private const val KEY_INSTALL_ID = "presence_install_id"
    private val preferences = Preferences.userRoot().node("com.music.beatwave.desktop")

    fun install(owner: DesktopResourceOwner) {
        owner.own("presence") {
            val presence = Presence(PresencePlatform.Pc, installId())
            val subscription = owner.scope.launch {
                DesktopWindowVisibility.visible.collect(presence::setOpen)
            }
            AutoCloseable {
                subscription.cancel()
                presence.closeBlocking()
            }
        }
    }

    /** Random and local to this install: not the machine, and not the account. */
    private fun installId(): String {
        preferences.get(KEY_INSTALL_ID, null)?.let { return it }
        val id = UUID.randomUUID().toString()
        preferences.put(KEY_INSTALL_ID, id)
        runCatching { preferences.flush() }
        return id
    }
}
