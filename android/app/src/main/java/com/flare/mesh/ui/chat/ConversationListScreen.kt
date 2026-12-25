package com.flare.mesh.ui.chat

import android.text.format.DateUtils
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.GroupAdd
import androidx.compose.material.icons.rounded.PersonAdd
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.flare.mesh.R
import com.flare.mesh.ui.components.Avatar
import com.flare.mesh.ui.components.Count
import com.flare.mesh.ui.components.HorizonView
import com.flare.mesh.ui.components.Line
import com.flare.mesh.ui.components.MainButton
import com.flare.mesh.ui.components.NameLabel
import com.flare.mesh.ui.components.Page
import com.flare.mesh.ui.components.Trail
import com.flare.mesh.ui.components.card
import com.flare.mesh.ui.navigation.LocalStore
import com.flare.mesh.ui.navigation.Routes
import com.flare.mesh.ui.network.ProblemCard
import uniffi.flare_core.ChatMessage
import uniffi.flare_core.Conversation
import uniffi.flare_core.ConversationKind
import uniffi.flare_core.MessageKind
import uniffi.flare_core.broadcastConversation

@Composable
fun ConversationListScreen(go: (String) -> Unit) {
    val state = LocalStore.current.state
    val chats = state.conversations.filter { it.kind != ConversationKind.BROADCAST }
    // Always in the list, also before the first public message.
    val everybody = state.conversations.find { it.kind == ConversationKind.BROADCAST }
        ?: Conversation(broadcastConversation(), ConversationKind.BROADCAST, "", false, true, 0u, null)
    Page(stringResource(R.string.tab_chats), back = null, actions = { NewMenu(go) }) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                // One thing at a time: "no phone in range" says nothing while
                // the user must first allow or switch on something.
                val phones = state.stats.neighbours.toInt()
                if (state.problem == null || phones > 0) HorizonView(phones)
                ProblemCard()
            }
        }
        if (state.requests.isNotEmpty()) {
            card {
                val count = state.requests.size
                Line(
                    pluralStringResource(R.plurals.requests, count, count), icon = Icons.Rounded.PersonAdd,
                    color = MaterialTheme.colorScheme.primary,
                ) { go(Routes.REQUESTS) }
            }
        }
        if (chats.isEmpty()) {
            card {
                Column(Modifier.padding(16.dp), Arrangement.spacedBy(10.dp)) {
                    Text(stringResource(R.string.first_person_title), style = MaterialTheme.typography.titleMedium)
                    Text(
                        stringResource(R.string.first_person_text),
                        color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium,
                    )
                    MainButton(stringResource(R.string.add_person)) { go(Routes.ADD) }
                }
            }
        }
        card {
            ConversationRow(everybody, go)
            chats.forEach { ConversationRow(it, go) }
        }
    }
}

@Composable
private fun NewMenu(go: (String) -> Unit) {
    var open by remember { mutableStateOf(false) }
    IconButton({ go(Routes.SETTINGS) }) { Icon(Icons.Rounded.Settings, stringResource(R.string.settings)) }
    Box {
        IconButton({ open = true }) { Icon(Icons.Rounded.Add, stringResource(R.string.new_menu)) }
        DropdownMenu(open, { open = false }) {
            for ((title, icon, route) in listOf(
                Triple(R.string.add_person, Icons.Rounded.PersonAdd, Routes.ADD),
                Triple(R.string.new_group, Icons.Rounded.GroupAdd, Routes.NEW_GROUP),
            )) {
                DropdownMenuItem(
                    { Text(stringResource(title)) },
                    onClick = {
                        open = false
                        go(route)
                    },
                    leadingIcon = { Icon(icon, contentDescription = null) },
                )
            }
        }
    }
}

@Composable
private fun ConversationRow(chat: Conversation, go: (String) -> Unit) {
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    Row(
        Modifier.fillMaxWidth().clickable { go(Routes.chat(chat.id)) }.padding(horizontal = 16.dp, vertical = 12.dp),
        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
    ) {
        Avatar(chat.id, chat.title, chat.kind)
        Column(Modifier.weight(1f), Arrangement.spacedBy(3.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                NameLabel(chat.shownTitle(), chat.verified, Modifier.weight(1f), MaterialTheme.typography.titleMedium)
                chat.lastMessage?.let {
                    Text(it.shortTime(), color = quiet, style = MaterialTheme.typography.labelSmall)
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    preview(chat), Modifier.weight(1f), color = quiet, maxLines = 1,
                    overflow = TextOverflow.Ellipsis, style = MaterialTheme.typography.bodyMedium,
                )
                val status = chat.lastMessage?.status
                if (chat.unread > 0u) Count(chat.unread.toInt()) else if (status != null) Trail(status)
            }
        }
    }
}

@Composable
private fun preview(chat: Conversation): String {
    val last = chat.lastMessage ?: return stringResource(
        when {
            chat.kind == ConversationKind.BROADCAST -> R.string.public_hint
            chat.kind == ConversationKind.DIRECT && !chat.ready -> R.string.meet_once
            else -> R.string.no_messages
        },
    )
    val text = when (last.kind) {
        MessageKind.TEXT -> last.text
        MessageKind.VOICE -> stringResource(R.string.voice_message)
        MessageKind.IMAGE -> stringResource(R.string.photo)
    }
    val named = chat.kind != ConversationKind.DIRECT && !last.outgoing
    return if (named) "${isolated(last.senderName)}: ${isolated(text)}" else isolated(text)
}

/**
 * Keeps the direction of a foreign text to itself. Without this, the "?" of an
 * English message stands on the wrong side in the Hebrew app.
 */
private fun isolated(text: String) = "\u2068$text\u2069"

@Composable
fun Conversation.shownTitle(): String =
    if (kind == ConversationKind.BROADCAST) stringResource(R.string.everybody) else title

@Composable
fun ChatMessage.shortTime(): String {
    val time = sentAtMs.toLong()
    val format = if (DateUtils.isToday(time)) DateUtils.FORMAT_SHOW_TIME
    else DateUtils.FORMAT_SHOW_DATE or DateUtils.FORMAT_ABBREV_MONTH or DateUtils.FORMAT_NO_YEAR
    return DateUtils.formatDateTime(LocalContext.current, time, format)
}
