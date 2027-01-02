package com.motionstudio

import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import com.motionstudio.core.EditorSession
import com.motionstudio.core.EditorState
import com.motionstudio.core.engineVersion
import com.motionstudio.ui.editor.EditorScreen
import com.motionstudio.ui.editor.EditorViewModel
import com.motionstudio.ui.hub.HubScreen
import com.motionstudio.ui.hub.NewProject
import com.motionstudio.ui.hub.NewProjectSheet
import com.motionstudio.ui.hub.ProjectCardState
import com.motionstudio.ui.settings.SettingsScreen
import com.motionstudio.ui.theme.AppSettings
import com.motionstudio.ui.theme.MotionStudioTheme
import com.motionstudio.ui.theme.ThemeMode

private enum class Screen { Hub, Editor, Settings }

private fun EditorState.card(engine: String, id: String = "") = ProjectCardState(
    width = settings.width.toInt(),
    height = settings.height.toInt(),
    fps = settings.fps.toInt(),
    backgroundArgb = settings.backgroundArgb?.toInt(),
    engineVersion = engine,
    id = id,
)

private fun NewProject.session() = EditorSession(
    width.toUInt(),
    height.toUInt(),
    fps.toUInt(),
    durationMs.toULong(),
    backgroundArgb?.toUInt(),
)

class MainActivity : ComponentActivity() {
    private val editor: EditorViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        val engine = engineVersion()
        val demo = EditorSession.demo().use { it.state().card(engine) }
        setContent {
            var settings by remember { mutableStateOf(AppSettings.load(this)) }
            val darkTheme = when (settings.themeMode) {
                ThemeMode.System -> isSystemInDarkTheme()
                ThemeMode.Light -> false
                ThemeMode.Dark -> true
            }
            // System bar icons must follow the app theme, not only the system one.
            LaunchedEffect(darkTheme) {
                val style = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { darkTheme }
                enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
            }
            MotionStudioTheme(
                darkTheme = darkTheme,
                dynamicColor = settings.dynamicColor,
                expressiveMotion = settings.expressiveMotion,
            ) {
                var screen by rememberSaveable { mutableStateOf(Screen.Hub) }
                var creating by rememberSaveable { mutableStateOf(false) }
                // Sessions do not survive process death, so fall back to the hub.
                val shown = if (screen == Screen.Editor && editor.session == null) {
                    Screen.Hub
                } else {
                    screen
                }
                val toHub = {
                    editor.playing = false
                    screen = Screen.Hub
                }
                BackHandler(enabled = shown != Screen.Hub, onBack = toHub)
                when (shown) {
                    Screen.Hub -> {
                        val importProject = rememberLauncherForActivityResult(
                            ActivityResultContracts.OpenDocument(),
                        ) { uri ->
                            if (uri != null) editor.importFile(uri) { screen = Screen.Editor }
                        }
                        // Also picks up the edits saved since the hub was last shown.
                        LaunchedEffect(Unit) { editor.refresh() }
                        HubScreen(
                            demo = demo,
                            projects = editor.projects.map { it.state.card(engine, it.id) },
                            message = editor.message,
                            onMessageShown = { editor.message = null },
                            onOpenDemo = {
                                editor.openDemo()
                                screen = Screen.Editor
                            },
                            onOpen = { editor.openSaved(it) { screen = Screen.Editor } },
                            onDelete = editor::delete,
                            // Some file providers do not label JSON as such.
                            onImport = { importProject.launch(arrayOf("*/*")) },
                            onNewProject = { creating = true },
                            onSettings = { screen = Screen.Settings },
                        )
                    }
                    Screen.Editor -> EditorScreen(editor, onBack = toHub)
                    Screen.Settings -> SettingsScreen(
                        settings = settings,
                        engineVersion = engine,
                        onChange = {
                            settings = it
                            it.save(this)
                        },
                        onBack = toHub,
                    )
                }
                if (creating) {
                    NewProjectSheet(
                        onDismiss = { creating = false },
                        onCreate = {
                            creating = false
                            if (editor.create { it.session() }) screen = Screen.Editor
                        },
                    )
                }
            }
        }
    }
}
