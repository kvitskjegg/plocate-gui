//! SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::hash_map::RandomState;
use std::env;
use std::ffi::{CString, OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::io::AsRawFd;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const SYSTEM_DB: &str = "/var/lib/plocate/plocate.db";

/// One row of a result list: (type label, path).
type Row = (&'static str, OsString);

/// Process-wide configuration, computed once at start-up (the Bash globals).
struct Config {
    /// Language code from the desktop locale (LC_ALL / LC_MESSAGES / LANG / LANGUAGE).
    lang: String,
    home: PathBuf,
    data_dir: PathBuf,
    config_dir: PathBuf,
    home_db: PathBuf,
    settings_file: PathBuf,
}

static CONFIG: OnceLock<Config> = OnceLock::new();

fn cfg() -> &'static Config {
    CONFIG.get().expect("configuration is initialised in main")
}

/// Picks the string for the current language (English, Nynorsk or Bokmål).
fn trn(en: &'static str, nn: &'static str, nb: &'static str) -> &'static str {
    let lang = cfg().lang.as_str();
    if lang.starts_with("nn") {
        nn
    } else if lang.starts_with("nb") || lang.starts_with("no") {
        nb
    } else {
        en
    }
}

// ---------------------------------------------------------------------------
// Settings (plain `key=value` data, never executed)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Settings {
    last_query: String,
    last_scope: usize,
    last_mode: usize,
    last_type: usize,
    last_case: usize,
    last_limit: usize,
    last_hidden: usize,
    last_cache: usize,
}

/// Accepts a single digit in `0..=max`, otherwise leaves `slot` unchanged.
fn set_digit(slot: &mut usize, value: &str, max: u8) {
    if let [digit @ b'0'..=b'9'] = value.as_bytes() {
        let d = digit - b'0';
        if d <= max {
            *slot = usize::from(d);
        }
    }
}

fn load_settings(path: &Path) -> Settings {
    let mut s = Settings::default();
    if !is_readable(path) {
        return s;
    }
    let Ok(content) = fs::read(path) else {
        return s;
    };
    let mut lines: Vec<&[u8]> = content.split(|&b| b == b'\n').collect();
    if lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    for line in lines {
        let line = String::from_utf8_lossy(line);
        let (key, value) = match line.split_once('=') {
            Some(pair) => pair,
            None => (&*line, ""),
        };
        match key {
            "last_query" => s.last_query = value.to_string(),
            "last_scope" => set_digit(&mut s.last_scope, value, 2),
            "last_type" => set_digit(&mut s.last_type, value, 2),
            "last_mode" => set_digit(&mut s.last_mode, value, 1),
            "last_case" => set_digit(&mut s.last_case, value, 1),
            "last_hidden" => set_digit(&mut s.last_hidden, value, 1),
            "last_cache" => set_digit(&mut s.last_cache, value, 1),
            "last_limit" => set_digit(&mut s.last_limit, value, 3),
            _ => {}
        }
    }
    s
}

fn save_settings(s: &Settings) {
    let c = cfg();
    let Ok((temp, mut file)) = make_temp(&c.config_dir, "settings.") else {
        return;
    };
    let body = format!(
        "last_query={}\nlast_scope={}\nlast_mode={}\nlast_type={}\nlast_case={}\nlast_limit={}\nlast_hidden={}\nlast_cache={}\n",
        s.last_query,
        s.last_scope,
        s.last_mode,
        s.last_type,
        s.last_case,
        s.last_limit,
        s.last_hidden,
        s.last_cache
    );
    let _ = file.write_all(body.as_bytes());
    drop(file);
    let _ = fs::rename(&temp, &c.settings_file);
}

/// Equivalent of `[[ -r file ]]`.
fn is_readable(path: &Path) -> bool {
    match CString::new(path.as_os_str().as_bytes()) {
        Ok(c) => unsafe { libc::access(c.as_ptr(), libc::R_OK) == 0 },
        Err(_) => false,
    }
}

/// Equivalent of `command -v name >/dev/null`.
fn command_exists(name: &str) -> bool {
    let Some(paths) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&paths).any(|dir| {
        fs::metadata(dir.join(name))
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    })
}

fn env_nonempty(name: &str) -> Option<OsString> {
    env::var_os(name).filter(|value| !value.is_empty())
}

fn exit_code(status: ExitStatus) -> i32 {
    status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
}

