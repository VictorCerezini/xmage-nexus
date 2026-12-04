use crate::manifest::ComponentsManifest;
use std::io;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LayoutError {
    #[error("io error: {0}")]
    Io(#[from] io::Error),
}

pub const INSTALLED_MARKER: &str = ".installed";

#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
    pub components: PathBuf,
    pub data: PathBuf,
    pub logs: PathBuf,
}

pub fn resolve(data_root: &Path) -> Paths {
    Paths {
        root: data_root.to_path_buf(),
        components: data_root.join("components"),
        data: data_root.join("data"),
        logs: data_root.join("logs"),
    }
}

pub fn release_dir(paths: &Paths, release: &str) -> PathBuf {
    paths.components.join(release)
}

pub fn is_installed(paths: &Paths, release: &str) -> bool {
    release_dir(paths, release).join(INSTALLED_MARKER).is_file()
}

pub fn mark_installed(paths: &Paths, release: &str) -> Result<(), LayoutError> {
    let dir = release_dir(paths, release);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(INSTALLED_MARKER), release)?;
    Ok(())
}

/// Release folders other than `keep`: what earlier updates left behind. Each one holds a
/// whole runtime, server and model-seat files (about 0.7 GB), and nothing ever removed them:
/// after forty updates they took 28 GB. Only folders named like a release (starting with a
/// digit); files and links are never touched.
pub fn other_releases(paths: &Paths, keep: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(&paths.components) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name != keep && name.chars().next().is_some_and(|c| c.is_ascii_digit())
        })
        .map(|e| e.path())
        .collect();
    dirs.sort();
    dirs
}

/// Deletes the release folders earlier updates left behind ([`other_releases`]). Best
/// effort: a folder a running process still holds a file of stays, and goes on a later
/// start. Returns how many folders went.
pub fn remove_other_releases(paths: &Paths, keep: &str) -> usize {
    let mut removed = 0;
    for dir in other_releases(paths, keep) {
        // the marker first: a folder left half deleted is never taken for an installed release
        let _ = std::fs::remove_file(dir.join(INSTALLED_MARKER));
        if std::fs::remove_dir_all(&dir).is_ok() {
            removed += 1;
        }
    }
    removed
}

pub fn missing_components(
    manifest: &ComponentsManifest,
    target: &str,
    paths: &Paths,
) -> Vec<String> {
    if is_installed(paths, &manifest.release) {
        return Vec::new();
    }
    manifest
        .component_names()
        .into_iter()
        .filter(|name| manifest.get(name, target).is_some())
        .collect()
}

pub fn component_archive(paths: &Paths, release: &str, component: &str) -> PathBuf {
    release_dir(paths, release).join(format!("{component}.tar.gz"))
}

pub fn component_dir(paths: &Paths, release: &str, component: &str) -> PathBuf {
    release_dir(paths, release).join(component)
}

pub fn server_data_dir(paths: &Paths) -> PathBuf {
    paths.data.join("server")
}

pub fn llm_data_dir(paths: &Paths) -> PathBuf {
    paths.data.join("llm")
}

#[derive(Debug, serde::Deserialize)]
struct LlmComponent {
    python: String,
}

pub fn llm_proxy_args(paths: &Paths, release: &str) -> Result<Vec<String>, String> {
    let component = component_dir(paths, release, "llm");
    let Ok(description) = std::fs::read_to_string(component.join("llm.json")) else {
        return Ok(Vec::new());
    };
    let llm: LlmComponent =
        serde_json::from_str(&description).map_err(|e| format!("llm.json: {e}"))?;
    let python = llm
        .python
        .split('/')
        .fold(component.clone(), |path, part| path.join(part));
    if !python.is_file() {
        return Err(format!("missing {}", python.display()));
    }
    let data = llm_data_dir(paths);
    std::fs::create_dir_all(&data).map_err(|e| format!("llm data dir: {e}"))?;
    let desktop = serde_json::json!({
        "java_home": component_dir(paths, release, "jre").display().to_string(),
        "server_dir": component_dir(paths, release, "server").display().to_string(),
    });
    std::fs::write(data.join("desktop.json"), format!("{desktop:#}\n"))
        .map_err(|e| format!("desktop.json: {e}"))?;
    Ok(vec![
        "--llm".to_string(),
        "on".to_string(),
        "--llmRoot".to_string(),
        component.display().to_string(),
        "--llmPython".to_string(),
        python.display().to_string(),
        "--llmData".to_string(),
        data.display().to_string(),
    ])
}

