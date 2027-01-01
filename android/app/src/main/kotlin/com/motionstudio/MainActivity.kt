package com.motionstudio

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.motionstudio.core.defaultProject
import com.motionstudio.core.engineVersion
import com.motionstudio.ui.hub.HubScreen
import com.motionstudio.ui.hub.ProjectCardState
import com.motionstudio.ui.theme.MotionStudioTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        val snapshot = defaultProject()
        val card = ProjectCardState(
            width = snapshot.width.toInt(),
            height = snapshot.height.toInt(),
            fps = snapshot.fps.toInt(),
            backgroundArgb = snapshot.backgroundArgb?.toInt(),
            engineVersion = engineVersion(),
        )
        setContent {
            MotionStudioTheme { HubScreen(card) }
        }
    }
}
