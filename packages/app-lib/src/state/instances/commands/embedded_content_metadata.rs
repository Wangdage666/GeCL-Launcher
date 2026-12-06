use crate::ErrorKind;
use crate::state::{
    CacheValue, CachedEmbeddedContentMetadata, CachedEntry, ContentFile,
    EmbeddedContentMetadata, Instance, ModLoader, ProjectType, State,
};
use anyhow::Context;
use bytes::Bytes;
use futures::stream::{self, StreamExt};
use serde_json::Value as JsonValue;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Cursor, Read, Seek};
use std::path::Path;
use toml::Value as TomlValue;
use zip::ZipArchive;

const MAX_METADATA_BYTES: u64 = 1024 * 1024;
const MAX_ICON_BYTES: u64 = 8 * 1024 * 1024;
const PREFERRED_ICON_SIZE: u32 = 96;
const MAX_NAME_CHARS: usize = 256;
const MAX_VERSION_CHARS: usize = 128;

pub(crate) struct ArchiveInspection {
    pub metadata: Option<EmbeddedContentMetadata>,
    pub icon: Option<Bytes>,
}

#[derive(Clone, Copy)]
enum ModMetadataKind {
    Fabric,
    Quilt,
    NeoForge,
    Forge,
    LegacyForge,
}

pub(crate) async fn infer_project_type_path(
    path: &Path,
) -> crate::Result<ProjectType> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let mut archive = ZipArchive::new(File::open(path)?).context(
            ErrorKind::InputError(
                "无法读取这个压缩包，请选择完整的模组、资源包、光影包或数据包文件。".to_string(),
            ),
        )?;
        infer_project_type(&mut archive)
    })
    .await?
}

pub(crate) fn infer_project_type_bytes(
    bytes: &Bytes,
) -> crate::Result<ProjectType> {
    let mut archive = ZipArchive::new(Cursor::new(&**bytes)).context(
        ErrorKind::InputError(
            "unable to infer project type for input file".to_string(),
        ),
    )?;
    infer_project_type(&mut archive)
}

fn inspect_content_file(
    path: &Path,
    loader: ModLoader,
) -> crate::Result<ArchiveInspection> {
    let file = File::open(path).context(format!(
        "could not open content archive {}",
        path.display()
    ))?;
    inspect_content_archive(file, Some(loader))
}

fn inspect_content_archive<R: Read + Seek>(
    reader: R,
    loader: Option<ModLoader>,
) -> crate::Result<ArchiveInspection> {
    let mut archive =
        ZipArchive::new(reader).context(ErrorKind::InputError(
            "unable to infer project type for input file".to_string(),
        ))?;
    let project_type = infer_project_type(&mut archive)?;
    let (metadata, icon) = match project_type {
        ProjectType::Mod => inspect_mod(&mut archive, loader),
        ProjectType::DataPack | ProjectType::ResourcePack => {
            inspect_pack(&mut archive)
        }
        ProjectType::ShaderPack => (None, None),
    };

    Ok(ArchiveInspection { metadata, icon })
}

fn infer_project_type<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
) -> crate::Result<ProjectType> {
    let curseforge_pack = read_json_entry(archive, "manifest.json")
        .is_some_and(|manifest| {
            manifest.get("manifestType").and_then(JsonValue::as_str)
                == Some("minecraftModpack")
        });
    if has_entry(archive, "modrinth.index.json") || curseforge_pack {
        return Err(ErrorKind::InputError(
            "这是整合包，请通过“导入整合包”添加。".to_string(),
        )
        .into());
    }
    if has_entry(archive, "fabric.mod.json")
        || has_entry(archive, "quilt.mod.json")
        || has_entry(archive, "META-INF/neoforge.mods.toml")
        || has_entry(archive, "META-INF/mods.toml")
        || has_entry(archive, "mcmod.info")
    {
        Ok(ProjectType::Mod)
    } else if archive
        .file_names()
        .any(|name| name.starts_with("shaders/"))
    {
        Ok(ProjectType::ShaderPack)
    } else if has_entry(archive, "pack.mcmeta") {
        if archive.file_names().any(|name| name.starts_with("data/")) {
            Ok(ProjectType::DataPack)
        } else {
            Ok(ProjectType::ResourcePack)
        }
    } else {
        Err(ErrorKind::InputError(
            "无法识别文件类型，请选择包含标准目录结构的模组、资源包、光影包或数据包；整合包请使用“导入整合包”。".to_string(),
        )
        .into())
    }
}

