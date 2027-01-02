package dev.mobilemic

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.bluetooth.BluetoothManager
import android.content.Intent
import android.content.pm.ServiceInfo
import android.content.res.Configuration
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.audiofx.AutomaticGainControl
import android.media.audiofx.NoiseSuppressor
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import dev.pmb.Link
import dev.pmb.PhoneTrust
import dev.pmb.Overlay
import dev.pmb.Ui
import dev.pmb.Wire
import java.io.Closeable
import java.io.IOException
import java.net.Socket
import java.util.UUID
import kotlin.concurrent.thread

/** Records and sends in the foreground, so it keeps going with the screen off. */
class MicService : Service() {
    enum class State { DISCONNECTED, CONNECTING, CONNECTED }

    companion object {
        const val ACTION_STOP = "dev.mobilemic.STOP"
        const val PORT = 47601
        private const val APP = "mic"
        private val SERVICE_UUID: UUID = UUID.fromString("7f3a9c2e-5b1d-4e8a-9f60-2c4d8b1a6e35")
        private const val SAMPLE_RATE = 48_000

        /** 10 ms of audio. */
        private const val CHUNK_BYTES = 960

        var state = State.DISCONNECTED
            private set
        var message = "Not connected"
            private set

        @Volatile
        var muted = false
            private set

        /** True while the push-to-talk button is held. */
        @Volatile
        var talking = false

        @Volatile
        var level = 0f
            private set

        /** Set by the visible activity; called on the main thread. */
        var listener: (() -> Unit)? = null

        private var running: MicService? = null

        /** Also tells the PC and the overlay. Main thread only. */
        fun setMute(mute: Boolean) {
            muted = mute
            running?.link?.control("mute", if (mute) 1 else 0)
            refresh()
        }

        /** Call after a setting that the overlay or screen shows has changed. */
        fun refresh() {
            running?.showOverlay()
            listener?.invoke()
        }
    }

    private val main = Handler(Looper.getMainLooper())

    /** Only the newest session may report back. Changed on the main thread only. */
    private var session = 0
    private var socket: Closeable? = null

