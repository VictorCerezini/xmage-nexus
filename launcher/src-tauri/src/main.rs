#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use nexus_launcher::{claude_sign_in, current_target, extract, fetch, layout, manifest::ComponentsManifest};
use serde::Serialize;
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::UpdaterExt;

const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/VictorCerezini/xmage-nexus/releases/latest/download/components-manifest.json";

#[derive(Clone, Serialize)]
struct StateEvent {
    state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    component: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

#[derive(Clone, Serialize)]
struct ProgressEvent {
    component: String,
    done: u64,
    total: Option<u64>,
}

#[derive(Debug, serde::Deserialize)]
struct ContractServer {
    #[serde(rename = "mainClass")]
    main_class: String,
    #[serde(rename = "systemProperties", default)]
    system_properties: HashMap<String, String>,
    #[serde(rename = "addOpens", default)]
    add_opens: Vec<String>,
    classpath: Vec<String>,
    #[serde(default)]
    port: u16,
}

#[derive(Debug, serde::Deserialize)]
struct ContractProxy {
    #[serde(rename = "mainClass")]
    main_class: String,
    jar: String,
    #[serde(rename = "addOpens", default)]
    add_opens: Vec<String>,
    #[serde(rename = "wsPort", default = "default_ws")]
    ws_port: u16,
    #[serde(rename = "httpPort", default = "default_http")]
    http_port: u16,
}

#[derive(Debug, serde::Deserialize)]
struct Contract {
    server: ContractServer,
    proxy: ContractProxy,
    /// Second proxy flavor (XDHS): same web UI, different port and card DB.
    #[serde(rename = "proxyXdhs", default)]
    proxy_xdhs: Option<ContractProxy>,
}

fn default_ws() -> u16 {
    8787
}

fn default_http() -> u16 {
    8788
}

/// The proxy friends open in their browser (http://<host address>:8778). Not in the contract:
/// the launcher alone decides to run it, from the same proxy component.
const FRIENDS_WS_PORT: u16 = 8777;
const FRIENDS_HTTP_PORT: u16 = 8778;

struct Processes {
    server: Mutex<Option<Child>>,
    proxy: Mutex<Option<Child>>,
    proxy_xdhs: Mutex<Option<Child>>,
    proxy_friends: Mutex<Option<Child>>,
}

/// Whether closing the main window asks first. The web app turns it on once it can ask (its own
/// confirm dialog); until then, or if the page never loaded, the close button closes at once.
struct CloseGuard {
    armed: AtomicBool,
}

/// The DOM event the main window's web app answers by asking whether to close.
const CLOSE_REQUESTED_JS: &str = "window.dispatchEvent(new Event('nexus-close-requested'))";

struct Bootstrap {
    running: Mutex<bool>,
    skip_update: Mutex<bool>,
    last_state: Mutex<StateEvent>,
}

impl Bootstrap {
    fn initial() -> Self {
        Bootstrap {
            running: Mutex::new(false),
            skip_update: Mutex::new(false),
            last_state: Mutex::new(StateEvent {
                state: "checking-update".to_string(),
                component: None,
                message: None,
            }),
        }
    }
}

fn bootstrap_clock() -> std::time::Instant {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    *START.get_or_init(std::time::Instant::now)
}

fn emit_state(app: &AppHandle, state: &str, component: Option<&str>, message: Option<String>) {
    let event = StateEvent {
        state: state.to_string(),
        component: component.map(|s| s.to_string()),
        message,
    };
    eprintln!(
        "[bootstrap] +{:?} state={} component={}",
        bootstrap_clock().elapsed(),
        event.state,
        event.component.as_deref().unwrap_or("-"),
    );
    if let Some(bootstrap) = app.try_state::<Bootstrap>() {
        *bootstrap
            .last_state
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = event.clone();
    }
    append_bootstrap_log(app, &event);
    if let Err(e) = app.emit("bootstrap://state", event) {
        eprintln!("[bootstrap] emit failed: {e}");
    }
}

fn append_bootstrap_log(app: &AppHandle, event: &StateEvent) {
    let dir = data_root(app).join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("bootstrap.log"))
    {
        let _ = writeln!(
            f,
            "[+{:?}] state={} component={} message={}",
            bootstrap_clock().elapsed(),
            event.state,
            event.component.as_deref().unwrap_or("-"),
            event.message.as_deref().unwrap_or("-"),
        );
    }
}

fn data_root(app: &AppHandle) -> PathBuf {
    if let Ok(dir) = std::env::var("NEXUS_DATA_DIR") {
        return PathBuf::from(dir);
    }
    app.path()
        .app_local_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("xmage-nexus"))
}

