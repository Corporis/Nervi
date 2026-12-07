use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

fn path() -> PathBuf {
    nervi_windows_surface::settings::settings_path().with_file_name("desktop.json")
}

pub(crate) fn read() -> Option<Vec<u8>> {
    #[cfg(feature = "snapshot")]
    if crate::snapshot::drawing() {
        return None;
    }
    std::fs::read(path()).ok()
}

pub(crate) fn merge(fields: impl IntoIterator<Item = (&'static str, Value)>) {
    #[cfg(feature = "snapshot")]
    if crate::snapshot::drawing() {
        return;
    }
    let path = path();
    let mut blob: Map<String, Value> = read()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    blob.extend(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value)),
    );
    if let Err(error) = write_blob(&path, &blob) {
        tracing::warn!(%error, "saving desktop preferences");
        return;
    }
    export_companion(&blob);
}

fn write_blob(path: &Path, blob: &Map<String, Value>) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec(blob)?)?;
    std::fs::rename(tmp, path)
}

pub(crate) fn sync_companion() {
    let blob = read()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    export_companion(&blob);
}
fn export_companion(blob: &Map<String, Value>) {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Companion {
        plugin: String,
        settings_fields: Vec<String>,
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Ok(metadata) = std::fs::read(exe.with_extension("cordis.json")) else {
        return;
    };
    let Ok(companion) = serde_json::from_slice::<Companion>(&metadata) else {
        return;
    };
    if companion.plugin != "app.nervi.cordis" {
        return;
    }
    let values = companion
        .settings_fields
        .into_iter()
        .filter_map(|key| Some((key.clone(), blob.get(&key)?.clone())))
        .collect();
    if let Err(error) = write_blob(&exe.with_extension("cordis-settings.json"), &values) {
        tracing::warn!(%error,"saving Cordis companion preferences");
    }
}
