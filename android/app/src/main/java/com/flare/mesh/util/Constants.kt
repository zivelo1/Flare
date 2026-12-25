package com.flare.mesh.util

import java.util.UUID

/**
 * Every tunable value of the Android app. Limits for messages, groups and
 * searches come from the core.
 */
object Constants {
    // Bluetooth names. The iOS app uses the same ones.
    val SERVICE: UUID = UUID.fromString("7A8B0011-F5A0-4D6B-8C3E-1B2A3C4D5E6F")
    val WRITE: UUID = UUID.fromString("7A8B0012-F5A0-4D6B-8C3E-1B2A3C4D5E6F")
    val NOTIFY: UUID = UUID.fromString("7A8B0013-F5A0-4D6B-8C3E-1B2A3C4D5E6F")

    /** The standard Bluetooth descriptor that switches notifications on. */
    val NOTIFY_SWITCH: UUID = UUID.fromString("00002902-0000-1000-8000-00805F9B34FB")

    /** The largest size that Android allows. */
    const val REQUESTED_MTU = 517

    /** Bluetooth puts three bytes of its own into each write. */
    const val MTU_OVERHEAD = 3

    /** The size before two phones agree on a larger one. */
    const val SMALLEST_MTU = 23

    /** Android cuts longer values without an error. */
    const val LARGEST_VALUE = 512

    /** Many phones allow about seven links. Leave room for phones that connect to us. */
    const val MAX_OUTGOING_CONNECTIONS = 4

    /** A phone that does not answer in this time is gone, or stopped Flare. */
    const val ANSWER_TIMEOUT_MS = 10_000L

    /** A new call gets less time, because the next one waits for it. */
    const val CALL_TIMEOUT_MS = 5_000L

    /** After such a silence, call the phone again after this time. */
    const val CALL_AGAIN_MS = 3_000L

    /** Phones use a new Bluetooth address after about this time. */
    const val ADDRESS_LIFETIME_MS = 900_000L

    /**
     * Without power saving, the search restarts this often. Android stops an
     * app that starts more than five searches in 30 seconds.
     */
    const val SCAN_RESTART_MS = 30_000L
    const val TICK_MS = 60_000L

    /** Shortest time between two updates of the screens. */
    const val REFRESH_PAUSE_MS = 200L

    /** How long a short message stays on the screen. */
    const val NOTICE_MS = 4_000L

    // Files and settings
    const val DATABASE_FILE = "messages.db"

    /** The database of versions before 2.0. It cannot be used any more. */
    const val OLD_DATABASE_FILE = "flare.db"
    const val OLD_SETTINGS = "flare_prefs"
    const val SETTINGS = "settings"
    const val DATABASE_KEY = "database-key"
    const val DATABASE_KEY_BYTES = 32
    const val LOCK = "app-lock"
    const val KEYSTORE_ALIAS = "flare-storage"
    const val SETTING_WELCOME_DONE = "welcome_done"
    const val SETTING_READ_RECEIPTS = "read_receipts"
    const val SETTING_BATTERY_SAVER = "battery_saver"
    const val SETTING_THEME = "theme"

    // App lock
    const val MIN_CODE_LENGTH = 6
    const val FREE_ATTEMPTS = 5
    const val FIRST_WAIT_MS = 30_000L
    const val LONGEST_WAIT_MS = 3_600_000L

    // Notifications
    const val CHANNEL_SERVICE = "mesh"
    const val CHANNEL_MESSAGES = "messages"
    const val NOTIFICATION_SERVICE = 1
    const val NOTIFICATION_MESSAGE = 2
    const val NOTIFICATION_REQUEST = 3

    // Media
    const val PHOTO_MAX_SIDE = 1024
    const val PHOTO_SMALLEST_SIDE = 256

    /** A received photo may claim a giant size. It is opened at most this large. */
    const val PHOTO_OPEN_SIDE = 2048
    val PHOTO_QUALITIES = listOf(70, 50, 35, 20)
    const val VOICE_BIT_RATE = 16_000
    const val VOICE_SAMPLE_RATE = 16_000

    /** 60 KB at 16 kbit/s is 30 seconds. This leaves room for the file header. */
    const val VOICE_MAX_MS = 25_000
    const val VOICE_MIN_MS = 700L
    const val WAVEFORM_BARS = 24
    const val METER_MS = 80L

    /** Parts of the cache folder that other apps may read, one file at a time. */
    const val PHOTO_FOLDER = "photo"
    const val SHARE_FOLDER = "share"

    /** The recording that runs now, in the cache folder. No other app may read it. */
    const val VOICE_FILE = "voice.m4a"

    const val SOURCE_URL = "https://github.com/zivelo1/Flare"

    /** Languages with a translation. An empty code follows the phone. */
    val LANGUAGES = listOf(
        "" to "", "en" to "English", "he" to "עברית", "ar" to "العربية", "fa" to "فارسی", "es" to "Español",
        "ru" to "Русский", "zh-CN" to "中文", "ko" to "한국어",
    )
}
