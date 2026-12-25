package com.flare.mesh.ui.chat

import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Campaign
import androidx.compose.material.icons.rounded.Groups
import androidx.compose.material.icons.rounded.Key
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Shield
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState
import com.flare.mesh.R
import com.flare.mesh.ui.components.Avatar
import com.flare.mesh.ui.components.BackButton
import com.flare.mesh.ui.components.NameLabel
import com.flare.mesh.ui.components.Trail
import com.flare.mesh.ui.components.title
import com.flare.mesh.ui.navigation.LocalModel
import com.flare.mesh.ui.navigation.LocalStore
import com.flare.mesh.ui.navigation.Routes
import com.flare.mesh.ui.theme.Dusk
import com.flare.mesh.util.Constants
import com.flare.mesh.util.Media
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.flare_core.ChatMessage
import uniffi.flare_core.ConversationKind
import uniffi.flare_core.MessageKind
import uniffi.flare_core.MessageStatus
import uniffi.flare_core.broadcastConversation

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChatScreen(id: String, go: (String) -> Unit, back: () -> Unit) {
    val model = LocalModel.current
    val store = LocalStore.current
    val state = store.state
    val chat = state.conversations.find { it.id == id }
    val kind = if (id == broadcastConversation()) ConversationKind.BROADCAST else chat?.kind ?: ConversationKind.DIRECT
    // The page of a deleted chat closes. Until then it must not promise anything.
    val isDeleted = kind != ConversationKind.BROADCAST && chat == null
    val canWrite = !isDeleted && (kind != ConversationKind.GROUP || chat?.ready == true)
    var messages by remember { mutableStateOf(emptyList<ChatMessage>()) }
    var draft by rememberSaveable { mutableStateOf("") }

    // Read means: the user can see it now.
    val resumed = LocalLifecycleOwner.current.lifecycle.currentStateAsState().value == Lifecycle.State.RESUMED
    val visible = resumed && !model.locked
    DisposableEffect(visible) {
        if (visible) store.visibleConversation = id
        onDispose { if (store.visibleConversation == id) store.visibleConversation = null }
    }
    LaunchedEffect(state.revision, visible) {
        messages = store.messages(id) ?: return@LaunchedEffect
        if (visible && messages.any { !it.outgoing && !it.isRead }) {
            val tell = model.settings.getBoolean(Constants.SETTING_READ_RECEIPTS, false)
            store.act({ it.markRead(id, tell) })
        }
    }

    // The list grows from the bottom, so the newest message is number 0.
    val list = rememberLazyListState()
    val newest = messages.lastOrNull()
    LaunchedEffect(newest?.id) { if (newest != null) list.animateScrollToItem(0) }

    val page = MaterialTheme.colorScheme.background
    Scaffold(
        Modifier.imePadding(),
        containerColor = page,
        topBar = {
            TopAppBar(
                title = {
                    val open = when (kind) {
                        ConversationKind.DIRECT -> Routes.person(id)
                        ConversationKind.GROUP -> Routes.group(id)
                        ConversationKind.BROADCAST -> null
                    }
                    Row(
                        if (open != null) Modifier.clickable { go(open) } else Modifier,
                        Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
                    ) {
                        Avatar(id, chat?.title.orEmpty(), kind, 36.dp)
                        val everybody = if (isDeleted) "" else stringResource(R.string.everybody)
                        NameLabel(chat?.shownTitle() ?: everybody, chat?.verified == true)
                    }
                },
                navigationIcon = { BackButton(back) },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = page, scrolledContainerColor = page),
            )
        },
        bottomBar = {
            if (canWrite) {
                MessageBar(
                    draft, { draft = it }, allowsMedia = kind != ConversationKind.BROADCAST,
                    sendText = {
                        val text = draft
                        draft = ""
                        // Give the text back if it could not be stored.
                        store.act({ it.sendText(id, text) }, failed = { draft = text })
                    },
                    sendMedia = { type, data -> store.act({ it.sendMedia(id, type, data) }) },
                )
            }
        },
    ) { inside ->
        LazyColumn(
            Modifier.fillMaxSize().padding(inside), list, PaddingValues(12.dp, 8.dp), reverseLayout = true,
            verticalArrangement = Arrangement.spacedBy(8.dp, Alignment.Top),
        ) {
            val explained = messages.lastOrNull { it.outgoing }?.id
            items(messages.asReversed(), key = { it.id }) {
                MessageBubble(it, showSender = kind != ConversationKind.DIRECT, explain = it.id == explained)
            }
            item {
                when {
                    isDeleted -> Unit
                    kind == ConversationKind.BROADCAST ->
                        Banner(Icons.Rounded.Campaign, R.string.banner_public, MaterialTheme.colorScheme.error)
                    !canWrite -> Banner(Icons.Rounded.Groups, R.string.banner_left)
                    kind == ConversationKind.DIRECT && chat?.ready == false ->
                        Banner(Icons.Rounded.Key, R.string.banner_keys)
                    kind == ConversationKind.DIRECT && chat?.verified == false ->
                        Banner(Icons.Rounded.Shield, R.string.banner_compare) { go(Routes.person(id)) }
                    messages.isEmpty() -> Banner(Icons.Rounded.Lock, R.string.banner_private)
                }
            }
        }
    }
}

