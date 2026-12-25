package com.flare.mesh.service

import android.Manifest
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.location.LocationManager
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import androidx.core.content.ContextCompat
import androidx.core.location.LocationManagerCompat
import com.flare.mesh.ble.BleScanner
import com.flare.mesh.ble.GattClient
import com.flare.mesh.ble.GattServer
import com.flare.mesh.ble.RadioListener
import com.flare.mesh.util.Constants
import java.util.concurrent.CountDownLatch
import timber.log.Timber
import uniffi.flare_core.FlareException
import uniffi.flare_core.FlareNode
import uniffi.flare_core.LinkType

/**
 * Connects Bluetooth to the core: pieces in, pieces out, and a regular tick.
 * All of it runs on one thread, so nothing here needs a lock.
 */
class Mesh(
    private val context: Context,
    private val node: FlareNode,
    /** Called on the radio thread when something may have changed. */
    private val changed: () -> Unit,
    /** Called on the radio thread if the phone itself has a problem. */
    private val failure: (FlareException) -> Unit,
) : RadioListener {
    private val worker = HandlerThread("mesh").apply { start() }
    private val thread = Handler(worker.looper)
    private val client = GattClient(context, thread, this)
    private val server = GattServer(context, thread, this)
    private val scanner = BleScanner(context, thread) {
        node.peerDiscovered()
        client.connect(it)
    }
    private var running = false
    private var radioOn = false

    fun start() = thread.post {
        if (running) return@post
        running = true
        val switches = IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED)
        switches.addAction(LocationManager.MODE_CHANGED_ACTION)
        context.registerReceiver(radioSwitch, switches, null, thread)
        everyMinute()
        switchRadio()
    }

    /** Closes all links. Returns when nothing uses the core any more. */
    fun stop() {
        val done = CountDownLatch(1)
        thread.post {
            if (running) context.unregisterReceiver(radioSwitch)
            running = false
            switchRadio()
            thread.removeCallbacksAndMessages(null)
            done.countDown()
        }
        done.await()
        worker.quitSafely()
    }

    /** Sends what the core has ready. Call it after every user action. */
    fun pump() = thread.post(::send)

    /** Call it when the user gives the Bluetooth permission. */
    fun permissionChanged() = thread.post(::switchRadio)

    private val radioSwitch = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = switchRadio()
    }

    /** Starts or stops the radio, so that it fits Bluetooth, permission and `running`. */
    private fun switchRadio() {
        val wanted = running && problem(context) == null
        if (wanted == radioOn) return
        radioOn = wanted
        try {
            if (wanted) {
                server.start()
                thread.post(scanTurn)
            } else {
                thread.removeCallbacks(scanTurn)
                scanner.stop()
                client.stop()
                server.stop()
            }
        } catch (e: SecurityException) {
            // The user took the permission away at this moment.
            Timber.w(e, "no Bluetooth permission")
        }
        changed()
    }

    /** Searches for phones, then rests if the battery needs it. */
    private val scanTurn = object : Runnable {
        private var searching = false

        override fun run() {
            if (!radioOn) return
            attempt {
                val plan = node.powerPlan()
                client.closeExtra(node.extraLinks(client.openedLinks))
                // The plan with short rests is made for the screen of an iPhone.
                // Android's own low-power search rests by itself, and finds
                // more. Only an almost empty battery needs both.
                val rests = plan.useBurstMode && plan.tier != "low_power"
                val rest = searching && rests
                if (rest) scanner.stop() else scanner.start(plan.tier)
                searching = !rest
                val next = when {
                    !rests -> Constants.SCAN_RESTART_MS
                    rest -> plan.burstSleepMs.toLong()
                    else -> plan.burstScanMs.toLong()
                }
                thread.postDelayed(this, next)
            }
        }
    }

    private fun everyMinute() {
        if (!running) return
        attempt { node.tick() }
        send()
        changed()
        thread.postDelayed(::everyMinute, Constants.TICK_MS)
    }

    private fun send() = attempt {
        for (link in node.linksWaiting()) {
            while (true) {
                val room = client.room(link) ?: server.room(link) ?: break
                val piece = node.nextPiece(link, room.toUInt())
                if (piece == null) {
                    // The last piece has left. A message can be on its way now.
                    changed()
                    break
                }
                client.send(piece, link)
                server.send(piece, link)
            }
        }
    }

    private fun attempt(work: () -> Unit) {
        try {
            work()
        } catch (e: FlareException) {
            Timber.e(e, "the core reports a problem")
            failure(e)
        } catch (e: SecurityException) {
            Timber.w(e, "no Bluetooth permission")
        }
    }

    // ── RadioListener ───────────────────────────────────────────────

    override fun opened(link: String): Boolean =
        node.linkConnected(link, LinkType.BLUETOOTH).also { changed() }

    override fun closed(link: String) {
        node.linkDisconnected(link)
        client.callAgain()
        changed()
    }

    override fun received(piece: ByteArray, link: String) {
        attempt { node.receive(link, piece) }
        node.dataMoved()
        send()
        changed()
    }

    override fun ready() = send()

    enum class Problem { NO_BLUETOOTH, NO_PERMISSION, BLUETOOTH_OFF, LOCATION_OFF }

    companion object {
        /** Android 11 and older count a Bluetooth search as a location. */
        val PERMISSIONS: List<String> =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                listOf(
                    Manifest.permission.BLUETOOTH_SCAN, Manifest.permission.BLUETOOTH_ADVERTISE,
                    Manifest.permission.BLUETOOTH_CONNECT,
                )
            } else {
                listOf(Manifest.permission.ACCESS_FINE_LOCATION)
            }

        private fun locationOn(context: Context) =
            LocationManagerCompat.isLocationEnabled(context.getSystemService(LocationManager::class.java))

        fun allowed(context: Context) = PERMISSIONS.all {
            ContextCompat.checkSelfPermission(context, it) == PackageManager.PERMISSION_GRANTED
        }

        /** Why this phone cannot reach others, or null if it can. */
        fun problem(context: Context): Problem? {
            val adapter = context.getSystemService(BluetoothManager::class.java)?.adapter
            return when {
                adapter == null -> Problem.NO_BLUETOOTH
                !allowed(context) -> Problem.NO_PERMISSION
                !adapter.isEnabled -> Problem.BLUETOOTH_OFF
                Build.VERSION.SDK_INT < Build.VERSION_CODES.S && !locationOn(context) -> Problem.LOCATION_OFF
                else -> null
            }
        }
    }
}
