package com.motionstudio.ui.preview

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.motionstudio.R
import com.motionstudio.canvas.PreviewSurface
import java.util.Locale

/** `MM:SS:FF`, where FF is the frame within the second. */
private fun timecode(timeMs: Long, fps: Int): String {
    val seconds = timeMs / 1000
    val frame = timeMs % 1000 * fps / 1000
    return String.format(Locale.ROOT, "%02d:%02d:%02d", seconds / 60, seconds % 60, frame)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PreviewScreen(
    width: Int,
    height: Int,
    fps: Int,
    durationMs: Long,
    onBack: () -> Unit,
) {
    var timeMs by rememberSaveable { mutableLongStateOf(0L) }
    var playing by rememberSaveable { mutableStateOf(true) }
    var error by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(playing) {
        if (!playing) return@LaunchedEffect
        var last = withFrameMillis { it }
        while (true) {
            val now = withFrameMillis { it }
            timeMs = (timeMs + now - last) % durationMs
            last = now
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.demo_scene)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.action_back))
                    }
                },
            )
        },
    ) { insets ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(insets)
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            PreviewSurface(
                timeMs = timeMs,
                onError = { error = it },
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(width.toFloat() / height),
            )
            error?.let {
                Text(
                    stringResource(R.string.preview_error, it),
                    color = MaterialTheme.colorScheme.error,
                )
            }
            Slider(
                value = timeMs.toFloat(),
                onValueChange = {
                    playing = false
                    timeMs = it.toLong()
                },
                valueRange = 0f..(durationMs - 1).toFloat(),
            )
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Text("${timecode(timeMs, fps)} / ${timecode(durationMs, fps)}")
                FilledIconButton(
                    onClick = { playing = !playing },
                    colors = IconButtonDefaults.filledIconButtonColors(
                        containerColor = MaterialTheme.colorScheme.tertiary,
                        contentColor = MaterialTheme.colorScheme.onTertiary,
                    ),
                ) {
                    Icon(
                        if (playing) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                        stringResource(if (playing) R.string.action_pause else R.string.action_play),
                    )
                }
            }
        }
    }
}