    @Volatile
    private var link: Link? = null
    private var wakeLock: PowerManager.WakeLock? = null
    private var wifiLock: WifiManager.WifiLock? = null
    private lateinit var settings: Settings
    private lateinit var overlay: Overlay

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        settings = Settings(this)
        overlay = Overlay(this, R.drawable.ic_mic)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent == null || intent.action == ACTION_STOP) {
            finish("Disconnected")
        } else {
            // The microphone service type does not exist before Android 11.
            if (Build.VERSION.SDK_INT >= 30) {
                startForeground(1, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
            } else {
                startForeground(1, notification())
            }
            connect()
        }
        return START_NOT_STICKY
    }

    @SuppressLint("MissingPermission", "WakelockTimeout")
    private fun connect() {
        closeLink()
        val current = ++session
        running = this
        muted = false
        talking = false
        val open: () -> Link
        val trust = PhoneTrust(this)
        try {
            if (settings.bluetooth) {
                val adapter = getSystemService(BluetoothManager::class.java).adapter
                val device = adapter.getRemoteDevice(settings.device)
                val bluetooth = device.createRfcommSocketToServiceRecord(SERVICE_UUID)
                socket = bluetooth
                open = { Link.bluetooth(bluetooth, APP, 0, trust) }
            } else {
                val tcp = Socket()
                val host = settings.host
                socket = tcp
                open = { Link.tcp(tcp, host, PORT, APP, 0, 0, trust) }
            }
        } catch (e: IOException) {
            return finish("Bluetooth error: ${e.message}")
        } catch (e: IllegalArgumentException) {
            return finish("Choose your PC first")
        }
        holdAwake()
        publish(State.CONNECTING, if (settings.bluetooth) "Connecting…" else "Press Accept on your PC…")
        val pending = socket
        thread(name = "mic-stream") { stream(open, pending, current) }
    }

    private fun stream(open: () -> Link, pending: Closeable?, current: Int) {
        var error = "Disconnected"
        var opened: Link? = null
        try {
            val link = open()
            opened = link
            main.post {
                if (current == session) {
                    this.link = link
                    link.control("mute", if (muted) 1 else 0)
                    publish(State.CONNECTED, "Connected")
                }
            }
            thread(name = "mic-controls") { listen(link) }
            record(link, current)
        } catch (e: IOException) {
            // Before the link is up the message says what to do.
            if (opened == null) error = e.message ?: error
        } catch (e: RuntimeException) {
            error = "Microphone error: ${e.message}"
        } finally {
            opened?.close()
            try {
                pending?.close()
            } catch (_: IOException) {
            }
            main.post { if (current == session) finish(error) }
        }
    }

    /** Settings coming from the PC. Ends when the link does. */
    private fun listen(link: Link) {
        try {
            while (true) {
                val message = link.receive()
                if (message is Wire.Message.Control && message.key == "mute") {
                    main.post { setMute(message.value == "1") }
                }
            }
        } catch (_: IOException) {
            // Makes the recording loop stop too.
            link.close()
        }
    }

    @SuppressLint("MissingPermission")
    private fun newRecorder(source: Int): AudioRecord {
        val minimum = AudioRecord.getMinBufferSize(
            SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT,
        )
        return AudioRecord(
            Settings.SOURCES[source].second,
            SAMPLE_RATE,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT,
            maxOf(minimum, CHUNK_BYTES * 4),
        )
    }

    private fun record(link: Link, current: Int) {
        val chunk = ByteArray(CHUNK_BYTES)
        val audio = Audio()
        var recorder: AudioRecord? = null
        val effects = mutableListOf<android.media.audiofx.AudioEffect>()
        var applied: Triple<Int, Boolean, Boolean>? = null
        fun releaseRecorder() {
            effects.forEach { it.release() }
            effects.clear()
            recorder?.release()
            recorder = null
        }
        try {
            while (current == session) {
                val wanted = Triple(settings.source, settings.noiseSuppression, settings.autoGain)
                if (wanted != applied) {
                    applied = wanted
                    releaseRecorder()
                    val fresh = newRecorder(wanted.first)
                    recorder = fresh
                    check(fresh.state == AudioRecord.STATE_INITIALIZED) { "microphone not available" }
                    val id = fresh.audioSessionId
                    if (NoiseSuppressor.isAvailable()) {
                        NoiseSuppressor.create(id)?.let { it.enabled = wanted.second; effects.add(it) }
                    }
                    if (AutomaticGainControl.isAvailable()) {
                        AutomaticGainControl.create(id)?.let { it.enabled = wanted.third; effects.add(it) }
                    }
                    fresh.startRecording()
                    check(fresh.recordingState == AudioRecord.RECORDSTATE_RECORDING) { "microphone busy" }
                }
                val read = recorder!!.read(chunk, 0, chunk.size)
                check(read >= 0) { "microphone error $read" }
                // Muted still sends silence: only a write notices a closed or lost link.
                level = if (muted || settings.pushToTalk && !talking) {
                    chunk.fill(0)
                    0f
                } else {
                    audio.process(chunk, read, settings.gain, settings.gate)
                }
                link.send(chunk, read)
            }
        } finally {
            level = 0f
            releaseRecorder()
        }
    }

    private fun holdAwake() {
        if (wakeLock == null) {
            wakeLock = getSystemService(PowerManager::class.java)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "mobilemic:stream")
                .apply { acquire() }
        }
        if (wifiLock == null && !settings.bluetooth) {
            // Keeps Wi-Fi quick with the screen off.
            @Suppress("DEPRECATION")
            val mode = WifiManager.WIFI_MODE_FULL_HIGH_PERF
            wifiLock = getSystemService(WifiManager::class.java)
                .createWifiLock(mode, "mobilemic:stream")
                .apply { acquire() }
        }
    }

    private fun showOverlay() {
        if (!settings.overlay || state == State.DISCONNECTED) return overlay.hide()
        val ptt = settings.pushToTalk
        val (status, color) = when {
            state == State.CONNECTING -> "Connecting" to Ui.WARN
            muted -> "Muted" to Ui.BAD
            ptt && !talking -> "Hold to talk" to Ui.ACCENT
            else -> "Mic is live" to Ui.GOOD
        }
        val actions = buildList {
            add(Overlay.Action(if (muted) "Unmute" else "Mute") { setMute(!muted) })
            if (ptt) {
                add(Overlay.Action("Hold to talk", hold = { pressed ->
                    talking = pressed
                    refresh()
                }))
            }
            add(Overlay.Action("Open app") {
                startActivity(
                    Intent(this@MicService, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                )
            })
            add(Overlay.Action("Disconnect") { finish("Disconnected") })
        }
        overlay.show(status, color, actions)
    }

    private fun publish(newState: State, newMessage: String) {
        state = newState
        message = newMessage
        refresh()
    }

    private fun closeLink() {
        link?.close()
        link = null
        try {
            socket?.close()
        } catch (_: IOException) {
        }
        socket = null
    }

    private fun release() {
        session++
        closeLink()
        wakeLock?.release()
        wakeLock = null
        wifiLock?.release()
        wifiLock = null
        talking = false
        overlay.hide()
    }

    private fun finish(reason: String) {
        release()
        publish(State.DISCONNECTED, reason)
        running = null
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    override fun onDestroy() {
        release()
        if (state != State.DISCONNECTED) publish(State.DISCONNECTED, "Disconnected")
        if (running === this) running = null
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        overlay.onConfigurationChanged(newConfig)
    }

    private fun notification(): Notification {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel("mic", "Microphone", NotificationManager.IMPORTANCE_LOW),
        )
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val stop = PendingIntent.getService(
            this, 1, Intent(this, MicService::class.java).setAction(ACTION_STOP), PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, "mic")
            .setSmallIcon(R.drawable.ic_mic)
            .setContentTitle("MobileMic is using the microphone")
            .setContentIntent(open)
            .addAction(Notification.Action.Builder(null, "Disconnect", stop).build())
            .setOngoing(true)
            .build()
    }
}