/// Creates a new file `dir/<prefix><random>` with mode 0600, like `mktemp`.
fn make_temp(dir: &Path, prefix: &str) -> io::Result<(PathBuf, File)> {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let random = || RandomState::new().build_hasher().finish();
    for _ in 0..100 {
        let name: String = (0..6)
            .map(|_| ALPHABET[(random() % ALPHABET.len() as u64) as usize] as char)
            .collect();
        let path = dir.join(format!("{prefix}{name}"));
        match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(file) => return Ok((path, file)),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not create a temporary file",
    ))
}

/// Starts a program without waiting for it (like `cmd &`), reaping it later.
fn spawn_detached(program: &str, args: &[&OsStr]) {
    let spawned = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(mut child) = spawned {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

/// Writes `input` to the standard input of `program` and waits for it.
fn pipe_to(program: &str, args: &[&str], input: &OsStr) {
    let Ok(mut child) = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
    else {
        return;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    let _ = child.wait();
}

/// POSIX `dirname` for a byte-string path.
fn dirname(path: &[u8]) -> Vec<u8> {
    let mut end = path.len();
    while end > 1 && path[end - 1] == b'/' {
        end -= 1;
    }
    let trimmed = &path[..end];
    match trimmed.iter().rposition(|&b| b == b'/') {
        None => b".".to_vec(),
        Some(slash) => {
            let mut head = slash;
            while head > 0 && trimmed[head - 1] == b'/' {
                head -= 1;
            }
            if head == 0 {
                b"/".to_vec()
            } else {
                trimmed[..head].to_vec()
            }
        }
    }
}

fn has_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

/// Case folding used for "Ignore case" (Unicode-aware for valid UTF-8).
fn fold_case(input: &[u8]) -> Vec<u8> {
    match std::str::from_utf8(input) {
        Ok(text) => text.to_lowercase().into_bytes(),
        Err(_) => input.to_ascii_lowercase(),
    }
}

/// Local time as `YYYY-MM-DD HH:MM:SS` (the seconds part of `stat -c %y`).
fn local_time_string(seconds: i64) -> String {
    let t = seconds as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return String::new();
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec
    )
}

/// Size formatted like `du -h` (base 1024, rounded up).
fn human_size(bytes: u64) -> String {
    const UNITS: [char; 6] = ['K', 'M', 'G', 'T', 'P', 'E'];
    if bytes < 1024 {
        return bytes.to_string();
    }
    let b = u128::from(bytes);
    let mut unit = 0usize;
    while unit < UNITS.len() - 1 && b >= 1024u128.pow(unit as u32 + 2) {
        unit += 1;
    }
    loop {
        let base = 1024u128.pow(unit as u32 + 1);
        let tenths = (b * 10).div_ceil(base);
        if tenths < 100 {
            return format!("{}.{}{}", tenths / 10, tenths % 10, UNITS[unit]);
        }
        let whole = b.div_ceil(base);
        if whole < 1024 || unit == UNITS.len() - 1 {
            return format!("{}{}", whole, UNITS[unit]);
        }
        unit += 1;
    }
}

/// Equivalent of `find FILE -maxdepth 0 -mmin +N`.
fn older_than_minutes(path: &Path, minutes: i64) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    (now - meta.mtime()) / 60 > minutes
}

// ---------------------------------------------------------------------------
// Database maintenance
// ---------------------------------------------------------------------------

/// Runs `updatedb` for the personal index; returns its exit status
/// (127 when it cannot be started, like the shell).
fn run_updatedb(home_db: &Path, home: &Path, log_path: &Path) -> i32 {
    let mut log = match File::create(log_path) {
        Ok(file) => file,
        Err(_) => return 1,
    };
    let (out, err) = match (log.try_clone(), log.try_clone()) {
        (Ok(out), Ok(err)) => (out, err),
        _ => return 1,
    };
    let mut cmd = Command::new("updatedb");
    cmd.args(["-l", "0", "-o"])
        .arg(home_db)
        .arg("-U")
        .arg(home)
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err));
    match cmd.status() {
        Ok(status) => exit_code(status),
        Err(err) => {
            let _ = writeln!(log, "updatedb: {err}");
            127
        }
    }
}