fn inspect_pack<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
) -> (Option<EmbeddedContentMetadata>, Option<Bytes>) {
    let icon = read_icon_entry(archive, "pack.png");
    let metadata = EmbeddedContentMetadata::default();

    if metadata.is_empty() && icon.is_none() {
        (None, None)
    } else {
        (Some(metadata), icon)
    }
}

fn inspect_mod<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    loader: Option<ModLoader>,
) -> (Option<EmbeddedContentMetadata>, Option<Bytes>) {
    let manifest = read_manifest(archive);
    let order = metadata_order(loader);
    let parsed = order.iter().find_map(|kind| match kind {
        ModMetadataKind::Fabric => parse_fabric_metadata(archive),
        ModMetadataKind::Quilt => parse_quilt_metadata(archive),
        ModMetadataKind::NeoForge => parse_toml_metadata(
            archive,
            "META-INF/neoforge.mods.toml",
            &manifest,
        ),
        ModMetadataKind::Forge => {
            parse_toml_metadata(archive, "META-INF/mods.toml", &manifest)
        }
        ModMetadataKind::LegacyForge => parse_legacy_forge_metadata(archive),
    });
    let (mut metadata, icon_path) =
        parsed.unwrap_or_else(|| (EmbeddedContentMetadata::default(), None));

    if metadata.name.is_none() {
        metadata.name = manifest
            .get("implementation-title")
            .and_then(|value| clean_string(value, MAX_NAME_CHARS));
    }
    if metadata.version.is_none() {
        metadata.version = manifest
            .get("implementation-version")
            .and_then(|value| clean_string(value, MAX_VERSION_CHARS));
    }

    let icon = icon_path
        .as_deref()
        .and_then(|path| read_icon_entry(archive, path));
    if metadata.is_empty() && icon.is_none() {
        (None, None)
    } else {
        (Some(metadata), icon)
    }
}

fn metadata_order(loader: Option<ModLoader>) -> [ModMetadataKind; 5] {
    match loader {
        Some(ModLoader::Fabric) => [
            ModMetadataKind::Fabric,
            ModMetadataKind::Quilt,
            ModMetadataKind::NeoForge,
            ModMetadataKind::Forge,
            ModMetadataKind::LegacyForge,
        ],
        Some(ModLoader::Quilt) => [
            ModMetadataKind::Quilt,
            ModMetadataKind::Fabric,
            ModMetadataKind::NeoForge,
            ModMetadataKind::Forge,
            ModMetadataKind::LegacyForge,
        ],
        Some(ModLoader::Forge) => [
            ModMetadataKind::Forge,
            ModMetadataKind::LegacyForge,
            ModMetadataKind::NeoForge,
            ModMetadataKind::Fabric,
            ModMetadataKind::Quilt,
        ],
        Some(ModLoader::NeoForge) => [
            ModMetadataKind::NeoForge,
            ModMetadataKind::Forge,
            ModMetadataKind::LegacyForge,
            ModMetadataKind::Fabric,
            ModMetadataKind::Quilt,
        ],
        Some(ModLoader::Vanilla) | None => [
            ModMetadataKind::Fabric,
            ModMetadataKind::Quilt,
            ModMetadataKind::NeoForge,
            ModMetadataKind::Forge,
            ModMetadataKind::LegacyForge,
        ],
    }
}