fn manifest_spec() -> String {
    std::env::var("NEXUS_MANIFEST").unwrap_or_else(|_| DEFAULT_MANIFEST_URL.to_string())
}

fn fetch_manifest() -> Option<ComponentsManifest> {
    fetch::download_text(&manifest_spec(), Duration::from_secs(20))
        .ok()
        .and_then(|text| ComponentsManifest::parse(&text).ok())
}

fn target_tag() -> String {
    std::env::var("NEXUS_TARGET").unwrap_or_else(|_| current_target())
}

fn installed_release(paths: &layout::Paths) -> Option<String> {
    let entries = std::fs::read_dir(&paths.components).ok()?;
    let mut releases: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().join(layout::INSTALLED_MARKER).is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    newest_release(releases)
}

/// Release folders are versions: compare their numbers, since as text
/// "0.7.9" sorts after "0.7.10".
fn newest_release(mut releases: Vec<String>) -> Option<String> {
    releases.sort_by(|a, b| release_key(a).cmp(&release_key(b)).then_with(|| a.cmp(b)));
    releases.pop()
}

fn release_key(release: &str) -> Vec<(u64, String)> {
    release
        .split(['.', '-'])
        .map(|part| {
            let digits = part.chars().take_while(|c| c.is_ascii_digit()).count();
            (part[..digits].parse().unwrap_or(0), part[digits..].to_string())
        })
        .collect()
}

