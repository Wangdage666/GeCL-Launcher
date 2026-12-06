//! Local Minecraft servers. A server is an ordinary instance (so content, files and
//! modpack export keep working) that gecl installs and runs as a dedicated server.

use crate::launcher::get_loader_version_from_profile;
use crate::state::instances::commands::{
    DeclaredEnvironment, declared_environment, get_instance_launch_context,
};
use crate::state::{
    InstanceIconConfig, InstanceLink, ModLoader, Settings, State,
};
use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::broadcast;

const LOG_LIMIT: usize = 5000;
const STOP_TIMEOUT: Duration = Duration::from_secs(60);
const ENCODING_ARGS: [&str; 4] = [
    "-Dstdout.encoding=UTF-8",
    "-Dstderr.encoding=UTF-8",
    "-Dsun.stdout.encoding=UTF-8",
    "-Dsun.stderr.encoding=UTF-8",
];

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LocalServer {
    pub instance_id: String,
    pub installed: bool,
    pub eula_accepted: bool,
    pub running: bool,
    pub port: u16,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub text: String,
    pub error: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ServerEvent {
    Line(LogLine),
    /// A stable install step id, translated by the frontend.
    Stage {
        stage: String,
    },
    State {
        running: bool,
        exit_code: Option<i32>,
    },
    /// Bytes of the current install download; `total` is 0 when unknown.
    Progress {
        done: u64,
        total: u64,
    },
}

/// What an in-progress install is doing, so a console opened midway can show it.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct InstallState {
    pub stage: String,
    pub done: u64,
    pub total: u64,
    /// Unix milliseconds when the install began.
    pub started: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Property {
    pub key: String,
    pub value: String,
}

/// A mod jar in a server's `mods` folder and the environment it declares.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ModEnvironment {
    /// Path relative to the server folder, e.g. `mods/example.jar`.
    pub path: String,
    pub environment: Option<DeclaredEnvironment>,
}

/// Size of the `server-icon.png` Minecraft shows in the multiplayer list.
const SERVER_ICON_SIZE: u32 = 64;
const MAX_ICON_SOURCE_BYTES: u64 = 32 * 1024 * 1024;

struct Console {
    lines: VecDeque<LogLine>,
    events: broadcast::Sender<ServerEvent>,
    install: Option<InstallState>,
}

struct Running {
    stdin: tokio::sync::Mutex<ChildStdin>,
    child: tokio::sync::Mutex<Option<Child>>,
}

static CONSOLES: LazyLock<Mutex<HashMap<String, Console>>> =
    LazyLock::new(Default::default);
static RUNNING: LazyLock<Mutex<HashMap<String, Arc<Running>>>> =
    LazyLock::new(Default::default);
/// Servers with an install in progress, so a second click cannot race the first.
static INSTALLING: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(Default::default);
/// Process ids of loader installers gecl started, stopped when gecl exits.
static INSTALLER_PIDS: LazyLock<Mutex<HashSet<u32>>> =
    LazyLock::new(Default::default);

struct InstallGuard(String);

impl Drop for InstallGuard {
    fn drop(&mut self) {
        if let Ok(mut installing) = INSTALLING.lock() {
            installing.remove(&self.0);
        }
    }
}

/// Kills processes whose command line runs something from `folder`. A loader installer
/// keeps running if gecl was closed mid-install, and it locks its jar for the next try.
async fn kill_processes_using(folder: &Path) {
    let needle = folder.to_string_lossy().to_lowercase();
    let mut system = sysinfo::System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::nothing()
            .with_cmd(sysinfo::UpdateKind::Always),
    );
    let mut killed = false;
    for process in system.processes().values() {
        let command = process
            .cmd()
            .iter()
            .map(|part| part.to_string_lossy().to_lowercase())
            .collect::<Vec<_>>()
            .join(" ");
        if command.contains(&needle) && process.kill() {
            killed = true;
        }
    }
    if killed {
        // Give Windows a moment to release the files the process held.
        tokio::time::sleep(Duration::from_millis(800)).await;
    }
}

fn kill_pid(pid: u32) {
    let mut system = sysinfo::System::new();
    let pid = sysinfo::Pid::from_u32(pid);
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    if let Some(process) = system.process(pid) {
        process.kill();
    }
}

fn publish(instance_id: &str, event: ServerEvent) {
    let Ok(mut consoles) = CONSOLES.lock() else {
        return;
    };
    let console =
        consoles
            .entry(instance_id.to_owned())
            .or_insert_with(|| Console {
                lines: VecDeque::new(),
                events: broadcast::channel(1024).0,
                install: None,
            });
    match &event {
        ServerEvent::Line(line) => {
            if console.lines.len() >= LOG_LIMIT {
                console.lines.pop_front();
            }
            console.lines.push_back(line.clone());
        }
        ServerEvent::Stage { stage }
            if stage == "done" || stage == "failed" =>
        {
            console.install = None;
        }
        ServerEvent::Stage { stage } => {
            let started = console.install.as_ref().map_or_else(
                || chrono::Utc::now().timestamp_millis(),
                |i| i.started,
            );
            console.install = Some(InstallState {
                stage: stage.clone(),
                done: 0,
                total: 0,
                started,
            });
        }
        ServerEvent::Progress { done, total } => {
            if let Some(install) = console.install.as_mut() {
                install.done = *done;
                install.total = *total;
            }
        }
        ServerEvent::State { .. } => {}
    }
    let _ = console.events.send(event);
}

