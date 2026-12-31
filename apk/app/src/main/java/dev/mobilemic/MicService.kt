package dev.mobilemic

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothSocket
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import java.io.IOException
import kotlin.concurrent.thread

/** Records and sends in the foreground, so it keeps going with the screen off. */
class MicService : Service() {
    enum class State { DISCONNECTED, CONNECTING, CONNECTED }

    companion object {
        const val EXTRA_ADDRESS = "address"
        const val ACTION_STOP = "dev.mobilemic.STOP"

        var state = State.DISCONNECTED
            private set
        var message = "Not connected"
            private set

        @Volatile
        var muted = false

        /** Set by the visible activity; called on the main thread. */
        var listener: (() -> Unit)? = null

        private fun publish(newState: State, newMessage: String) {
            state = newState
            message = newMessage
            listener?.invoke()
        }
    }

    private val main = Handler(Looper.getMainLooper())

    /** Only the newest session may report back. Touched on the main thread only. */
    private var session = 0
    private var socket: BluetoothSocket? = null
    private var wakeLock: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val address = intent?.getStringExtra(EXTRA_ADDRESS)
        if (intent?.action == ACTION_STOP || address == null) {
            finish("Disconnected")
        } else {
            // The microphone service type does not exist before Android 11.
            if (Build.VERSION.SDK_INT >= 30) {
                startForeground(1, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
            } else {
                startForeground(1, notification())
            }
            connect(address)
        }
        return START_NOT_STICKY
    }

    @SuppressLint("MissingPermission", "WakelockTimeout")
    private fun connect(address: String) {
        closeSocket()
        val current = ++session
        val newSocket: BluetoothSocket
        try {
            val adapter = getSystemService(BluetoothManager::class.java).adapter
            newSocket = adapter.getRemoteDevice(address)
                .createRfcommSocketToServiceRecord(Protocol.SERVICE_UUID)
        } catch (e: IOException) {
            finish("Bluetooth error: ${e.message}")
            return
        }
        socket = newSocket
        if (wakeLock == null) {
            wakeLock = getSystemService(PowerManager::class.java)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "mobilemic:stream")
                .apply { acquire() }
        }
        publish(State.CONNECTING, "Connecting…")
        thread(name = "mic-stream") { stream(newSocket, current) }
    }

    @SuppressLint("MissingPermission")
    private fun stream(link: BluetoothSocket, current: Int) {
        var recorder: AudioRecord? = null
        var error = "Disconnected"
        var connected = false
        try {
            link.connect()
            connected = true
            val minimum = AudioRecord.getMinBufferSize(
                Protocol.SAMPLE_RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT,
            )
            recorder = AudioRecord(
                MediaRecorder.AudioSource.MIC,
                Protocol.SAMPLE_RATE,
                AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT,
                maxOf(minimum, Protocol.CHUNK_BYTES * 4),
            )
            recorder.startRecording()
            check(recorder.recordingState == AudioRecord.RECORDSTATE_RECORDING) { "microphone busy" }
            val output = link.outputStream
            output.write(Protocol.HEADER)
            main.post { if (current == session) publish(State.CONNECTED, "Connected") }
            val chunk = ByteArray(Protocol.CHUNK_BYTES)
            while (true) {
                val read = recorder.read(chunk, 0, chunk.size)
                check(read >= 0) { "microphone error $read" }
                // Muted still sends silence: only a write notices a closed or lost link.
                if (muted) chunk.fill(0)
                output.write(chunk, 0, read)
            }
        } catch (e: IOException) {
            if (!connected) error = "Could not connect. Is MobileMic running on the PC?"
        } catch (e: RuntimeException) {
            error = "Microphone error: ${e.message}"
        } finally {
            recorder?.release()
            main.post { if (current == session) finish(error) }
        }
    }

    private fun closeSocket() {
        try {
            socket?.close()
        } catch (_: IOException) {
        }
        socket = null
    }

    private fun release() {
        session++
        closeSocket()
        wakeLock?.release()
        wakeLock = null
    }

    private fun finish(reason: String) {
        release()
        publish(State.DISCONNECTED, reason)
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    override fun onDestroy() {
        release()
        if (state != State.DISCONNECTED) publish(State.DISCONNECTED, "Disconnected")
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
