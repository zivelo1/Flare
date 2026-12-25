package com.flare.mesh.ui.navigation

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.Chat
import androidx.compose.material.icons.rounded.CellTower
import androidx.compose.material.icons.rounded.People
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.flare.mesh.R
import com.flare.mesh.service.Mesh
import com.flare.mesh.service.MeshService
import com.flare.mesh.ui.chat.ChatScreen
import com.flare.mesh.ui.chat.ConversationListScreen
import com.flare.mesh.ui.contacts.AddInviteScreen
import com.flare.mesh.ui.contacts.ContactDetailScreen
import com.flare.mesh.ui.contacts.ContactsScreen
import com.flare.mesh.ui.contacts.FindContactScreen
import com.flare.mesh.ui.contacts.PhoneSearchScreen
import com.flare.mesh.ui.contacts.QrScannerScreen
import com.flare.mesh.ui.contacts.RequestsScreen
import com.flare.mesh.ui.contacts.SharedPhraseScreen
import com.flare.mesh.ui.groups.CreateGroupScreen
import com.flare.mesh.ui.groups.GroupScreen
import com.flare.mesh.ui.network.NetworkScreen
import com.flare.mesh.ui.settings.LicencesScreen
import com.flare.mesh.ui.settings.LockSetupScreen
import com.flare.mesh.ui.settings.SettingsScreen
import com.flare.mesh.ui.settings.ShareAppScreen
import com.flare.mesh.ui.theme.Dusk
import com.flare.mesh.ui.theme.Glow
import com.flare.mesh.ui.theme.Night
import com.flare.mesh.util.Constants
import kotlinx.coroutines.delay

/** Every screen, and what is needed to open it. */
object Routes {
    const val CHATS = "chats"
    const val PEOPLE = "people"
    const val NEARBY = "nearby"
    const val REQUESTS = "requests"
    const val ADD = "add"
    const val SCAN = "scan"
    const val PHRASE = "phrase"
    const val PHONE = "phone"
    const val NEW_GROUP = "new-group"
    const val SETTINGS = "settings"
    const val LOCK = "lock"
    const val SHARE_APP = "share-app"
    const val LICENCES = "licences"
    const val ID = "id"
    const val CHAT = "chat/{$ID}"
    const val PERSON = "person/{$ID}"
    const val GROUP = "group/{$ID}"

    fun chat(id: String) = "chat/$id"
    fun person(id: String) = "person/$id"
    fun group(id: String) = "group/$id"
}

private data class Tab(val route: String, val title: Int, val icon: ImageVector)

private val Tabs = listOf(
    Tab(Routes.CHATS, R.string.tab_chats, Icons.AutoMirrored.Rounded.Chat),
    Tab(Routes.PEOPLE, R.string.tab_people, Icons.Rounded.People),
    Tab(Routes.NEARBY, R.string.tab_nearby, Icons.Rounded.CellTower),
)

