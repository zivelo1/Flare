package com.flare.mesh.data

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.SharedPreferences
import android.os.BatteryManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import com.flare.mesh.R
import com.flare.mesh.service.Mesh
import com.flare.mesh.service.Notifications
import com.flare.mesh.util.Constants
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import timber.log.Timber
import uniffi.flare_core.ChatMessage
import uniffi.flare_core.Contact
import uniffi.flare_core.Conversation
import uniffi.flare_core.FlareEvent
import uniffi.flare_core.FlareException
import uniffi.flare_core.FlareNode
import uniffi.flare_core.GroupInfo
import uniffi.flare_core.InvitePreview
import uniffi.flare_core.MeshStats
import uniffi.flare_core.Search
import uniffi.flare_core.broadcastConversation

/**
 * What the screens show. The screens call the core only through this class, on
 * one background thread at a time.
 */
class FlareStore(
    private val context: Context,
    private val node: FlareNode,
    private val settings: SharedPreferences,
) {
    data class State(
        val name: String = "",
        val conversations: List<Conversation> = emptyList(),
        val contacts: List<Contact> = emptyList(),
        val requests: List<Contact> = emptyList(),
        val groups: List<GroupInfo> = emptyList(),
        val searches: List<Search> = emptyList(),
        val stats: MeshStats = MeshStats(0u, 0u, 0uL, 0u, 0uL, false),
        /** Why this phone cannot reach others now. */
        val problem: Mesh.Problem? = null,
        /** Changes when a screen should read its messages again. */
        val revision: Int = 0,
    )

    data class OpenedInvite(val link: String, val preview: InvitePreview, val inPerson: Boolean)

    var state by mutableStateOf(State())
        private set

    /** A short text at the bottom of the screen. */
    var notice by mutableStateOf<String?>(null)

    /** An invite that waits for the user's "yes". */
    var openedInvite by mutableStateOf<OpenedInvite?>(null)

    /** The conversation that the user sees now. It gets no notification. */
    @Volatile var visibleConversation: String? = null

    val myId: String = node.myId()

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @OptIn(ExperimentalCoroutinesApi::class)
    private val core = Dispatchers.IO.limitedParallelism(1)
    private var closed = false
    private val refreshes = Channel<Unit>(Channel.CONFLATED)
    private val mesh = Mesh(context, node, changed = ::refresh, failure = ::show)

    init {
        node.setBatterySaver(settings.getBoolean(Constants.SETTING_BATTERY_SAVER, false))
        scope.launch {
            for (request in refreshes) {
                read()
                // While a photo arrives there are many requests in a second.
                delay(Constants.REFRESH_PAUSE_MS)
            }
        }
    }

    fun start() {
        mesh.start()
        refresh()
    }

    /** Stops all work and closes the database. */
    fun close() {
        mesh.stop()
        runBlocking(core) {
            closed = true
            node.close()
        }
        scope.cancel()
    }

    fun permissionChanged() {
        mesh.permissionChanged()
        refresh()
    }

    // ── Reading ─────────────────────────────────────────────────────

    fun refresh() {
        refreshes.trySend(Unit)
    }

    private suspend fun read() {
        val battery = context.getSystemService(BatteryManager::class.java)
            .getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY)
        val (new, events) = call {
            if (battery in 0..100) it.setBattery(battery.toUByte())
            val events = it.takeEvents()
            State(
                it.myName(), it.conversations(), it.contacts(), it.contactRequests(), it.groups(),
                it.searches(), it.stats(), Mesh.problem(context), state.revision,
            ) to events
        } ?: return
        val old = state
        val same = new.conversations.map(::mark) == old.conversations.map(::mark)
        state = when {
            events.isNotEmpty() -> new.copy(revision = old.revision + 1)
            // Equal states do not draw the screen again.
            same -> new.copy(conversations = old.conversations)
            else -> new.copy(revision = old.revision + 1)
        }
        events.forEach(::handle)
    }

    /** What a list row shows. A message itself is never equal to a copy: it holds an array. */
    private fun mark(chat: Conversation) =
        chat.copy(lastMessage = null) to chat.lastMessage?.let { Triple(it.id, it.status, it.senderName) }

    private fun handle(event: FlareEvent) {
        when (event) {
            is FlareEvent.MessageReceived -> {
                // Anybody can write to everybody. That must not ring all day.
                val quiet = event.conversationId == broadcastConversation()
                if (!quiet && event.conversationId != visibleConversation) Notifications.message(context)
            }
            is FlareEvent.ContactRequest -> Notifications.request(context)
            is FlareEvent.SearchMatched -> {
                val name = state.contacts.find { it.id == event.contactId }?.name.orEmpty()
                notice = text(R.string.search_found, name)
            }
            is FlareEvent.SearchEnded -> notice = text(R.string.search_ended)
            // The phone that shows its code sees nothing else when the other one scans it.
            is FlareEvent.ContactReady -> state.contacts.find { it.id == event.contactId }?.let {
                notice = text(R.string.ready_now, it.name)
            }
            is FlareEvent.StatusChanged, is FlareEvent.GroupChanged -> Unit
        }
    }

    /** Without the bytes of photos and voice messages. See [media]. */
    suspend fun messages(conversation: String): List<ChatMessage>? = call { it.messages(conversation) }

    /** The bytes of one photo or voice message. */
    suspend fun media(message: String): ByteArray? = call { it.message(message) }?.data

    // ── Doing ───────────────────────────────────────────────────────

    /** Runs calls to the core. An error is shown to the user, and gives null. */
    suspend fun <T : Any> call(work: (FlareNode) -> T): T? = withContext(core) {
        if (closed) return@withContext null
        try {
            work(node)
        } catch (e: FlareException) {
            show(e)
            null
        }
    }

    /**
     * Like [call], for something that changes data. It goes on when the user
     * leaves the screen. [done] runs on the main thread if it worked.
     */
    fun <T : Any> act(work: (FlareNode) -> T, failed: () -> Unit = {}, done: (T) -> Unit = {}) {
        scope.launch {
            val result = call(work)
            mesh.pump()
            refresh()
            withContext(Dispatchers.Main) { if (result != null) done(result) else failed() }
        }
    }

    /** Starts another app. Some phones have none that fits. */
    fun openOther(work: () -> Unit) = try {
        work()
    } catch (e: ActivityNotFoundException) {
        Timber.w(e)
        notice = text(R.string.no_app)
    }

    /** The language of the app can be another one than that of the phone. */
    private fun text(id: Int, vararg values: Any) =
        ContextCompat.getContextForLanguage(context).getString(id, *values)

    /** Reads an invite and asks the user. Nothing is added before the "yes". */
    fun openInvite(link: String, inPerson: Boolean) {
        scope.launch {
            call { it.previewInvite(link.trim()) }?.let { openedInvite = OpenedInvite(link.trim(), it, inPerson) }
        }
    }

    private fun show(error: FlareException) {
        Timber.w(error)
        notice = text(
            when (error) {
                is FlareException.Storage, is FlareException.DatabaseLocked -> R.string.error_storage
                is FlareException.InvalidData -> R.string.error_invite
                is FlareException.Crypto -> R.string.error_other
                is FlareException.Rejected -> when (error.message) {
                    "this is your own invite" -> R.string.error_own_invite
                    "the two phone numbers are the same" -> R.string.error_same_numbers
                    "the phone number is too short" -> R.string.error_short_number
                    "too many searches are running" -> R.string.error_many_searches
                    "the group is too large" -> R.string.error_large_group
                    "the message is too long" -> R.string.error_long_message
                    // The screens do not offer the other ones.
                    else -> R.string.error_other
                }
            },
        )
    }
}