/// Where a mod says it needs to run, as declared inside its own jar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeclaredEnvironment {
    /// Loads on both sides; players need it to join.
    Both,
    /// Only runs on a dedicated server; players do not need it.
    ServerOnly,
    /// Only runs on the client.
    ClientOnly,
    /// Runs on both sides, but players can join without it.
    ClientOptional,
}

/// Reads the environment a mod jar declares for `loader`, falling back to any other loader's
/// metadata in the same jar. `None` when the jar declares nothing usable.
pub fn declared_environment(
    path: &Path,
    loader: ModLoader,
) -> Option<DeclaredEnvironment> {
    let mut archive = ZipArchive::new(File::open(path).ok()?).ok()?;
    archive_environment(&mut archive, loader)
}

fn archive_environment<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    loader: ModLoader,
) -> Option<DeclaredEnvironment> {
    let order: [fn(&mut ZipArchive<R>) -> Option<DeclaredEnvironment>; 3] =
        match loader {
            ModLoader::Quilt => [
                quilt_environment::<R>,
                fabric_environment::<R>,
                toml_environment::<R>,
            ],
            ModLoader::Forge | ModLoader::NeoForge => [
                toml_environment::<R>,
                fabric_environment::<R>,
                quilt_environment::<R>,
            ],
            _ => [
                fabric_environment::<R>,
                quilt_environment::<R>,
                toml_environment::<R>,
            ],
        };
    order.iter().find_map(|read| read(archive))
}

fn fabric_environment<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
) -> Option<DeclaredEnvironment> {
    let root = read_json_entry(archive, "fabric.mod.json")?;
    Some(
        match root.get("environment").and_then(JsonValue::as_str) {
            Some("client") => DeclaredEnvironment::ClientOnly,
            Some("server") => DeclaredEnvironment::ServerOnly,
            _ => DeclaredEnvironment::Both,
        },
    )
}

fn quilt_environment<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
) -> Option<DeclaredEnvironment> {
    let text = read_text_entry(archive, "quilt.mod.json")?;
    let root = json5::from_str::<JsonValue>(&text).ok()?;
    Some(
        match root
            .pointer("/minecraft/environment")
            .and_then(JsonValue::as_str)
        {
            Some("client") => DeclaredEnvironment::ClientOnly,
            Some("dedicated_server") => DeclaredEnvironment::ServerOnly,
            _ => DeclaredEnvironment::Both,
        },
    )
}

fn toml_environment<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
) -> Option<DeclaredEnvironment> {
    let text = read_text_entry(archive, "META-INF/neoforge.mods.toml")
        .or_else(|| read_text_entry(archive, "META-INF/mods.toml"))?;
    let root = toml::from_str::<TomlValue>(&text).ok()?;
    let mod_table = root.get("mods")?.as_array()?.first()?.as_table()?;
    let flag = |key: &str| {
        mod_table
            .get(key)
            .or_else(|| root.get(key))
            .and_then(TomlValue::as_bool)
            .unwrap_or(false)
    };
    if flag("clientSideOnly") {
        return Some(DeclaredEnvironment::ClientOnly);
    }
    Some(
        match mod_table.get("displayTest").and_then(TomlValue::as_str) {
            Some("IGNORE_SERVER_VERSION") => DeclaredEnvironment::ServerOnly,
            Some("IGNORE_ALL_VERSION" | "NONE") => {
                DeclaredEnvironment::ClientOptional
            }
            _ => DeclaredEnvironment::Both,
        },
    )
}

fn parse_fabric_metadata<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
) -> Option<(EmbeddedContentMetadata, Option<String>)> {
    let root = read_json_entry(archive, "fabric.mod.json")?;
    let metadata = EmbeddedContentMetadata {
        authors: json_authors(root.get("authors")),
        name: root
            .get("name")
            .and_then(JsonValue::as_str)
            .or_else(|| root.get("id").and_then(JsonValue::as_str))
            .and_then(|value| clean_string(value, MAX_NAME_CHARS)),
        version: root
            .get("version")
            .and_then(json_scalar_string)
            .and_then(|value| clean_string(&value, MAX_VERSION_CHARS)),
        ..Default::default()
    };
    let icon = root.get("icon").and_then(json_icon_path);
    Some((metadata, icon))
}