@Composable
fun FlareNavHost() {
    val store = LocalStore.current
    val nav = rememberNavController()
    val route = nav.currentBackStackEntryAsState().value?.destination?.route
    val go: (String) -> Unit = { nav.navigate(it) { launchSingleTop = true } }
    // A second fast tap must not remove the last screen too.
    val back: () -> Unit = { if (nav.previousBackStackEntry != null) nav.popBackStack() }
    // After the user added a person or made a group, the next thing is to write.
    val write: (String) -> Unit = { nav.navigate(Routes.chat(it)) { popUpTo(Routes.CHATS) } }

    // Also after a visit to the settings of the phone, where the user may have
    // changed a permission.
    val context = LocalContext.current
    LifecycleResumeEffect(store) {
        store.permissionChanged()
        if (Mesh.allowed(context)) MeshService.start(context)
        onPauseOrDispose {}
    }

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        bottomBar = { if (Tabs.any { it.route == route }) TabBar(nav, route) },
    ) { inside ->
        // Only the bar at the bottom takes space. The screens do the rest.
        val bottom = PaddingValues(bottom = if (Tabs.any { it.route == route }) inside.calculateBottomPadding() else 0.dp)
        NavHost(nav, Routes.CHATS, Modifier.padding(bottom).consumeWindowInsets(bottom)) {
            composable(Routes.CHATS) { ConversationListScreen(go) }
            composable(Routes.PEOPLE) { ContactsScreen(go) }
            composable(Routes.NEARBY) { NetworkScreen() }
            composable(Routes.CHAT) { ChatScreen(it.shownId, go, back) }
            // Back to the list: the chat behind these screens may not exist any more.
            composable(Routes.PERSON) { ContactDetailScreen(it.shownId, go, back) { nav.popBackStack(Routes.CHATS, false) } }
            composable(Routes.GROUP) { GroupScreen(it.shownId, back) { nav.popBackStack(Routes.CHATS, false) } }
            composable(Routes.REQUESTS) { RequestsScreen(back) }
            composable(Routes.ADD) { FindContactScreen(go, back) }
            composable(Routes.SCAN) { QrScannerScreen(back) }
            composable(Routes.PHRASE) { SharedPhraseScreen(back) }
            composable(Routes.PHONE) { PhoneSearchScreen(back) }
            composable(Routes.NEW_GROUP) { CreateGroupScreen(back, write) }
            composable(Routes.SETTINGS) { SettingsScreen(go, back) }
            composable(Routes.LOCK) { LockSetupScreen(back) }
            composable(Routes.SHARE_APP) { ShareAppScreen(back) }
            composable(Routes.LICENCES) { LicencesScreen(back) }
        }
    }
    // A new window would open above the lock.
    if (!LocalModel.current.locked) store.openedInvite?.let { AddInviteScreen(it, write) { store.openedInvite = null } }
    Notice()
}

/** The ID in the route. The entry has an "id" of its own, which means something else. */
private val NavBackStackEntry.shownId: String get() = requireNotNull(arguments?.getString(Routes.ID))

@Composable
private fun TabBar(nav: NavHostController, current: String?) {
    val state = LocalStore.current.state
    NavigationBar(containerColor = MaterialTheme.colorScheme.surface) {
        for (tab in Tabs) {
            val count = when (tab.route) {
                Routes.CHATS -> state.conversations.sumOf { it.unread.toInt() }
                Routes.PEOPLE -> state.requests.size
                else -> 0
            }
            NavigationBarItem(
                selected = tab.route == current,
                onClick = {
                    nav.navigate(tab.route) {
                        popUpTo(Routes.CHATS) { saveState = true }
                        launchSingleTop = true
                        restoreState = true
                    }
                },
                icon = {
                    BadgedBox({ if (count > 0) Badge { Text("$count") } }) { Icon(tab.icon, contentDescription = null) }
                },
                label = { Text(stringResource(tab.title)) },
                colors = NavigationBarItemDefaults.colors(selectedIconColor = Color.White, indicatorColor = Dusk),
            )
        }
    }
}

/** A short message at the bottom. It goes away alone. */
@Composable
private fun Notice() {
    val store = LocalStore.current
    val notice = store.notice
    // Keeps the text while the box moves away.
    var last by remember { mutableStateOf("") }
    LaunchedEffect(notice) {
        if (notice == null) return@LaunchedEffect
        last = notice
        delay(Constants.NOTICE_MS)
        store.notice = null
    }
    Box(Modifier.fillMaxSize(), Alignment.BottomCenter) {
        AnimatedVisibility(
            notice != null, enter = slideInVertically { it } + fadeIn(), exit = slideOutVertically { it } + fadeOut(),
        ) {
            Text(
                notice ?: last,
                Modifier.navigationBarsPadding().padding(start = 20.dp, end = 20.dp, bottom = 96.dp)
                    .background(Glow, MaterialTheme.shapes.medium)
                    .clickable { store.notice = null }
                    .padding(horizontal = 18.dp, vertical = 12.dp)
                    .semantics { liveRegion = LiveRegionMode.Polite },
                color = Night, style = MaterialTheme.typography.titleSmall,
            )
        }
    }
}
