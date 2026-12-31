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
import android.view.View
import android.widget.ArrayAdapter
import android.widget.Button
import android.widget.LinearLayout
import android.widget.Spinner
import android.widget.TextView

class MainActivity : Activity() {
    private lateinit var devicePicker: Spinner
    private lateinit var connectButton: Button
    private lateinit var muteButton: Button
    private lateinit var status: TextView
    private var devices: List<BluetoothDevice> = emptyList()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        devicePicker = Spinner(this)
        connectButton = Button(this).apply { setOnClickListener { toggleConnection() } }
        muteButton = Button(this).apply {
            setOnClickListener {
                MicService.muted = !MicService.muted
                render()
            }
        }
        status = TextView(this).apply { textSize = 18f }
        val label = TextView(this).apply { text = "Your PC (pair it in the Bluetooth settings first)" }
        val padding = (24 * resources.displayMetrics.density).toInt()
        val content = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(padding, padding, padding, padding)
            listOf<View>(label, devicePicker, connectButton, muteButton, status).forEach { addView(it) }
        }
        // The outer view takes the system bar insets, the inner one keeps its padding.
        setContentView(LinearLayout(this).apply {
            fitsSystemWindows = true
            addView(content, LinearLayout.LayoutParams(-1, -2))
        })

        val missing = buildList {
            add(Manifest.permission.RECORD_AUDIO)
            if (Build.VERSION.SDK_INT >= 31) add(Manifest.permission.BLUETOOTH_CONNECT)
            if (Build.VERSION.SDK_INT >= 33) add(Manifest.permission.POST_NOTIFICATIONS)
        }.filter { !granted(it) }
        if (missing.isNotEmpty()) requestPermissions(missing.toTypedArray(), 0)
    }

    override fun onResume() {
        super.onResume()
        MicService.listener = ::render
        loadDevices()
        render()
    }

    override fun onPause() {
        MicService.listener = null
        super.onPause()
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<String>, results: IntArray) {
        loadDevices()
        render()
    }

    private fun granted(permission: String) =
        checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED

    private fun hasPermissions() = granted(Manifest.permission.RECORD_AUDIO) &&
        (Build.VERSION.SDK_INT < 31 || granted(Manifest.permission.BLUETOOTH_CONNECT))

    @SuppressLint("MissingPermission")
    private fun loadDevices() {
        if (!hasPermissions()) return
        val adapter = getSystemService(BluetoothManager::class.java).adapter ?: return
        val last = getPreferences(MODE_PRIVATE).getString("address", null)
        val selected = devices.getOrNull(devicePicker.selectedItemPosition)?.address ?: last
        devices = adapter.bondedDevices.sortedBy { it.name ?: it.address }
        devicePicker.adapter = ArrayAdapter(
            this, android.R.layout.simple_spinner_dropdown_item, devices.map { it.name ?: it.address },
        )
        devicePicker.setSelection(devices.indexOfFirst { it.address == selected }.coerceAtLeast(0))
    }

    private fun toggleConnection() {
        val service = Intent(this, MicService::class.java)
        if (MicService.state != MicService.State.DISCONNECTED) {
            startService(service.setAction(MicService.ACTION_STOP))
            return
        }
        val device = devices.getOrNull(devicePicker.selectedItemPosition) ?: return
        getPreferences(MODE_PRIVATE).edit().putString("address", device.address).apply()
        startForegroundService(service.putExtra(MicService.EXTRA_ADDRESS, device.address))
    }

    private fun render() {
        val idle = MicService.state == MicService.State.DISCONNECTED
        devicePicker.isEnabled = idle
        connectButton.text = if (idle) "Connect" else "Disconnect"
        connectButton.isEnabled = !idle || (hasPermissions() && devices.isNotEmpty())
        muteButton.text = if (MicService.muted) "Unmute" else "Mute"
        status.text = when {
            !hasPermissions() -> "Allow Microphone and Nearby devices in the app settings."
            idle && devices.isEmpty() -> "No paired devices. Turn Bluetooth on and pair your PC."
            MicService.muted && !idle -> "${MicService.message} (muted)"
            else -> MicService.message
        }
    }
}
