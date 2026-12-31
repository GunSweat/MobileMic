package dev.mobilemic

import android.content.Context
import android.content.SharedPreferences
import android.media.MediaRecorder

/** Read by the service while it records, so changes apply at once. */
class Settings(context: Context) {
    private val prefs: SharedPreferences = context.getSharedPreferences("settings", Context.MODE_PRIVATE)

    var bluetooth: Boolean
        get() = prefs.getBoolean("bluetooth", true)
        set(value) = put { putBoolean("bluetooth", value) }

    /** Bluetooth address of the chosen PC. */
    var device: String?
        get() = prefs.getString("device", null)
        set(value) = put { putString("device", value) }

    /** Network address of the chosen PC. */
    var host: String
        get() = prefs.getString("host", "") ?: ""
        set(value) = put { putString("host", value) }

    var source: Int
        get() = prefs.getInt("source", 0).coerceIn(SOURCES.indices)
        set(value) = put { putInt("source", value) }

    var noiseSuppression: Boolean
        get() = prefs.getBoolean("noise", false)
        set(value) = put { putBoolean("noise", value) }

    var autoGain: Boolean
        get() = prefs.getBoolean("agc", false)
        set(value) = put { putBoolean("agc", value) }

    /** Percent. */
    var gain: Int
        get() = prefs.getInt("gain", 100)
        set(value) = put { putInt("gain", value) }

    /** Quieter than this is sent as silence; percent of full scale, 0 is off. */
    var gate: Int
        get() = prefs.getInt("gate", 0)
        set(value) = put { putInt("gate", value) }

    var pushToTalk: Boolean
        get() = prefs.getBoolean("ptt", false)
        set(value) = put { putBoolean("ptt", value) }

    var overlay: Boolean
        get() = prefs.getBoolean("overlay", false)
        set(value) = put { putBoolean("overlay", value) }

    var autoConnect: Boolean
        get() = prefs.getBoolean("autoConnect", false)
        set(value) = put { putBoolean("autoConnect", value) }

    var keepScreenOn: Boolean
        get() = prefs.getBoolean("keepScreenOn", false)
        set(value) = put { putBoolean("keepScreenOn", value) }

    private inline fun put(change: SharedPreferences.Editor.() -> Unit) =
        prefs.edit().apply(change).apply()

    companion object {
        val SOURCES = listOf(
            "Normal" to MediaRecorder.AudioSource.MIC,
            "Calls (echo cancelling)" to MediaRecorder.AudioSource.VOICE_COMMUNICATION,
            "Unprocessed" to MediaRecorder.AudioSource.UNPROCESSED,
        )
    }
}