fn parse_quilt_metadata<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
) -> Option<(EmbeddedContentMetadata, Option<String>)> {
    let text = read_text_entry(archive, "quilt.mod.json")?;
    let root = json5::from_str::<JsonValue>(&text).ok()?;
    let loader = root.get("quilt_loader").unwrap_or(&root);
    let display = loader.get("metadata").unwrap_or(loader);
    let metadata = EmbeddedContentMetadata {
        authors: quilt_authors(display.get("contributors")),
        name: display
            .get("name")
            .and_then(JsonValue::as_str)
            .or_else(|| loader.get("id").and_then(JsonValue::as_str))
            .and_then(|value| clean_string(value, MAX_NAME_CHARS)),
        version: loader
            .get("version")
            .and_then(json_scalar_string)
            .and_then(|value| clean_string(&value, MAX_VERSION_CHARS)),
        ..Default::default()
    };
    let icon = display
        .get("icon")
        .or_else(|| loader.get("icon"))
        .and_then(json_icon_path);
    Some((metadata, icon))
}

fn parse_toml_metadata<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    path: &str,
    manifest: &HashMap<String, String>,
) -> Option<(EmbeddedContentMetadata, Option<String>)> {
    let text = read_text_entry(archive, path)?;
    let root = toml::from_str::<TomlValue>(&text).ok()?;
    let mod_table = root.get("mods")?.as_array()?.first()?.as_table()?;
    let name = mod_table
        .get("displayName")
        .or_else(|| mod_table.get("modId"))
        .and_then(toml_scalar_string)
        .and_then(|value| clean_string(&value, MAX_NAME_CHARS));
    let version = mod_table
        .get("version")
        .and_then(toml_scalar_string)
        .and_then(|value| resolve_toml_value(&value, &root, manifest))
        .and_then(|value| clean_string(&value, MAX_VERSION_CHARS));
    let icon = mod_table
        .get("logoFile")
        .and_then(TomlValue::as_str)
        .and_then(safe_archive_path);

    Some((
        EmbeddedContentMetadata {
            authors: mod_table
                .get("authors")
                .and_then(TomlValue::as_str)
                .and_then(|value| clean_string(value, 512))
                .into_iter()
                .collect(),
            name,
            version,
            ..Default::default()
        },
        icon,
    ))
}

fn parse_legacy_forge_metadata<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
) -> Option<(EmbeddedContentMetadata, Option<String>)> {
    let root = read_json_entry(archive, "mcmod.info")?;
    let entry = root
        .as_array()
        .and_then(|entries| entries.first())
        .or_else(|| {
            root.get("modList")
                .and_then(JsonValue::as_array)
                .and_then(|entries| entries.first())
        })?;
    let metadata = EmbeddedContentMetadata {
        authors: json_authors(
            entry.get("authorList").or_else(|| entry.get("authors")),
        ),
        name: entry
            .get("name")
            .and_then(JsonValue::as_str)
            .or_else(|| entry.get("modid").and_then(JsonValue::as_str))
            .and_then(|value| clean_string(value, MAX_NAME_CHARS)),
        version: entry
            .get("version")
            .and_then(json_scalar_string)
            .and_then(|value| clean_string(&value, MAX_VERSION_CHARS)),
        ..Default::default()
    };
    let icon = entry
        .get("logoFile")
        .and_then(JsonValue::as_str)
        .and_then(safe_archive_path);
    Some((metadata, icon))
}

fn json_authors(value: Option<&JsonValue>) -> Vec<String> {
    let values = match value {
        Some(JsonValue::Array(values)) => values.as_slice(),
        Some(value) => std::slice::from_ref(value),
        None => return Vec::new(),
    };
    let mut authors = Vec::new();
    for value in values.iter().take(32) {
        let name = value
            .as_str()
            .or_else(|| value.get("name").and_then(JsonValue::as_str));
        if let Some(name) = name.and_then(|name| clean_string(name, 128)) {
            if !authors.contains(&name) {
                authors.push(name);
            }
        }
    }
    authors
}

