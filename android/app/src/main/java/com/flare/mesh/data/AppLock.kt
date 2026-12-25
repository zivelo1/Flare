package com.flare.mesh.data

import android.os.SystemClock
import com.flare.mesh.util.Constants
import java.io.IOException
import java.security.GeneralSecurityException
import java.util.UUID
import org.json.JSONObject
import timber.log.Timber
import uniffi.flare_core.hashLockCode
import uniffi.flare_core.verifyLockCode

/**
 * The lock screen codes. Only slow, salted hashes are stored.
 *
 * The lock protects the screen, not the file: the database has its own key.
 */
data class AppLock(
    private val unlockHash: String,
    private val eraseHash: String,
    val biometrics: Boolean,
    private val failures: Int = 0,
    private val lastFailure: Long = 0,
) {
    enum class Answer { UNLOCK, ERASE, WRONG }

    /**
     * The unlock code is not accepted before this time. The wait doubles with
     * each wrong code, so nobody can try all codes. The time is the one since
     * the phone started: nobody can change it in the settings.
     */
    val blockedUntil: Long
        get() {
            val extra = failures - Constants.FREE_ATTEMPTS
            if (extra < 0) return 0
            val wait = Constants.FIRST_WAIT_MS shl extra.coerceAtMost(MOST_DOUBLINGS)
            return lastFailure + wait.coerceAtMost(Constants.LONGEST_WAIT_MS)
        }

    fun save(vault: Vault) {
        val json = JSONObject()
            .put("unlock", unlockHash).put("erase", eraseHash).put("biometrics", biometrics)
            .put("failures", failures).put("lastFailure", lastFailure)
        vault.write(Constants.LOCK, json.toString().toByteArray())
    }

    /** Checks a code. Slow on purpose: do not call it on the main thread. */
    fun check(code: String, vault: Vault): Pair<AppLock, Answer> {
        val now = SystemClock.elapsedRealtime()
        val waits = now < blockedUntil
        // Count first. Closing the app during the check must not give a free try.
        val counted = if (waits) this else copy(failures = failures + 1, lastFailure = now).also { it.trySave(vault) }
        // Always check both, so that the time does not show which code exists.
        val unlocks = verifyLockCode(code, unlockHash)
        val erases = verifyLockCode(code, eraseHash)
        // The erase code works during the wait too: its user is in danger.
        if (erases) return counted to Answer.ERASE
        if (waits || !unlocks) return counted to Answer.WRONG
        return copy(failures = 0).also { it.trySave(vault) } to Answer.UNLOCK
    }

    /** A phone without free space must still open, and must still erase. */
    private fun trySave(vault: Vault) {
        try {
            save(vault)
        } catch (e: IOException) {
            Timber.e(e, "cannot store the number of wrong codes")
        } catch (e: IllegalStateException) {
            Timber.e(e, "cannot store the number of wrong codes")
        } catch (e: GeneralSecurityException) {
            Timber.e(e, "cannot store the number of wrong codes")
        }
    }

    companion object {
        /** Enough to pass the longest wait, and too few to overflow. */
        private const val MOST_DOUBLINGS = 20

        /**
         * Without an erase code, the hash of a random code that nobody knows
         * takes its place. So nothing shows if there is an erase code or not.
         */
        fun create(unlockCode: String, eraseCode: String?, biometrics: Boolean) =
            AppLock(hashLockCode(unlockCode), hashLockCode(eraseCode ?: UUID.randomUUID().toString()), biometrics)

        fun load(vault: Vault): AppLock? {
            val json = JSONObject(String(vault.read(Constants.LOCK) ?: return null))
            return AppLock(
                json.getString("unlock"), json.getString("erase"), json.getBoolean("biometrics"),
                json.getInt("failures"),
                // After a restart of the phone its clock begins at 0 again, so
                // the wait begins again too.
                json.getLong("lastFailure").coerceAtMost(SystemClock.elapsedRealtime()),
            )
        }
    }
}
