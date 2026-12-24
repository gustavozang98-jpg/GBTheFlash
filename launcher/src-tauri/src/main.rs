#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

const NO_WINDOW: u32 = 0x08000000;
const SCHEMA: &str = include_str!("../../src/schema-f10.json");
const STARTUP_SCHEMA: &str = include_str!("../../src/schema-inicializacao.json");
#[derive(Deserialize)]
struct OptionDef {
    key: String,
    choices: Vec<String>,
}
#[derive(Deserialize)]
struct StartupDef {
    key: String,
    choices: Vec<String>,
    file: String,
}
#[derive(Default)]
struct Session {
    child: Mutex<Option<std::process::Child>>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    root: String,
    game: String,
    game_valid: bool,
    python: bool,
    runtime: bool,
    collector: bool,
    running: bool,
    settings: HashMap<String, String>,
    startup: HashMap<String, String>,
    message: String,
}

fn root() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("GBTHEFLASH_HOME") {
        return Ok(PathBuf::from(p));
    }
    std::env::current_exe()
        .map_err(|e| e.to_string())?
        .parent()
        .map(Path::to_path_buf)
        .ok_or("Pasta do launcher indisponível".into())
}
fn read_text(path: &Path) -> String {
    fs::read(path)
        .map(|v| {
            String::from_utf8_lossy(&v)
                .trim_start_matches('\u{feff}')
                .to_string()
        })
        .unwrap_or_default()
}
fn read_config(path: &Path) -> Result<String, String> {
    match fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map(|s| s.trim_start_matches('\u{feff}').to_string())
            .map_err(|e| {
                format!(
                    "Configuração com codificação inválida: {}: {e}",
                    path.display()
                )
            }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("Não foi possível ler {}: {e}", path.display())),
    }
}
fn log_tail(r: &Path, limit: u64) -> Result<String, String> {
    use std::io::{Read, Seek, SeekFrom};
    let path = r.join("logs/launcher-gbtheflash.log");
    if !path.is_file() {
        return Ok(String::new());
    }
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(limit)))
        .map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    file.read_to_end(&mut data).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&data).into_owned())
}
fn defs() -> Vec<OptionDef> {
    serde_json::from_str(SCHEMA).unwrap_or_default()
}
fn ini_values(text: &str) -> HashMap<String, String> {
    ini_values_in(text, "picture")
}
fn ini_values_in(text: &str, wanted: &str) -> HashMap<String, String> {
    let mut section = String::new();
    let mut values = HashMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_lowercase();
            continue;
        }
        if section != wanted || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            values.insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }
    values
}
fn update_ini(text: &str, changes: &HashMap<String, String>) -> String {
    update_ini_in(text, changes, "picture")
}
fn update_ini_in(text: &str, changes: &HashMap<String, String>, wanted: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut section = String::new();
    let mut found = HashMap::<String, usize>::new();
    let mut end = None;
    for (i, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            if section == wanted && end.is_none() {
                end = Some(i);
            }
            section = line[1..line.len() - 1].trim().to_lowercase();
        } else if section == wanted && !line.starts_with(';') && !line.starts_with('#') {
            if let Some((k, _)) = line.split_once('=') {
                found.insert(k.trim().to_lowercase(), i);
            }
        }
    }
    if section == wanted && end.is_none() {
        end = Some(lines.len());
    }
    for (k, v) in changes {
        if let Some(i) = found.get(k) {
            lines[*i] = format!("{k} = {v}");
        }
    }
    let mut missing: Vec<_> = changes
        .iter()
        .filter(|(k, _)| !found.contains_key(*k))
        .collect();
    missing.sort_by_key(|(k, _)| *k);
    if !missing.is_empty() {
        let mut at = match end {
            Some(i) => i,
            None => {
                if !wanted.is_empty() {
                    lines.push(format!("[{wanted}]"));
                }
                lines.len()
            }
        };
        for (k, v) in missing {
            lines.insert(at, format!("{k} = {v}"));
            at += 1;
        }
    }
    lines.join("\r\n") + "\r\n"
}
fn write_atomic(path: &Path, contents: &str) -> Result<(), String> {
    let dir = path.parent().ok_or("Caminho inválido")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let tmp = dir.join(format!(".gbtheflash-{nonce}.tmp"));
    fs::write(&tmp, contents).map_err(|e| e.to_string())?;
    if path.exists() {
        let backup = dir.join(format!(".gbtheflash-{nonce}.bak"));
        if let Err(e) = fs::copy(path, &backup) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Falha ao criar backup: {e}"));
        }
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("Falha ao salvar: {e}"));
    }
    Ok(())
}
fn comparable_path(p: &Path) -> String {
    fs::canonicalize(p)
        .unwrap_or_else(|_| p.to_path_buf())
        .to_string_lossy()
        .to_lowercase()
}
fn game_running(root: &Path, game: &str) -> Result<bool, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    let bin = comparable_path(&root.join("bin"));
    let game = if game.is_empty() {
        None
    } else {
        Some(comparable_path(Path::new(game)))
    };
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(format!(
                "Falha ao consultar processos: {}",
                std::io::Error::last_os_error()
            ));
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snapshot, &mut entry);
        if ok == 0 {
            let e = std::io::Error::last_os_error();
            CloseHandle(snapshot);
            return Err(format!("Falha ao ler processos: {e}"));
        }
        loop {
            let len = entry
                .szExeFile
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
            if [
                "gbtheflash-runtime.exe",
                "gbtheflash-runtime-admin.exe",
                "game_scarlett_master.exe",
            ]
            .contains(&name.as_str())
            {
                let process =
                    OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
                if !process.is_null() {
                    let mut buffer = vec![0u16; 32768];
                    let mut size = buffer.len() as u32;
                    let queried =
                        QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut size);
                    CloseHandle(process);
                    if queried != 0 {
                        let path =
                            PathBuf::from(String::from_utf16_lossy(&buffer[..size as usize]));
                        let same_bin = name != "game_scarlett_master.exe"
                            && path.parent().map(comparable_path).as_deref() == Some(bin.as_str());
                        let same_game = game.as_deref() == Some(comparable_path(&path).as_str());
                        if same_bin || same_game {
                            CloseHandle(snapshot);
                            return Ok(true);
                        }
                    }
                }
            }
            ok = Process32NextW(snapshot, &mut entry);
            if ok == 0 {
                let e = std::io::Error::last_os_error();
                CloseHandle(snapshot);
                return if e.raw_os_error() == Some(18) {
                    Ok(false)
                } else {
                    Err(format!("Falha ao enumerar processos: {e}"))
                };
            }
        }
    }
}
fn idle(s: &Session) -> Result<(), String> {
    let mut c = s.child.lock().map_err(|e| e.to_string())?;
    if let Some(p) = c.as_mut() {
        match p.try_wait() {
            Ok(Some(_)) => *c = None,
            Ok(None) => {
                return Err(
                    "Feche o jogo antes de gravar pelo launcher. Durante a partida, use F10."
                        .into(),
                )
            }
            Err(e) => return Err(e.to_string()),
        }
    }
    if game_running(&root()?, read_text(&root()?.join("caminho-gta.txt")).trim())? {
        return Err("O jogo está aberto. Use F10 durante a partida.".into());
    }
    Ok(())
}
fn python(r: &Path) -> Option<PathBuf> {
    let bundled = r.join("bin/python/python.exe");
    if bundled.is_file() {
        return Some(bundled);
    }
    let p = PathBuf::from(read_text(&r.join("bin/python-gbtheflash.txt")).trim());
    if p.is_file() {
        Some(p)
    } else {
        None
    }
}
fn settings_path(r: &Path) -> PathBuf {
    r.join("data/7952987A/settings.ini")
}
fn missing_runtime(r: &Path) -> Vec<&'static str> {
    [
        "bin/gbtheflash-runtime.exe",
        "bin/iniciar.py",
        "bin/perfil_f10.py",
        "bin/sessao_processos.py",
        "bin/sessao_job.py",
        "bin/runtime.sha256",
    ]
    .into_iter()
    .filter(|p| !r.join(p).is_file())
    .collect()
}
fn startup_values(r: &Path) -> HashMap<String, String> {
    let mut values = ini_values_in(&read_text(&r.join("gbtheflash.ini")), "inicializacao");
    if let Some(v) = ini_values_in(&read_text(&r.join("options.ini")), "").remove("stream_budget") {
        values.insert("stream_budget".into(), v);
    }
    values
}
#[tauri::command]
fn status(s: tauri::State<Session>) -> Result<Status, String> {
    let r = root()?;
    let mut child = s.child.lock().map_err(|e| e.to_string())?;
    let mut message = String::new();
    if let Some(p) = child.as_mut() {
        match p.try_wait() {
            Ok(Some(code)) => {
                message = format!("Sessão encerrada. Código {code}.");
                if !code.success() {
                    if let Ok(tail) = log_tail(&r, 2048) {
                        if !tail.trim().is_empty() {
                            message.push_str(" Consulte os registros. Última saída: ");
                            message.push_str(tail.trim());
                        }
                    }
                }
                *child = None;
            }
            Err(e) => {
                message = e.to_string();
                *child = None;
            }
            _ => (),
        }
    }
    let game = read_text(&r.join("caminho-gta.txt")).trim().to_string();
    let game_valid = Path::new(&game).is_file()
        && Path::new(&game)
            .file_name()
            .map(|n| {
                n.to_string_lossy()
                    .eq_ignore_ascii_case("game_scarlett_master.exe")
            })
            .unwrap_or(false);
    let missing = missing_runtime(&r);
    if !missing.is_empty() && message.is_empty() {
        message = format!("Arquivos do runtime ausentes: {}", missing.join(", "));
    }
    let running = child.is_some() || game_running(&r, &game).unwrap_or(true);
    Ok(Status {
        root: r.display().to_string(),
        game,
        game_valid,
        python: python(&r).is_some(),
        runtime: missing.is_empty(),
        collector: r.join("Auditoria/coletar.py").is_file(),
        running,
        settings: ini_values(&read_text(&settings_path(&r))),
        startup: startup_values(&r),
        message,
    })
}
#[tauri::command]
fn select_game(path: String, s: tauri::State<Session>) -> Result<(), String> {
    idle(&s)?;
    let p = PathBuf::from(&path);
    if !p.is_file()
        || !p
            .file_name()
            .map(|n| {
                n.to_string_lossy()
                    .eq_ignore_ascii_case("game_scarlett_master.exe")
            })
            .unwrap_or(false)
    {
        return Err("Selecione o arquivo game_scarlett_master.exe existente.".into());
    }
    write_atomic(&root()?.join("caminho-gta.txt"), &(path + "\r\n"))
}
#[tauri::command]
fn save_settings(
    changes: HashMap<String, String>,
    s: tauri::State<Session>,
) -> Result<HashMap<String, String>, String> {
    idle(&s)?;
    let schema = defs();
    for (k, v) in &changes {
        if !schema.iter().any(|d| d.key == *k && d.choices.contains(v)) {
            return Err(format!("Opção inválida: {k}"));
        }
    }
    let path = settings_path(&root()?);
    let text = read_config(&path)?;
    let next = update_ini(&text, &changes);
    write_atomic(&path, &next)?;
    Ok(ini_values(&next))
}
#[tauri::command]
fn save_startup(
    key: String,
    value: String,
    s: tauri::State<Session>,
) -> Result<HashMap<String, String>, String> {
    idle(&s)?;
    let schema: Vec<StartupDef> =
        serde_json::from_str(STARTUP_SCHEMA).map_err(|e| e.to_string())?;
    let def = schema
        .iter()
        .find(|d| d.key == key && d.choices.contains(&value))
        .ok_or("Opção inválida")?;
    let r = root()?;
    let (path, section) = if def.file == "options" {
        (r.join("options.ini"), "")
    } else {
        (r.join("gbtheflash.ini"), "inicializacao")
    };
    let next = update_ini_in(
        &read_config(&path)?,
        &HashMap::from([(key, value)]),
        section,
    );
    write_atomic(&path, &next)?;
    Ok(startup_values(&r))
}
#[tauri::command]
fn read_log() -> Result<String, String> {
    log_tail(&root()?, 64 * 1024)
}
#[tauri::command]
fn portgb_api(command: String, args: serde_json::Value) -> Result<serde_json::Value, String> {
    const ALLOWED: &[&str] = &[
        "status",
        "portgb_restore_preferred",
        "portgb_mod_config_get",
        "portgb_mod_config_save",
        "portgb_mods_list",
        "portgb_mods_save",
        "portgb_control_save",
        "portgb_weather_save",
        "portgb_presence_save",
        "portgb_camera_key_save",
        "portgb_saves_delete",
        "portgb_saves_import",
        "portgb_saves_create",
        "portgb_saves_select",
        "portgb_saves_backup",
    ];
    if !ALLOWED.contains(&command.as_str()) {
        return Err("Comando PortGB não permitido.".into());
    }
    let r = root()?;
    let py = python(&r).ok_or("Python do PortGB ausente.")?;
    let script = r.join("bin/launcher_api.py");
    if !script.is_file() {
        return Err("Arquivos de suporte do launcher ausentes.".into());
    }
    let encoded_args = serde_json::to_string(&args).map_err(|e| e.to_string())?;
    let output = Command::new(py)
        .args(["-I", "-S", "-B", "-X", "utf8"])
        .arg(script)
        .arg(&command)
        .arg(encoded_args)
        .current_dir(&r)
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if message.is_empty() {
            "A operação do launcher falhou.".into()
        } else {
            message
        });
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Resposta inválida do launcher: {e}"))
}
#[derive(Deserialize, Serialize)]
struct SessionInfo {
    pid: u32,
    path: String,
    visible: Option<bool>,
}
fn session_command(args: &[String]) -> Result<String, String> {
    let r = root()?;
    let py = python(&r).ok_or("Python do GBTheFlash ausente.")?;
    let output = Command::new(py)
        .args(["-I", "-S", "-B", "-X", "utf8"])
        .arg(r.join("bin/sessao_processos.py"))
        .args(args)
        .current_dir(&r)
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let text = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if text.is_empty() {
            "Não foi possível consultar a sessão.".into()
        } else {
            text
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
#[tauri::command]
fn residual_sessions() -> Result<Vec<SessionInfo>, String> {
    serde_json::from_str(&session_command(&["--listar-json".into()])?).map_err(|e| e.to_string())
}
#[tauri::command]
fn close_residual_session(pid: u32) -> Result<(), String> {
    session_command(&["--encerrar-confirmado".into(), pid.to_string()]).map(|_| ())
}
#[tauri::command]
fn launch(profile: String, no_mods: Option<bool>, s: tauri::State<Session>) -> Result<(), String> {
    if profile != "series-x" && profile != "series-s" {
        return Err("Perfil inválido".into());
    }
    idle(&s)?;
    let r = root()?;
    let game = PathBuf::from(read_text(&r.join("caminho-gta.txt")).trim());
    let missing = missing_runtime(&r);
    if !missing.is_empty() {
        return Err(format!(
            "Arquivos do runtime ausentes: {}",
            missing.join(", ")
        ));
    }
    if !game.is_file()
        || !game
            .file_name()
            .map(|n| {
                n.to_string_lossy()
                    .eq_ignore_ascii_case("game_scarlett_master.exe")
            })
            .unwrap_or(false)
    {
        return Err("Configure a pasta do GTA e confira os arquivos do runtime.".into());
    }
    let py = python(&r).ok_or("Python do gbtheflash ausente.")?;
    fs::create_dir_all(r.join("logs")).map_err(|e| e.to_string())?;
    let log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(r.join("logs/launcher-gbtheflash.log"))
        .map_err(|e| e.to_string())?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    let mut command = Command::new(py);
    command
        .args(["-I", "-S", "-B", "-X", "utf8"])
        .arg(r.join("bin/iniciar.py"))
        .arg(profile);
    if no_mods.unwrap_or(false) {
        command.arg("--sem-mods");
    }
    let child = command
        .current_dir(&r)
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(err)
        .spawn()
        .map_err(|e| e.to_string())?;
    *s.child.lock().map_err(|e| e.to_string())? = Some(child);
    Ok(())
}
#[tauri::command]
fn window_action(action: String, window: tauri::WebviewWindow) -> Result<(), String> {
    match action.as_str() {
        "minimize" => window.minimize(),
        "maximize" => {
            if window.is_maximized().unwrap_or(false) {
                window.unmaximize()
            } else {
                window.maximize()
            }
        }
        "close" => window.close(),
        _ => return Err("Ação inválida".into()),
    }
    .map_err(|e| e.to_string())
}
fn main() {
    tauri::Builder::default()
        .manage(Session::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            status,
            select_game,
            save_settings,
            save_startup,
            read_log,
            portgb_api,
            launch,
            window_action,
            residual_sessions,
            close_residual_session
        ])
        .run(tauri::generate_context!())
        .expect("GBTheFlash");
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_other_sections() {
        let changes = HashMap::from([
            ("hdr".into(), "on".into()),
            ("resolution".into(), "3840x2160".into()),
        ]);
        let out = update_ini(
            "; hello\n[picture]\nhdr = off\n[other]\nkeep = yes\n",
            &changes,
        );
        assert!(out.contains("[other]\r\nkeep = yes"));
        assert_eq!(ini_values(&out).get("hdr").unwrap(), "on");
        assert_eq!(ini_values(&out).get("resolution").unwrap(), "3840x2160");
    }
    #[test]
    fn schema_is_unique() {
        let d = defs();
        let unique: std::collections::HashSet<_> = d.iter().map(|x| &x.key).collect();
        assert!(!d.is_empty());
        assert_eq!(d.len(), unique.len());
    }
    #[test]
    fn startup_and_flat_options_are_preserved() {
        let changes = HashMap::from([("heap_compacto".into(), "false".into())]);
        let out = update_ini_in(
            "[inicializacao]\nheap_compacto = true\n[other]\nkeep = yes\n",
            &changes,
            "inicializacao",
        );
        assert_eq!(
            ini_values_in(&out, "inicializacao")
                .get("heap_compacto")
                .unwrap(),
            "false"
        );
        assert!(out.contains("[other]\r\nkeep = yes"));
        let flat = update_ini_in(
            "; options\nstream_budget = 4096\n[other]\nx = 1\n",
            &HashMap::from([("stream_budget".into(), "default".into())]),
            "",
        );
        assert_eq!(
            ini_values_in(&flat, "").get("stream_budget").unwrap(),
            "default"
        );
        assert!(flat.contains("[other]\r\nx = 1"));
    }
}
