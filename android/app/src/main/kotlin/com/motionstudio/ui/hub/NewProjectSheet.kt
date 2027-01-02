package com.motionstudio.ui.hub

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.motionstudio.R
import com.motionstudio.ui.common.ChoiceRow

data class NewProject(
    val width: Int,
    val height: Int,
    val fps: Int,
    val durationMs: Long,
    /** `null` is a transparent canvas. */
    val backgroundArgb: Int?,
)

private enum class Ratio(val label: String, val across: Int, val down: Int) {
    Wide("16:9", 16, 9),
    Tall("9:16", 9, 16),
    Square("1:1", 1, 1),
    Portrait("4:5", 4, 5),
}

// Project colors, not UI theme colors.
private enum class Backdrop(val argb: Int?) {
    Black(0xFF000000.toInt()),
    White(0xFFFFFFFF.toInt()),
    Transparent(null),
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NewProjectSheet(onDismiss: () -> Unit, onCreate: (NewProject) -> Unit) {
    var ratio by rememberSaveable { mutableStateOf(Ratio.Wide) }
    var shortSide by rememberSaveable { mutableIntStateOf(1080) }
    var fps by rememberSaveable { mutableIntStateOf(30) }
    var seconds by rememberSaveable { mutableIntStateOf(5) }
    var backdrop by rememberSaveable { mutableStateOf(Backdrop.Black) }

    val scale = minOf(ratio.across, ratio.down)
    val width = shortSide * ratio.across / scale
    val height = shortSide * ratio.down / scale

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp)
                .padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(stringResource(R.string.action_new_project), style = MaterialTheme.typography.titleLarge)
            Label(R.string.project_ratio)
            ChoiceRow(Ratio.entries.map { it to it.label }, ratio, { ratio = it })
            Label(R.string.project_resolution)
            ChoiceRow(listOf(720 to "720p", 1080 to "1080p"), shortSide, { shortSide = it })
            Label(R.string.project_fps)
            ChoiceRow(listOf(24, 30, 60).map { it to "$it" }, fps, { fps = it })
            Label(R.string.project_duration)
            ChoiceRow(listOf(5, 10, 30).map { it to "${it}s" }, seconds, { seconds = it })
            Label(R.string.project_background)
            ChoiceRow(
                options = listOf(
                    Backdrop.Black to stringResource(R.string.background_black),
                    Backdrop.White to stringResource(R.string.background_white),
                    Backdrop.Transparent to stringResource(R.string.background_transparent),
                ),
                selected = backdrop,
                onSelect = { backdrop = it },
            )
            Button(
                onClick = {
                    onCreate(NewProject(width, height, fps, seconds * 1000L, backdrop.argb))
                },
                modifier = Modifier.fillMaxWidth().padding(top = 16.dp),
            ) {
                Text(stringResource(R.string.action_create_size, width, height))
            }
        }
    }
}

@Composable
private fun Label(@StringRes text: Int) {
    Text(
        stringResource(text),
        style = MaterialTheme.typography.labelLarge,
        modifier = Modifier.padding(top = 8.dp),
    )
}
