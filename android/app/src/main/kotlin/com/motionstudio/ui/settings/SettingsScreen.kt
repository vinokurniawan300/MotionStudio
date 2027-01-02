package com.motionstudio.ui.settings

import android.os.Build
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SegmentedListItem
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.motionstudio.R
import com.motionstudio.ui.common.ChoiceRow
import com.motionstudio.ui.theme.AppSettings
import com.motionstudio.ui.theme.ThemeMode

@OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SettingsScreen(
    settings: AppSettings,
    engineVersion: String,
    onChange: (AppSettings) -> Unit,
    onBack: () -> Unit,
) {
    val dynamicAvailable = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.action_settings)) },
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
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text(stringResource(R.string.settings_theme), style = MaterialTheme.typography.titleSmall)
            ChoiceRow(
                options = listOf(
                    ThemeMode.System to stringResource(R.string.theme_system),
                    ThemeMode.Light to stringResource(R.string.theme_light),
                    ThemeMode.Dark to stringResource(R.string.theme_dark),
                ),
                selected = settings.themeMode,
                onSelect = { onChange(settings.copy(themeMode = it)) },
            )
            Column(verticalArrangement = Arrangement.spacedBy(ListItemDefaults.SegmentedGap)) {
                SegmentedListItem(
                    onClick = { onChange(settings.copy(dynamicColor = !settings.dynamicColor)) },
                    shapes = ListItemDefaults.segmentedShapes(index = 0, count = 3),
                    enabled = dynamicAvailable,
                    supportingContent = { Text(stringResource(R.string.settings_dynamic_color_hint)) },
                    trailingContent = {
                        Switch(
                            checked = dynamicAvailable && settings.dynamicColor,
                            onCheckedChange = null,
                            enabled = dynamicAvailable,
                        )
                    },
                ) { Text(stringResource(R.string.settings_dynamic_color)) }
                SegmentedListItem(
                    onClick = {
                        onChange(settings.copy(expressiveMotion = !settings.expressiveMotion))
                    },
                    shapes = ListItemDefaults.segmentedShapes(index = 1, count = 3),
                    supportingContent = { Text(stringResource(R.string.settings_motion_hint)) },
                    trailingContent = {
                        Switch(checked = settings.expressiveMotion, onCheckedChange = null)
                    },
                ) { Text(stringResource(R.string.settings_motion)) }
                SegmentedListItem(
                    onClick = {},
                    shapes = ListItemDefaults.segmentedShapes(index = 2, count = 3),
                    supportingContent = {
                        Text(stringResource(R.string.engine_version, engineVersion))
                    },
                ) { Text(stringResource(R.string.settings_renderer)) }
            }
        }
    }
}