fn line(instance_id: &str, text: impl Into<String>, error: bool) {
    publish(
        instance_id,
        ServerEvent::Line(LogLine {
            text: text.into(),
            error,
        }),
    );
}

/// Buffered output plus a receiver for everything that follows.
pub fn subscribe(
    instance_id: &str,
) -> (
    Vec<LogLine>,
    Option<InstallState>,
    broadcast::Receiver<ServerEvent>,
) {
    let mut consoles = CONSOLES.lock().unwrap_or_else(|e| e.into_inner());
    let console =
        consoles
            .entry(instance_id.to_owned())
            .or_insert_with(|| Console {
                lines: VecDeque::new(),
                events: broadcast::channel(1024).0,
                install: None,
            });
    (
        console.lines.iter().cloned().collect(),
        console.install.clone(),
        console.events.subscribe(),
    )
}

pub fn clear_console(instance_id: &str) {
    if let Ok(mut consoles) = CONSOLES.lock()
        && let Some(console) = consoles.get_mut(instance_id)
    {
        console.lines.clear();
    }
}

fn is_running(instance_id: &str) -> bool {
    RUNNING
        .lock()
        .map(|r| r.contains_key(instance_id))
        .unwrap_or(false)
}

async fn instance_dir(
    instance_id: &str,
    state: &State,
) -> anyhow::Result<PathBuf> {
    let context = get_instance_launch_context(instance_id, &state.pool)
        .await?
        .context("找不到这个服务器")?;
    Ok(state
        .directories
        .instances_dir()
        .join(&context.instance.path))
}

pub async fn is_server(instance_id: &str) -> anyhow::Result<bool> {
    let state = State::get().await?;
    Ok(sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM gecl_local_servers WHERE instance_id = ?",
    )
    .bind(instance_id)
    .fetch_one(&state.pool)
    .await?
        > 0)
}

pub async fn list() -> anyhow::Result<Vec<LocalServer>> {
    let state = State::get().await?;
    let rows: Vec<(String, bool, String)> = sqlx::query_as(
		"SELECT s.instance_id, s.installed, i.path FROM gecl_local_servers s JOIN instances i ON i.id = s.instance_id",
	)
	.fetch_all(&state.pool)
	.await?;
    let mut servers = Vec::with_capacity(rows.len());
    for (instance_id, installed, path) in rows {
        let dir = state.directories.instances_dir().join(path);
        let properties = read_properties(&dir).await.unwrap_or_default();
        let port = properties
            .iter()
            .find(|p| p.key == "server-port")
            .and_then(|p| p.value.trim().parse().ok())
            .unwrap_or(25565);
        servers.push(LocalServer {
            running: is_running(&instance_id),
            eula_accepted: eula_accepted(&dir).await,
            instance_id,
            installed,
            port,
        });
    }
    Ok(servers)
}

pub async fn create(
    name: String,
    game_version: String,
    loader: ModLoader,
    loader_version: Option<String>,
    icon_path: Option<String>,
    icon_config: Option<InstanceIconConfig>,
) -> anyhow::Result<String> {
    let metadata = crate::api::instance::create(
        name,
        game_version,
        loader,
        loader_version,
        icon_path,
        icon_config,
        InstanceLink::Unmanaged,
    )
    .await?;
    let state = State::get().await?;
    let id = metadata.instance.id;
    sqlx::query("INSERT INTO gecl_local_servers (instance_id) VALUES (?)")
        .bind(&id)
        .execute(&state.pool)
        .await?;
    if let Err(error) = sync_icon(&id).await {
        tracing::warn!(%error, "could not write server-icon.png for new server");
    }
    Ok(id)
}