pub fn seed_server_data(staging_server: &Path, data_server: &Path) -> Result<(), LayoutError> {
    for sub in ["saved", "gamesHistory"] {
        std::fs::create_dir_all(data_server.join(sub))?;
    }
    let seed = staging_server.join("config");
    if seed.is_dir() {
        let dest = data_server.join("config");
        if !dest.is_dir() {
            copy_dir(&seed, &dest)?;
        }
    }
    let staging_plugins = staging_server.join("plugins");
    if staging_plugins.is_dir() {
        let dest = data_server.join("plugins");
        let _ = std::fs::remove_dir_all(&dest);
        copy_dir(&staging_plugins, &dest)?;
        match_plugin_jars(&data_server.join("config").join("config.xml"), &dest)?;
    }
    Ok(())
}

/// A plugin jar's name without its version: `mage-game-twoplayerduel-1.4.63.jar` gives
/// `mage-game-twoplayerduel`.
fn plugin_base(jar: &str) -> &str {
    let stem = jar.strip_suffix(".jar").unwrap_or(jar);
    stem.char_indices()
        .find(|&(i, c)| c == '-' && stem[i + 1..].starts_with(|d: char| d.is_ascii_digit()))
        .map_or(stem, |(i, _)| &stem[..i])
}

/// Points the config's `jar="..."` plugin names at the jars in `plugins`. The config is seeded
/// once and keeps the user's settings, but the plugins are replaced on every start and their names
/// carry the engine version: after an engine update the old names loaded no game type, and every
/// new table failed with "this.match is null". A name whose jar is there, or with no jar of the
/// same plugin, is left alone. Returns whether the file changed.
pub fn match_plugin_jars(config_xml: &Path, plugins: &Path) -> Result<bool, LayoutError> {
    if !config_xml.is_file() || !plugins.is_dir() {
        return Ok(false);
    }
    let mut installed = std::collections::HashMap::new();
    for entry in std::fs::read_dir(plugins)? {
        if let Ok(name) = entry?.file_name().into_string() {
            if name.ends_with(".jar") {
                installed.insert(plugin_base(&name).to_string(), name);
            }
        }
    }
    let text = std::fs::read_to_string(config_xml)?;
    let mut patched = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(start) = rest.find("jar=\"") {
        let value = start + 5;
        let Some(len) = rest[value..].find('"') else {
            break;
        };
        let jar = &rest[value..value + len];
        patched.push_str(&rest[..value]);
        match installed.get(plugin_base(jar)) {
            Some(found) if !plugins.join(jar).is_file() => patched.push_str(found),
            _ => patched.push_str(jar),
        }
        rest = &rest[value + len..];
    }
    patched.push_str(rest);
    if patched == text {
        return Ok(false);
    }
    replace_file(config_xml, patched.as_bytes())?;
    Ok(true)
}

/// Points the server config at `port`, the contract's. Runs on every start, so it leaves the file
/// alone when the port already matches (the usual case) and otherwise replaces it whole: a power
/// cut during a plain write left the config as zeros and the server would not start again.
/// Returns whether the file changed.
pub fn set_server_port(config_xml: &Path, port: u16) -> Result<bool, LayoutError> {
    if !config_xml.is_file() {
        return Ok(false);
    }
    let text = std::fs::read_to_string(config_xml)?;
    let Some(start) = text.find("port=\"") else {
        return Ok(false);
    };
    let digits = start + 6;
    let end = text[digits..]
        .find('"')
        .map(|i| digits + i)
        .unwrap_or(text.len());
    let wanted = port.to_string();
    if text[digits..end] == wanted {
        return Ok(false);
    }
    let mut patched = text;
    patched.replace_range(digits..end, &wanted);
    replace_file(config_xml, patched.as_bytes())?;
    Ok(true)
}

const IDLE_ATTRIBUTE: &str = "maxSecondsIdle=\"";

