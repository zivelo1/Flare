package com.flare.mesh.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import com.flare.mesh.R
import com.flare.mesh.ui.theme.Flare
import com.flare.mesh.ui.theme.Night

/** A screen with a title and a list of cards. The first pages have a large title. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Page(
    title: String,
    back: (() -> Unit)?,
    actions: @Composable RowScope.() -> Unit = {},
    content: LazyListScope.() -> Unit,
) {
    val page = MaterialTheme.colorScheme.background
    val colors = TopAppBarDefaults.topAppBarColors(containerColor = page, scrolledContainerColor = page)
    // One line for the title and the buttons: a small phone has no space for two.
    val style = if (back == null) MaterialTheme.typography.headlineLarge else MaterialTheme.typography.titleLarge
    Scaffold(
        containerColor = page,
        topBar = {
            TopAppBar(
                { Text(title, Modifier.semantics { heading() }, style = style) },
                navigationIcon = { if (back != null) BackButton(back) }, actions = actions, colors = colors,
            )
        },
    ) { inside ->
        LazyColumn(
            Modifier.fillMaxSize().padding(inside).imePadding(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
            content = content,
        )
    }
}

@Composable
fun BackButton(back: () -> Unit) = IconButton(back) {
    Icon(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.back))
}

/** One card in a [Page], with a title over it and an explanation under it. */
fun LazyListScope.card(title: Int? = null, note: String? = null, content: @Composable ColumnScope.() -> Unit) = item {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (title != null) {
            Text(
                stringResource(title), Modifier.padding(horizontal = 16.dp).semantics { heading() },
                color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelLarge,
            )
        }
        Surface(shape = MaterialTheme.shapes.large, color = MaterialTheme.colorScheme.surface) {
            Column(Modifier.fillMaxWidth(), content = content)
        }
        if (note != null) Note(note)
    }
}

@Composable
fun Note(text: String, modifier: Modifier = Modifier, color: Color = MaterialTheme.colorScheme.onSurfaceVariant) =
    Text(text, modifier.padding(horizontal = 16.dp), color = color, style = MaterialTheme.typography.bodySmall)

/** One line in a card. It does something if there is an [onClick]. */
@Composable
fun Line(
    text: String,
    modifier: Modifier = Modifier,
    icon: ImageVector? = null,
    note: String? = null,
    value: String? = null,
    color: Color = Color.Unspecified,
    onClick: (() -> Unit)? = null,
) {
    Row(
        modifier.fillMaxWidth()
            .then(if (onClick != null) Modifier.clickable(role = Role.Button, onClick = onClick) else Modifier)
            .heightIn(min = 56.dp).padding(horizontal = 16.dp, vertical = 10.dp),
        Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
    ) {
        if (icon != null) Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.primary)
        Column(Modifier.weight(1f)) {
            Text(text, color = color, style = MaterialTheme.typography.bodyLarge)
            if (note != null) {
                Text(note, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
            }
        }
        if (value != null) Text(value, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
fun SwitchLine(text: String, on: Boolean, change: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().toggleable(on, role = Role.Switch, onValueChange = change)
            .heightIn(min = 56.dp).padding(horizontal = 16.dp, vertical = 6.dp),
        Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
    ) {
        Text(text, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
        val colors = SwitchDefaults.colors(checkedTrackColor = MaterialTheme.colorScheme.tertiary)
        Switch(on, onCheckedChange = null, colors = colors)
    }
}

@Composable
fun MainButton(text: String, modifier: Modifier = Modifier, enabled: Boolean = true, onClick: () -> Unit) {
    // Dark text: white on this orange is too hard to read.
    val colors = ButtonDefaults.buttonColors(
        containerColor = Flare, contentColor = Night,
        disabledContainerColor = Flare.copy(alpha = 0.4f), disabledContentColor = Night.copy(alpha = 0.6f),
    )
    WideButton(text, modifier, enabled, onClick, colors)
}

@Composable
fun QuietButton(
    text: String, modifier: Modifier = Modifier,
    color: Color = MaterialTheme.colorScheme.onSurface, onClick: () -> Unit,
) {
    val colors = ButtonDefaults.buttonColors(
        containerColor = MaterialTheme.colorScheme.surfaceVariant, contentColor = color,
    )
    WideButton(text, modifier, true, onClick, colors)
}

@Composable
private fun WideButton(
    text: String, modifier: Modifier, enabled: Boolean, onClick: () -> Unit,
    colors: ButtonColors,
) = Button(
    onClick, modifier.fillMaxWidth().heightIn(min = 52.dp), enabled, shape = MaterialTheme.shapes.medium, colors = colors,
) { Text(text, style = MaterialTheme.typography.titleMedium) }

@Composable
fun Field(
    value: String,
    label: String,
    modifier: Modifier = Modifier,
    keyboard: KeyboardOptions = KeyboardOptions.Default,
    hidden: VisualTransformation = VisualTransformation.None,
    singleLine: Boolean = true,
    trailing: @Composable (() -> Unit)? = null,
    change: (String) -> Unit,
) {
    val clear = Color.Transparent
    val field = MaterialTheme.colorScheme.surface
    TextField(
        value, change, modifier.fillMaxWidth(), label = { Text(label) }, trailingIcon = trailing,
        visualTransformation = hidden, keyboardOptions = keyboard, singleLine = singleLine,
        shape = MaterialTheme.shapes.medium,
        colors = TextFieldDefaults.colors(
            focusedContainerColor = field, unfocusedContainerColor = field,
            focusedIndicatorColor = clear, unfocusedIndicatorColor = clear, disabledIndicatorColor = clear,
        ),
    )
}

/** Asks before something that cannot be undone. */
@Composable
fun Confirm(title: String, text: String?, action: String, close: () -> Unit, confirm: () -> Unit) = AlertDialog(
    onDismissRequest = close,
    title = { Text(title) },
    text = text?.let { { Text(it) } },
    confirmButton = {
        TextButton({
            close()
            confirm()
        }) { Text(action, color = MaterialTheme.colorScheme.error) }
    },
    dismissButton = { TextButton(close) { Text(stringResource(R.string.cancel)) } },
)

/** The number of new things, as a small light. */
@Composable
fun Count(number: Int) = Box(
    Modifier.background(Flare, MaterialTheme.shapes.medium).padding(horizontal = 8.dp, vertical = 2.dp),
) { Text("$number", color = Night, style = MaterialTheme.typography.labelMedium) }