/// Writes the instance icon as the server's 64×64 `server-icon.png`, which players see in
/// their multiplayer list; removes the file when the instance has no icon.
pub async fn sync_icon(instance_id: &str) -> anyhow::Result<()> {
    let state = State::get().await?;
    let dir = instance_dir(instance_id, &state).await?;
    let target = dir.join("server-icon.png");
    let metadata = crate::api::instance::get(instance_id)
        .await?
        .context("找不到这个服务器")?;
    let Some(source) = metadata.instance.icon_path.map(PathBuf::from) else {
        match tokio::fs::remove_file(&target).await {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(error.into());
            }
            _ => return Ok(()),
        }
    };
    if tokio::fs::metadata(&source).await?.len() > MAX_ICON_SOURCE_BYTES {
        bail!("图标文件过大，无法用作服务器图标");
    }
    tokio::fs::create_dir_all(&dir).await?;
    tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        let image = image::ImageReader::open(&source)?
            .with_guessed_format()?
            .decode()
            .context("无法读取这个图标，请使用 PNG、JPG、WebP 或 GIF 图片")?;
        let side = image.width().min(image.height());
        let square = image.crop_imm(
            (image.width() - side) / 2,
            (image.height() - side) / 2,
            side,
            side,
        );
        let icon = square.resize_exact(
            SERVER_ICON_SIZE,
            SERVER_ICON_SIZE,
            image::imageops::FilterType::Lanczos3,
        );
        let temporary = target.with_extension("png.tmp");
        icon.to_rgba8().save_with_format(&temporary, image::ImageFormat::Png)?;
        std::fs::rename(&temporary, &target)?;
        Ok(())
    })
    .await?
}

/// Lists the enabled mod jars in a server's `mods` folder with the environment each
/// declares, so a client modpack export can leave out server-only mods.
pub async fn mod_environments(
    instance_id: &str,
) -> anyhow::Result<Vec<ModEnvironment>> {
    let state = State::get().await?;
    let context = get_instance_launch_context(instance_id, &state.pool)
        .await?
        .context("找不到这个服务器")?;
    let loader = context.applied_content_set.loader;
    let mods = state
        .directories
        .instances_dir()
        .join(&context.instance.path)
        .join("mods");
    tokio::task::spawn_blocking(move || {
        let Ok(entries) = std::fs::read_dir(&mods) else {
            return Ok(Vec::new());
        };
        let mut list = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.to_lowercase().ends_with(".jar")
                || !entry.file_type().is_ok_and(|kind| kind.is_file())
            {
                continue;
            }
            list.push(ModEnvironment {
                path: format!("mods/{name}"),
                environment: declared_environment(&entry.path(), loader),
            });
        }
        list.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
        Ok(list)
    })
    .await?
}

#[derive(Clone)]
enum LaunchTarget {
    Jar(String),
    ArgsFile(String),
}

fn stage(instance_id: &str, stage: &str) {
    publish(
        instance_id,
        ServerEvent::Stage {
            stage: stage.to_owned(),
        },
    );
}

async fn download(
    instance_id: &str,
    url: &str,
    sha1: Option<&str>,
    target: &Path,
    state: &State,
) -> anyhow::Result<()> {
    if let Some(sha1) = sha1
        && tokio::fs::try_exists(target).await?
        && crate::util::fetch::sha1_file_async(target)
            .await
            .is_ok_and(|(_, hash)| hash == sha1)
    {
        return Ok(());
    }
    let parent = target.parent().context("下载目标没有上级目录")?;
    tokio::fs::create_dir_all(parent).await?;
    let id = instance_id.to_owned();
    let mut last = std::time::Instant::now() - Duration::from_secs(1);
    let mut progress = move |done: u64,
                             total: u64|
          -> std::pin::Pin<
        Box<dyn std::future::Future<Output = crate::Result<()>> + Send>,
    > {
        // Throttled so a fast download does not flood the console channel.
        if (total > 0 && done >= total)
            || last.elapsed() >= Duration::from_millis(200)
        {
            last = std::time::Instant::now();
            publish(&id, ServerEvent::Progress { done, total });
        }
        Box::pin(async { Ok(()) })
    };
    publish(instance_id, ServerEvent::Progress { done: 0, total: 0 });
    let file = crate::util::fetch::fetch_file(
        url,
        sha1,
        None,
        None,
        &state.fetch_semaphore,
        &state.pool,
        Some(&mut progress),
        parent,
    )
    .await?;
    let partial = target.with_extension("part");
    tokio::fs::copy(file.path(), &partial).await?;
    drop(file);
    tokio::fs::rename(&partial, target).await?;
    Ok(())
}

async fn fetch_text(url: &str, state: &State) -> anyhow::Result<String> {
    let bytes = crate::util::fetch::fetch(
        url,
        None,
        None,
        None,
        &state.fetch_semaphore,
        &state.pool,
    )
    .await?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Runs a loader installer, echoing its output to the server console.
async fn run_installer(
    instance_id: &str,
    java: &str,
    args: &[String],
    dir: &Path,
) -> anyhow::Result<()> {
    let mut command = Command::new(java);
    command
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let mut child = command.spawn().context("无法启动加载器安装程序")?;
    let pid = child.id();
    if let (Some(pid), Ok(mut pids)) = (pid, INSTALLER_PIDS.lock()) {
        pids.insert(pid);
    }
    let out = pump(instance_id.to_owned(), child.stdout.take(), false);
    let err = pump(instance_id.to_owned(), child.stderr.take(), true);
    let status = child.wait().await;
    if let (Some(pid), Ok(mut pids)) = (pid, INSTALLER_PIDS.lock()) {
        pids.remove(&pid);
    }
    let status = status?;
    let _ = tokio::join!(out, err);
    if !status.success() {
        bail!(
            "加载器安装程序失败（退出码 {}），详情见控制台输出",
            status.code().unwrap_or(-1)
        );
    }
    Ok(())
}

fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        // Older Java on Chinese Windows ignores the UTF-8 flags and writes GBK.
        Err(_) => encoding_rs::GBK.decode(bytes).0.into_owned(),
    }
}

