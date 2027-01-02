package com.motionstudio.ui.editor

import android.app.Activity
import android.content.Intent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.motionstudio.R
import com.motionstudio.export.ExportFormat
import com.motionstudio.ui.common.ChoiceRow
import kotlin.math.roundToInt

/**
 * The export options and progress. [format] opens the sheet when not `null`.
 * Stays composed so that it can receive the chosen file.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
internal fun ExportHost(editor: EditorViewModel, format: ExportFormat?, onFormat: (ExportFormat?) -> Unit) {
    // 0 until the user picks one: GIF files are large, so they start smaller.
    var picked by rememberSaveable { mutableIntStateOf(0) }
    var pending by rememberSaveable { mutableStateOf(ExportFormat.MP4) }
    var pendingSize by rememberSaveable { mutableIntStateOf(720) }

    val create = rememberLauncherForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val uri = result.data?.data
        if (result.resultCode == Activity.RESULT_OK && uri != null) {
            editor.startExport(uri, pending, pendingSize)
        }
    }

    if (format != null) {
        val size = if (picked != 0) picked else if (format == ExportFormat.GIF) 480 else 720
        ModalBottomSheet(onDismissRequest = { onFormat(null) }) {
            Column(
                modifier = Modifier.fillMaxWidth().navigationBarsPadding().padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(stringResource(R.string.action_export), style = MaterialTheme.typography.titleLarge)
                ChoiceRow(
                    options = ExportFormat.entries.map { it to stringResource(it.label) },
                    selected = format,
                    onSelect = { onFormat(it) },
                )
                ChoiceRow(
                    options = listOf(480, 720, 1080).map { it to "${it}p" },
                    selected = size,
                    onSelect = { picked = it },
                )
                Text(
                    stringResource(
                        when (format) {
                            ExportFormat.MP4 -> R.string.export_hint_mp4
                            ExportFormat.GIF -> R.string.export_hint_gif
                            ExportFormat.PNG -> R.string.export_hint_png
                        },
                    ),
                    style = MaterialTheme.typography.bodySmall,
                )
                Button(
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        pending = format
                        pendingSize = size
                        onFormat(null)
                        create.launch(
                            Intent(Intent.ACTION_CREATE_DOCUMENT)
                                .addCategory(Intent.CATEGORY_OPENABLE)
                                .setType(format.mime)
                                .putExtra(Intent.EXTRA_TITLE, format.fileName),
                        )
                    },
                ) {
                    Text(stringResource(R.string.action_export))
                }
            }
        }
    }

    val progress = editor.exportProgress ?: return
    val view = LocalView.current
    DisposableEffect(view) {
        view.keepScreenOn = true
        onDispose { view.keepScreenOn = false }
    }
    AlertDialog(
        onDismissRequest = {},
        title = { Text(stringResource(R.string.export_running)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                LinearWavyProgressIndicator(progress = { progress }, modifier = Modifier.fillMaxWidth())
                Text("${(progress * 100).roundToInt()}%")
            }
        },
        confirmButton = {
            TextButton(onClick = editor::cancelExport) {
                Text(stringResource(R.string.action_cancel))
            }
        },
    )
}
