package com.motionstudio

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import com.motionstudio.core.demoProject
import com.motionstudio.core.engineVersion
import com.motionstudio.ui.hub.HubScreen
import com.motionstudio.ui.hub.ProjectCardState
import com.motionstudio.ui.preview.PreviewScreen
import com.motionstudio.ui.theme.MotionStudioTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        val snapshot = demoProject()
        val card = ProjectCardState(
            width = snapshot.width.toInt(),
            height = snapshot.height.toInt(),
            fps = snapshot.fps.toInt(),
            backgroundArgb = snapshot.backgroundArgb?.toInt(),
            engineVersion = engineVersion(),
        )
        setContent {
            MotionStudioTheme {
                var previewing by rememberSaveable { mutableStateOf(false) }
                if (previewing) {
                    BackHandler { previewing = false }
                    PreviewScreen(
                        width = card.width,
                        height = card.height,
                        fps = card.fps,
                        durationMs = snapshot.durationMs.toLong(),
                        onBack = { previewing = false },
                    )
                } else {
                    HubScreen(card, onOpenProject = { previewing = true })
                }
            }
        }
    }
}
