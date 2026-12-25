package com.flare.mesh.ble

import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothGattServer
import android.bluetooth.BluetoothGattServerCallback
import android.bluetooth.BluetoothGattService
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.BluetoothStatusCodes
import android.bluetooth.le.AdvertiseCallback
import android.bluetooth.le.AdvertiseData
import android.bluetooth.le.AdvertiseSettings
import android.content.Context
import android.os.Build
import android.os.Handler
import android.os.ParcelUuid
import com.flare.mesh.util.Constants
import timber.log.Timber

/**
 * Connections that other phones open to this one. Used only on the radio
 * thread, and only while the app has the Bluetooth permission.
 *
 * The phone announces only that it runs Flare: no name, no ID and no version.
 */
@SuppressLint("MissingPermission")
class GattServer(
    private val context: Context,
    private val thread: Handler,
    private val listener: RadioListener,
) {
    private class Visitor(val device: BluetoothDevice) {
        var room = Constants.SMALLEST_MTU - Constants.MTU_OVERHEAD
        var busy = false
        var open = false
    }

    private val manager = context.getSystemService(BluetoothManager::class.java)
    private var server: BluetoothGattServer? = null
    private var notify: BluetoothGattCharacteristic? = null
    private val visitors = mutableMapOf<String, Visitor>()

    private fun link(address: String) = "in-$address"

    fun start() {
        if (server != null) return
        val notify = BluetoothGattCharacteristic(
            Constants.NOTIFY, BluetoothGattCharacteristic.PROPERTY_NOTIFY, BluetoothGattCharacteristic.PERMISSION_READ,
        )
        notify.addDescriptor(
            BluetoothGattDescriptor(
                Constants.NOTIFY_SWITCH,
                BluetoothGattDescriptor.PERMISSION_READ or BluetoothGattDescriptor.PERMISSION_WRITE,
            ),
        )
        val service = BluetoothGattService(Constants.SERVICE, BluetoothGattService.SERVICE_TYPE_PRIMARY)
        service.addCharacteristic(notify)
        service.addCharacteristic(
            BluetoothGattCharacteristic(
                Constants.WRITE, BluetoothGattCharacteristic.PROPERTY_WRITE, BluetoothGattCharacteristic.PERMISSION_WRITE,
            ),
        )
        server = manager.openGattServer(context, callback)?.also { it.addService(service) }
        this.notify = notify
        advertise()
    }

    private fun advertise() {
        val settings = AdvertiseSettings.Builder()
            .setAdvertiseMode(AdvertiseSettings.ADVERTISE_MODE_BALANCED)
            .setTxPowerLevel(AdvertiseSettings.ADVERTISE_TX_POWER_HIGH)
            .setConnectable(true)
            .build()
        val data = AdvertiseData.Builder()
            .setIncludeDeviceName(false)
            .addServiceUuid(ParcelUuid(Constants.SERVICE))
            .build()
        // Null: this phone cannot advertise. It can still connect to others.
        manager.adapter.bluetoothLeAdvertiser?.startAdvertising(settings, data, advertising)
            ?: Timber.w("this phone cannot advertise")
    }

    fun stop() {
        manager.adapter?.bluetoothLeAdvertiser?.stopAdvertising(advertising)
        server?.close()
        server = null
        visitors.keys.toList().forEach(::forget)
    }

    private fun forget(address: String) {
        if (visitors.remove(address)?.open == true) listener.closed(link(address))
    }

    /** The largest piece this link takes now, or null while it is busy. */
    fun room(link: String): Int? =
        visitors.entries.find { link(it.key) == link }?.value?.takeIf { it.open && !it.busy }?.room

    fun send(piece: ByteArray, link: String) {
        val (address, visitor) = visitors.entries.find { link(it.key) == link } ?: return
        val (server, notify) = (server ?: return) to (notify ?: return)
        val started = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            server.notifyCharacteristicChanged(visitor.device, notify, false, piece) == BluetoothStatusCodes.SUCCESS
        } else {
            @Suppress("DEPRECATION")
            notify.run {
                value = piece
                server.notifyCharacteristicChanged(visitor.device, this, false)
            }
        }
        if (started) visitor.busy = true else disconnect(address)
    }

    private fun disconnect(address: String) {
        visitors[address]?.let { server?.cancelConnection(it.device) }
        forget(address)
    }

    private val advertising = object : AdvertiseCallback() {
        override fun onStartFailure(error: Int) = Timber.w("cannot advertise: %d", error)
    }

    // Android calls these on its own threads, so each one moves to ours.
    private val callback = object : BluetoothGattServerCallback() {
        override fun onConnectionStateChange(device: BluetoothDevice, status: Int, state: Int) {
            thread.post {
                if (state == BluetoothProfile.STATE_CONNECTED) {
                    visitors.getOrPut(device.address) { Visitor(device) }
                } else {
                    forget(device.address)
                }
            }
        }

        override fun onMtuChanged(device: BluetoothDevice, mtu: Int) {
            thread.post {
                visitors.getOrPut(device.address) { Visitor(device) }.room =
                    (mtu - Constants.MTU_OVERHEAD).coerceAtMost(Constants.LARGEST_VALUE)
            }
        }

        override fun onDescriptorWriteRequest(
            device: BluetoothDevice, request: Int, descriptor: BluetoothGattDescriptor,
            prepared: Boolean, answer: Boolean, offset: Int, value: ByteArray?,
        ) {
            val on = BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE.contentEquals(value)
            thread.post {
                if (answer) server?.sendResponse(device, request, BluetoothGatt.GATT_SUCCESS, 0, null)
                val visitor = visitors.getOrPut(device.address) { Visitor(device) }
                if (on) {
                    // A link that is open can begin again: the other phone
                    // started Flare anew, and the radio link stayed.
                    if (!listener.opened(link(device.address))) return@post disconnect(device.address)
                    visitor.open = true
                    listener.ready()
                } else {
                    forget(device.address)
                }
            }
        }

        override fun onCharacteristicWriteRequest(
            device: BluetoothDevice, request: Int, characteristic: BluetoothGattCharacteristic,
            prepared: Boolean, answer: Boolean, offset: Int, value: ByteArray?,
        ) {
            val piece = value?.copyOf()
            thread.post {
                // Flare never splits a value, so a prepared write is not ours.
                val good = !prepared && offset == 0 && piece != null && visitors[device.address]?.open == true
                if (answer) {
                    val status = if (good) BluetoothGatt.GATT_SUCCESS else BluetoothGatt.GATT_REQUEST_NOT_SUPPORTED
                    server?.sendResponse(device, request, status, 0, null)
                }
                if (good) listener.received(piece, link(device.address))
            }
        }

        override fun onNotificationSent(device: BluetoothDevice, status: Int) {
            thread.post {
                if (status != BluetoothGatt.GATT_SUCCESS) return@post disconnect(device.address)
                visitors[device.address]?.busy = false
                listener.ready()
            }
        }
    }
}
