package com.flare.mesh.ui.network

import android.Manifest
import android.bluetooth.BluetoothAdapter
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.text.format.Formatter
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.core.app.ActivityCompat
import com.flare.mesh.R
import com.flare.mesh.service.Mesh
import com.flare.mesh.service.MeshService
import com.flare.mesh.ui.MainActivity
import com.flare.mesh.ui.components.HorizonView
import com.flare.mesh.ui.components.Line
import com.flare.mesh.ui.components.MainButton
import com.flare.mesh.ui.components.Page
import com.flare.mesh.ui.components.card
import com.flare.mesh.ui.navigation.LocalStore

@Composable
fun NetworkScreen() {
    val stats = LocalStore.current.state.stats
    Page(stringResource(R.string.tab_nearby), back = null) {
        item {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                HorizonView(stats.neighbours.toInt(), height = 260.dp)
                ProblemCard()
            }
        }
        card {
            val memory = Formatter.formatShortFileSize(LocalContext.current, stats.carriedBytes.toLong())
            Line(stringResource(R.string.undelivered), value = "${stats.undelivered}")
            Line(stringResource(R.string.carried), value = "${stats.carriedPackets}")
            Line(stringResource(R.string.carried_memory), value = memory)
        }
        card {
            Column(Modifier.padding(16.dp), Arrangement.spacedBy(8.dp)) {
                Text(stringResource(R.string.how_title), style = MaterialTheme.typography.titleMedium)
                for (text in listOf(R.string.how_text, R.string.range_text)) {
                    Text(
                        stringResource(text), color = MaterialTheme.colorScheme.onSurfaceVariant,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
            }
        }
    }
}

/** Says why this phone cannot reach others, with a button that helps. */
@Composable
fun ProblemCard() {
    val store = LocalStore.current
    val problem = store.state.problem ?: return ClockCard()
    val fix = problemFix(problem)
    Surface(shape = MaterialTheme.shapes.large, color = MaterialTheme.colorScheme.surface) {
        Column(Modifier.padding(16.dp), Arrangement.spacedBy(10.dp)) {
            val (title, text) = when (problem) {
                Mesh.Problem.NO_BLUETOOTH -> R.string.no_bluetooth_title to R.string.no_bluetooth_text
                Mesh.Problem.NO_PERMISSION -> R.string.permission_title to permissionText()
                Mesh.Problem.BLUETOOTH_OFF -> R.string.bluetooth_off_title to R.string.bluetooth_off_text
                Mesh.Problem.LOCATION_OFF -> R.string.location_off_title to R.string.location_off_text
            }
            Text(stringResource(title), style = MaterialTheme.typography.titleMedium)
            Text(
                stringResource(text), color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.bodyMedium,
            )
            if (fix != null) MainButton(stringResource(fix.first), onClick = fix.second)
        }
    }
}

/** Phones with a wrong time refuse each other's packets. */
@Composable
private fun ClockCard() {
    val store = LocalStore.current
    val context = LocalContext.current
    if (!store.state.stats.clockMayBeWrong) return
    Surface(shape = MaterialTheme.shapes.large, color = MaterialTheme.colorScheme.surface) {
        Column(Modifier.padding(16.dp), Arrangement.spacedBy(10.dp)) {
            Text(stringResource(R.string.clock_title), style = MaterialTheme.typography.titleMedium)
            Text(
                stringResource(R.string.clock_text), color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.bodyMedium,
            )
            MainButton(stringResource(R.string.open_settings)) {
                store.openOther { context.startActivity(Intent(Settings.ACTION_DATE_SETTINGS)) }
            }
        }
    }
}

private fun permissionText() =
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) R.string.permission_text else R.string.permission_text_old

/** The text and the work of the button. */
@Composable
private fun problemFix(problem: Mesh.Problem): Pair<Int, () -> Unit>? {
    val context = LocalContext.current
    val store = LocalStore.current
    val screens = rememberLauncherForActivityResult(StartActivityForResult()) { store.permissionChanged() }
    val permissions = rememberLauncherForActivityResult(RequestMultiplePermissions()) {
        store.permissionChanged()
        val activity = context as MainActivity
        val refused = Mesh.PERMISSIONS.filter { name -> it[name] == false }
        if (refused.isEmpty()) {
            MeshService.start(context)
        } else if (refused.none { ActivityCompat.shouldShowRequestPermissionRationale(activity, it) }) {
            // Android does not ask again. Only its settings can change this.
            val settings = Uri.fromParts("package", context.packageName, null)
            screens.launch(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, settings))
        }
    }
    return when (problem) {
        Mesh.Problem.NO_BLUETOOTH -> null
        Mesh.Problem.NO_PERMISSION -> R.string.allow to {
            val notifications = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                listOf(Manifest.permission.POST_NOTIFICATIONS)
            } else {
                emptyList()
            }
            permissions.launch((Mesh.PERMISSIONS + notifications).toTypedArray())
        }
        Mesh.Problem.BLUETOOTH_OFF ->
            R.string.switch_on to { screens.launch(Intent(BluetoothAdapter.ACTION_REQUEST_ENABLE)) }
        Mesh.Problem.LOCATION_OFF ->
            R.string.open_settings to { screens.launch(Intent(Settings.ACTION_LOCATION_SOURCE_SETTINGS)) }
    }
}
