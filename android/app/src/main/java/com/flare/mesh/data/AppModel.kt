package com.flare.mesh.data

import android.content.Context
import android.content.SharedPreferences
import android.database.sqlite.SQLiteDatabase
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit
import com.flare.mesh.service.MeshService
import com.flare.mesh.service.Notifications
import com.flare.mesh.util.Constants
import java.io.File
import java.io.IOException
import java.security.GeneralSecurityException
import java.security.SecureRandom
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONException
import timber.log.Timber
import uniffi.flare_core.FlareException
import uniffi.flare_core.FlareNode

/** Opens the data, and decides which part of the app is on the screen. */
class AppModel(private val context: Context) {
    sealed interface Phase {
        data object Opening : Phase

        /** Data of a version before 2.0 exists. It cannot be read any more. */
        data object OldData : Phase

        /** The data cannot be opened. Nothing is deleted without the user. */
        data class Broken(val problem: String) : Phase
        data object Welcome : Phase
        data object Ready : Phase
    }

    val settings: SharedPreferences = context.getSharedPreferences(Constants.SETTINGS, Context.MODE_PRIVATE)
    private val vault = Vault(context)
    private val background = CoroutineScope(Dispatchers.IO)

    var phase by mutableStateOf<Phase>(Phase.Opening)
        private set
    var lock by mutableStateOf<AppLock?>(null)
        private set
    var locked by mutableStateOf(false)
        private set

    /** True while the user can see the app. */
    @Volatile private var visible = false

    /** Counts how often the app was locked. */
    private val timesLocked = AtomicInteger()

    /** An invite link that Android gave to the app before it was open. */
    private var waitingLink: String? = null

    var store by mutableStateOf<FlareStore?>(null)
        private set

    private val database get() = File(context.noBackupFilesDir, Constants.DATABASE_FILE)
    private val oldDatabase get() = File(context.filesDir, Constants.OLD_DATABASE_FILE)

    /** Opens the data once. Later calls do nothing. */
    fun open() {
        background.launch { openNow() }
    }

    @Synchronized
    private fun openNow() {
        if (store != null) return
        phase = Phase.Opening
        var next: Phase = Phase.OldData
        val problem = attempt {
            if (!database.exists()) {
                if (oldDatabase.exists()) return@attempt
                val key = ByteArray(Constants.DATABASE_KEY_BYTES).also(SecureRandom()::nextBytes)
                vault.write(Constants.DATABASE_KEY, key)
            }
            val key = checkNotNull(vault.read(Constants.DATABASE_KEY)) { "the key for the data is missing" }
            lock = AppLock.load(vault)
            locked = lock != null
            val new = FlareStore(context, FlareNode.open(database.path, key), settings)
            store = new
            next = if (settings.getBoolean(Constants.SETTING_WELCOME_DONE, false)) {
                new.start()
                useWaitingLink(new)
                Phase.Ready
            } else {
                Phase.Welcome
            }
        }
        phase = problem ?: next
    }

    /** Runs work on the stored data. A failure becomes a screen, not a crash. */
    private inline fun attempt(work: () -> Unit): Phase.Broken? = try {
        work()
        null
    } catch (e: FlareException) {
        broken(e)
    } catch (e: GeneralSecurityException) {
        broken(e)
    } catch (e: IllegalStateException) {
        broken(e)
    } catch (e: IllegalArgumentException) {
        broken(e)
    } catch (e: IOException) {
        broken(e)
    } catch (e: JSONException) {
        broken(e)
    }

    private fun broken(e: Exception): Phase.Broken {
        Timber.e(e, "cannot open the data")
        return Phase.Broken(e.message ?: e.javaClass.simpleName)
    }

    suspend fun finishWelcome(name: String) {
        val store = store ?: return
        store.call { it.setMyName(name.trim()) } ?: return
        settings.edit { putBoolean(Constants.SETTING_WELCOME_DONE, true) }
        store.start()
        useWaitingLink(store)
        phase = Phase.Ready
    }

    /** A link that the user opened in another app. */
    fun openLink(link: String) {
        background.launch { keepLink(link) }
    }

    @Synchronized
    private fun keepLink(link: String) {
        waitingLink = link
        store?.let { if (phase == Phase.Ready) useWaitingLink(it) }
    }

    @Synchronized
    private fun useWaitingLink(store: FlareStore) {
        waitingLink?.let { store.openInvite(it, inPerson = false) }
        waitingLink = null
    }

    // ── Lock ────────────────────────────────────────────────────────

    /** Makes the two codes, or removes the lock. The hashes need some time. */
    suspend fun setLock(unlock: String, erase: String?, biometrics: Boolean) = withContext(Dispatchers.Default) {
        val new = AppLock.create(unlock, erase, biometrics)
        new.save(vault)
        lock = new
        // The user may have left in the meantime.
        if (!visible) lockNow()
    }

    fun removeLock() {
        vault.delete(Constants.LOCK)
        lock = null
    }

    /** The user sees the app again, or does not see it any more. */
    fun visibilityChanged(visible: Boolean) {
        this.visible = visible
        if (!visible) lockNow()
    }

    fun lockNow() {
        timesLocked.incrementAndGet()
        if (lock != null) locked = true
    }

    fun unlock() {
        locked = false
    }

    suspend fun enter(code: String): AppLock.Answer = withContext(Dispatchers.Default) {
        val current = lock ?: return@withContext AppLock.Answer.UNLOCK
        val before = timesLocked.get()
        val (updated, answer) = current.check(code, vault)
        lock = updated
        when (answer) {
            // The check needs some time. If the user left during it, the app
            // stays locked.
            AppLock.Answer.UNLOCK -> withContext(Dispatchers.Main) { if (timesLocked.get() == before) unlock() }
            AppLock.Answer.ERASE -> eraseNow()
            AppLock.Answer.WRONG -> Unit
        }
        answer
    }

    // ── Erase ───────────────────────────────────────────────────────

    /**
     * Deletes the identity, the messages and all settings, then starts new.
     * The key goes first: without it, the file is unreadable at once. Every
     * step runs, also if one before it failed.
     */
    fun eraseEverything() {
        background.launch { eraseNow() }
    }

    @Synchronized
    private fun eraseNow() {
        phase = Phase.Opening
        val open = store
        store = null
        val steps = listOf<() -> Unit>(
            { vault.destroyKey() },
            { open?.close() },
            { vault.delete(Constants.DATABASE_KEY) },
            { vault.delete(Constants.LOCK) },
            { deleteData(database) },
            { deleteData(oldDatabase) },
            { settings.edit(commit = true) { clear() } },
            { context.deleteSharedPreferences(Constants.OLD_SETTINGS) },
            { context.cacheDir.listFiles()?.forEach { it.deleteRecursively() } },
            { Notifications.clear(context) },
            { MeshService.stop(context) },
        )
        val problem = steps.mapNotNull { attempt(it) }.firstOrNull()
        lock = null
        locked = false
        if (problem == null) openNow() else phase = problem
    }

    private fun deleteData(file: File) {
        if (file.exists()) check(SQLiteDatabase.deleteDatabase(file)) { "cannot delete the old data" }
    }
}