/// How long the server lets a player with a pending decision do nothing before it concedes the
/// game for them (`maxSecondsIdle`); None without a config or the attribute.
pub fn server_idle_seconds(config_xml: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(config_xml).ok()?;
    let digits = text.find(IDLE_ATTRIBUTE)? + IDLE_ATTRIBUTE.len();
    let end = text[digits..].find('"')? + digits;
    text[digits..end].trim().parse().ok()
}

/// Sets [`server_idle_seconds`]; the server reads it when it starts. Like [`set_server_port`] it
/// replaces the file whole and only when the value changes. Returns whether the file changed.
pub fn set_server_idle_seconds(config_xml: &Path, seconds: u32) -> Result<bool, LayoutError> {
    if !config_xml.is_file() {
        return Ok(false);
    }
    let text = std::fs::read_to_string(config_xml)?;
    let Some(start) = text.find(IDLE_ATTRIBUTE) else {
        return Ok(false);
    };
    let digits = start + IDLE_ATTRIBUTE.len();
    let end = text[digits..]
        .find('"')
        .map(|i| digits + i)
        .unwrap_or(text.len());
    let wanted = seconds.to_string();
    if text[digits..end] == wanted {
        return Ok(false);
    }
    let mut patched = text;
    patched.replace_range(digits..end, &wanted);
    replace_file(config_xml, patched.as_bytes())?;
    Ok(true)
}

/// The server's log settings (reload4j). Its built-in ones append to one `mageserver.log` forever
/// and echo every line to the console: AI simulation errors in Commander games grew that file to
/// 2 GB in ten days. These roll the file over at 10 MB, keep five old ones and log to it only, so
/// the launcher's `server.log` (the console) keeps just what the JVM itself prints.
pub fn server_log_config(log_file: &Path) -> String {
    let file = log_file.display().to_string().replace('\\', "/");
    format!(
        "log4j.rootLogger=info, logfile\n\
         log4j.logger.com.j256.ormlite=warn\n\
         log4j.logger.mage.player.ai=warn\n\
         log4j.appender.logfile=org.apache.log4j.RollingFileAppender\n\
         log4j.appender.logfile.File={file}\n\
         log4j.appender.logfile.MaxFileSize=10MB\n\
         log4j.appender.logfile.MaxBackupIndex=5\n\
         log4j.appender.logfile.append=true\n\
         log4j.appender.logfile.layout=org.apache.log4j.PatternLayout\n\
         log4j.appender.logfile.layout.ConversionPattern=%-5p %d{{yyyy-MM-dd HH:mm:ss,SSS}} %-90m =>[%t] %C{{1}}.%M %n\n"
    )
}

/// Writes [`server_log_config`] to `config`, only when it differs from what is there. Returns
/// whether the file changed.
pub fn write_server_log_config(config: &Path, log_file: &Path) -> Result<bool, LayoutError> {
    let wanted = server_log_config(log_file);
    if std::fs::read_to_string(config).is_ok_and(|text| text == wanted) {
        return Ok(false);
    }
    if let Some(dir) = config.parent() {
        std::fs::create_dir_all(dir)?;
    }
    replace_file(config, wanted.as_bytes())?;
    Ok(true)
}

/// `path` as the `file:` URL reload4j's `-Dlog4j.configuration` expects.
pub fn file_url(path: &Path) -> String {
    let text = path
        .display()
        .to_string()
        .replace('\\', "/")
        .replace('%', "%25")
        .replace(' ', "%20");
    if text.starts_with('/') {
        format!("file:{text}")
    } else {
        format!("file:/{text}")
    }
}