fn pump(
    instance_id: String,
    stream: Option<impl AsyncRead + Unpin + Send + 'static>,
    error: bool,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let Some(stream) = stream else { return };
        let mut reader = BufReader::new(stream);
        let mut buffer = Vec::new();
        loop {
            buffer.clear();
            match reader.read_until(b'\n', &mut buffer).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let text =
                        decode(buffer.strip_suffix(b"\n").unwrap_or(&buffer));
                    line(&instance_id, text, error);
                }
            }
        }
    })
}

fn full_forge_version(game_version: &str, version: &str) -> String {
    if version.starts_with(&format!("{game_version}-")) {
        version.to_owned()
    } else {
        format!("{game_version}-{version}")
    }
}

/// Finds how a Forge/NeoForge server should be started after its installer ran.
async fn detect_forge_target(
    dir: &Path,
    version: &str,
) -> anyhow::Result<LaunchTarget> {
    let args_name = if cfg!(windows) {
        "win_args.txt"
    } else {
        "unix_args.txt"
    };
    let mut candidates = Vec::new();
    let libraries = dir.join("libraries");
    if tokio::fs::try_exists(&libraries).await? {
        let mut stack = vec![libraries];
        while let Some(folder) = stack.pop() {
            let mut entries = tokio::fs::read_dir(&folder).await?;
            while let Some(entry) = entries.next_entry().await? {
                let path = entry.path();
                if entry.file_type().await?.is_dir() {
                    stack.push(path);
                } else if path.file_name().is_some_and(|n| n == args_name) {
                    candidates.push(path);
                }
            }
        }
    }
    candidates.sort_by_key(|p| !p.to_string_lossy().contains(version));
    if let Some(path) = candidates.first() {
        return Ok(LaunchTarget::ArgsFile(
            path.strip_prefix(dir)?.to_string_lossy().replace('\\', "/"),
        ));
    }
    let mut jars = Vec::new();
    let mut entries = tokio::fs::read_dir(dir).await?;
    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if (name.starts_with("forge-") || name.starts_with("neoforge-"))
            && name.ends_with(".jar")
            && !name.contains("installer")
        {
            jars.push(name);
        }
    }
    jars.sort_by_key(|n| {
        (
            !n.ends_with("-shim.jar"),
            !n.ends_with("-universal.jar"),
            n.clone(),
        )
    });
    jars.into_iter()
        .next()
        .map(LaunchTarget::Jar)
        .context("安装完成，但找不到服务器启动文件")
}

pub async fn install(instance_id: &str) -> anyhow::Result<()> {
    let result = install_inner(instance_id).await;
    if let Err(error) = &result {
        line(instance_id, format!("[gecl] {error:#}"), true);
        stage(instance_id, "failed");
    }
    result
}

