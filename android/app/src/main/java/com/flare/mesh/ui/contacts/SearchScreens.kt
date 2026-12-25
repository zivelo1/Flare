package com.flare.mesh.ui.contacts

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.ContactsContract.CommonDataKinds.Phone
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Contacts
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.flare.mesh.R
import com.flare.mesh.ui.components.Field
import com.flare.mesh.ui.components.MainButton
import com.flare.mesh.ui.components.Note
import com.flare.mesh.ui.components.Page
import com.flare.mesh.ui.navigation.LocalStore
import uniffi.flare_core.minPhraseChars

@Composable
fun SharedPhraseScreen(back: () -> Unit) {
    val store = LocalStore.current
    val searching = stringResource(R.string.searching)
    val least = minPhraseChars().toInt()
    var phrase by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    Page(stringResource(R.string.phrase_title), back) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                // The keyboard must not learn or suggest the phrase.
                val keyboard = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Password)
                Field(phrase, stringResource(R.string.phrase_title), keyboard = keyboard) { phrase = it }
                Note(stringResource(R.string.phrase_note, least))
            }
        }
        item {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val long = phrase.trim().let { it.codePointCount(0, it.length) } >= least
                MainButton(stringResource(R.string.search_button), enabled = long && !busy) {
                    busy = true
                    store.act({ it.searchPhrase(phrase) }, failed = { busy = false }) {
                        store.notice = searching
                        back()
                    }
                }
                Note(stringResource(R.string.phrase_warning))
            }
        }
    }
}

@Composable
fun PhoneSearchScreen(back: () -> Unit) {
    val context = LocalContext.current
    val store = LocalStore.current
    val searching = stringResource(R.string.searching)
    var mine by remember { mutableStateOf("") }
    var theirs by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    // The contact list of the phone. Flare gets only the one number that the
    // user taps, so it needs no access to the contacts.
    val picker = rememberLauncherForActivityResult(StartActivityForResult()) { result ->
        val chosen = result.data?.data
        if (result.resultCode == Activity.RESULT_OK && chosen != null) theirs = number(context, chosen) ?: theirs
    }
    Page(stringResource(R.string.phones_title), back) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val keyboard = KeyboardOptions(keyboardType = KeyboardType.Phone)
                Field(mine, stringResource(R.string.your_number), keyboard = keyboard) { mine = it }
                Field(
                    theirs, stringResource(R.string.their_number), keyboard = keyboard,
                    trailing = {
                        val pick = Intent(Intent.ACTION_PICK).setType(Phone.CONTENT_TYPE)
                        IconButton({ store.openOther { picker.launch(pick) } }) {
                            Icon(Icons.Rounded.Contacts, stringResource(R.string.choose_contact))
                        }
                    },
                ) { theirs = it }
                Note(stringResource(R.string.phones_note))
            }
        }
        item {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val ready = mine.isNotBlank() && theirs.isNotBlank() && !busy
                MainButton(stringResource(R.string.search_button), enabled = ready) {
                    busy = true
                    store.act({ it.searchPhone(mine, theirs) }, failed = { busy = false }) {
                        store.notice = searching
                        back()
                    }
                }
                Note(stringResource(R.string.phones_warning))
            }
        }
    }
}

private fun number(context: Context, chosen: Uri): String? =
    context.contentResolver.query(chosen, arrayOf(Phone.NUMBER), null, null, null)?.use {
        if (it.moveToFirst()) it.getString(0) else null
    }
