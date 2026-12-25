package com.flare.mesh.ui.contacts

import android.text.format.DateUtils
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Inbox
import androidx.compose.material.icons.rounded.PersonAdd
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import com.flare.mesh.R
import com.flare.mesh.ui.components.Avatar
import com.flare.mesh.ui.components.Confirm
import com.flare.mesh.ui.components.Field
import com.flare.mesh.ui.components.Line
import com.flare.mesh.ui.components.MainButton
import com.flare.mesh.ui.components.NameLabel
import com.flare.mesh.ui.components.Note
import com.flare.mesh.ui.components.Page
import com.flare.mesh.ui.components.QuietButton
import com.flare.mesh.ui.components.SwitchLine
import com.flare.mesh.ui.components.card
import com.flare.mesh.ui.navigation.LocalStore
import com.flare.mesh.ui.navigation.Routes
import uniffi.flare_core.Contact

@Composable
fun ContactsScreen(go: (String) -> Unit) {
    val store = LocalStore.current
    val state = store.state
    Page(stringResource(R.string.tab_people), back = null) {
        card {
            Line(stringResource(R.string.add_person), icon = Icons.Rounded.PersonAdd) { go(Routes.ADD) }
            if (state.requests.isNotEmpty()) {
                Line(stringResource(R.string.requests_line), icon = Icons.Rounded.Inbox, value = "${state.requests.size}") {
                    go(Routes.REQUESTS)
                }
            }
        }
        if (state.searches.isNotEmpty()) {
            card(R.string.searching) {
                for (search in state.searches) {
                    Row(Modifier.padding(end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        val end = DateUtils.getRelativeTimeSpanString(search.expiresAtMs.toLong()).toString()
                        Line(search.label, Modifier.weight(1f), note = stringResource(R.string.search_end, end))
                        TextButton({ store.act({ it.cancelSearch(search.id) }) }) { Text(stringResource(R.string.stop)) }
                    }
                }
            }
        }
        card {
            for (person in state.contacts) PersonRow(person) { go(Routes.person(person.id)) }
            if (state.contacts.isEmpty()) Line(stringResource(R.string.nobody))
        }
    }
}

@Composable
private fun PersonRow(person: Contact, onClick: () -> Unit) = Row(
    Modifier.fillMaxWidth().clickable(onClick = onClick).padding(horizontal = 16.dp, vertical = 10.dp),
    Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
) {
    Avatar(person.id, person.name, size = 40.dp)
    Column {
        NameLabel(person.name, person.verified, style = MaterialTheme.typography.titleMedium)
        if (!person.ready) {
            Text(
                stringResource(R.string.no_keys), color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.bodySmall,
            )
        }
    }
}

@Composable
fun RequestsScreen(back: () -> Unit) {
    val store = LocalStore.current
    val requests = store.state.requests
    Page(stringResource(R.string.requests_title), back) {
        for (person in requests) {
            card {
                Column(Modifier.padding(16.dp), Arrangement.spacedBy(12.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                        Avatar(person.id, person.name)
                        NameLabel(person.name, verified = false, style = MaterialTheme.typography.titleMedium)
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        QuietButton(stringResource(R.string.decline), Modifier.weight(1f)) {
                            store.act({ it.declineRequest(person.id) })
                        }
                        MainButton(stringResource(R.string.accept), Modifier.weight(1f)) {
                            store.act({ it.acceptRequest(person.id) })
                        }
                    }
                }
            }
        }
        if (requests.isEmpty()) card { Line(stringResource(R.string.no_requests)) }
        item { Note(stringResource(R.string.requests_note)) }
    }
}

@Composable
fun ContactDetailScreen(id: String, go: (String) -> Unit, back: () -> Unit, close: () -> Unit) {
    val store = LocalStore.current
    val person = store.state.contacts.find { it.id == id }
    var digits by remember { mutableStateOf("") }
    var renames by remember { mutableStateOf(false) }
    var deletes by remember { mutableStateOf(false) }
    LaunchedEffect(id) { digits = store.call { it.safetyNumber(id) }.orEmpty() }
    val safetyNote = stringResource(R.string.safety_note)
    Page("", back) {
        if (person == null) return@Page
        item {
            Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp), Alignment.CenterHorizontally) {
                Avatar(person.id, person.name, size = 84.dp)
                NameLabel(person.name, person.verified, style = MaterialTheme.typography.headlineMedium)
                if (person.name != person.profileName) Note(stringResource(R.string.calls_themself, person.profileName))
            }
        }
        card {
            Line(stringResource(R.string.write_message)) { go(Routes.chat(id)) }
            Line(stringResource(R.string.change_name)) { renames = true }
        }
        card(R.string.safety_title, safetyNote) {
            SafetyNumber(digits)
            SwitchLine(stringResource(R.string.safety_same), person.verified) { on ->
                store.act({ it.setVerified(id, on) })
            }
        }
        card {
            Line(stringResource(R.string.delete_person), color = MaterialTheme.colorScheme.error) { deletes = true }
        }
    }
    if (renames && person != null) {
        Rename(person.name, { renames = false }) { name -> store.act({ it.renameContact(id, name) }) }
    }
    if (deletes) {
        Confirm(
            stringResource(R.string.delete_person_title), stringResource(R.string.cannot_undo),
            stringResource(R.string.delete), { deletes = false },
        ) {
            close()
            store.act({ it.deleteContact(id) })
        }
    }
}

@Composable
private fun Rename(current: String, close: () -> Unit, save: (String) -> Unit) {
    var name by remember { mutableStateOf(current) }
    AlertDialog(
        onDismissRequest = close,
        title = { Text(stringResource(R.string.change_name)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(stringResource(R.string.rename_note))
                Field(name, stringResource(R.string.name)) { name = it }
            }
        },
        confirmButton = {
            TextButton({
                close()
                save(name.trim())
            }) { Text(stringResource(R.string.save)) }
        },
        dismissButton = { TextButton(close) { Text(stringResource(R.string.cancel)) } },
    )
}

/** 60 digits in 12 groups, easy to read aloud. */
@Composable
private fun SafetyNumber(digits: String) = SelectionContainer {
    Column(Modifier.fillMaxWidth().padding(vertical = 14.dp), Arrangement.spacedBy(8.dp)) {
        for (line in digits.chunked(5).chunked(4)) {
            Text(
                line.joinToString("  "), Modifier.fillMaxWidth(), fontFamily = FontFamily.Monospace,
                textAlign = TextAlign.Center,
                // In every language in the same order, or two people cannot compare it.
                style = MaterialTheme.typography.titleMedium.copy(textDirection = TextDirection.Ltr),
            )
        }
    }
}
