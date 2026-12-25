package com.flare.mesh.ui.groups

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.PersonAdd
import androidx.compose.material.icons.rounded.RadioButtonUnchecked
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.flare.mesh.R
import com.flare.mesh.ui.components.Avatar
import com.flare.mesh.ui.components.Confirm
import com.flare.mesh.ui.components.Field
import com.flare.mesh.ui.components.Line
import com.flare.mesh.ui.components.MainButton
import com.flare.mesh.ui.components.NameLabel
import com.flare.mesh.ui.components.Page
import com.flare.mesh.ui.components.card
import com.flare.mesh.ui.navigation.LocalStore
import uniffi.flare_core.Contact
import uniffi.flare_core.ConversationKind
import uniffi.flare_core.GroupInfo
import uniffi.flare_core.maxGroupMembers

@Composable
fun CreateGroupScreen(back: () -> Unit, write: (String) -> Unit) {
    val store = LocalStore.current
    val people = store.state.contacts
    var name by remember { mutableStateOf("") }
    var chosen by remember { mutableStateOf(emptySet<String>()) }
    var busy by remember { mutableStateOf(false) }
    val note = stringResource(R.string.group_note, maxGroupMembers().toInt())
    Page(stringResource(R.string.new_group), back) {
        item { Field(name, stringResource(R.string.group_name)) { name = it } }
        card(R.string.tab_people, note) {
            if (people.isEmpty()) Line(stringResource(R.string.add_people_first))
            for (person in people) {
                PickRow(person, person.id in chosen) { on -> chosen = if (on) chosen + person.id else chosen - person.id }
            }
        }
        item {
            MainButton(stringResource(R.string.create), enabled = name.isNotBlank() && chosen.isNotEmpty() && !busy) {
                busy = true
                store.act({ it.createGroup(name.trim(), chosen.toList()) }, failed = { busy = false }) { write(it.id) }
            }
        }
    }
}

@Composable
private fun PickRow(person: Contact, on: Boolean, change: (Boolean) -> Unit) = Row(
    Modifier.fillMaxWidth().toggleable(on, role = Role.Checkbox, onValueChange = change)
        .padding(horizontal = 16.dp, vertical = 10.dp),
    Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
) {
    Avatar(person.id, person.name, size = 36.dp)
    NameLabel(person.name, person.verified, Modifier.weight(1f))
    val colors = MaterialTheme.colorScheme
    Icon(
        if (on) Icons.Rounded.CheckCircle else Icons.Rounded.RadioButtonUnchecked, contentDescription = null,
        tint = if (on) colors.tertiary else colors.onSurfaceVariant,
    )
}

@Composable
fun GroupScreen(id: String, back: () -> Unit, close: () -> Unit) {
    val store = LocalStore.current
    val group = store.state.groups.find { it.id == id }
    var leaves by remember { mutableStateOf(false) }
    Page("", back) {
        if (group == null) {
            card { Line(stringResource(R.string.group_deleted)) }
            return@Page
        }
        item {
            Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp), Alignment.CenterHorizontally) {
                Avatar(group.id, group.name, ConversationKind.GROUP, 84.dp)
                Text(group.name, style = MaterialTheme.typography.headlineMedium)
            }
        }
        val canChange = group.iAmAdmin && group.active
        card(R.string.tab_people) {
            for (member in group.members) {
                Row(
                    Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
                    Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
                ) {
                    Avatar(member.id, member.name, size = 36.dp)
                    Text(member.name, Modifier.weight(1f))
                    if (canChange && member.id != store.myId) {
                        TextButton({ store.act({ it.removeGroupMember(id, member.id) }) }) {
                            Text(stringResource(R.string.remove), color = MaterialTheme.colorScheme.error)
                        }
                    }
                }
            }
            if (canChange) AddMember(group)
        }
        card {
            val red = MaterialTheme.colorScheme.error
            if (group.active) {
                Line(stringResource(if (group.iAmAdmin) R.string.end_group else R.string.leave_group), color = red) {
                    leaves = true
                }
            } else {
                Line(stringResource(R.string.delete_chat), color = red) {
                    close()
                    store.act({ it.deleteGroup(id) })
                }
            }
        }
    }
    if (leaves && group != null) {
        val (title, action) = if (group.iAmAdmin) R.string.end_group_title to R.string.end_group
        else R.string.leave_group_title to R.string.leave_group
        Confirm(stringResource(title), null, stringResource(action), { leaves = false }) {
            store.act({ it.leaveGroup(id) })
        }
    }
}

@Composable
private fun AddMember(group: GroupInfo) {
    val store = LocalStore.current
    val others = store.state.contacts.filter { person -> group.members.none { it.id == person.id } }
    if (others.isEmpty()) return
    var open by remember { mutableStateOf(false) }
    Box {
        Line(stringResource(R.string.add_person), icon = Icons.Rounded.PersonAdd) { open = true }
        DropdownMenu(open, { open = false }) {
            for (person in others) {
                DropdownMenuItem({ Text(person.name) }, {
                    open = false
                    store.act({ it.addGroupMember(group.id, person.id) })
                })
            }
        }
    }
}