/// Writes `bytes` beside `path` and moves them over it once they are on disk, so `path` holds
/// either its old content or the new one, never a half-written file.
fn replace_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let tmp = path.with_file_name(name);
    {
        let mut file = std::fs::File::create(&tmp)?;
        io::Write::write_all(&mut file, bytes)?;
        file.sync_all()?;
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Where the copy of the game page that friends open in their browser lives.
pub fn friends_web_dir(paths: &Paths) -> PathBuf {
    paths.root.join("friends-web")
}

/// Hosting is on when the server config accepts other machines (`serverAddress` is not a
/// loopback address): that is the step a host takes to let friends in, so the proxy friends
/// open in a browser runs only then and a normal install opens nothing new.
pub fn server_open_to_network(config_xml: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(config_xml) else {
        return false;
    };
    let Some(start) = text.find("serverAddress=\"") else {
        return false;
    };
    let value = &text[start + 15..];
    let address = value[..value.find('"').unwrap_or(value.len())].trim();
    !matches!(address, "" | "127.0.0.1" | "localhost" | "::1")
}

/// The proxy friends reach: every address of this machine, the copied page, logins only to the
/// local server and never model seats (it gets no `--llm`, and the proxy refuses the two together).
pub fn friends_proxy_args(web_dir: &Path, server_port: u16) -> Vec<String> {
    vec![
        "--bind".to_string(),
        "0.0.0.0".to_string(),
        "--webDir".to_string(),
        web_dir.display().to_string(),
        "--friendsServer".to_string(),
        format!("127.0.0.1:{server_port}"),
    ]
}

const FRIENDS_PAGE_MARKER: &str = ".complete";

/// The copy is current when it was finished for this app version and its `index.html` (which
/// names the fingerprinted bundles) is the one the app carries.
pub fn friends_page_current(dir: &Path, version: &str, index_html: &[u8]) -> bool {
    std::fs::read_to_string(dir.join(FRIENDS_PAGE_MARKER)).is_ok_and(|v| v == version)
        && std::fs::read(dir.join("index.html")).is_ok_and(|b| b == index_html)
}

/// Writes the page files (paths as the app's bundle names them, `/assets/x.js`) into a fresh
/// `dir`. A name that would leave `dir` is skipped. The marker is written last, so a copy cut
/// short is redone on the next start.
pub fn write_friends_page(
    dir: &Path,
    version: &str,
    files: impl IntoIterator<Item = (String, Vec<u8>)>,
) -> Result<(), LayoutError> {
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }
    std::fs::create_dir_all(dir)?;
    for (name, bytes) in files {
        let parts: Vec<&str> = name.split('/').filter(|p| !p.is_empty()).collect();
        let safe = !parts.is_empty()
            && parts
                .iter()
                .all(|p| *p != "." && *p != ".." && !p.contains(['\\', ':']));
        if !safe {
            continue;
        }
        let path = parts.iter().fold(dir.to_path_buf(), |path, part| path.join(part));
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, bytes)?;
    }
    std::fs::write(dir.join(FRIENDS_PAGE_MARKER), version)?;
    Ok(())
}