fn quilt_authors(value: Option<&JsonValue>) -> Vec<String> {
    let Some(contributors) = value.and_then(JsonValue::as_object) else {
        return Vec::new();
    };
    contributors
        .iter()
        .filter(|(_, role)| {
            role.as_str().is_some_and(|role| {
                role.eq_ignore_ascii_case("author")
                    || role.eq_ignore_ascii_case("owner")
            }) || role.as_array().is_some_and(|roles| {
                roles.iter().any(|role| {
                    role.as_str().is_some_and(|role| {
                        role.eq_ignore_ascii_case("author")
                            || role.eq_ignore_ascii_case("owner")
                    })
                })
            })
        })
        .filter_map(|(name, _)| clean_string(name, 128))
        .take(32)
        .collect()
}

fn resolve_toml_value(
    value: &str,
    root: &TomlValue,
    manifest: &HashMap<String, String>,
) -> Option<String> {
    if value == "${file.jarVersion}" {
        return manifest.get("implementation-version").cloned();
    }
    if let Some(key) = value
        .strip_prefix("${file.")
        .and_then(|value| value.strip_suffix('}'))
    {
        return root
            .get("properties")
            .and_then(TomlValue::as_table)
            .and_then(|properties| properties.get(key))
            .and_then(toml_scalar_string);
    }
    Some(value.to_string())
}

fn json_icon_path(value: &JsonValue) -> Option<String> {
    if let Some(path) = value.as_str() {
        return safe_archive_path(path);
    }
    let icons = value.as_object()?;
    let mut candidates = icons
        .iter()
        .filter_map(|(size, path)| {
            Some((
                size.parse::<u32>().ok()?,
                safe_archive_path(path.as_str()?)?,
            ))
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|(size, _)| *size);
    candidates
        .iter()
        .find(|(size, _)| *size >= PREFERRED_ICON_SIZE)
        .or_else(|| candidates.last())
        .map(|(_, path)| path.clone())
}

fn safe_archive_path(path: &str) -> Option<String> {
    let path = path.trim().trim_start_matches('/');
    if path.is_empty()
        || path.contains('\0')
        || path.contains('\\')
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    Some(path.to_string())
}

fn clean_string(value: &str, max_chars: usize) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || value.contains("${") {
        return None;
    }
    let value = value
        .chars()
        .filter(|character| !character.is_control())
        .take(max_chars)
        .collect::<String>();
    (!value.is_empty()).then_some(value)
}

fn json_scalar_string(value: &JsonValue) -> Option<String> {
    match value {
        JsonValue::String(value) => Some(value.clone()),
        JsonValue::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

fn toml_scalar_string(value: &TomlValue) -> Option<String> {
    match value {
        TomlValue::String(value) => Some(value.clone()),
        TomlValue::Integer(value) => Some(value.to_string()),
        TomlValue::Float(value) => Some(value.to_string()),
        _ => None,
    }
}

fn read_manifest<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
) -> HashMap<String, String> {
    let Some(text) = read_text_entry(archive, "META-INF/MANIFEST.MF") else {
        return HashMap::new();
    };
    let mut attributes: HashMap<String, String> = HashMap::new();
    let mut current_key: Option<String> = None;
    for line in text.lines() {
        if let Some(continuation) = line.strip_prefix(' ') {
            if let Some(key) = current_key.as_ref()
                && let Some(value) = attributes.get_mut(key)
            {
                value.push_str(continuation);
            }
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            current_key = None;
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        attributes.insert(key.clone(), value.trim_start().to_string());
        current_key = Some(key);
    }
    attributes
}

fn has_entry<R: Read + Seek>(archive: &mut ZipArchive<R>, path: &str) -> bool {
    archive.by_name(path).is_ok()
}

fn read_json_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    path: &str,
) -> Option<JsonValue> {
    let text = read_text_entry(archive, path)?;
    serde_json::from_str(&text).ok()
}

fn read_text_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    path: &str,
) -> Option<String> {
    let bytes = read_entry(archive, path, MAX_METADATA_BYTES)?;
    String::from_utf8(bytes).ok()
}