fn wait_log(path: &Path, marker: &str, secs: u64) -> bool {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        // Windows JUL logs "INFORMACIÓN" in the ANSI codepage: read_to_string
        // fails on the whole file and the marker would never be seen.
        if let Ok(bytes) = std::fs::read(path) {
            if String::from_utf8_lossy(&bytes).contains(marker) {
                return true;
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    false
}

fn port_in_use(port: u16) -> bool {
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
    TcpStream::connect_timeout(&addr, Duration::from_secs(1)).is_ok()
}

fn wait_port_free(port: u16, secs: u64) {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline && port_in_use(port) {
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn child_running(slot: &Mutex<Option<Child>>) -> bool {
    if let Ok(mut guard) = slot.lock() {
        if let Some(child) = guard.as_mut() {
            return matches!(child.try_wait(), Ok(None));
        }
    }
    false
}

fn wait_port_or_exit(slot: &Mutex<Option<Child>>, port: u16, secs: u64) -> bool {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if port_in_use(port) {
            return true;
        }
        if !child_running(slot) {
            return false;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    false
}

fn hide_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn kill_all(processes: &State<Processes>) {
    for slot in [
        &processes.server,
        &processes.proxy,
        &processes.proxy_xdhs,
        &processes.proxy_friends,
    ] {
        if let Ok(mut guard) = slot.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

fn patch_seeded_port(config: &Path, port: u16) -> Result<(), String> {
    layout::set_server_port(config, port).map_err(|e| format!("config: {e}"))?;
    Ok(())
}

fn append_log(path: &Path) -> Stdio {    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map(Stdio::from)
        .unwrap_or_else(|_| Stdio::null())
}

fn rotate_log(path: &Path) {
    if path.exists() {
        let _ = std::fs::rename(path, path.with_extension("previous.log"));
    }
}

/// The server's memory limit. Java's default, a quarter of the RAM, is what a big table of
/// mad bots runs out of: the server then stops answering and the players get disconnected.
const SERVER_MAX_RAM: &str = "-XX:MaxRAMPercentage=90";

fn java_bin(jre_dir: &Path) -> PathBuf {
    if cfg!(windows) {
        jre_dir.join("bin").join("java.exe")
    } else {
        jre_dir.join("bin").join("java")
    }
}

/// Spawns a proxy flavor from its release component (`proxy` or `proxy-xdhs`).
/// Each instance gets its own workdir so their card databases never collide.
fn start_proxy(
    paths: &layout::Paths,
    java: &Path,
    release: &str,
    component: &str,
    proxy: &ContractProxy,
    log_name: &str,
    workdir: &Path,
    extra_args: &[String],
) -> Result<Child, String> {
    let jar = layout::component_dir(paths, release, component).join(&proxy.jar);
    if !jar.is_file() {
        return Err(format!("missing {}", jar.display()));
    }
    std::fs::create_dir_all(workdir).map_err(|e| format!("proxy workdir: {e}"))?;
    rotate_log(&paths.logs.join(log_name));
    let mut cmd = Command::new(java);
    for flag in &proxy.add_opens {
        cmd.arg(flag);
    }
    cmd.arg("-cp")
        .arg(&jar)
        .arg(&proxy.main_class)
        .arg("--wsPort")
        .arg(proxy.ws_port.to_string())
        .arg("--httpPort")
        .arg(proxy.http_port.to_string())
        .args(extra_args)
        .current_dir(workdir)
        .stdout(append_log(&paths.logs.join(log_name)))
        .stderr(append_log(&paths.logs.join(log_name)));
    hide_console(&mut cmd);
    cmd.spawn().map_err(|e| format!("proxy: {e}"))
}

/// Copies the game page the app carries out to a folder (once per build) and starts the proxy
/// friends join from the main proxy component, on its own ports, workdir and card database.
fn start_friends_proxy(
    app: &AppHandle,
    paths: &layout::Paths,
    java: &Path,
    release: &str,
    contract: &Contract,
) -> Result<Child, String> {
    let web = layout::friends_web_dir(paths);
    let resolver = app.asset_resolver();
    let index = resolver
        .get("index.html".to_string())
        .ok_or("the app carries no game page")?
        .bytes;
    let version = app.package_info().version.to_string();
    if !layout::friends_page_current(&web, &version, &index) {
        let files = resolver.iter().filter_map(|(name, _)| {
            let name = name.into_owned();
            resolver.get(name.clone()).map(|asset| (name, asset.bytes))
        });
        layout::write_friends_page(&web, &version, files)
            .map_err(|e| format!("friends page: {e}"))?;
    }
    let friends = ContractProxy {
        main_class: contract.proxy.main_class.clone(),
        jar: contract.proxy.jar.clone(),
        add_opens: contract.proxy.add_opens.clone(),
        ws_port: FRIENDS_WS_PORT,
        http_port: FRIENDS_HTTP_PORT,
    };
    start_proxy(
        paths,
        java,
        release,
        "proxy",
        &friends,
        "proxy-friends.log",
        &paths.root.join("proxy-friends"),
        &layout::friends_proxy_args(&web, contract.server.port),
    )
}

fn run_bootstrap(app: AppHandle) {
    let running = app.state::<Bootstrap>();
    {
        let mut guard = running.running.lock().unwrap_or_else(|e| e.into_inner());
        if *guard {
            return;
        }
        *guard = true;
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| bootstrap_or_update(&app)))
        .map_err(|_| {
            format!(
                "ERR_INTERNAL|{}",
                data_root(&app).join("logs").display()
            )
        })
        .and_then(|r| r);
    *running.running.lock().unwrap_or_else(|e| e.into_inner()) = false;
    if let Err(message) = result {
        eprintln!("bootstrap failed: {message}");
        emit_state(&app, "error", None, Some(error_code(&message)));
    }
}

/// Maps known user-facing bootstrap failures to stable codes the splash
/// screen translates to the active language. Unknown (technical) errors
/// pass through verbatim as a safe fallback.
fn error_code(message: &str) -> String {
    if message.starts_with("esta versión solo es compatible") {
        return "ERR_MAC_INTEL".to_string();
    }
    if message.starts_with("actualización: ") {
        return format!("ERR_UPDATE_FAILED|{}", message["actualización: ".len()..].trim());
    }
    match message {
        "plataforma no soportada por el instalador" => "ERR_PLATFORM".to_string(),
        "no connection and no downloaded components yet" => "ERR_OFFLINE".to_string(),
        "downloaded runtime is incomplete" => "ERR_INCOMPLETE".to_string(),
        "ya no hay actualización disponible" => "ERR_NO_UPDATE".to_string(),
        _ => message.to_string(),
    }
}

fn bootstrap_or_update(app: &AppHandle) -> Result<(), String> {
    let skip = *app.state::<Bootstrap>().skip_update.lock().unwrap();
    emit_state(app, "checking", None, None);
    let remote = fetch_manifest();
    if !skip {
        // every start: a daily check left a new release unseen for up to a day, and one small
        // file from the release is all it costs
        if let Some(info) = check_for_update(app)? {
            emit_state(app, "update-available", Some("app"), Some(info));
            return Ok(());
        }
    }
    bootstrap(app, remote)
}

fn check_for_update(app: &AppHandle) -> Result<Option<String>, String> {
    emit_state(app, "checking-update", None, None);
    let result = tauri::async_runtime::block_on(async {
        tokio::time::timeout(Duration::from_secs(12), async {
            app.updater_builder()
                .timeout(Duration::from_secs(8))
                .build()
                .map_err(|e| e.to_string())?
                .check()
                .await
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|_| "update check exceeded hard timeout".to_string())?
    });
    match result {
        Ok(Some(update)) => Ok(Some(format!(
            "{}|{}",
            update.version,
            update.body.clone().unwrap_or_default()
        ))),
        Ok(None) => Ok(None),
        Err(e) => {
            eprintln!("update check failed, continuing offline-capable bootstrap: {e}");
            Ok(None)
        }
    }
}

fn bootstrap(app: &AppHandle, remote: Option<ComponentsManifest>) -> Result<(), String> {
    let processes = app.state::<Processes>();
    kill_all(&processes);
    emit_state(app, "checking", None, None);

    let paths = layout::resolve(&data_root(app));
    std::fs::create_dir_all(&paths.components).map_err(|e| format!("data dir: {e}"))?;
    std::fs::create_dir_all(&paths.logs).map_err(|e| format!("logs dir: {e}"))?;
    let target = target_tag();
    if target == "mac-x64" {
        return Err(
            "esta versión solo es compatible con Apple Silicon (arm64): no hay componentes para Mac Intel"
                .to_string(),
        );
    }
    if target == "unknown" {
        return Err("plataforma no soportada por el instalador".to_string());
    }

    let release = match (&remote, installed_release(&paths)) {
        (Some(m), _) if layout::missing_components(m, &target, &paths).is_empty() => m.release.clone(),
        (Some(m), _) => {
            fetch_release(app, m, &target, &paths)?;
            m.release.clone()
        }
        (None, Some(installed)) => installed,
        (None, None) => {
            return Err("no connection and no downloaded components yet".to_string())
        }
    };

    let server_comp = layout::component_dir(&paths, &release, "server");
    let contract_text = std::fs::read_to_string(server_comp.join("version.json"))
        .map_err(|e| format!("version.json: {e}"))?;
    let mut contract: Contract =
        serde_json::from_str(&contract_text).map_err(|e| format!("contract: {e}"))?;
    if let Ok(port) = std::env::var("NEXUS_SERVER_PORT") {
        if let Ok(port) = port.parse() {
            contract.server.port = port;
        }
    }
    if let Ok(port) = std::env::var("NEXUS_WS_PORT") {
        if let Ok(port) = port.parse() {
            contract.proxy.ws_port = port;
        }
    }
    if let Ok(port) = std::env::var("NEXUS_HTTP_PORT") {
        if let Ok(port) = port.parse() {
            contract.proxy.http_port = port;
        }
    }
    let java = java_bin(&layout::component_dir(&paths, &release, "jre"));
    if !java.is_file() {
        return Err("downloaded runtime is incomplete".to_string());
    }
    layout::seed_server_data(&server_comp, &layout::server_data_dir(&paths))
        .map_err(|e| format!("seed: {e}"))?;
    patch_seeded_port(
        &layout::server_data_dir(&paths).join("config").join("config.xml"),
        contract.server.port,
    )?;

    emit_state(app, "starting-server", None, None);
    rotate_log(&paths.logs.join("server.log"));
    if port_in_use(contract.server.port) {
        wait_port_free(contract.server.port, 15);
    }
    if port_in_use(contract.server.port) {
        return Err(format!("ERR_SERVER_START|{}", paths.logs.display()));
    }
    let sep = if cfg!(windows) { ";" } else { ":" };
    let classpath: Vec<String> = contract
        .server
        .classpath
        .iter()
        .map(|e| {
            let p = Path::new(e);
            if p.is_absolute() {
                e.clone()
            } else {
                server_comp.join(p).display().to_string()
            }
        })
        .collect();
    let server_data = layout::server_data_dir(&paths);
    let log_config = server_data.join("config").join("log4j.properties");
    layout::write_server_log_config(&log_config, &paths.logs.join("mageserver.log"))
        .map_err(|e| format!("log config: {e}"))?;
    // The server's built-in settings wrote here without a size limit; nothing writes it any more.
    let _ = std::fs::remove_file(server_data.join("mageserver.log"));
    let mut server_cmd = Command::new(&java);
    server_cmd.arg(SERVER_MAX_RAM);
    server_cmd.arg(format!(
        "-Dlog4j.configuration={}",
        layout::file_url(&log_config)
    ));
    for (k, v) in &contract.server.system_properties {
        server_cmd.arg(format!("-D{k}={v}"));
    }
    for flag in &contract.server.add_opens {
        server_cmd.arg(flag);
    }
    server_cmd
        .arg("-cp")
        .arg(classpath.join(sep))
        .arg(&contract.server.main_class)
        .current_dir(layout::server_data_dir(&paths))
        .stdout(append_log(&paths.logs.join("server.log")))
        .stderr(append_log(&paths.logs.join("server.log")));
    hide_console(&mut server_cmd);
    let server_child = server_cmd.spawn().map_err(|e| format!("server: {e}"))?;
    *processes.server.lock().unwrap() = Some(server_child);
    if !wait_port_or_exit(&processes.server, contract.server.port, 240) {
        kill_all(&processes);
        wait_port_free(contract.server.port, 10);
        return Err(format!("ERR_SERVER_START|{}", paths.logs.display()));
    }

    emit_state(app, "starting-proxy", None, None);
    let llm_args = layout::llm_proxy_args(&paths, &release).unwrap_or_else(|e| {
        eprintln!("[bootstrap] model seats unavailable: {e} (continuing)");
        Vec::new()
    });
    let proxy_child = start_proxy(
        &paths,
        &java,
        &release,
        "proxy",
        &contract.proxy,
        "proxy.log",
        &paths.root,
        &llm_args,
    )?;
    *processes.proxy.lock().unwrap() = Some(proxy_child);

    // Second proxy flavor (XDHS server). Best-effort: a missing or broken
    // component must not brick local/beta play.
    let mut xdhs_http_port: Option<u16> = None;
    if let Some(xdhs) = contract.proxy_xdhs.as_ref() {
        match start_proxy(
            &paths,
            &java,
            &release,
            "proxy-xdhs",
            xdhs,
            "proxy-xdhs.log",
            &paths.root.join("proxy-xdhs"),
            &[],
        ) {
            Ok(child) => {
                *processes.proxy_xdhs.lock().unwrap() = Some(child);
                xdhs_http_port = Some(xdhs.http_port);
            }
            Err(e) => eprintln!("[bootstrap] proxy-xdhs unavailable: {e} (continuing)"),
        }
    }

    // The proxy friends open in their browser, only while hosting. Best-effort like XDHS, and
    // nothing waits for it: its first card database must not hold up the host's own window.
    if layout::server_open_to_network(
        &layout::server_data_dir(&paths)
            .join("config")
            .join("config.xml"),
    ) {
        match start_friends_proxy(app, &paths, &java, &release, &contract) {
            Ok(child) => *processes.proxy_friends.lock().unwrap() = Some(child),
            Err(e) => eprintln!("[bootstrap] friends proxy unavailable: {e} (continuing)"),
        }
    }

    if !wait_port_or_exit(&processes.proxy, contract.proxy.http_port, 120) {
        kill_all(&processes);
        return Err(format!("ERR_PROXY_START|{}", paths.logs.display()));
    }
    let mut xdhs_started = xdhs_http_port.is_some();
    if let Some(port) = xdhs_http_port {
        if !wait_port_or_exit(&processes.proxy_xdhs, port, 120) {
            eprintln!("[bootstrap] proxy-xdhs did not open its http port (continuing)");
            xdhs_started = false;
        }
    }

    emit_state(app, "warming", None, None);
    if !wait_log(&paths.logs.join("proxy.log"), "card db READY", 600) {
        kill_all(&processes);
        return Err(format!("ERR_WARMING|{}", paths.logs.display()));
    }
    if xdhs_started && !wait_log(&paths.logs.join("proxy-xdhs.log"), "card db READY", 600) {
        eprintln!("[bootstrap] proxy-xdhs card db did not finish warming (continuing)");
    }

    emit_state(app, "ready", None, None);
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.set_focus();
    }
    if let Some(splash) = app.get_webview_window("splash") {
        let _ = splash.close();
    }
    // the release folders earlier updates left behind (about 0.7 GB each); deleting one takes
    // seconds, so only now that everything runs from this release, and off the start path
    let cleanup_paths = paths.clone();
    let keep = release.clone();
    std::thread::spawn(move || {
        let removed = layout::remove_other_releases(&cleanup_paths, &keep);
        if removed > 0 {
            eprintln!("[bootstrap] removed {removed} old component release folder(s), kept {keep}");
        }
    });
    Ok(())
}

fn fetch_release(
    app: &AppHandle,
    manifest: &ComponentsManifest,
    target: &str,
    paths: &layout::Paths,
) -> Result<(), String> {
    for name in layout::missing_components(manifest, target, paths) {
        let file = manifest
            .get(&name, target)
            .ok_or_else(|| format!("no {name} for {target}"))?;
        emit_state(app, "downloading", Some(&name), None);
        let archive = layout::component_archive(paths, &manifest.release, &name);
        let component = name.clone();
        let handle = app.clone();
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        let mut progress = |done: u64, total: Option<u64>| {
            if last_emit.elapsed() >= Duration::from_millis(200)
                || total.is_some_and(|t| done >= t)
            {
                last_emit = Instant::now();
                let _ = handle.emit(
                    "bootstrap://progress",
                    ProgressEvent {
                        component: component.clone(),
                        done,
                        total,
                    },
                );
            }
        };
        fetch::download(&file.url, &archive, &mut progress)
            .map_err(|e| format!("download {name}: {e}"))?;
        emit_state(app, "verifying", Some(&name), None);
        if let Err(e) = fetch::verify(&archive, &file.sha256) {
            let _ = std::fs::remove_file(&archive);
            return Err(format!("verify {name}: {e}"));
        }
        emit_state(app, "extracting", Some(&name), None);
        extract::extract_tar_gz(&archive, &layout::component_dir(paths, &manifest.release, &name))
            .map_err(|e| format!("extract {name}: {e}"))?;
    }
    layout::mark_installed(paths, &manifest.release).map_err(|e| format!("mark: {e}"))?;
    Ok(())
}

#[tauri::command]
fn bootstrap_status(app: AppHandle) -> StateEvent {
    app.state::<Bootstrap>()
        .last_state
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

#[tauri::command]
fn splash_ready(app: AppHandle) {
    std::thread::spawn(move || run_bootstrap(app));
}

#[tauri::command]
fn retry_bootstrap(app: AppHandle) {
    *app.state::<Bootstrap>().skip_update.lock().unwrap() = false;
    std::thread::spawn(move || run_bootstrap(app));
}

#[tauri::command]
fn skip_update(app: AppHandle) {
    *app.state::<Bootstrap>().skip_update.lock().unwrap() = true;
    std::thread::spawn(move || run_bootstrap(app));
}

#[tauri::command]
fn apply_update(app: AppHandle) {
    std::thread::spawn(move || {
        emit_state(&app, "update-downloading", Some("app"), None);
        let result = tauri::async_runtime::block_on(async {
            let update = app
                .updater_builder()
                .timeout(Duration::from_secs(30))
                .build()
                .map_err(|e| e.to_string())?
                .check()
                .await
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "ya no hay actualización disponible".to_string())?;
            let handle = app.clone();
            let bytes = update
                .download(
                    move |chunk, total| {
                        let _ = handle.emit(
                            "bootstrap://progress",
                            ProgressEvent {
                                component: "app".to_string(),
                                done: chunk as u64,
                                total,
                            },
                        );
                    },
                    || {},
                )
                .await
                .map_err(|e| e.to_string())?;
            update.install(&bytes).map_err(|e| e.to_string())?;
            app.restart();
            #[allow(unreachable_code)]
            Ok::<(), String>(())
        });
        if let Err(message) = result {
            emit_state(
                &app,
                "error",
                None,
                Some(error_code(&format!("actualización: {message}"))),
            );
        }
    });
}

/// LBY-33: the Create Table screen's "Sign in" for Claude. Opens a window that signs `program` (the
/// Claude Code the model service found) in with the Claude subscription, the way model seats run it.
#[tauri::command]
fn open_claude_sign_in(program: String) -> Result<(), String> {
    let program = claude_sign_in::claude_program(&program)?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("cmd.exe");
        cmd.raw_arg(claude_sign_in::start_command_line())
            .env(claude_sign_in::PROGRAM_ENV, &program);
        for name in claude_sign_in::DROPPED_ENV {
            cmd.env_remove(name);
        }
        // cmd's own window stays hidden; `start` gives PowerShell a window of its own
        hide_console(&mut cmd);
        cmd.spawn().map(|_| ()).map_err(|e| format!("sign-in window: {e}"))
    }
    #[cfg(not(windows))]
    {
        let _ = program;
        Err("the Claude sign-in window opens only on Windows".into())
    }
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    // already answered: the windows closing on the way out don't ask again
    app.state::<CloseGuard>().armed.store(false, Ordering::SeqCst);
    kill_all(&app.state::<Processes>());
    app.exit(0);
}

/// The web app can ask before the main window closes: from now on its close button asks first.
#[tauri::command]
fn ask_before_close(app: AppHandle) {
    app.state::<CloseGuard>().armed.store(true, Ordering::SeqCst);
}

/// The idle time limits the tray offers, in seconds: how long a player with a pending decision
/// may do nothing before the server concedes the game for them. The server's own default is 600.
const IDLE_LIMITS: [(u32, &str); 5] = [
    (600, "10 minutes"),
    (1200, "20 minutes"),
    (1800, "30 minutes"),
    (3600, "1 hour"),
    (7200, "2 hours"),
];

fn server_config(app: &AppHandle) -> PathBuf {
    layout::server_data_dir(&layout::resolve(&data_root(app)))
        .join("config")
        .join("config.xml")
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
    use tauri::tray::TrayIconBuilder;
    use tauri_plugin_autostart::ManagerExt;

    let autostart = CheckMenuItemBuilder::new("Launch at login")
        .id("autostart")
        .checked(app.autolaunch().is_enabled().unwrap_or(false))
        .build(app)?;
    // Hosting's tables use this machine's server, so the limit applies to everyone at them.
    let idle_now = layout::server_idle_seconds(&server_config(app));
    let mut idle_items = Vec::new();
    let mut idle_menu = SubmenuBuilder::new(app, "Idle time limit");
    for (seconds, label) in IDLE_LIMITS {
        let item = CheckMenuItemBuilder::new(label)
            .id(format!("idle-{seconds}"))
            .checked(idle_now == Some(seconds))
            .build(app)?;
        idle_menu = idle_menu.item(&item);
        idle_items.push((seconds, item));
    }
    let idle_menu = idle_menu
        .separator()
        .item(
            &MenuItemBuilder::new("Takes effect after Restart")
                .enabled(false)
                .build(app)?,
        )
        .build()?;
    let menu = MenuBuilder::new(app)
        .item(&autostart)
        .item(&idle_menu)
        .item(&MenuItemBuilder::new("Open data folder").id("data").build(app)?)
        .item(&MenuItemBuilder::new("Restart").id("restart").build(app)?)
        .separator()
        .item(&MenuItemBuilder::new("Quit").id("quit").build(app)?)
        .build()?;
    TrayIconBuilder::new()
        .icon(app.default_window_icon().unwrap().clone())
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            id if id.starts_with("idle-") => {
                let wanted = id["idle-".len()..].parse::<u32>().ok();
                if let Some(seconds) = wanted {
                    if let Err(e) = layout::set_server_idle_seconds(&server_config(app), seconds) {
                        eprintln!("[tray] idle time limit not saved: {e}");
                    }
                }
                // A check item toggles itself when clicked; show what the config holds now.
                let saved = layout::server_idle_seconds(&server_config(app));
                for (seconds, item) in &idle_items {
                    let _ = item.set_checked(saved == Some(*seconds));
                }
            }
            "quit" => {
                app.state::<CloseGuard>().armed.store(false, Ordering::SeqCst);
                kill_all(&app.state::<Processes>());
                app.exit(0);
            }
            "restart" => app.restart(),
            "data" => {
                let dir = data_root(app);
                let _ = tauri_plugin_opener::reveal_item_in_dir(dir);
            }
            "autostart" => {
                let manager = app.autolaunch();
                let _ = if manager.is_enabled().unwrap_or(false) {
                    manager.disable()
                } else {
                    manager.enable()
                };
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            use tauri::tray::TrayIconEvent;
            if matches!(event, TrayIconEvent::Click { button: tauri::tray::MouseButton::Left, .. })
            {
                let app = tray.app_handle();
                if let Some(main) = app.get_webview_window("main") {
                    let _ = main.show();
                    let _ = main.set_focus();
                }
            }
        })
        .build(app)?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .manage(Processes {
            server: Mutex::new(None),
            proxy: Mutex::new(None),
            proxy_xdhs: Mutex::new(None),
            proxy_friends: Mutex::new(None),
        })
        .manage(Bootstrap::initial())
        .manage(CloseGuard {
            armed: AtomicBool::new(false),
        })
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let shown = app
                .get_webview_window("main")
                .map(|w| {
                    let _ = w.show();
                    let _ = w.set_focus();
                })
                .is_some();
            if !shown {
                if let Some(splash) = app.get_webview_window("splash") {
                    let _ = splash.set_focus();
                }
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            splash_ready,
            bootstrap_status,
            retry_bootstrap,
            apply_update,
            skip_update,
            quit_app,
            ask_before_close,
            open_claude_sign_in
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            build_tray(&handle)?;
            std::thread::spawn(move || run_bootstrap(handle));
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    // The web app asks; "Close" there quits through quit_app.
                    let asking = window.state::<CloseGuard>().armed.load(Ordering::SeqCst)
                        && window
                            .app_handle()
                            .get_webview_window("main")
                            .is_some_and(|main| main.eval(CLOSE_REQUESTED_JS).is_ok());
                    if asking {
                        api.prevent_close();
                    } else {
                        kill_all(&window.state::<Processes>());
                    }
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to run XMage Nexus");
}

#[cfg(test)]
mod tests {
    use super::{error_code, newest_release, rotate_log, wait_log, Contract};

    #[test]
    fn newest_release_compares_version_numbers_not_text() {
        let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(newest_release(names(&["0.7.9", "0.7.10", "0.5.3"])).as_deref(), Some("0.7.10"));
        assert_eq!(newest_release(names(&["0.10.0", "0.9.12"])).as_deref(), Some("0.10.0"));
        assert_eq!(newest_release(names(&["0.7.9"])).as_deref(), Some("0.7.9"));
        assert_eq!(newest_release(names(&["r1", "r2"])).as_deref(), Some("r2"));
        assert_eq!(newest_release(Vec::new()), None);
    }

    const CONTRACT_BASE: &str = r#"{
        "server": {"mainClass": "mage.server.Main", "classpath": ["lib/*"], "port": 17171},
        "proxy": {"mainClass": "org.mage.proxy.Main", "jar": "mage-proxy-1.4.63.jar", "wsPort": 8787, "httpPort": 8788}
    }"#;

    const CONTRACT_XDHS: &str = r#"{
        "server": {"mainClass": "mage.server.Main", "classpath": ["lib/*"], "port": 17171},
        "proxy": {"mainClass": "org.mage.proxy.Main", "jar": "mage-proxy-1.4.63.jar", "wsPort": 8787, "httpPort": 8788},
        "proxyXdhs": {"mainClass": "org.mage.proxy.Main", "jar": "mage-proxy-1.6.1.jar", "wsPort": 8797, "httpPort": 8798}
    }"#;

    #[test]
    fn contract_without_proxy_xdhs_is_supported() {
        let c: Contract = serde_json::from_str(CONTRACT_BASE).unwrap();
        assert_eq!(c.proxy.ws_port, 8787);
        assert!(c.proxy_xdhs.is_none());
    }

    #[test]
    fn contract_parses_proxy_xdhs() {
        let c: Contract = serde_json::from_str(CONTRACT_XDHS).unwrap();
        let xdhs = c.proxy_xdhs.unwrap();
        assert_eq!(xdhs.jar, "mage-proxy-1.6.1.jar");
        assert_eq!(xdhs.ws_port, 8797);
        assert_eq!(xdhs.http_port, 8798);
    }

    #[test]
    fn rotate_log_keeps_previous_content_out_of_the_fresh_file() {
        let dir = std::env::temp_dir().join(format!("nexus-rotate-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("proxy.log");
        std::fs::write(&log, b"card db READY in 1ms\n").unwrap();
        rotate_log(&log);
        assert!(!log.exists());
        assert!(dir.join("proxy.previous.log").exists());
        assert!(!wait_log(&log, "card db READY", 1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wait_log_matches_marker_when_log_is_not_utf8() {
        let path = std::env::temp_dir().join(format!("nexus-wait-log-{}.log", std::process::id()));
        let mut bytes = b"Sep 22, 2026 10:39:25 AM INFORMACI\xd3N: card db READY in 10137ms\n".to_vec();
        bytes.extend_from_slice(b"INFO later line\n");
        std::fs::write(&path, bytes).unwrap();
        assert!(wait_log(&path, "card db READY", 1));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn wait_log_returns_false_when_marker_is_absent() {
        let path = std::env::temp_dir().join(format!("nexus-wait-log-absent-{}.log", std::process::id()));
        std::fs::write(&path, b"proxy started\n").unwrap();
        assert!(!wait_log(&path, "card db READY", 1));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn known_errors_map_to_stable_codes() {
        assert_eq!(
            error_code("esta versión solo es compatible con Apple Silicon (arm64): no hay componentes para Mac Intel"),
            "ERR_MAC_INTEL"
        );
        assert_eq!(
            error_code("plataforma no soportada por el instalador"),
            "ERR_PLATFORM"
        );
        assert_eq!(
            error_code("no connection and no downloaded components yet"),
            "ERR_OFFLINE"
        );
        assert_eq!(
            error_code("downloaded runtime is incomplete"),
            "ERR_INCOMPLETE"
        );
        assert_eq!(
            error_code("ya no hay actualización disponible"),
            "ERR_NO_UPDATE"
        );
        assert_eq!(
            error_code("actualización: timeout"),
            "ERR_UPDATE_FAILED|timeout"
        );
    }

    #[test]
    fn unknown_errors_pass_through_verbatim() {
        assert_eq!(error_code("server: boom"), "server: boom");
    }
}
