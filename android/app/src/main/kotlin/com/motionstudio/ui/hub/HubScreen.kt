package com.motionstudio.ui.hub

import androidx.annotation.StringRes
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Category
import androidx.compose.material.icons.outlined.DashboardCustomize
import androidx.compose.material.icons.outlined.Delete
import androidx.compose.material.icons.outlined.FileOpen
import androidx.compose.material.icons.outlined.Folder
import androidx.compose.material.icons.outlined.Home
import androidx.compose.material.icons.outlined.Search
import androidx.compose.material.icons.outlined.Settings
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.motionstudio.R
import com.motionstudio.canvas.ProjectCanvas
import com.motionstudio.data.projectDate

/** Plain UI state, so previews never need the native library. */
data class ProjectCardState(
    val width: Int,
    val height: Int,
    val fps: Int,
    val backgroundArgb: Int?,
    val engineVersion: String,
    /** Empty for the demo scene. */
    val id: String = "",
)

private enum class HubTab(@param:StringRes val label: Int, val icon: ImageVector) {
    Home(R.string.nav_home, Icons.Outlined.Home),
    Projects(R.string.nav_projects, Icons.Outlined.Folder),
    Elements(R.string.nav_elements, Icons.Outlined.Category),
    Templates(R.string.nav_templates, Icons.Outlined.DashboardCustomize),
}

private val Filters = listOf(R.string.filter_all, R.string.filter_drafts, R.string.filter_templates)

/** Navigation tabs and filters hold selection only until projects are stored. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HubScreen(
    demo: ProjectCardState,
    projects: List<ProjectCardState>,
    message: String?,
    onMessageShown: () -> Unit,
    onOpenDemo: () -> Unit,
    onOpen: (String) -> Unit,
    onDelete: (String) -> Unit,
    onImport: () -> Unit,
    onNewProject: () -> Unit,
    onSettings: () -> Unit,
) {
    var tab by rememberSaveable { mutableStateOf(HubTab.Projects) }
    var filter by rememberSaveable { mutableIntStateOf(R.string.filter_all) }
    var deleting by rememberSaveable { mutableStateOf<String?>(null) }
    val snackbar = remember { SnackbarHostState() }

    LaunchedEffect(message) {
        if (message != null) {
            snackbar.showSnackbar(message)
            onMessageShown()
        }
    }

    deleting?.let { id ->
        AlertDialog(
            onDismissRequest = { deleting = null },
            title = { Text(stringResource(R.string.delete_project_title)) },
            text = { Text(stringResource(R.string.project_name, projectDate(id))) },
            confirmButton = {
                TextButton(
                    onClick = {
                        deleting = null
                        onDelete(id)
                    },
                ) { Text(stringResource(R.string.action_delete)) }
            },
            dismissButton = {
                TextButton(onClick = { deleting = null }) {
                    Text(stringResource(R.string.action_cancel))
                }
            },
        )
    }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbar) },
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.app_name)) },
                actions = {
                    IconButton(onClick = onImport) {
                        Icon(Icons.Outlined.FileOpen, stringResource(R.string.action_import))
                    }
                    IconButton(onClick = {}, enabled = false) {
                        Icon(Icons.Outlined.Search, stringResource(R.string.action_search))
                    }
                    IconButton(onClick = onSettings) {
                        Icon(Icons.Outlined.Settings, stringResource(R.string.action_settings))
                    }
                },
            )
        },
        bottomBar = {
            NavigationBar {
                HubTab.entries.forEach { entry ->
                    NavigationBarItem(
                        selected = tab == entry,
                        onClick = { tab = entry },
                        icon = { Icon(entry.icon, contentDescription = null) },
                        label = { Text(stringResource(entry.label)) },
                    )
                }
            }
        },
        floatingActionButton = {
            FloatingActionButton(onClick = onNewProject) {
                Icon(Icons.Rounded.Add, stringResource(R.string.action_new_project))
            }
        },
    ) { insets ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(insets)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Column {
                Text(
                    stringResource(R.string.welcome_back),
                    style = MaterialTheme.typography.bodyLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(stringResource(R.string.my_projects), style = MaterialTheme.typography.headlineMedium)
            }
            Row(
                modifier = Modifier.horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Filters.forEach { label ->
                    FilterChip(
                        selected = filter == label,
                        onClick = { filter = label },
                        label = { Text(stringResource(label)) },
                    )
                }
            }
            // The demo comes first, followed by the saved projects, two per row.
            (listOf(demo) + projects).chunked(2).forEach { pair ->
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    pair.forEach { card ->
                        val saved = card.id.isNotEmpty()
                        ProjectCard(
                            project = card,
                            title = if (saved) {
                                stringResource(R.string.project_name, projectDate(card.id))
                            } else {
                                stringResource(R.string.demo_scene)
                            },
                            onClick = { if (saved) onOpen(card.id) else onOpenDemo() },
                            onDelete = if (saved) {
                                { deleting = card.id }
                            } else {
                                null
                            },
                            modifier = Modifier.weight(1f),
                        )
                    }
                    if (pair.size == 1) Spacer(Modifier.weight(1f))
                }
            }
            Text(
                stringResource(R.string.engine_version, demo.engineVersion),
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}

@Composable
private fun ProjectCard(
    project: ProjectCardState,
    title: String,
    onClick: () -> Unit,
    onDelete: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    OutlinedCard(onClick = onClick, modifier = modifier) {
        // One thumbnail shape for every project, whatever its aspect ratio.
        Box(
            modifier = Modifier.fillMaxWidth().aspectRatio(16f / 10),
            contentAlignment = Alignment.Center,
        ) {
            ProjectCanvas(
                backgroundArgb = project.backgroundArgb,
                modifier = Modifier.aspectRatio(project.width.toFloat() / project.height),
            )
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).padding(12.dp)) {
                Text(
                    title,
                    style = MaterialTheme.typography.titleSmall,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    stringResource(
                        R.string.project_format,
                        minOf(project.width, project.height),
                        project.fps,
                    ),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            if (onDelete != null) {
                IconButton(onClick = onDelete) {
                    Icon(Icons.Outlined.Delete, stringResource(R.string.action_delete))
                }
            }
        }
    }
}