async fn install_inner(instance_id: &str) -> anyhow::Result<()> {
    {
        let mut installing = INSTALLING
            .lock()
            .map_err(|_| anyhow::anyhow!("服务器状态不可用"))?;
        if !installing.insert(instance_id.to_owned()) {
            bail!("这个服务器正在安装中，请等待完成");
        }
    }
    let _guard = InstallGuard(instance_id.to_owned());
    if is_running(instance_id) {
        bail!("请先停止服务器再重新安装");
    }
    let state = State::get().await?;
    if !is_server(instance_id).await? {
        bail!("这个游戏版本不是服务器");
    }
    let context = get_instance_launch_context(instance_id, &state.pool)
        .await?
        .context("找不到这个服务器")?;
    let dir = state
        .directories
        .instances_dir()
        .join(&context.instance.path);
    tokio::fs::create_dir_all(&dir).await?;
    // Leftovers from an install that was cut off (e.g. gecl closed midway).
    let installer_dir = dir.join(".gecl-installer");
    kill_processes_using(&installer_dir).await;
    let _ = tokio::fs::remove_dir_all(&installer_dir).await;
    let set = &context.applied_content_set;
    let game_version = set.game_version.clone();

    stage(instance_id, "java");
    let java = crate::launcher::resolve_java_for_launch(&context, &state)
        .await?
        .path;

    let loader_version = if set.loader == ModLoader::Vanilla {
        None
    } else {
        let mut found = get_loader_version_from_profile(
            &game_version,
            set.loader,
            set.loader_version.as_deref(),
            &state.directories,
        )
        .await?;
        if found.is_none() {
            found = get_loader_version_from_profile(
                &game_version,
                set.loader,
                Some("stable"),
                &state.directories,
            )
            .await?;
        }
        Some(found.context("找不到可用的加载器版本")?.id)
    };

    let target = match set.loader {
        ModLoader::Vanilla | ModLoader::Fabric => {
            stage(instance_id, "server-jar");
            let (manifest, index) =
                crate::launcher::resolve_minecraft_manifest(
                    &game_version,
                    &state,
                )
                .await?;
            let info = crate::launcher::download::download_version_info(
                &state,
                &manifest.versions[index],
                None,
                None,
                None,
                None,
            )
            .await?;
            let server = info
                .downloads
                .get(&daedalus::minecraft::DownloadType::Server)
                .context("这个 Minecraft 版本没有官方服务端")?;
            download(
                instance_id,
                &server.url,
                Some(&server.sha1),
                &dir.join("server.jar"),
                &state,
            )
            .await?;
            if set.loader == ModLoader::Fabric {
                stage(instance_id, "loader");
                let installers: Vec<serde_json::Value> = serde_json::from_str(
                    &fetch_text(
                        "https://meta.fabricmc.net/v2/versions/installer",
                        &state,
                    )
                    .await?,
                )?;
                let installer = installers
                    .iter()
                    .find(|v| v["stable"].as_bool() == Some(true))
                    .or(installers.first())
                    .and_then(|v| v["version"].as_str())
                    .context("无法获取 Fabric 安装器版本")?;
                let loader =
                    loader_version.as_deref().context("缺少 Fabric 版本")?;
                download(
					instance_id,
					&format!("https://meta.fabricmc.net/v2/versions/loader/{game_version}/{loader}/{installer}/server/jar"),
					None,
					&dir.join("fabric-server-launch.jar"),
					&state,
				)
				.await?;
                LaunchTarget::Jar("fabric-server-launch.jar".into())
            } else {
                LaunchTarget::Jar("server.jar".into())
            }
        }
        ModLoader::Quilt => {
            stage(instance_id, "loader");
            let metadata = fetch_text("https://maven.quiltmc.org/repository/release/org/quiltmc/quilt-installer/maven-metadata.xml", &state).await?;
            let installer = regex::Regex::new(r"<release>([^<]+)</release>")?
                .captures(&metadata)
                .map(|c| c[1].to_owned())
                .context("无法获取 Quilt 安装器版本")?;
            let jar = installer_dir
                .join(format!("quilt-installer-{}.jar", uuid::Uuid::new_v4()));
            download(
				instance_id,
				&format!("https://maven.quiltmc.org/repository/release/org/quiltmc/quilt-installer/{installer}/quilt-installer-{installer}.jar"),
				None,
				&jar,
				&state,
			)
			.await?;
            stage(instance_id, "installer");
            let loader = loader_version.clone().context("缺少 Quilt 版本")?;
            run_installer(
                instance_id,
                &java,
                &[
                    "-jar".into(),
                    jar.to_string_lossy().into_owned(),
                    "install".into(),
                    "server".into(),
                    game_version.clone(),
                    loader,
                    "--download-server".into(),
                    format!("--install-dir={}", dir.to_string_lossy()),
                ],
                &dir,
            )
            .await?;
            LaunchTarget::Jar("quilt-server-launch.jar".into())
        }
        ModLoader::Forge | ModLoader::NeoForge => {
            stage(instance_id, "loader");
            let version = loader_version.clone().context("缺少加载器版本")?;
            let (url, wanted) = if set.loader == ModLoader::Forge {
                let full = full_forge_version(&game_version, &version);
                (
                    format!(
                        "https://maven.minecraftforge.net/net/minecraftforge/forge/{full}/forge-{full}-installer.jar"
                    ),
                    full,
                )
            } else if game_version == "1.20.1" {
                // NeoForge for 1.20.1 still used Forge's coordinates.
                let full = full_forge_version(&game_version, &version);
                (
                    format!(
                        "https://maven.neoforged.net/releases/net/neoforged/forge/{full}/forge-{full}-installer.jar"
                    ),
                    full,
                )
            } else {
                let version = version
                    .trim_start_matches(&format!("{game_version}-"))
                    .to_owned();
                (
                    format!(
                        "https://maven.neoforged.net/releases/net/neoforged/neoforge/{version}/neoforge-{version}-installer.jar"
                    ),
                    version,
                )
            };
            let jar = installer_dir
                .join(format!("installer-{}.jar", uuid::Uuid::new_v4()));
            download(instance_id, &url, None, &jar, &state).await?;
            stage(instance_id, "installer");
            run_installer(
                instance_id,
                &java,
                &[
                    "-jar".into(),
                    jar.to_string_lossy().into_owned(),
                    "--installServer".into(),
                    dir.to_string_lossy().into_owned(),
                ],
                &dir,
            )
            .await?;
            detect_forge_target(&dir, &wanted).await?
        }
    };
    let _ = tokio::fs::remove_dir_all(dir.join(".gecl-installer")).await;
    // Without this file the first start logs "Failed to load properties"; the server
    // fills in every default key itself, and the settings page can edit it before then.
    let properties = dir.join("server.properties");
    if !tokio::fs::try_exists(&properties).await? {
        tokio::fs::write(&properties, "#Minecraft server properties\n").await?;
    }
    for log in ["installer.jar.log", "installer.log"] {
        let _ = tokio::fs::remove_file(dir.join(log)).await;
    }

    let (kind, path) = match target {
        LaunchTarget::Jar(path) => ("jar", path),
        LaunchTarget::ArgsFile(path) => ("args", path),
    };
    sqlx::query("UPDATE gecl_local_servers SET installed = TRUE, launch_kind = ?, launch_target = ? WHERE instance_id = ?")
		.bind(kind)
		.bind(path)
		.bind(instance_id)
		.execute(&state.pool)
		.await?;
    // The content pages treat the instance as ready once it is installed.
    sqlx::query(
        "UPDATE instances SET install_stage = 'installed' WHERE id = ?",
    )
    .bind(instance_id)
    .execute(&state.pool)
    .await?;
    let _ = crate::event::emit::emit_instance(
        instance_id,
        crate::event::InstancePayloadType::Edited,
    )
    .await;
    stage(instance_id, "done");
    Ok(())
}

