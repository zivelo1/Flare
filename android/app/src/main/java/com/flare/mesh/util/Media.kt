package com.flare.mesh.util

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
// The safer copy of this class is one more library. Flare reads with it only
// photos that this phone has just taken, never photos from other people.
//noinspection ExifInterface
import android.media.ExifInterface
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException

object Media {
    private val JPEG_START = byteArrayOf(0xFF.toByte(), 0xD8.toByte(), 0xFF.toByte())

    /** Deletes a photo and a recording that were not sent. They are not encrypted. */
    fun deleteTemporary(context: Context) {
        File(context.cacheDir, Constants.PHOTO_FOLDER).deleteRecursively()
        File(context.cacheDir, Constants.VOICE_FILE).delete()
    }

    /**
     * Opens a photo from a message, or returns null. It comes from another
     * phone, so only the format that Flare sends is accepted.
     */
    fun open(data: ByteArray): Bitmap? {
        if (data.size < JPEG_START.size || !data.copyOf(JPEG_START.size).contentEquals(JPEG_START)) return null
        val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(data, 0, data.size, size)
        return BitmapFactory.decodeByteArray(data, 0, data.size, reduced(size))
    }

    /** Opens a photo from the camera, the right way up, or returns null. */
    fun open(file: File): Bitmap? {
        val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.path, size)
        val photo = BitmapFactory.decodeFile(file.path, reduced(size)) ?: return null
        val direction = try {
            ExifInterface(file.path).getAttributeInt(ExifInterface.TAG_ORIENTATION, 0)
        } catch (_: IOException) {
            return null
        }
        val degrees = when (direction) {
            ExifInterface.ORIENTATION_ROTATE_90 -> 90f
            ExifInterface.ORIENTATION_ROTATE_180 -> 180f
            ExifInterface.ORIENTATION_ROTATE_270 -> 270f
            else -> 0f
        }
        val turn = Matrix().apply { postRotate(degrees) }
        return Bitmap.createBitmap(photo, 0, 0, photo.width, photo.height, turn, true)
    }

    private fun reduced(size: BitmapFactory.Options) = BitmapFactory.Options().apply {
        inSampleSize = 1
        while (maxOf(size.outWidth, size.outHeight) / inSampleSize > Constants.PHOTO_OPEN_SIDE) inSampleSize *= 2
    }

    /**
     * Makes a photo small enough for the mesh, or returns null. The new JPEG
     * has none of the place and time data that cameras write into a photo.
     */
    fun compress(photo: Bitmap, limit: Int): ByteArray? {
        var side = Constants.PHOTO_MAX_SIDE
        while (side >= Constants.PHOTO_SMALLEST_SIDE) {
            val scale = minOf(1f, side.toFloat() / maxOf(photo.width, photo.height))
            val width = (photo.width * scale).toInt().coerceAtLeast(1)
            val height = (photo.height * scale).toInt().coerceAtLeast(1)
            val small = Bitmap.createScaledBitmap(photo, width, height, true)
            for (quality in Constants.PHOTO_QUALITIES) {
                val out = ByteArrayOutputStream()
                small.compress(Bitmap.CompressFormat.JPEG, quality, out)
                if (out.size() <= limit) return out.toByteArray()
            }
            side = side * 3 / 4
        }
        return null
    }
}
