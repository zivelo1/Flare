package com.flare.mesh.ble

import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothManager
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanFilter
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.Context
import android.os.Handler
import android.os.ParcelUuid
import com.flare.mesh.util.Constants
import timber.log.Timber

/** Searches for phones that run Flare. Needs the Bluetooth permission. */
@SuppressLint("MissingPermission")
class BleScanner(context: Context, private val thread: Handler, private val found: (BluetoothDevice) -> Unit) {
    private val manager = context.getSystemService(BluetoothManager::class.java)
    private val filter = listOf(ScanFilter.Builder().setServiceUuid(ParcelUuid(Constants.SERVICE)).build())

    fun start(tier: String) {
        val mode = when (tier) {
            "high" -> ScanSettings.SCAN_MODE_LOW_LATENCY
            "balanced" -> ScanSettings.SCAN_MODE_BALANCED
            else -> ScanSettings.SCAN_MODE_LOW_POWER
        }
        stop()
        val settings = ScanSettings.Builder().setScanMode(mode).build()
        manager.adapter?.bluetoothLeScanner?.startScan(filter, settings, callback)
    }

    fun stop() {
        manager.adapter?.bluetoothLeScanner?.stopScan(callback)
    }

    private val callback = object : ScanCallback() {
        override fun onScanResult(type: Int, result: ScanResult) {
            thread.post { found(result.device) }
        }

        override fun onScanFailed(error: Int) = Timber.w("the search failed: %d", error)
    }
}