async fn eula_accepted(dir: &Path) -> bool {
    tokio::fs::read_to_string(dir.join("eula.txt"))
        .await
        .map(|text| {
            text.lines()
                .any(|l| l.trim().eq_ignore_ascii_case("eula=true"))
        })
        .unwrap_or(false)
}

/// Called only after the user agreed to the Minecraft EULA in the app.
pub async fn accept_eula(instance_id: &str) -> anyhow::Result<()> {
    let state = State::get().await?;
    let dir = instance_dir(instance_id, &state).await?;
    tokio::fs::write(
		dir.join("eula.txt"),
		"#By changing the setting below to TRUE you are indicating your agreement to the EULA (https://aka.ms/MinecraftEULA).\neula=true\n",
	)
	.await?;
    Ok(())
}

pub async fn start(instance_id: &str) -> anyhow::Result<()> {
    if is_running(instance_id) {
        return Ok(());
    }
    let state = State::get().await?;
    let row: Option<(bool, Option<String>, Option<String>)> =
		sqlx::query_as("SELECT installed, launch_kind, launch_target FROM gecl_local_servers WHERE instance_id = ?")
			.bind(instance_id)
			.fetch_optional(&state.pool)
			.await?;
    let Some((true, Some(kind), Some(target))) = row else {
        bail!("服务器尚未安装");
    };
    let context = get_instance_launch_context(instance_id, &state.pool)
        .await?
        .context("找不到这个服务器")?;
    let dir = state
        .directories
        .instances_dir()
        .join(&context.instance.path);
    if !eula_accepted(&dir).await {
        bail!("请先同意 Minecraft 最终用户许可协议");
    }
    let settings = Settings::get(&state.pool).await?;
    let java = crate::launcher::resolve_java_for_launch(&context, &state)
        .await?
        .path;
    let overrides = &context.launch_overrides;
    let memory = overrides.memory.unwrap_or(settings.memory).maximum;
    let java_args = overrides
        .extra_launch_args
        .clone()
        .unwrap_or(settings.extra_launch_args);
    let env = overrides
        .custom_env_vars
        .clone()
        .unwrap_or(settings.custom_env_vars);

    let mut command = Command::new(&java);
    command
        .arg(format!("-Xmx{memory}M"))
        .args(java_args.iter().filter(|a| !a.trim().is_empty()))
        .args(ENCODING_ARGS);
    match kind.as_str() {
        "args" => command.arg(format!("@{target}")),
        _ => command.arg("-jar").arg(&target),
    };
    command
        .arg("nogui")
        .envs(env)
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let mut child = command
        .spawn()
        .with_context(|| format!("无法启动 Java：{java}"))?;
    let stdin = child.stdin.take().context("无法连接服务器输入")?;
    let out = pump(instance_id.to_owned(), child.stdout.take(), false);
    let err = pump(instance_id.to_owned(), child.stderr.take(), true);
    let running = Arc::new(Running {
        stdin: tokio::sync::Mutex::new(stdin),
        child: tokio::sync::Mutex::new(Some(child)),
    });
    RUNNING
        .lock()
        .map_err(|_| anyhow::anyhow!("服务器状态不可用"))?
        .insert(instance_id.to_owned(), running.clone());
    publish(
        instance_id,
        ServerEvent::State {
            running: true,
            exit_code: None,
        },
    );

    let id = instance_id.to_owned();
    tokio::spawn(async move {
        let status = loop {
            let mut guard = running.child.lock().await;
            let Some(child) = guard.as_mut() else {
                break None;
            };
            match child.try_wait() {
                Ok(Some(status)) => break status.code(),
                Ok(None) => {}
                Err(_) => break None,
            }
            drop(guard);
            tokio::time::sleep(Duration::from_millis(300)).await;
        };
        let _ = tokio::join!(out, err);
        if let Ok(mut running) = RUNNING.lock() {
            running.remove(&id);
        }
        publish(
            &id,
            ServerEvent::State {
                running: false,
                exit_code: status,
            },
        );
    });
    Ok(())
}