fn read_icon_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    path: &str,
) -> Option<Bytes> {
    let path = safe_archive_path(path)?;
    read_entry(archive, &path, MAX_ICON_BYTES).map(Bytes::from)
}

fn read_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    path: &str,
    max_bytes: u64,
) -> Option<Vec<u8>> {
    let entry = archive.by_name(path).ok()?;
    if entry.size() > max_bytes {
        return None;
    }
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= max_bytes).then_some(bytes)
}

pub(crate) async fn resolve_embedded_content_metadata(
    instance: &Instance,
    loader: ModLoader,
    files: &[(String, ContentFile)],
    state: &State,
) -> crate::Result<HashMap<String, EmbeddedContentMetadata>> {
    let tracked = crate::state::instances::adapters::sqlite::content_rows::get_instance_files(&instance.id, &state.pool).await?;
    let curseforge_hashes =
        crate::curseforge::known_sha1(&instance.id, &state.pool).await?;
    let mut candidates = HashMap::new();
    for (relative_path, file) in files {
        if (file.metadata.is_some() && !curseforge_hashes.contains(&file.hash))
            || !matches!(
                file.project_type,
                ProjectType::Mod
                    | ProjectType::DataPack
                    | ProjectType::ResourcePack
            )
        {
            continue;
        }
        let Some(tracked) = tracked
            .iter()
            .find(|tracked| &tracked.relative_path == relative_path)
        else {
            continue;
        };
        if let Ok(path) =
            state.content_store.read_path(tracked, &instance.path).await
        {
            candidates.insert(file.hash.clone(), path);
        }
    }
    if candidates.is_empty() {
        return Ok(HashMap::new());
    }

    let cache_keys = candidates
        .keys()
        .map(|hash| metadata_cache_key(hash, loader))
        .collect::<Vec<_>>();
    let cache_key_refs =
        cache_keys.iter().map(String::as_str).collect::<Vec<_>>();
    let cached = CachedEntry::get_embedded_content_metadata_many(
        &cache_key_refs,
        None,
        &state.pool,
        &state.api_semaphore,
    )
    .await?;
    let mut resolved = HashMap::new();
    let mut resolved_hashes = HashSet::new();
    for cached in cached {
        let icon_exists = cached
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.icon_path.as_deref())
            .is_none_or(|path| Path::new(path).is_file());
        if icon_exists {
            resolved_hashes.insert(cached.hash.clone());
            if let Some(metadata) = cached.metadata {
                resolved.insert(cached.hash, metadata);
            }
        }
    }

    let pending = candidates
        .into_iter()
        .filter(|(hash, _)| !resolved_hashes.contains(hash))
        .collect::<Vec<_>>();
    let inspected_metadata = stream::iter(pending)
        .map(|(hash, path)| async move {
            let inspection = tokio::task::spawn_blocking(move || {
                inspect_content_file(path.path(), loader)
            })
            .await;
            let (mut metadata, icon) = match inspection {
                Ok(Ok(inspection)) => {
                    (inspection.metadata.unwrap_or_default(), inspection.icon)
                }
                Ok(Err(error)) => {
                    tracing::debug!(
                        hash,
                        error = %error,
                        "Could not inspect content metadata"
                    );
                    return None;
                }
                Err(error) => {
                    tracing::debug!(
                        hash,
                        error = %error,
                        "Content metadata inspection task failed"
                    );
                    return None;
                }
            };
            if let Some(icon) = icon {
                match crate::api::instance::cache_icon(icon, state).await {
                    Ok(path) => {
                        metadata.icon_path =
                            Some(path.to_string_lossy().to_string());
                    }
                    Err(error) => {
                        tracing::debug!(
                            hash,
                            error = %error,
                            "Could not cache embedded content icon"
                        );
                    }
                }
            }
            let metadata = (!metadata.is_empty()).then_some(metadata);
            Some((hash, metadata))
        })
        .buffer_unordered(8)
        .collect::<Vec<_>>()
        .await;
    let mut entries = Vec::with_capacity(inspected_metadata.len());
    for (hash, metadata) in inspected_metadata.into_iter().flatten() {
        if let Some(metadata) = metadata.as_ref() {
            resolved.insert(hash.clone(), metadata.clone());
        }
        entries.push(
            CacheValue::EmbeddedContentMetadata(
                CachedEmbeddedContentMetadata {
                    cache_key: metadata_cache_key(&hash, loader),
                    hash,
                    metadata,
                },
            )
            .get_entry(),
        );
    }
    CachedEntry::upsert_many(&entries, &state.pool).await?;

    Ok(resolved)
}

