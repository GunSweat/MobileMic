package dev.mobilemic

import kotlin.math.abs

/** Gain and noise gate on 16-bit little-endian samples. */
class Audio {
    /** Chunks left before the gate closes, so words are not cut off. */
    private var open = 0

    /** Changes [pcm] in place and returns its peak, 0 to 1. */
    fun process(pcm: ByteArray, length: Int, gainPercent: Int, gatePercent: Int): Float {
        var peak = 0
        for (i in 0 until length - 1 step 2) {
            val sample = (pcm[i].toInt() and 0xff) or (pcm[i + 1].toInt() shl 8)
            val value = (sample.toLong() * gainPercent / 100).coerceIn(-32768L, 32767L).toInt()
            pcm[i] = value.toByte()
            pcm[i + 1] = (value shr 8).toByte()
            peak = maxOf(peak, abs(value))
        }
        val level = peak / 32768f
        if (gatePercent > 0) {
            if (level * 100 >= gatePercent) open = HOLD else if (open > 0) open--
            if (open == 0) {
                pcm.fill(0, 0, length)
                return 0f
            }
        }
        return level
    }

    companion object {
        /** 300 ms of 10 ms chunks. */
        const val HOLD = 30
    }
}
