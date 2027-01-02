package com.motionstudio.ui.editor

import androidx.compose.foundation.layout.Box
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Circle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.ContentCut
import androidx.compose.material.icons.rounded.CropSquare
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Hexagon
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.RoundedCorner
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FloatingActionButtonMenu
import androidx.compose.material3.FloatingActionButtonMenuItem
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.SplitButtonDefaults
import androidx.compose.material3.SplitButtonLayout
import androidx.compose.material3.Text
import androidx.compose.material3.ToggleFloatingActionButton
import androidx.compose.material3.ToggleFloatingActionButtonDefaults.animateIcon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.rememberVectorPainter
import androidx.compose.ui.res.stringResource
import com.motionstudio.R
import com.motionstudio.core.ShapeChoice
import com.motionstudio.export.ExportFormat

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ExportButton(onExport: (ExportFormat) -> Unit, onSaveProject: () -> Unit) {
    var open by remember { mutableStateOf(false) }
    SplitButtonLayout(
        leadingButton = {
            SplitButtonDefaults.LeadingButton(onClick = { onExport(ExportFormat.MP4) }) {
                Text(stringResource(R.string.action_export))
            }
        },
        trailingButton = {
            SplitButtonDefaults.TrailingButton(checked = open, onCheckedChange = { open = it }) {
                Icon(
                    Icons.Rounded.KeyboardArrowDown,
                    stringResource(R.string.action_export_formats),
                )
            }
            DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.export_project)) },
                    onClick = {
                        open = false
                        onSaveProject()
                    },
                )
                ExportFormat.entries.forEach { format ->
                    DropdownMenuItem(
                        text = { Text(stringResource(format.label)) },
                        onClick = {
                            open = false
                            onExport(format)
                        },
                    )
                }
            }
        },
    )
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun AddLayerMenu(
    expanded: Boolean,
    onExpandedChange: (Boolean) -> Unit,
    onAdd: (ShapeChoice) -> Unit,
    modifier: Modifier = Modifier,
) {
    val choices = listOf(
        Triple(ShapeChoice.RECTANGLE, R.string.shape_rectangle, Icons.Rounded.CropSquare),
        Triple(ShapeChoice.ROUNDED_RECTANGLE, R.string.shape_rounded, Icons.Rounded.RoundedCorner),
        Triple(ShapeChoice.ELLIPSE, R.string.shape_ellipse, Icons.Rounded.Circle),
        Triple(ShapeChoice.STAR, R.string.shape_star, Icons.Rounded.Star),
        Triple(ShapeChoice.POLYGON, R.string.shape_polygon, Icons.Rounded.Hexagon),
    )
    val description = stringResource(R.string.action_add_layer)
    FloatingActionButtonMenu(
        expanded = expanded,
        modifier = modifier,
        button = {
            ToggleFloatingActionButton(checked = expanded, onCheckedChange = onExpandedChange) {
                val icon = if (checkedProgress > 0.5f) Icons.Rounded.Close else Icons.Rounded.Add
                Icon(
                    painter = rememberVectorPainter(icon),
                    contentDescription = description,
                    modifier = Modifier.animateIcon({ checkedProgress }),
                )
            }
        },
    ) {
        choices.forEach { (choice, label, icon) ->
            FloatingActionButtonMenuItem(
                onClick = { onAdd(choice) },
                icon = { Icon(icon, contentDescription = null) },
                text = { Text(stringResource(label)) },
            )
        }
    }
}

/** Actions for the selected layer; trimming and splitting happen at the playhead. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun LayerToolbar(editor: EditorViewModel, id: ULong) {
    HorizontalFloatingToolbar(expanded = true) {
        IconButton(onClick = { editor.inspecting = true }) {
            Icon(Icons.Rounded.Tune, stringResource(R.string.action_inspect))
        }
        IconButton(onClick = { editor.edit { it.splitLayer(id, editor.timeMs.toULong()) } }) {
            Icon(Icons.Rounded.ContentCut, stringResource(R.string.action_split))
        }
        IconButton(onClick = { editor.edit { it.trimLayerStart(id, editor.timeMs.toULong()); null } }) {
            Icon(Icons.Rounded.SkipPrevious, stringResource(R.string.action_trim_start))
        }
        IconButton(onClick = { editor.edit { it.trimLayerEnd(id, editor.timeMs.toULong()); null } }) {
            Icon(Icons.Rounded.SkipNext, stringResource(R.string.action_trim_end))
        }
        IconButton(onClick = { editor.edit { it.removeLayer(id); null } }) {
            Icon(Icons.Rounded.Delete, stringResource(R.string.action_delete))
        }
        var more by remember { mutableStateOf(false) }
        Box {
            IconButton(onClick = { more = true }) {
                Icon(Icons.Rounded.MoreVert, stringResource(R.string.action_more))
            }
            DropdownMenu(expanded = more, onDismissRequest = { more = false }) {
                DropdownMenuItem(
                    text = { Text(stringResource(R.string.action_duplicate)) },
                    leadingIcon = { Icon(Icons.Rounded.ContentCopy, contentDescription = null) },
                    onClick = {
                        more = false
                        editor.edit { it.duplicateLayer(id) }
                    },
                )
                listOf(true to R.string.action_move_up, false to R.string.action_move_down)
                    .forEach { (up, label) ->
                        DropdownMenuItem(
                            text = { Text(stringResource(label)) },
                            onClick = {
                                more = false
                                editor.edit { it.reorderLayer(id, up); null }
                            },
                        )
                    }
            }
        }
    }
}