pub async fn send(instance_id: &str, command: &str) -> anyhow::Result<()> {
    let running = RUNNING
        .lock()
        .map_err(|_| anyhow::anyhow!("服务器状态不可用"))?
        .get(instance_id)
        .cloned()
        .context("服务器没有运行")?;
    let command = command.trim_end_matches(['\r', '\n']);
    line(instance_id, format!("> {command}"), false);
    let mut stdin = running.stdin.lock().await;
    stdin.write_all(format!("{command}\n").as_bytes()).await?;
    stdin.flush().await?;
    Ok(())
}

/// Asks the server to save and stop, killing it if it does not exit in time.
pub async fn stop(instance_id: &str) -> anyhow::Result<()> {
    let Some(running) = RUNNING
        .lock()
        .ok()
        .and_then(|r| r.get(instance_id).cloned())
    else {
        return Ok(());
    };
    let _ = send(instance_id, "stop").await;
    let deadline = tokio::time::Instant::now() + STOP_TIMEOUT;
    while tokio::time::Instant::now() < deadline {
        if !is_running(instance_id) {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    kill_running(&running).await;
    Ok(())
}

async fn kill_running(running: &Running) {
    if let Some(child) = running.child.lock().await.as_mut() {
        let _ = child.kill().await;
    }
}

pub async fn kill(instance_id: &str) -> anyhow::Result<()> {
    if let Some(running) = RUNNING
        .lock()
        .ok()
        .and_then(|r| r.get(instance_id).cloned())
    {
        kill_running(&running).await;
    }
    Ok(())
}

/// Stops every running server; used when gecl exits so no server is left orphaned.
pub async fn stop_all() {
    let installers: Vec<u32> = INSTALLER_PIDS
        .lock()
        .map(|pids| pids.iter().copied().collect())
        .unwrap_or_default();
    for pid in installers {
        kill_pid(pid);
    }
    let ids: Vec<String> = RUNNING
        .lock()
        .map(|r| r.keys().cloned().collect())
        .unwrap_or_default();
    let stops = ids.iter().map(|id| stop(id));
    let _ = tokio::time::timeout(
        Duration::from_secs(20),
        futures::future::join_all(stops),
    )
    .await;
    for id in ids {
        let _ = kill(&id).await;
    }
}

fn unescape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('f') => out.push('\u{c}'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                match u32::from_str_radix(&hex, 16)
                    .ok()
                    .and_then(char::from_u32)
                {
                    Some(decoded) => out.push(decoded),
                    None => out.push_str(&hex),
                }
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

fn escape(value: &str, key: bool) -> String {
    let mut out = String::with_capacity(value.len());
    for (index, c) in value.chars().enumerate() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '=' | ':' if key => {
                out.push('\\');
                out.push(c);
            }
            ' ' if key || index == 0 => out.push_str("\\ "),
            // Older servers read the file as ISO-8859-1, so keep it ASCII.
            c if !c.is_ascii() => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            c => out.push(c),
        }
    }
    out
}

fn split_entry(line: &str) -> Option<(String, String)> {
    let mut escaped = false;
    for (index, c) in line.char_indices() {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '=' || c == ':' {
            return Some((
                unescape(line[..index].trim()),
                unescape(line[index + 1..].trim_start()),
            ));
        }
    }
    (!line.trim().is_empty()).then(|| (unescape(line.trim()), String::new()))
}

async fn read_properties(dir: &Path) -> anyhow::Result<Vec<Property>> {
    let text = match tokio::fs::read(dir.join("server.properties")).await {
        Ok(bytes) => decode(&bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Vec::new());
        }
        Err(error) => return Err(error.into()),
    };
    Ok(text
        .lines()
        .map(str::trim_start)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with('!'))
        .filter_map(split_entry)
        .map(|(key, value)| Property { key, value })
        .collect())
}

pub async fn properties(instance_id: &str) -> anyhow::Result<Vec<Property>> {
    let state = State::get().await?;
    read_properties(&instance_dir(instance_id, &state).await?).await
}