/// Runs `plocate`, writing results to `out` and diagnostics to `log`.
fn run_plocate(args: &[OsString], query: &str, out: File, mut log: File) -> i32 {
    let err_out = match log.try_clone() {
        Ok(file) => file,
        Err(_) => return 1,
    };
    let mut cmd = Command::new("plocate");
    cmd.args(args)
        .arg("--")
        .arg(query)
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err_out));
    match cmd.status() {
        Ok(status) => exit_code(status),
        Err(err) => {
            let _ = writeln!(log, "plocate: {err}");
            127
        }
    }
}
/// Exclusive, blocking `flock` on an open file (the `flock -x 9` step).
fn lock_exclusive(file: &File) -> bool {
    unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) == 0 }
}

/// Status block for one database: state, size and modification time.
fn database_info(path: &Path) -> DbInfo {
    let meta = if is_readable(path) { fs::symlink_metadata(path).ok() } else { None };
    match meta {
        Some(m) => DbInfo { ready: true, size: human_size(m.blocks() * 512).into(), updated: local_time_string(m.mtime()).into() },
        None => DbInfo { ready: false, size: "—".into(), updated: "—".into() },
    }
}
fn passes_filters(path: &[u8], s: &Settings) -> bool {
    if s.last_hidden == 0 && has_bytes(path, b"/.") {
        return false;
    }
    if s.last_cache == 0 {
        let mut with_slash = path.to_vec();
        with_slash.push(b'/');
        const CACHE_DIRS: [&[u8]; 5] = [
            b"/.cache/",
            b"/Cache/",
            b"/cache/",
            b"/Code Cache/",
            b"/GPUCache/",
        ];
        if CACHE_DIRS
            .iter()
            .any(|pattern| has_bytes(&with_slash, pattern))
        {
            return false;
        }
    }
    !path.contains(&b'\n')
}