fn metadata_cache_key(hash: &str, loader: ModLoader) -> String {
    format!("v2-{hash}-{}", loader.as_str())
}

#[cfg(test)]
mod local_content_type_tests {
    use super::*;
    use std::io::Write;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    fn archive(entries: &[&str]) -> Bytes {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for entry in entries {
            writer
                .start_file(*entry, SimpleFileOptions::default())
                .unwrap();
            writer
                .write_all(if *entry == "manifest.json" {
                    br#"{"manifestType":"minecraftModpack"}"#
                } else {
                    b"{}"
                })
                .unwrap();
        }
        Bytes::from(writer.finish().unwrap().into_inner())
    }

    fn environment(entries: &[(&str, &str)], loader: ModLoader) -> Option<DeclaredEnvironment> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in entries {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(body.as_bytes()).unwrap();
        }
        let bytes = writer.finish().unwrap().into_inner();
        archive_environment(&mut ZipArchive::new(Cursor::new(bytes)).unwrap(), loader)
    }

    #[test]
    fn reads_declared_environments_across_loaders() {
        use DeclaredEnvironment::*;
        for (entries, loader, expected) in [
            (vec![("fabric.mod.json", r#"{"id":"a","environment":"server"}"#)], ModLoader::Fabric, Some(ServerOnly)),
            (vec![("fabric.mod.json", r#"{"id":"a","environment":"client"}"#)], ModLoader::Fabric, Some(ClientOnly)),
            (vec![("fabric.mod.json", r#"{"id":"a"}"#)], ModLoader::Fabric, Some(Both)),
            (vec![("quilt.mod.json", r#"{"quilt_loader":{"id":"a"},"minecraft":{"environment":"dedicated_server"}}"#)], ModLoader::Quilt, Some(ServerOnly)),
            (vec![("META-INF/mods.toml", "[[mods]]\nmodId=\"a\"\ndisplayTest=\"IGNORE_SERVER_VERSION\"")], ModLoader::Forge, Some(ServerOnly)),
            (vec![("META-INF/mods.toml", "[[mods]]\nmodId=\"a\"\ndisplayTest=\"IGNORE_ALL_VERSION\"")], ModLoader::Forge, Some(ClientOptional)),
            (vec![("META-INF/neoforge.mods.toml", "clientSideOnly=true\n[[mods]]\nmodId=\"a\"")], ModLoader::NeoForge, Some(ClientOnly)),
            (vec![("META-INF/mods.toml", "[[mods]]\nmodId=\"a\"")], ModLoader::Forge, Some(Both)),
            (
                vec![
                    ("fabric.mod.json", r#"{"id":"a","environment":"client"}"#),
                    ("META-INF/mods.toml", "[[mods]]\nmodId=\"a\"\ndisplayTest=\"IGNORE_SERVER_VERSION\""),
                ],
                ModLoader::Forge,
                Some(ServerOnly),
            ),
            (vec![("mcmod.info", "[]")], ModLoader::Forge, None),
        ] {
            assert_eq!(environment(&entries, loader), expected, "{entries:?}");
        }
    }

    #[test]
    fn reads_declared_authors_and_icons_across_loaders() {
        for (marker, body, loader, expected) in [
            (
                "fabric.mod.json",
                r#"{"id":"local","version":"1","authors":["甲",{"name":"乙"},"甲"],"icon":"assets/local.png"}"#,
                ModLoader::Fabric,
                vec!["甲", "乙"],
            ),
            (
                "quilt.mod.json",
                r#"{"quilt_loader":{"id":"local","version":"1","metadata":{"contributors":{"甲":"Author","Translator":"Translator"},"icon":"assets/local.png"}}}"#,
                ModLoader::Quilt,
                vec!["甲"],
            ),
            (
                "META-INF/mods.toml",
                "[[mods]]\nmodId=\"local\"\nversion=\"1\"\nauthors=\"甲, 乙\"\nlogoFile=\"assets/local.png\"",
                ModLoader::Forge,
                vec!["甲, 乙"],
            ),
            (
                "META-INF/neoforge.mods.toml",
                "[[mods]]\nmodId=\"local\"\nversion=\"1\"\nauthors=\"甲\"\nlogoFile=\"assets/local.png\"",
                ModLoader::NeoForge,
                vec!["甲"],
            ),
            (
                "mcmod.info",
                r#"[{"modid":"local","version":"1","authorList":["甲"],"logoFile":"assets/local.png"}]"#,
                ModLoader::Forge,
                vec!["甲"],
            ),
        ] {
            let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
            writer
                .start_file(marker, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(body.as_bytes()).unwrap();
            writer
                .start_file("assets/local.png", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"icon data").unwrap();
            let inspection = inspect_content_archive(
                Cursor::new(writer.finish().unwrap().into_inner()),
                Some(loader),
            )
            .unwrap();
            assert_eq!(
                inspection.metadata.unwrap().authors,
                expected,
                "{marker}"
            );
            assert_eq!(inspection.icon.unwrap().as_ref(), b"icon data");
        }
        assert!(
            json_authors(Some(&serde_json::json!([{}, "", false]))).is_empty()
        );
        assert_ne!(metadata_cache_key("hash", ModLoader::Forge), "hash-forge");
    }

    #[test]
    fn identifies_mod_metadata_across_loaders() {
        for marker in [
            "fabric.mod.json",
            "quilt.mod.json",
            "META-INF/mods.toml",
            "META-INF/neoforge.mods.toml",
            "mcmod.info",
        ] {
            assert_eq!(
                infer_project_type_bytes(&archive(&[marker])).unwrap(),
                ProjectType::Mod
            );
        }
    }

    #[test]
    fn separates_pack_types_and_shader_with_pack_metadata() {
        for (entries, expected) in [
            (
                vec!["pack.mcmeta", "assets/test/lang/zh_cn.json"],
                ProjectType::ResourcePack,
            ),
            (
                vec!["pack.mcmeta", "data/test/function/main.mcfunction"],
                ProjectType::DataPack,
            ),
            (vec!["shaders/composite.fsh"], ProjectType::ShaderPack),
            (
                vec!["pack.mcmeta", "shaders/composite.fsh"],
                ProjectType::ShaderPack,
            ),
        ] {
            assert_eq!(
                infer_project_type_bytes(&archive(&entries)).unwrap(),
                expected
            );
        }
    }

    #[test]
    fn rejects_modpacks_instead_of_installing_overrides_as_content() {
        for marker in ["modrinth.index.json", "manifest.json"] {
            let error =
                infer_project_type_bytes(&archive(&[marker, "pack.mcmeta"]))
                    .unwrap_err();
            assert!(error.to_string().contains("导入整合包"));
        }
    }

    #[test]
    fn refuses_unknown_or_broken_archives() {
        assert!(infer_project_type_bytes(&archive(&["readme.txt"])).is_err());
        assert!(
            infer_project_type_bytes(&Bytes::from_static(b"not a zip archive"))
                .is_err()
        );
    }
}