/// Rewrites server.properties, keeping its comments and the order of existing keys.
pub async fn set_properties(
    instance_id: &str,
    entries: Vec<Property>,
) -> anyhow::Result<()> {
    let state = State::get().await?;
    let dir = instance_dir(instance_id, &state).await?;
    let path = dir.join("server.properties");
    let existing = match tokio::fs::read(&path).await {
        Ok(bytes) => decode(&bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            "#Minecraft server properties\n".to_owned()
        }
        Err(error) => return Err(error.into()),
    };
    let mut remaining: Vec<Property> = entries;
    let mut out = String::new();
    for raw in existing.lines() {
        let trimmed = raw.trim_start();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with('!')
        {
            out.push_str(raw);
            out.push('\n');
            continue;
        }
        let Some((key, _)) = split_entry(trimmed) else {
            continue;
        };
        if let Some(index) = remaining.iter().position(|p| p.key == key) {
            let property = remaining.remove(index);
            out.push_str(&format!(
                "{}={}\n",
                escape(&property.key, true),
                escape(&property.value, false)
            ));
        }
    }
    for property in remaining.into_iter().filter(|p| !p.key.trim().is_empty()) {
        out.push_str(&format!(
            "{}={}\n",
            escape(property.key.trim(), true),
            escape(&property.value, false)
        ));
    }
    let partial = path.with_extension("properties.part");
    tokio::fs::write(&partial, out).await?;
    tokio::fs::rename(&partial, &path).await?;
    Ok(())
}

/// The machine's LAN address, so friends on the same network can join.
pub fn lan_address() -> Option<String> {
    #[cfg(windows)]
    if let Some(address) = gateway_adapter_address() {
        return Some(address.to_string());
    }
    fallback_lan_address()
}

/// The private IPv4 of a connected adapter that has a default gateway, i.e. the real
/// network card; VMware/WSL/Hyper-V adapters have no gateway and proxy TUNs aren't private.
#[cfg(windows)]
fn gateway_adapter_address() -> Option<std::net::Ipv4Addr> {
    use std::net::IpAddr;
    ipconfig::get_adapters()
        .ok()?
        .iter()
        .filter(|adapter| {
            adapter.oper_status() == ipconfig::OperStatus::IfOperStatusUp
                && adapter.gateways().iter().any(IpAddr::is_ipv4)
        })
        .flat_map(|adapter| adapter.ip_addresses().to_vec())
        .filter_map(|address| match address {
            IpAddr::V4(address) if address.is_private() => Some(address),
            _ => None,
        })
        .min_by_key(lan_preference)
}

fn fallback_lan_address() -> Option<String> {
    use std::net::{IpAddr, Ipv4Addr, ToSocketAddrs};
    // The routed interface is right on a plain network, but proxy/VPN adapters
    // (e.g. a TUN on 198.18.0.0/15) take the route, so only trust a private address.
    let routed =
        std::net::UdpSocket::bind("0.0.0.0:0")
            .ok()
            .and_then(|socket| {
                socket.connect("192.168.0.1:9").ok()?;
                match socket.local_addr().ok()?.ip() {
                    IpAddr::V4(address) => Some(address),
                    IpAddr::V6(_) => None,
                }
            });
    if let Some(address) = routed.filter(Ipv4Addr::is_private) {
        return Some(address.to_string());
    }
    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()?;
    (host.as_str(), 0)
        .to_socket_addrs()
        .ok()?
        .filter_map(|address| match address.ip() {
            IpAddr::V4(address) if address.is_private() => Some(address),
            _ => None,
        })
        .min_by_key(lan_preference)
        .map(|address| address.to_string())
}

/// Home routers mostly hand out 192.168.x.x; 172.16/12 is often a virtual switch.
fn lan_preference(address: &std::net::Ipv4Addr) -> u8 {
    match address.octets() {
        [192, 168, ..] => 0,
        [10, ..] => 1,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn properties_round_trip_non_ascii_and_separators() {
        let motd = "我的服务器: a=b";
        let line = format!("motd={}", escape(motd, false));
        assert!(line.is_ascii());
        assert_eq!(split_entry(&line), Some(("motd".into(), motd.into())));
        assert_eq!(
            split_entry("level-seed="),
            Some(("level-seed".into(), String::new()))
        );
        assert_eq!(split_entry("a\\:b=c"), Some(("a:b".into(), "c".into())));
    }

    #[test]
    fn forge_versions_are_normalized() {
        assert_eq!(full_forge_version("1.20.1", "47.3.0"), "1.20.1-47.3.0");
        assert_eq!(
            full_forge_version("1.20.1", "1.20.1-47.3.0"),
            "1.20.1-47.3.0"
        );
    }

    #[test]
    fn console_decodes_gbk_fallback() {
        assert_eq!(decode("服务器".as_bytes()), "服务器");
        let (gbk, _, _) = encoding_rs::GBK.encode("服务器");
        assert_eq!(decode(&gbk), "服务器");
    }
}