fn copy_dir(src: &Path, dest: &Path) -> Result<(), LayoutError> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_manifest() -> ComponentsManifest {
        ComponentsManifest::parse(
            r#"{"schema":1,"release":"r1","xmage":"x","components":{
                "server": {"t1": {"url": "file:///s", "sha256": "aa", "bytes": 1}},
                "proxy": {"t1": {"url": "file:///p", "sha256": "bb", "bytes": 2}}}}"#,
        )
        .unwrap()
    }

    #[test]
    fn an_update_removes_the_release_folders_left_behind() {
        let dir = tempfile::tempdir().unwrap();
        let paths = resolve(dir.path());
        for release in ["0.9.14", "0.9.15", "0.9.16"] {
            mark_installed(&paths, release).unwrap();
            std::fs::create_dir_all(component_dir(&paths, release, "server").join("lib")).unwrap();
            std::fs::write(component_dir(&paths, release, "server").join("lib").join("a.jar"), b"x").unwrap();
        }
        // a download that never finished is a leftover too
        std::fs::create_dir_all(release_dir(&paths, "0.9.13").join("jre")).unwrap();
        // not a release folder, and a file: both stay
        std::fs::create_dir_all(paths.components.join("notes")).unwrap();
        std::fs::write(paths.components.join("0.9.12.tar.gz"), b"x").unwrap();

        assert_eq!(
            other_releases(&paths, "0.9.16"),
            vec![release_dir(&paths, "0.9.13"), release_dir(&paths, "0.9.14"), release_dir(&paths, "0.9.15")]
        );
        assert_eq!(remove_other_releases(&paths, "0.9.16"), 3);
        assert!(is_installed(&paths, "0.9.16"));
        assert!(component_dir(&paths, "0.9.16", "server").join("lib").join("a.jar").is_file());
        for gone in ["0.9.13", "0.9.14", "0.9.15"] {
            assert!(!release_dir(&paths, gone).exists(), "{gone} is still there");
        }
        assert!(paths.components.join("notes").is_dir());
        assert!(paths.components.join("0.9.12.tar.gz").is_file());
        assert_eq!(remove_other_releases(&paths, "0.9.16"), 0, "nothing left to remove");
    }

    #[test]
    fn removing_old_releases_without_a_components_folder_is_a_no_op() {
        let dir = tempfile::tempdir().unwrap();
        let paths = resolve(&dir.path().join("missing"));
        assert!(other_releases(&paths, "0.9.16").is_empty());
        assert_eq!(remove_other_releases(&paths, "0.9.16"), 0);
    }

    #[test]
    fn install_lifecycle() {
        let dir = tempfile::tempdir().unwrap();
        let paths = resolve(dir.path());
        let m = sample_manifest();
        assert_eq!(missing_components(&m, "t1", &paths), vec!["proxy", "server"]);
        assert_eq!(missing_components(&m, "other", &paths), Vec::<String>::new());
        mark_installed(&paths, "r1").unwrap();
        assert!(is_installed(&paths, "r1"));
        assert!(missing_components(&m, "t1", &paths).is_empty());
    }

    #[test]
    fn llm_component_turns_on_model_seats_with_the_bundled_java_and_server() {
        let dir = tempfile::tempdir().unwrap();
        let paths = resolve(dir.path());
        assert!(llm_proxy_args(&paths, "r1").unwrap().is_empty());
        let component = component_dir(&paths, "r1", "llm");
        std::fs::create_dir_all(component.join("python")).unwrap();
        std::fs::write(
            component.join("llm.json"),
            r#"{"python": "python/python.exe", "bridge": {}}"#,
        )
        .unwrap();
        assert!(llm_proxy_args(&paths, "r1")
            .unwrap_err()
            .contains("python.exe"));
        let python = component.join("python").join("python.exe");
        std::fs::write(&python, "").unwrap();
        let data = llm_data_dir(&paths);
        assert_eq!(
            llm_proxy_args(&paths, "r1").unwrap(),
            vec![
                "--llm".to_string(),
                "on".to_string(),
                "--llmRoot".to_string(),
                component.display().to_string(),
                "--llmPython".to_string(),
                python.display().to_string(),
                "--llmData".to_string(),
                data.display().to_string(),
            ]
        );
        let text = std::fs::read_to_string(data.join("desktop.json")).unwrap();
        let desktop: serde_json::Value = serde_json::from_str(&text).unwrap();
        let jre = component_dir(&paths, "r1", "jre");
        let server = component_dir(&paths, "r1", "server");
        assert_eq!(desktop["java_home"], jre.display().to_string());
        assert_eq!(desktop["server_dir"], server.display().to_string());
    }

    #[test]
    fn seeds_config_once_and_creates_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path().join("staging");
        std::fs::create_dir_all(staging.join("config")).unwrap();
        std::fs::write(staging.join("config").join("config.xml"), "<c/>").unwrap();
        std::fs::create_dir_all(staging.join("plugins")).unwrap();
        std::fs::write(staging.join("plugins").join("p-1.jar"), "v1").unwrap();
        let data = dir.path().join("data").join("server");
        seed_server_data(&staging, &data).unwrap();
        assert!(data.join("saved").is_dir());
        assert!(data.join("gamesHistory").is_dir());
        assert_eq!(
            std::fs::read(data.join("config").join("config.xml")).unwrap(),
            b"<c/>"
        );
        assert_eq!(
            std::fs::read(data.join("plugins").join("p-1.jar")).unwrap(),
            b"v1"
        );
        std::fs::write(data.join("config").join("config.xml"), "<user/>").unwrap();
        std::fs::write(staging.join("plugins").join("p-1.jar"), "v2").unwrap();
        seed_server_data(&staging, &data).unwrap();
        assert_eq!(
            std::fs::read(data.join("config").join("config.xml")).unwrap(),
            b"<user/>"
        );
        assert_eq!(
            std::fs::read(data.join("plugins").join("p-1.jar")).unwrap(),
            b"v2"
        );
    }

    #[test]
    fn an_engine_update_points_the_kept_config_at_the_new_plugin_jars() {
        let dir = tempfile::tempdir().unwrap();
        let staging = dir.path().join("staging");
        std::fs::create_dir_all(staging.join("plugins")).unwrap();
        for jar in [
            "mage-game-twoplayerduel-1.4.63.jar",
            "mage-player-ai-mad-1.4.63.jar",
            "mage-deck-constructed-1.4.63.jar",
        ] {
            std::fs::write(staging.join("plugins").join(jar), "jar").unwrap();
        }
        let data = dir.path().join("data").join("server");
        std::fs::create_dir_all(data.join("config")).unwrap();
        let config = data.join("config").join("config.xml");
        let user = "<server serverAddress=\"26.10.20.30\" maxSecondsIdle=\"7200\"/>\r\n\
            <gameType name=\"Two Player Duel\" jar=\"mage-game-twoplayerduel-1.4.62.jar\" className=\"mage.game.TwoPlayerMatch\"/>\r\n\
            <playerType name=\"Computer - mad\" jar=\"mage-player-ai-mad-1.4.62.jar\"/>\r\n\
            <deckType name=\"Constructed - Standard\" jar=\"mage-deck-constructed-1.4.63.jar\"/>\r\n\
            <deckType name=\"Gone\" jar=\"mage-deck-gone-1.4.62.jar\"/>\r\n";
        std::fs::write(&config, user).unwrap();

        seed_server_data(&staging, &data).unwrap();
        assert_eq!(
            std::fs::read_to_string(&config).unwrap(),
            user.replace("twoplayerduel-1.4.62", "twoplayerduel-1.4.63")
                .replace("mad-1.4.62", "mad-1.4.63")
        );
        assert!(!match_plugin_jars(&config, &data.join("plugins")).unwrap());
    }

    #[test]
    fn a_plugin_name_without_its_version() {
        assert_eq!(
            plugin_base("mage-player-ai-draftbot-1.4.63.jar"),
            "mage-player-ai-draftbot"
        );
        assert_eq!(
            plugin_base("mage-game-freeforall-1.4.63-V1.jar"),
            "mage-game-freeforall"
        );
        assert_eq!(plugin_base("mage-custom.jar"), "mage-custom");
    }

    #[test]
    fn hosting_is_on_only_when_the_server_accepts_other_machines() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.xml");
        assert!(!server_open_to_network(&config));
        for (address, open) in [
            ("127.0.0.1", false),
            ("localhost", false),
            ("", false),
            ("0.0.0.0", true),
            ("26.10.20.30", true),
        ] {
            std::fs::write(
                &config,
                format!("<config>\n  <server serverAddress=\"{address}\" port=\"17171\"/>\n</config>"),
            )
            .unwrap();
            assert_eq!(server_open_to_network(&config), open, "{address}");
        }
    }

    #[test]
    fn the_server_port_is_only_written_when_it_changes() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.xml");
        assert!(!set_server_port(&config, 17171).unwrap(), "no config yet");

        let text = "<config>\r\n  <server serverAddress=\"0.0.0.0\" port=\"17171\" secondaryBindPort=\"-1\"/>\r\n</config>";
        std::fs::write(&config, text).unwrap();
        let written = std::fs::metadata(&config).unwrap().modified().unwrap();
        assert!(!set_server_port(&config, 17171).unwrap());
        assert_eq!(std::fs::read_to_string(&config).unwrap(), text);
        assert_eq!(std::fs::metadata(&config).unwrap().modified().unwrap(), written);

        assert!(set_server_port(&config, 17200).unwrap());
        assert_eq!(std::fs::read_to_string(&config).unwrap(), text.replace("17171", "17200"));
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, vec!["config.xml"], "no temporary file left behind");
    }

    #[test]
    fn the_idle_limit_is_read_and_written_without_touching_the_rest_of_the_config() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.xml");
        assert_eq!(server_idle_seconds(&config), None);
        assert!(!set_server_idle_seconds(&config, 1800).unwrap(), "no config yet");

        // The header comment names the attribute too; only the server element's value changes.
        let text = "<config>\r\n  <!-- maxSecondsIdle      - Number of seconds -->\r\n  <server port=\"17171\"\r\n            maxSecondsIdle=\"600\"\r\n            maxAiOpponents=\"15\"/>\r\n</config>";
        std::fs::write(&config, text).unwrap();
        assert_eq!(server_idle_seconds(&config), Some(600));
        assert!(!set_server_idle_seconds(&config, 600).unwrap());
        assert!(set_server_idle_seconds(&config, 3600).unwrap());
        assert_eq!(std::fs::read_to_string(&config).unwrap(), text.replace("\"600\"", "\"3600\""));
        assert_eq!(server_idle_seconds(&config), Some(3600));

        std::fs::write(&config, "<config/>").unwrap();
        assert_eq!(server_idle_seconds(&config), None);
        assert!(!set_server_idle_seconds(&config, 600).unwrap());
    }

    #[test]
    fn a_config_without_a_port_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.xml");
        std::fs::write(&config, "<config/>").unwrap();
        assert!(!set_server_port(&config, 17171).unwrap());
        assert_eq!(std::fs::read_to_string(&config).unwrap(), "<config/>");
    }

    #[test]
    fn the_server_log_rolls_over_and_is_only_rewritten_when_it_changes() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config").join("log4j.properties");
        let log_file = Path::new(r"C:\Users\Some One\logs\mageserver.log");
        assert!(write_server_log_config(&config, log_file).unwrap());
        let text = std::fs::read_to_string(&config).unwrap();
        assert!(text.contains("log4j.rootLogger=info, logfile\n"), "no console echo");
        assert!(text.contains("=org.apache.log4j.RollingFileAppender\n"));
        assert!(text.contains("MaxFileSize=10MB\n"));
        assert!(text.contains("File=C:/Users/Some One/logs/mageserver.log\n"), "{text}");
        assert!(text.contains("%d{yyyy-MM-dd HH:mm:ss,SSS}"));

        let written = std::fs::metadata(&config).unwrap().modified().unwrap();
        assert!(!write_server_log_config(&config, log_file).unwrap());
        assert_eq!(std::fs::metadata(&config).unwrap().modified().unwrap(), written);
        assert!(write_server_log_config(&config, Path::new("/home/a/logs/mageserver.log")).unwrap());
    }

    #[test]
    fn file_urls_use_forward_slashes_and_escape_spaces() {
        assert_eq!(
            file_url(Path::new(r"C:\Users\Some One\cfg\log4j.properties")),
            "file:/C:/Users/Some%20One/cfg/log4j.properties"
        );
        assert_eq!(
            file_url(Path::new("/home/a/100%/log4j.properties")),
            "file:/home/a/100%25/log4j.properties"
        );
    }

    #[test]
    fn the_friends_proxy_serves_the_page_and_logs_in_only_to_this_server() {
        let web = Path::new("C:/data/friends-web");
        assert_eq!(
            friends_proxy_args(web, 17171),
            vec![
                "--bind".to_string(),
                "0.0.0.0".to_string(),
                "--webDir".to_string(),
                web.display().to_string(),
                "--friendsServer".to_string(),
                "127.0.0.1:17171".to_string(),
            ]
        );
        assert!(!friends_proxy_args(web, 17171).iter().any(|a| a.starts_with("--llm")));
    }

    #[test]
    fn friends_page_is_copied_once_per_build_and_stays_inside_its_folder() {
        let root = tempfile::tempdir().unwrap();
        let paths = resolve(root.path());
        let dir = friends_web_dir(&paths);
        let index = b"<script src=./assets/index-a.js></script>".to_vec();
        assert!(!friends_page_current(&dir, "0.5.2", &index));
        write_friends_page(
            &dir,
            "0.5.2",
            vec![
                ("/index.html".to_string(), index.clone()),
                ("/assets/index-a.js".to_string(), b"js".to_vec()),
                ("/../escape.txt".to_string(), b"no".to_vec()),
                ("/assets/c:evil".to_string(), b"no".to_vec()),
            ],
        )
        .unwrap();
        assert_eq!(std::fs::read(dir.join("assets").join("index-a.js")).unwrap(), b"js");
        assert!(!root.path().join("escape.txt").exists());
        assert!(!dir.join("escape.txt").exists());
        assert!(friends_page_current(&dir, "0.5.2", &index));
        assert!(!friends_page_current(&dir, "0.5.3", &index), "another app version");
        assert!(!friends_page_current(&dir, "0.5.2", b"<other build>"), "another web build");

        write_friends_page(&dir, "0.5.3", vec![("/index.html".to_string(), index.clone())]).unwrap();
        assert!(!dir.join("assets").exists(), "files of the old build are gone");
    }
}