@Composable
private fun Banner(
    icon: ImageVector, text: Int, color: Color = MaterialTheme.colorScheme.onSurfaceVariant, onClick: (() -> Unit)? = null,
) {
    Surface(
        Modifier.fillMaxWidth(), MaterialTheme.shapes.medium, MaterialTheme.colorScheme.surface, contentColor = color,
    ) {
        Row(
            (if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier).padding(12.dp),
            Arrangement.spacedBy(10.dp),
        ) {
            Icon(icon, contentDescription = null)
            Text(stringResource(text), style = MaterialTheme.typography.bodySmall)
        }
    }
}

/** [explain]: show the status in words too. */
@Composable
private fun MessageBubble(message: ChatMessage, showSender: Boolean, explain: Boolean) {
    val mine = message.outgoing
    val quiet = MaterialTheme.colorScheme.onSurfaceVariant
    Column(
        Modifier.fillMaxWidth().padding(start = if (mine) 48.dp else 0.dp, end = if (mine) 0.dp else 48.dp),
        Arrangement.spacedBy(3.dp), if (mine) Alignment.End else Alignment.Start,
    ) {
        if (showSender && !mine) {
            Text(
                message.senderName, Modifier.padding(start = 6.dp), color = MaterialTheme.colorScheme.primary,
                style = MaterialTheme.typography.labelMedium,
            )
        }
        Surface(
            shape = RoundedCornerShape(18.dp),
            color = if (mine) Dusk else MaterialTheme.colorScheme.surface,
            contentColor = if (mine) Color.White else MaterialTheme.colorScheme.onSurface,
        ) {
            when (message.kind) {
                MessageKind.TEXT -> SelectionContainer {
                    Text(
                        message.text, Modifier.padding(horizontal = 14.dp, vertical = 9.dp),
                        // A message may have another direction than the app, for example Hebrew.
                        style = LocalTextStyle.current.copy(textDirection = TextDirection.Content),
                    )
                }
                MessageKind.VOICE -> VoiceView(message.id)
                MessageKind.IMAGE -> PhotoView(message.id)
            }
        }
        Row(
            Modifier.padding(horizontal = 6.dp), Arrangement.spacedBy(5.dp), Alignment.CenterVertically,
        ) {
            Text(message.shortTime(), color = quiet, style = MaterialTheme.typography.labelSmall)
            message.status?.let {
                Trail(it)
                if (explain || it == MessageStatus.FAILED) {
                    Text(stringResource(it.title), color = quiet, style = MaterialTheme.typography.labelSmall)
                }
            }
        }
    }
}

@Composable
private fun PhotoView(message: String) {
    val store = LocalStore.current
    var photo by remember { mutableStateOf<ImageBitmap?>(null) }
    var opened by remember { mutableStateOf(false) }
    LaunchedEffect(message) {
        val data = store.media(message)
        photo = withContext(Dispatchers.Default) { data?.let(Media::open)?.asImageBitmap() }
        opened = true
    }
    val shown = photo
    when {
        shown != null ->
            Image(shown, stringResource(R.string.photo), Modifier.sizeIn(maxWidth = 260.dp, maxHeight = 320.dp))
        opened -> Text(stringResource(R.string.photo_damaged), Modifier.padding(12.dp))
        else -> Box(Modifier.size(260.dp, 195.dp))
    }
}
