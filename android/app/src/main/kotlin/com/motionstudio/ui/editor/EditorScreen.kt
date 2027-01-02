package com.motionstudio.ui.editor

import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Redo
import androidx.compose.material.icons.automirrored.rounded.Undo
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Slider
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameMillis
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.motionstudio.R
import com.motionstudio.canvas.PreviewSurface
import com.motionstudio.core.LayerRow
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** `MM:SS:FF`, where FF is the frame within the second. */
private fun timecode(timeMs: Long, fps: Int): String {
    val seconds = timeMs / 1000
    val frame = timeMs % 1000 * fps / 1000
    return String.format(Locale.ROOT, "%02d:%02d:%02d", seconds / 60, seconds % 60, frame)
}

/** Time of the frame [delta] frames away from the one shown at [timeMs]. */
private fun stepFrame(timeMs: Long, delta: Int, fps: Int, durationMs: Long): Long {
    val frame = timeMs * fps / 1000 + delta
    // Round up so that the result lands inside the target frame.
    return ((frame * 1000 + fps - 1) / fps).coerceIn(0L, durationMs - 1)
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun EditorScreen(editor: EditorViewModel, onBack: () -> Unit) {
    val session = editor.session ?: return
    val state = editor.state ?: return
    val settings = state.settings
    val durationMs = settings.durationMs.toLong()
    val fps = settings.fps.toInt()

    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val snackbar = remember { SnackbarHostState() }
    var addMenuOpen by remember { mutableStateOf(false) }
    var previewError by remember(session) { mutableStateOf<String?>(null) }
    val saved = stringResource(R.string.export_done)

    val saveProject = rememberLauncherForActivityResult(
        ActivityResultContracts.CreateDocument("application/json"),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            editor.message = runCatching {
                val json = session.toJson()
                withContext(Dispatchers.IO) {
                    val stream = checkNotNull(context.contentResolver.openOutputStream(uri, "wt"))
                    stream.use { it.write(json.toByteArray()) }
                }
            }.fold(onSuccess = { saved }, onFailure = { it.message })
        }
    }

    LaunchedEffect(editor.message) {
        editor.message?.let {
            snackbar.showSnackbar(it)
            editor.message = null
        }
    }

    LaunchedEffect(editor.playing, durationMs) {
        if (!editor.playing) return@LaunchedEffect
        var last = withFrameMillis { it }
        while (true) {
            val now = withFrameMillis { it }
            editor.timeMs = (editor.timeMs + now - last) % durationMs
            last = now
        }
    }

    BackHandler(enabled = addMenuOpen) { addMenuOpen = false }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Text(
                        stringResource(
                            if (session === editor.project) {
                                R.string.current_project
                            } else {
                                R.string.demo_scene
                            },
                        ),
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.action_back))
                    }
                },
                actions = {
                    IconButton(onClick = { editor.edit { it.undo(); null } }, enabled = state.canUndo) {
                        Icon(Icons.AutoMirrored.Rounded.Undo, stringResource(R.string.action_undo))
                    }
                    IconButton(onClick = { editor.edit { it.redo(); null } }, enabled = state.canRedo) {
                        Icon(Icons.AutoMirrored.Rounded.Redo, stringResource(R.string.action_redo))
                    }
                    ExportButton(onSaveProject = { saveProject.launch("motionstudio-project.json") })
                },
            )
        },
        bottomBar = {
            editor.selected?.let { id ->
                Box(
                    modifier = Modifier.fillMaxWidth().navigationBarsPadding().padding(8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    LayerToolbar(editor, id)
                }
            }
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { insets ->
        Box(Modifier.fillMaxSize().padding(insets)) {
            Column(Modifier.fillMaxSize()) {
                Box(
                    modifier = Modifier.weight(1.4f).fillMaxWidth().padding(8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    PreviewSurface(
                        session = session,
                        timeMs = editor.timeMs,
                        revision = editor.revision,
                        onError = { previewError = it },
                        modifier = Modifier.aspectRatio(
                            settings.width.toInt().toFloat() / settings.height.toInt(),
                        ),
                    )
                }
                previewError?.let {
                    Text(
                        stringResource(R.string.preview_error, it),
                        color = MaterialTheme.colorScheme.error,
                        modifier = Modifier.padding(horizontal = 16.dp),
                    )
                }
                Transport(editor, fps, durationMs)
                LayerList(
                    layers = state.layers,
                    fps = fps,
                    selected = editor.selected,
                    onSelect = { editor.selected = if (editor.selected == it) null else it },
                    onToggleVisible = { id -> editor.edit { it.toggleLayerVisible(id); null } },
                    modifier = Modifier.weight(1f),
                )
            }
            AddLayerMenu(
                expanded = addMenuOpen,
                onExpandedChange = { addMenuOpen = it },
                onAdd = { shape ->
                    addMenuOpen = false
                    editor.edit { it.addShape(shape, editor.timeMs.toULong()) }
                },
                modifier = Modifier.align(Alignment.BottomEnd),
            )
        }
    }
}

@Composable
private fun Transport(editor: EditorViewModel, fps: Int, durationMs: Long) {
    Column(
        modifier = Modifier.padding(horizontal = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Slider(
            value = editor.timeMs.toFloat(),
            onValueChange = {
                editor.playing = false
                editor.timeMs = it.toLong()
            },
            valueRange = 0f..(durationMs - 1).toFloat(),
        )
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text("${timecode(editor.timeMs, fps)} / ${timecode(durationMs, fps)}")
            TextButton(
                onClick = {
                    editor.playing = false
                    editor.timeMs = stepFrame(editor.timeMs, -1, fps, durationMs)
                },
            ) { Text("-1") }
            FilledIconButton(
                onClick = { editor.playing = !editor.playing },
                colors = IconButtonDefaults.filledIconButtonColors(
                    containerColor = MaterialTheme.colorScheme.tertiary,
                    contentColor = MaterialTheme.colorScheme.onTertiary,
                ),
            ) {
                Icon(
                    if (editor.playing) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    stringResource(if (editor.playing) R.string.action_pause else R.string.action_play),
                )
            }
            TextButton(
                onClick = {
                    editor.playing = false
                    editor.timeMs = stepFrame(editor.timeMs, 1, fps, durationMs)
                },
            ) { Text("+1") }
        }
    }
}

@Composable
private fun LayerList(
    layers: List<LayerRow>,
    fps: Int,
    selected: ULong?,
    onSelect: (ULong) -> Unit,
    onToggleVisible: (ULong) -> Unit,
    modifier: Modifier = Modifier,
) {
    LazyColumn(
        modifier = modifier.fillMaxWidth(),
        // Room for the add button, which floats over the list.
        contentPadding = PaddingValues(start = 12.dp, end = 12.dp, top = 8.dp, bottom = 96.dp),
        verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap),
    ) {
        if (layers.isEmpty()) {
            item {
                Text(
                    stringResource(R.string.no_layers),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(16.dp),
                )
            }
        }
        itemsIndexed(layers, key = { _, layer -> layer.id.toLong() }) { index, layer ->
            SegmentedListItem(
                selected = layer.id == selected,
                onClick = { onSelect(layer.id) },
                shapes = ListItemDefaults.segmentedShapes(index = index, count = layers.size),
                leadingContent = {
                    IconButton(onClick = { onToggleVisible(layer.id) }) {
                        Icon(
                            if (layer.visible) {
                                Icons.Rounded.Visibility
                            } else {
                                Icons.Rounded.VisibilityOff
                            },
                            stringResource(R.string.action_toggle_visibility),
                        )
                    }
                },
                supportingContent = {
                    val start = timecode(layer.startMs.toLong(), fps)
                    val end = timecode(layer.endMs.toLong(), fps)
                    Text("$start - $end")
                },
            ) { Text(layer.name) }
        }
    }
}
