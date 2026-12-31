package dev.mobilemic

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.Spinner
import android.widget.Switch
import android.widget.TextView
import dev.pmb.Discovery
import dev.pmb.Overlay
import dev.pmb.Ui
import kotlin.concurrent.thread

class MainActivity : Activity() {
    private lateinit var settings: Settings
    private lateinit var page: Ui.Page
    private lateinit var bluetoothBox: LinearLayout
    private lateinit var networkBox: LinearLayout
    private lateinit var devicePicker: Spinner
    private lateinit var address: EditText
    private lateinit var connectButton: Button
    private lateinit var muteButton: Button
    private lateinit var talkButton: Button
    private lateinit var overlaySwitch: Switch
    private lateinit var meter: Ui.Meter
    private lateinit var status: TextView
    private var devices: List<BluetoothDevice> = emptyList()
    private var wantsOverlay = false

    private val ticker = Handler(Looper.getMainLooper())
    private val tick = object : Runnable {
        override fun run() {
            meter.level = MicService.level
            ticker.postDelayed(this, 50)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        settings = Settings(this)
        page = Ui.Page(this, "MobileMic")
        connectionCard()
        soundCard()
        appCard()

        val missing = buildList {
            add(Manifest.permission.RECORD_AUDIO)
            if (Build.VERSION.SDK_INT >= 31) add(Manifest.permission.BLUETOOTH_CONNECT)
            if (Build.VERSION.SDK_INT >= 33) add(Manifest.permission.POST_NOTIFICATIONS)
        }.filter { !granted(it) }
        if (missing.isNotEmpty()) requestPermissions(missing.toTypedArray(), 0)
        // A denied optional permission (notifications, say) must not stop this.
        if (savedInstanceState == null && settings.autoConnect) {
            loadDevices()
            if (MicService.state == MicService.State.DISCONNECTED && canConnect()) toggleConnection()
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun connectionCard() {
        val card = Ui.card(page.content)
        Ui.choice(card, "Connect over", listOf("Bluetooth", "Wi-Fi or USB"), if (settings.bluetooth) 0 else 1) {
            settings.bluetooth = it == 0
            render()
        }
        bluetoothBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        devicePicker = Ui.choice(bluetoothBox, "Your PC (pair it in the Bluetooth settings first)", emptyList(), 0) {
            settings.device = devices.getOrNull(it)?.address
        }
        Ui.add(card, bluetoothBox, 0)

        networkBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        Ui.hint(networkBox, "Address of your PC (shown in its window)")
        address = EditText(this).apply {
            hint = "192.168.1.20"
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            setTextColor(Ui.TEXT)
            setHintTextColor(Ui.MUTED)
            setText(settings.host)
            addTextChangedListener(object : TextWatcher {
                override fun afterTextChanged(text: Editable) {
                    settings.host = text.toString().trim()
                    render()
                }

                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
            })
        }
        Ui.add(networkBox, address, 0)
        Ui.button(networkBox, "Find my PC") { findPc() }
        Ui.add(card, networkBox, 0)

        connectButton = Ui.button(card, "Connect", primary = true) { toggleConnection() }
        muteButton = Ui.button(card, "Mute") { MicService.setMute(!MicService.muted) }
        talkButton = Ui.button(card, "Hold to talk") {}
        talkButton.setOnTouchListener { view, event ->
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    MicService.talking = true
                    view.isPressed = true
                    MicService.refresh()
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    MicService.talking = false
                    view.isPressed = false
                    MicService.refresh()
                }
            }
            true
        }
        meter = Ui.Meter(this)
        Ui.add(card, meter, 14)
        status = Ui.hint(card, "")
    }

    private fun soundCard() {
        val card = Ui.card(page.content, "Sound")
        Ui.choice(card, "Recording mode", Settings.SOURCES.map { it.first }, settings.source) {
            settings.source = it
        }
        Ui.toggle(card, "Noise suppression", settings.noiseSuppression) { settings.noiseSuppression = it }
        Ui.toggle(card, "Automatic volume", settings.autoGain) { settings.autoGain = it }
        Ui.slider(card, 0..300, settings.gain, { "Mic volume: $it %" }) { settings.gain = it }
        Ui.slider(card, 0..30, settings.gate, { if (it == 0) "Noise gate: off" else "Noise gate: $it %" }) {
            settings.gate = it
        }
        Ui.toggle(card, "Push to talk", settings.pushToTalk) {
            settings.pushToTalk = it
            MicService.refresh()
            render()
        }
    }

    private fun appCard() {
        val card = Ui.card(page.content, "App")
        overlaySwitch = Ui.toggle(card, "Floating controls", settings.overlay && Overlay.allowed(this)) {
            setOverlay(it)
        }
        Ui.hint(card, "A bubble over other apps shows that the mic is live, with mute and disconnect.")
        Ui.toggle(card, "Connect when the app opens", settings.autoConnect) { settings.autoConnect = it }
        Ui.toggle(card, "Keep the screen on", settings.keepScreenOn) {
            settings.keepScreenOn = it
            applyScreenOn()
        }
    }

    private fun setOverlay(on: Boolean) {
        if (on && !Overlay.allowed(this)) {
            wantsOverlay = true
            startActivity(Overlay.permissionIntent(this))
            return
        }
        settings.overlay = on
        MicService.refresh()
    }

    private fun applyScreenOn() {
        if (settings.keepScreenOn) {
            window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
    }

    override fun onResume() {
        super.onResume()
        // Back from the permission page.
        if (wantsOverlay) {
            wantsOverlay = false
            settings.overlay = Overlay.allowed(this)
        }
        overlaySwitch.isChecked = settings.overlay && Overlay.allowed(this)
        applyScreenOn()
        MicService.listener = ::render
        loadDevices()
        MicService.refresh()
        tick.run()
    }

    override fun onPause() {
        MicService.listener = null
        MicService.talking = false
        ticker.removeCallbacks(tick)
        super.onPause()
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<String>, results: IntArray) {
        loadDevices()
        render()
    }

    private fun granted(permission: String) =
        checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

    private fun bluetoothAllowed() =
        Build.VERSION.SDK_INT < 31 || granted(Manifest.permission.BLUETOOTH_CONNECT)

    @SuppressLint("MissingPermission")
    private fun loadDevices() {
        if (!bluetoothAllowed()) return
        val adapter = getSystemService(BluetoothManager::class.java).adapter ?: return
        devices = adapter.bondedDevices.sortedBy { it.name ?: it.address }
        val selected = devices.indexOfFirst { it.address == settings.device }.coerceAtLeast(0)
        Ui.fill(devicePicker, devices.map { it.name ?: it.address }, selected)
        devices.getOrNull(selected)?.let { settings.device = it.address }
    }

    private fun findPc() {
        status.text = "Looking for your PC…"
        thread {
            val found = Discovery.find("mic", MicService.PORT)
            runOnUiThread {
                val first = found.firstOrNull()
                if (first == null) {
                    status.text = "No PC found. Type the address shown in the PC window."
                } else {
                    address.setText(first.address)
                    status.text = "Found ${found.joinToString { "${it.name} (${it.address})" }}"
                }
            }
        }
    }

    private fun canConnect() = granted(Manifest.permission.RECORD_AUDIO) && if (settings.bluetooth) {
        bluetoothAllowed() && devices.isNotEmpty()
    } else {
        settings.host.isNotEmpty()
    }

    private fun toggleConnection() {
        val service = Intent(this, MicService::class.java)
        if (MicService.state != MicService.State.DISCONNECTED) {
            startService(service.setAction(MicService.ACTION_STOP))
        } else {
            startForegroundService(service)
        }
    }

    private fun render() {
        val idle = MicService.state == MicService.State.DISCONNECTED
        val connected = MicService.state == MicService.State.CONNECTED
        bluetoothBox.visibility = if (settings.bluetooth) View.VISIBLE else View.GONE
        networkBox.visibility = if (settings.bluetooth) View.GONE else View.VISIBLE
        connectButton.text = if (idle) "Connect" else "Disconnect"
        connectButton.isEnabled = !idle || canConnect()
        muteButton.text = if (MicService.muted) "Unmute" else "Mute"
        muteButton.visibility = if (idle) View.GONE else View.VISIBLE
        talkButton.visibility = if (connected && settings.pushToTalk) View.VISIBLE else View.GONE
        meter.visibility = if (connected) View.VISIBLE else View.GONE
        when {
            MicService.state == MicService.State.CONNECTING -> page.state("Connecting", Ui.WARN)
            !connected -> page.state("Offline", Ui.MUTED)
            MicService.muted -> page.state("Muted", Ui.BAD)
            else -> page.state("Live", Ui.GOOD)
        }
        status.text = when {
            !granted(Manifest.permission.RECORD_AUDIO) -> "Allow the microphone in the app settings."
            idle && settings.bluetooth && !bluetoothAllowed() -> "Allow Nearby devices in the app settings."
            idle && settings.bluetooth && devices.isEmpty() ->
                "No paired devices. Turn Bluetooth on and pair your PC."
            else -> MicService.message
        }
    }
}