slint::include_modules!();
use slint::{ModelRc, VecModel, ComponentHandle};
use std::rc::Rc;
use std::cell::RefCell;
fn refresh_home() -> Result<(), String> {
    let c = cfg();
    let lock = File::create(c.data_dir.join("update.lock")).map_err(|e| e.to_string())?;
    if !lock_exclusive(&lock) { return Err("Could not lock database".into()); }
    let log = c.data_dir.join("update.log");
    let rc = run_updatedb(&c.home_db, &c.home, &log);
    if rc == 0 && is_readable(&c.home_db) { Ok(()) } else { Err(fs::read_to_string(log).unwrap_or_else(|_| format!("updatedb: {rc}"))) }
}
fn search_backend(s: &Settings) -> Result<(Vec<Row>, usize), String> {
    let query = &s.last_query;
    let c = cfg();
    if s.last_scope != 2 && (!is_readable(&c.home_db) || older_than_minutes(&c.home_db, 1440)) { refresh_home()?; }
    let dbpath = match s.last_scope {
        1 => c.home_db.clone().into_os_string(),
        2 => { if !is_readable(Path::new(SYSTEM_DB)) { return Err("System database unavailable".into()); } OsString::from(SYSTEM_DB) },
        _ => { if is_readable(Path::new(SYSTEM_DB)) { let mut both = OsString::from(SYSTEM_DB); both.push(":"); both.push(&c.home_db); both } else { c.home_db.clone().into_os_string() } }
    };
    let max_results = [500,100,1000,2000][s.last_limit];
    let mut args: Vec<OsString> = vec![OsString::from("-d"), dbpath, OsString::from("-0")];
    if s.last_case == 0 {
        args.push(OsString::from("-i"));
    }
    if s.last_mode == 0 {
        args.push(OsString::from("-b"));
    }
    let (tmp_path, tmp_file) = make_temp(&c.data_dir, "search.").map_err(|e| e.to_string())?;
    let log_path = c.data_dir.join("search.log");
    let rc = match File::create(&log_path) { Ok(log) => run_plocate(&args, query, tmp_file, log), Err(_) => 127 };
    if rc != 0 && (rc != 1 || fs::metadata(&log_path).map(|m| m.len() > 0).unwrap_or(false)) {
        let message = fs::read_to_string(&log_path).unwrap_or_default(); let _ = fs::remove_file(&tmp_path); return Err(format!("plocate ({rc}): {message}"));
    }
    let folder_label = trn("Folder", "Mappe", "Mappe");
    let file_label = trn("File", "Fil", "Fil");
    // Rank exact basename matches first, then prefix matches, then the rest.
    // Each bucket is limited independently, as in the original.
    let needle: Vec<u8> = if s.last_case == 0 {
        fold_case(query.as_bytes())
    } else {
        query.as_bytes().to_vec()
    };
    let mut exact: Vec<Row> = Vec::new();
    let mut prefix: Vec<Row> = Vec::new();
    let mut other: Vec<Row> = Vec::new();
    let mut count: usize = 0;

    // `sort -zu` gives NUL-separated, sorted, unique paths (streamed, not held in memory).
    if let Ok(mut sort) = Command::new("sort")
        .arg("-zu")
        .arg(&tmp_path)
        .stdout(Stdio::piped())
        .spawn()
    {
        let mut reader = BufReader::new(sort.stdout.take().expect("stdout is piped"));
        let mut record: Vec<u8> = Vec::new();
        loop {
            record.clear();
            match reader.read_until(0, &mut record) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            if record.last() != Some(&0) {
                break;
            }
            record.pop();
            let path_bytes: &[u8] = &record;

            if !passes_filters(path_bytes, s) {
                continue;
            }
            let path = Path::new(OsStr::from_bytes(path_bytes));
            let label = if path.is_dir() {
                if s.last_type == 1 {
                    continue;
                }
                folder_label
            } else if path.is_file() {
                if s.last_type == 2 {
                    continue;
                }
                file_label
            } else {
                continue;
            };

            count += 1;
            let raw_name = path_bytes
                .rsplit(|&b| b == b'/')
                .next()
                .unwrap_or(path_bytes);
            let name = if s.last_case == 0 {
                fold_case(raw_name)
            } else {
                raw_name.to_vec()
            };
            let row: Row = (label, path.as_os_str().to_os_string());
            if name == needle {
                if exact.len() < max_results {
                    exact.push(row);
                }
            } else if name.starts_with(&needle) {
                if prefix.len() < max_results {
                    prefix.push(row);
                }
            } else if other.len() < max_results {
                other.push(row);
            }
        }
        let _ = sort.wait();
    }

    let mut rows: Vec<Row> = exact.into_iter().chain(prefix).chain(other).collect();
    rows.truncate(max_results);
    let _ = fs::remove_file(&tmp_path);
    Ok((rows, count))
}
fn db_status(ui: &MainWindow) {
    ui.set_home_info(database_info(&cfg().home_db));
    ui.set_system_info(database_info(Path::new(SYSTEM_DB)));
}
thread_local! { static PATHS: Rc<RefCell<Vec<Row>>> = Rc::new(RefCell::new(Vec::new())); }
fn main() {
    // umask 077: everything created is private to the user.
    unsafe {
        libc::umask(0o077);
    }

    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let data_home = env_nonempty("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    let config_home = env_nonempty("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    let data_dir = data_home.join("plocate-gui");
    let config_dir = config_home.join("plocate-gui");

    for dir in [&data_dir, &config_dir] {
        if let Err(err) = fs::create_dir_all(dir) {
            eprintln!("mkdir: cannot create directory '{}': {err}", dir.display());
        }
    }


    // Language follows the desktop locale; LANGUAGE overrides it.
    let lang = {
        let mut code = env_nonempty("LC_ALL")
            .or_else(|| env_nonempty("LC_MESSAGES"))
            .or_else(|| env_nonempty("LANG"))
            .unwrap_or_else(|| OsString::from("en"));
        if let Some(language) = env_nonempty("LANGUAGE") {
            code = language;
        }
        code.to_string_lossy().into_owned()
    };

    let home_db = data_dir.join("home.db");
    let settings_file = config_dir.join("settings.conf");
    let _ = CONFIG.set(Config {
        lang,
        home,
        data_dir,
        config_dir,
        home_db,
        settings_file,
    });
    let c = cfg();

    let ui = MainWindow::new().expect("Slint window");
    ui.set_language(if c.lang.starts_with("nn") { 1 } else if c.lang.starts_with("nb") || c.lang.starts_with("no") { 2 } else { 0 });
    ui.set_status(trn("Ready", "Klar", "Klar").into());
    let s = load_settings(&c.settings_file);
    ui.set_scope(s.last_scope as i32); ui.set_mode(s.last_mode as i32); ui.set_kind(s.last_type as i32);
    ui.set_case_sensitive(s.last_case != 0); ui.set_hidden(s.last_hidden != 0); ui.set_cache(s.last_cache != 0); ui.set_limit(s.last_limit as i32);
    let theme_path = c.config_dir.join("theme.conf");
    let index = fs::read_to_string(&theme_path).ok().and_then(|v| v.trim().parse::<i32>().ok()).filter(|v| (0..4).contains(v)).unwrap_or(0);
    ui.global::<Theme>().set_index(index);
    ui.on_theme_changed(move |i| { let _ = fs::write(&theme_path, i.to_string()); });
    db_status(&ui);
    let paths = PATHS.with(|p| p.clone());
    let weak = ui.as_weak(); let stored = paths.clone();
    ui.on_search(move || {
        let Some(u) = weak.upgrade() else { return; };
        if u.get_busy() || u.get_query().trim().is_empty() { return; }
        let s = Settings { last_query: u.get_query().to_string(), last_scope: u.get_scope() as usize, last_mode: u.get_mode() as usize, last_type: u.get_kind() as usize, last_case: u.get_case_sensitive() as usize, last_limit: u.get_limit() as usize, last_hidden: u.get_hidden() as usize, last_cache: u.get_cache() as usize };
        save_settings(&s); u.set_busy(true); u.set_status(trn("Searching…", "Søkjer …", "Søker …").into()); u.set_selected(-1); u.set_selected_path("".into()); u.set_results(ModelRc::new(VecModel::<FileRow>::default())); stored.borrow_mut().clear();
        let w = u.as_weak();
        std::thread::spawn(move || {
            let result = search_backend(&s);
            let _ = w.upgrade_in_event_loop(move |u| {
                u.set_busy(false); db_status(&u);
                match result {
                    Ok((found,count)) => {
                        let model: Vec<FileRow> = found.iter().map(|(label,path)| FileRow { kind: (*label).into(), path: path.to_string_lossy().as_ref().into() }).collect();
                        let n = model.len(); u.set_results(ModelRc::new(VecModel::from(model)));
                        PATHS.with(|p| *p.borrow_mut() = found);
                        u.set_status(format!("{n} {} {count} {}", trn("of", "av", "av"), trn("matches", "treff", "treff")).into());
                    }, Err(e) => u.set_status(e.into())
                }
            });
        });
    });
    let weak = ui.as_weak(); let stored = paths.clone();
    ui.on_file_action(move |action, index| {
        let Some(u) = weak.upgrade() else { return; }; let rows = stored.borrow(); let Some((_,path)) = rows.get(index as usize) else { return; };
        match action.as_str() {
            "open" => { if Path::new(path).exists() { spawn_detached("xdg-open", &[path.as_os_str()]); } else { u.set_status(trn("File no longer exists", "Fila finst ikkje lenger", "Filen finnes ikke lenger").into()); } },
            "location" => { if command_exists("dolphin") && Path::new(path).exists() { spawn_detached("dolphin", &[OsStr::new("--select"), path.as_os_str()]); } else { let parent = dirname(path.as_bytes()); spawn_detached("xdg-open", &[OsStr::from_bytes(&parent)]); } },
            "copy" => { if command_exists("wl-copy") && env_nonempty("WAYLAND_DISPLAY").is_some() { pipe_to("wl-copy", &[], path); } else if command_exists("xclip") { pipe_to("xclip", &["-selection", "clipboard"], path); } else if command_exists("xsel") { pipe_to("xsel", &["--clipboard", "--input"], path); } else { u.set_status("Install wl-clipboard, xclip or xsel".into()); return; } u.set_status(trn("Copy requested", "Kopiering førespurd", "Kopiering forespurt").into()); }, _ => {}
        }
    });
    let weak = ui.as_weak();
    ui.on_update_db(move |system| {
        let Some(u) = weak.upgrade() else { return; }; if u.get_busy() { return; } u.set_busy(true); u.set_status(trn("Updating database…", "Oppdaterer database …", "Oppdaterer database …").into()); let w = u.as_weak();
        std::thread::spawn(move || {
            let result = if system { if Command::new("pkexec").args(["/usr/bin/systemctl", "start", "plocate-updatedb.service"]).status().map(|s| s.success()).unwrap_or(false) && is_readable(Path::new(SYSTEM_DB)) { Ok(()) } else { Err("System database update failed or cancelled".into()) } } else { refresh_home() };
            let _ = w.upgrade_in_event_loop(move |u| { u.set_busy(false); db_status(&u); u.set_status(match result { Ok(()) => trn("Database updated", "Databasen er oppdatert", "Databasen er oppdatert").into(), Err(e) => e.into() }); });
        });
    });
    ui.run().expect("Slint event loop");
}
