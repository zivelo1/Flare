package com.flare.mesh.ble

/** What the Bluetooth classes report. All calls come on the radio thread. */
interface RadioListener {
    /** False if the connection should be closed again. */
    fun opened(link: String): Boolean
    fun closed(link: String)
    fun received(piece: ByteArray, link: String)

    /** A link can take the next piece. */
    fun ready()
}
