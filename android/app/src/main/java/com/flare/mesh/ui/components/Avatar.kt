package com.flare.mesh.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Campaign
import androidx.compose.material.icons.rounded.Groups
import androidx.compose.material.icons.rounded.VerifiedUser
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.flare.mesh.R
import com.flare.mesh.ui.theme.Dusk
import uniffi.flare_core.ConversationKind

private val PersonColors = listOf(
    0xFF3D5A99, 0xFF2B7A78, 0xFF8A4F7D, 0xFFA3552D, 0xFF5B6E3A, 0xFF6A4C93, 0xFF276C9E, 0xFF9C4A55,
).map(::Color)

/**
 * A round picture for a person or a group. The colour comes from the ID, so two
 * people with the same name look different.
 */
@Composable
fun Avatar(id: String, name: String, kind: ConversationKind = ConversationKind.DIRECT, size: Dp = 46.dp) {
    val number = id.take(2).toIntOrNull(16) ?: 0
    val color = if (kind == ConversationKind.BROADCAST) Dusk else PersonColors[number % PersonColors.size]
    // The name stands beside it, so a screen reader does not need the letters.
    Box(Modifier.size(size).background(color, CircleShape).clearAndSetSemantics {}, Alignment.Center) {
        when (kind) {
            ConversationKind.GROUP -> Symbol(Icons.Rounded.Groups, size)
            ConversationKind.BROADCAST -> Symbol(Icons.Rounded.Campaign, size)
            ConversationKind.DIRECT -> {
                val letters = name.split(" ").filter { it.isNotEmpty() }.take(2)
                    .joinToString("") { it.substring(0, it.offsetByCodePoints(0, 1)).uppercase() }
                val letterSize = with(LocalDensity.current) { (size * 0.38f).toSp() }
                Text(
                    letters.ifEmpty { "?" }, color = Color.White,
                    style = TextStyle(fontSize = letterSize, fontWeight = FontWeight.SemiBold),
                )
            }
        }
    }
}

@Composable
private fun Symbol(icon: ImageVector, size: Dp) =
    Icon(icon, contentDescription = null, Modifier.size(size * 0.52f), tint = Color.White)

/** A name with a green shield if the user checked the person's key. */
@Composable
fun NameLabel(name: String, verified: Boolean, modifier: Modifier = Modifier, style: TextStyle = LocalTextStyle.current) {
    Row(modifier, Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
        Text(
            name.ifEmpty { stringResource(R.string.no_name) }, Modifier.weight(1f, fill = false),
            style = style, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        if (verified) {
            Icon(
                Icons.Rounded.VerifiedUser, stringResource(R.string.verified), Modifier.size(16.dp),
                tint = MaterialTheme.colorScheme.tertiary,
            )
        }
    }
}
