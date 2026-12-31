package dev.mobilemic

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class AudioTest {
    private fun pcm(vararg samples: Int) = ByteArray(samples.size * 2) {
        (samples[it / 2] shr (8 * (it % 2))).toByte()
    }

    @Test
    fun gainScalesAndClips() {
        val audio = pcm(1000, -1000, 30000, -30000)
        Audio().process(audio, audio.size, 200, 0)
        assertArrayEquals(pcm(2000, -2000, 32767, -32768), audio)
    }

    @Test
    fun gateSilencesNoiseButKeepsTheTailOfAWord() {
        val gate = Audio()
        val loud = pcm(20000)
        gate.process(loud, 2, 100, 10)
        assertArrayEquals(pcm(20000), loud)
        repeat(Audio.HOLD - 1) {
            val tail = pcm(100)
            gate.process(tail, 2, 100, 10)
            assertArrayEquals(pcm(100), tail)
        }
        val noise = pcm(100)
        assertEquals(0f, gate.process(noise, 2, 100, 10))
        assertArrayEquals(pcm(0), noise)
    }
}
