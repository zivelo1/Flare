package com.flare.mesh.ble

import android.annotation.SuppressLint
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothProfile
import android.bluetooth.BluetoothStatusCodes
import android.content.Context
import android.os.Build
import android.os.Handler
import android.os.SystemClock
import com.flare.mesh.util.Constants
import timber.log.Timber

/**
 * Connections that this phone opens. Used only on the radio thread, and only
 * while the app has the Bluetooth permission.
 */
@SuppressLint("MissingPermission")
class GattClient(
    private val context: Context,
    private val thread: Handler,
    private val listener: RadioListener,
) {
    private class Neighbour {
        lateinit var gatt: BluetoothGatt
        var write: BluetoothGattCharacteristic? = null
        var subscribing = false
        var room = Constants.SMALLEST_MTU - Constants.MTU_OVERHEAD
        var busy = false
        var open = false

        /** Counts the questions to the other phone, and the answers. */
        var step = 0
    }

    /** In the order in which this phone found them. */
    private val neighbours = linkedMapOf<String, Neighbour>()

    /** Addresses that this phone does not call, and until when. */
    private val ignored = mutableMapOf<String, Long>()

    private fun link(address: String) = "out-$address"

    fun connect(device: BluetoothDevice) {
        val now = SystemClock.elapsedRealtime()
        ignored.values.removeAll { it < now }
        if (device.address in neighbours || device.address in ignored) return
        if (neighbours.size >= Constants.MAX_OUTGOING_CONNECTIONS) return
        // One call at a time. If an app makes two calls together, Android often
        // loses the answer to one of them. The search finds the other phone again.
        if (neighbours.values.any { !it.open }) return
        val neighbour = Neighbour()
        neighbours[device.address] = neighbour
        expectAnswer(device.address, neighbour, Constants.CALL_TIMEOUT_MS)
        val gatt = device.connectGatt(
            context, false, callback, BluetoothDevice.TRANSPORT_LE, BluetoothDevice.PHY_LE_1M_MASK, thread,
        )
        if (gatt == null) neighbours.remove(device.address) else neighbour.gatt = gatt
    }

    /**
     * Closes the link if nothing happens in time. Android itself waits 30
     * seconds, for example after the other phone stopped Flare, and it lets new
     * links wait too.
     */
    private fun expectAnswer(address: String, neighbour: Neighbour, timeoutMs: Long = Constants.ANSWER_TIMEOUT_MS) {
        val step = ++neighbour.step
        thread.postDelayed({
            if (neighbours[address] !== neighbour || neighbour.step != step) return@postDelayed
            Timber.w("a phone does not answer")
            drop(address)
            // Android keeps the radio link for one more second. A new call in
            // that time gets the same broken link again.
            ignored[address] = SystemClock.elapsedRealtime() + Constants.CALL_AGAIN_MS
        }, timeoutMs)
    }

    /** The links that this phone opened, the oldest first. */
    val openedLinks: List<String> get() = neighbours.filterValues { it.open }.keys.map(::link)

    /** Closes second links to the same phone. They would take the place of others. */
    fun closeExtra(links: List<String>) {
        val extra = neighbours.keys.filter { link(it) in links }
        extra.forEach(::drop)
        extra.forEach { ignored[it] = SystemClock.elapsedRealtime() + Constants.ADDRESS_LIFETIME_MS }
    }

    /**
     * Forgets the closed second links. Call it when any link ends: it may have
     * been the first link to the same phone.
     */
    fun callAgain() = ignored.clear()

    fun stop() = neighbours.keys.toList().forEach(::drop)

    private fun drop(address: String) {
        val neighbour = neighbours.remove(address) ?: return
        neighbour.gatt.disconnect()
        neighbour.gatt.close()
        if (neighbour.open) listener.closed(link(address))
    }

    /** The largest piece this link takes now, or null while it is busy. */
    fun room(link: String): Int? =
        neighbours.entries.find { link(it.key) == link }?.value?.takeIf { it.open && !it.busy }?.room

    /** Sends one piece. A link that cannot take it is broken, so it is closed. */
    fun send(piece: ByteArray, link: String) {
        val (address, neighbour) = neighbours.entries.find { link(it.key) == link } ?: return
        val write = neighbour.write ?: return
        val started = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            neighbour.gatt.writeCharacteristic(
                write, piece, BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT,
            ) == BluetoothStatusCodes.SUCCESS
        } else {
            @Suppress("DEPRECATION")
            write.run {
                value = piece
                writeType = BluetoothGattCharacteristic.WRITE_TYPE_DEFAULT
                neighbour.gatt.writeCharacteristic(this)
            }
        }
        if (!started) return drop(address)
        neighbour.busy = true
        expectAnswer(address, neighbour)
    }

    // Android calls these on the radio thread, because connectGatt got it.
    //
    // The order is: services, packet size, subscribe. Android can handle only
    // one question at a time, so each step waits for the answer before it.
    private val callback = object : BluetoothGattCallback() {
        override fun onConnectionStateChange(gatt: BluetoothGatt, status: Int, state: Int) {
            val address = gatt.device.address
            val connected = state == BluetoothProfile.STATE_CONNECTED && status == BluetoothGatt.GATT_SUCCESS
            if (!connected || !gatt.discoverServices()) return drop(address)
            neighbours[address]?.let { expectAnswer(address, it) }
        }

        override fun onServicesDiscovered(gatt: BluetoothGatt, status: Int) {
            val neighbour = neighbours[gatt.device.address] ?: return
            if (neighbour.write != null) return
            neighbour.write = gatt.getService(Constants.SERVICE)?.getCharacteristic(Constants.WRITE)
            if (neighbour.write == null) return drop(gatt.device.address)
            expectAnswer(gatt.device.address, neighbour)
            if (!gatt.requestMtu(Constants.REQUESTED_MTU)) subscribe(gatt, neighbour)
        }

        /** The other phone started Flare again. It does not know this link any more. */
        override fun onServiceChanged(gatt: BluetoothGatt) = drop(gatt.device.address)

        override fun onMtuChanged(gatt: BluetoothGatt, mtu: Int, status: Int) {
            val neighbour = neighbours[gatt.device.address] ?: return
            if (status == BluetoothGatt.GATT_SUCCESS) {
                neighbour.room = (mtu - Constants.MTU_OVERHEAD).coerceAtMost(Constants.LARGEST_VALUE)
            }
            // The other phone can change the size too, at any time.
            if (neighbour.write != null && !neighbour.subscribing) subscribe(gatt, neighbour)
        }

        private fun subscribe(gatt: BluetoothGatt, neighbour: Neighbour) {
            neighbour.subscribing = true
            val address = gatt.device.address
            val notify = gatt.getService(Constants.SERVICE)?.getCharacteristic(Constants.NOTIFY)
            val switch = notify?.getDescriptor(Constants.NOTIFY_SWITCH) ?: return drop(address)
            gatt.setCharacteristicNotification(notify, true)
            val started = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                gatt.writeDescriptor(switch, BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE) ==
                    BluetoothStatusCodes.SUCCESS
            } else {
                @Suppress("DEPRECATION")
                switch.run {
                    value = BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
                    gatt.writeDescriptor(this)
                }
            }
            if (started) expectAnswer(address, neighbour) else drop(address)
        }

        override fun onDescriptorWrite(gatt: BluetoothGatt, descriptor: BluetoothGattDescriptor, status: Int) {
            val address = gatt.device.address
            val neighbour = neighbours[address] ?: return
            if (status != BluetoothGatt.GATT_SUCCESS || !listener.opened(link(address))) return drop(address)
            neighbour.open = true
            neighbour.step++
            listener.ready()
        }

        override fun onCharacteristicWrite(gatt: BluetoothGatt, written: BluetoothGattCharacteristic, status: Int) {
            val address = gatt.device.address
            if (status != BluetoothGatt.GATT_SUCCESS) {
                Timber.w("a Bluetooth write failed: %d", status)
                return drop(address)
            }
            neighbours[address]?.run {
                busy = false
                step++
            }
            listener.ready()
        }

        override fun onCharacteristicChanged(
            gatt: BluetoothGatt, changed: BluetoothGattCharacteristic, value: ByteArray,
        ) = take(gatt, value)

        @Deprecated("Android 12 and older call this one")
        override fun onCharacteristicChanged(gatt: BluetoothGatt, changed: BluetoothGattCharacteristic) {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
                @Suppress("DEPRECATION")
                changed.value?.let { take(gatt, it.copyOf()) }
            }
        }

        private fun take(gatt: BluetoothGatt, value: ByteArray) {
            val address = gatt.device.address
            if (neighbours[address]?.open == true) listener.received(value, link(address))
        }
    }
}
