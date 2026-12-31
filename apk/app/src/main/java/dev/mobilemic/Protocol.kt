package dev.mobilemic

import java.util.UUID

/** Must match `app/src/protocol.rs`: header once, then 48 kHz mono s16le PCM. */
object Protocol {
    val SERVICE_UUID: UUID = UUID.fromString("7f3a9c2e-5b1d-4e8a-9f60-2c4d8b1a6e35")
    val HEADER = byteArrayOf('M'.code.toByte(), 'M'.code.toByte(), 'I'.code.toByte(), 'C'.code.toByte(), 1)
    const val SAMPLE_RATE = 48_000

    /** 10 ms of audio. */
    const val CHUNK_BYTES = 960
}
