package com.flare.mesh.util

import android.content.Context
import android.media.MediaDataSource
import android.media.MediaPlayer
import android.media.MediaRecorder
import android.os.Build
import android.os.SystemClock
import java.io.File
import java.io.IOException

/** Records one voice message. Needs the microphone permission. */
class VoiceRecorder(private val context: Context) {
    private val file = File(context.cacheDir, Constants.VOICE_FILE)
    private var recorder: MediaRecorder? = null
    private var started = 0L

    val elapsedMs: Long get() = SystemClock.elapsedRealtime() - started

    /** From 0 (silence) to 1 (loud), since the last call. */
    val level: Float get() = ((recorder?.maxAmplitude ?: 0) / LOUDEST).coerceIn(0f, 1f)

    fun start() {
        @Suppress("DEPRECATION")
        val new = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) MediaRecorder(context) else MediaRecorder()
        recorder = new
        new.setAudioSource(MediaRecorder.AudioSource.MIC)
        new.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
        new.setAudioEncoder(MediaRecorder.AudioEncoder.AAC)
        new.setAudioSamplingRate(Constants.VOICE_SAMPLE_RATE)
        new.setAudioEncodingBitRate(Constants.VOICE_BIT_RATE)
        new.setAudioChannels(1)
        new.setMaxDuration(Constants.VOICE_MAX_MS)
        new.setOutputFile(file)
        new.prepare()
        new.start()
        started = SystemClock.elapsedRealtime()
    }

    /** The recording, or null if it is too short. */
    fun finish(): ByteArray? {
        val long = elapsedMs >= Constants.VOICE_MIN_MS
        val good = try {
            recorder?.stop()
            true
        } catch (_: IllegalStateException) {
            // Android has already stopped it, at the time limit.
            true
        } catch (_: RuntimeException) {
            // Android reports in this way that there is no sound in the file.
            false
        }
        val data = if (long && good) file.readBytes() else null
        cancel()
        return data
    }

    /** Stops, and deletes the file: it is not encrypted. */
    fun cancel() {
        recorder?.release()
        recorder = null
        file.delete()
    }

    private companion object {
        const val LOUDEST = 20_000f
    }
}

/** Plays a voice message from memory. It never writes it to a file. */
class VoicePlayer {
    private var player: MediaPlayer? = null

    /** From 0 to 1. */
    val progress: Float
        get() = player?.let { if (it.duration > 0) it.currentPosition / it.duration.toFloat() else 0f } ?: 0f

    /** False if the recording is damaged. */
    fun play(data: ByteArray, ended: () -> Unit): Boolean {
        stop()
        val new = MediaPlayer()
        player = new
        return try {
            new.setDataSource(Source(data))
            new.setOnCompletionListener {
                stop()
                ended()
            }
            new.prepare()
            new.start()
            true
        } catch (_: IOException) {
            stop()
            false
        }
    }

    fun stop() {
        player?.release()
        player = null
    }

    private class Source(private val data: ByteArray) : MediaDataSource() {
        override fun getSize() = data.size.toLong()
        override fun close() = Unit
        override fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int): Int {
            if (position >= data.size) return -1
            val count = minOf(size, data.size - position.toInt())
            data.copyInto(buffer, offset, position.toInt(), position.toInt() + count)
            return count
        }
    }
}
