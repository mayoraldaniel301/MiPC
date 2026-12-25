use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{
    extract::{DefaultBodyLimit, Multipart, Path as AxPath, Query, State},
    http::{header, HeaderMap, StatusCode},
    middleware,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use sysinfo::{Components, Disks, System};

const COOKIE: &str = "mipc_session";

#[derive(Clone, Serialize, Deserialize)]
struct Program {
    #[serde(default)] id: String,
    name: String,
    command: String,
    #[serde(default)]
    args: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Config {
    password_hash: String,
    #[serde(default)]
    totp_secret: String,
    // 2FA opcional: solo se pide código si es true y hay secreto.
    // Las configs antiguas (sin este campo) cargan con false y su
    // secreto se conserva intacto, así que nada se rompe al actualizar.
    #[serde(default)]
    two_factor_enabled: bool,
    #[serde(default)]
    totp_pending_secret: String,
    #[serde(default)]
    roots: Vec<String>,
    #[serde(default)]
    programs: Vec<Program>,
    #[serde(default)] pc_name: String,
    #[serde(default)] mac: String,
    #[serde(default)] onboarded: bool,
    #[serde(default)] discord_webhook: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct LogEntry {
    time: u64,
    event: String,
    detail: String,
}

struct App {
    config: Mutex<Option<Config>>,
    config_path: PathBuf,
    sessions: Mutex<HashMap<String, u64>>, // token -> caduca (unix)
    login_fails: Mutex<Vec<u64>>,
    setup_code: String,
    last_totp_step: Mutex<u64>,
    scheduled: Mutex<Option<(String, String, u64, u64, tokio::task::JoinHandle<()>)>>, // etiqueta, acción, ejecuta_en, delay
    log: Mutex<Vec<LogEntry>>,
    history: Mutex<Vec<serde_json::Value>>,
    clipboard: Mutex<String>,
    notifications: Mutex<Vec<serde_json::Value>>,
}

type Shared = Arc<App>;

fn totp_required(cfg: &Config) -> bool {
    cfg.two_factor_enabled && !cfg.totp_secret.is_empty()
}

fn password_ok(cfg: &Config, password: &str) -> bool {
    PasswordHash::new(&cfg.password_hash)
        .map(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())
        .unwrap_or(false)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[optimize(speed)]
fn token_hash(t:&str)->String{use sha1::{Digest,Sha1};mipc::hex(&Sha1::digest(t.as_bytes()))}
fn random_token() -> String {
    let mut b = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut b);
    mipc::hex(&b)
}

impl App {
    fn save_config(&self, cfg: &Config) -> std::io::Result<()> {
        let tmp = self.config_path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(cfg).unwrap())?;
        #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _=std::fs::set_permissions(&tmp,std::fs::Permissions::from_mode(0o600)); }
        std::fs::rename(tmp, &self.config_path)
    }
    fn log(&self, event: &str, detail: &str) {
        let entry = LogEntry { time: now(), event: event.into(), detail: detail.into() };
        if let Ok(line) = serde_json::to_string(&entry) {
            use std::io::Write;
            if std::fs::metadata("mipc.log").map(|m|m.len()>5_000_000).unwrap_or(false){let _=std::fs::rename("mipc.log","mipc.log.1");}
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("mipc.log") {
                let _ = writeln!(f, "{line}");
            }
        }
        let mut log = self.log.lock().unwrap();
        log.push(entry);
        if log.len() > 500 {
            log.drain(0..100);
        }
    }
    fn authed(&self, headers: &HeaderMap) -> bool {
        let Some(cookie) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) else {
            return false;
        };
        let token = cookie
            .split(';')
            .filter_map(|p| p.trim().strip_prefix(&format!("{COOKIE}=")))
            .next();
        let Some(token) = token else { return false };
        let sessions = self.sessions.lock().unwrap();
        sessions.get(&token_hash(token)).map(|exp| *exp > now()).unwrap_or(false)
    }
}

fn err(status: StatusCode, msg: &str) -> Response {
    (status, Json(serde_json::json!({ "error": msg }))).into_response()
}

#[optimize(speed)]
fn require(app: &Shared, headers: &HeaderMap) -> Result<(), Response> {
    if app.authed(headers) {
        Ok(())
    } else {
        Err(err(StatusCode::UNAUTHORIZED, "Sesión no válida. Inicia sesión."))
    }
}

#[derive(Deserialize)]
struct SetupReq { password: String, #[serde(default)] setup_code: String }

#[optimize(size)]
async fn setup(State(app): State<Shared>, Json(req): Json<SetupReq>) -> Response {
    if app.config.lock().unwrap().is_some() {
        return err(StatusCode::CONFLICT, "MiPC ya está configurado.");
    }
    if req.setup_code.trim() != app.setup_code { app.log("setup_rechazado","Código incorrecto"); return err(StatusCode::FORBIDDEN,"Código de instalación incorrecto. Está en la ventana de MiPC en tu PC."); }
    if req.password.len() < 10 || req.password.len() > 128 {
        return err(StatusCode::BAD_REQUEST, "La contraseña debe tener al menos 10 caracteres.");
    }
    let salt = SaltString::generate(&mut rand::rngs::OsRng);
    let hash = match Argon2::default().hash_password(req.password.as_bytes(), &salt) {
        Ok(h) => h.to_string(),
        Err(_) => return err(StatusCode::INTERNAL_SERVER_ERROR, "Error al guardar la contraseña."),
    };
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".into());
    // Sin 2FA obligatorio: la cuenta nace con solo contraseña.
    // El doble factor es opcional y se activa después en Ajustes.
    let cfg = Config {
        password_hash: hash,
        totp_secret: String::new(),
        two_factor_enabled: false,
        totp_pending_secret: String::new(),
        roots: vec![home], pc_name: String::new(), mac: String::new(), onboarded: false, discord_webhook: String::new(),
        programs: vec![],
    };
    if app.save_config(&cfg).is_err() {
        return err(StatusCode::INTERNAL_SERVER_ERROR, "No se pudo guardar la configuración.");
    }
    *app.config.lock().unwrap() = Some(cfg);
    app.log("setup", "Configuración inicial creada");
    Json(serde_json::json!({
        "ok": true,
        "message": "Cuenta creada. Entra con tu contraseña; el 2FA es opcional en Ajustes."
    }))
    .into_response()
}

#[derive(Deserialize)]
struct LoginReq {
    password: String,
    // Opcional: solo se usa si el 2FA está activado. Los clientes
    // antiguos que lo envían siguen funcionando (se ignora si no hace falta).
    #[serde(default)]
    code: String,
}

async fn login(State(app): State<Shared>, headers: HeaderMap, Json(req): Json<LoginReq>) -> Response {
    {
        let mut fails = app.login_fails.lock().unwrap();
        fails.retain(|t| now() - t < 300);
        if fails.len() >= 5 {
            app.log("login_bloqueado", "Demasiados intentos");
            return err(StatusCode::TOO_MANY_REQUESTS, "Demasiados intentos. Espera 5 minutos.");
        }
    }
    let cfg = app.config.lock().unwrap().clone();
    let Some(cfg) = cfg else {
        return err(StatusCode::PRECONDITION_FAILED, "MiPC aún no está configurado.");
    };
    if req.password.len()>128 || req.code.len()>10 { return err(StatusCode::BAD_REQUEST,"Datos no válidos."); }
    let required = totp_required(&cfg);
    let fail_msg = if required { "Contraseña o código incorrectos." } else { "Contraseña incorrecta." };
    if !password_ok(&cfg, &req.password) {
        app.login_fails.lock().unwrap().push(now());
        app.log("login_fallido", "Contraseña incorrecta");
        return err(StatusCode::UNAUTHORIZED, fail_msg);
    }
    if required {
        let step = now() / 30;
        let code_ok = *app.last_totp_step.lock().unwrap() != step
            && mipc::totp_verify(&cfg.totp_secret, &req.code, now());
        if !code_ok {
            app.login_fails.lock().unwrap().push(now());
            app.log("login_fallido", "Código 2FA incorrecto");
            return err(StatusCode::UNAUTHORIZED, fail_msg);
        }
        *app.last_totp_step.lock().unwrap() = step;
    }
    let token = random_token();
    app.sessions.lock().unwrap().insert(token_hash(&token), now() + 7 * 24 * 3600);
    app.log("login", "Sesión iniciada");
    let mut resp = Json(serde_json::json!({ "ok": true, "two_factor_required": required })).into_response();
    resp.headers_mut().insert(
        header::SET_COOKIE,
        format!("{COOKIE}={token}; HttpOnly; SameSite=Strict;{} Path=/; Max-Age=604800", if headers.get("x-forwarded-proto").and_then(|v|v.to_str().ok())==Some("https") {" Secure;"} else {""})
            .parse()
            .unwrap(),
    );
    resp
}

async fn logout(State(app): State<Shared>, headers: HeaderMap) -> Response {
    if let Some(cookie) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        if let Some(token) = cookie
            .split(';')
            .filter_map(|p| p.trim().strip_prefix(&format!("{COOKIE}=")))
            .next()
        {
            app.sessions.lock().unwrap().remove(&token_hash(token));
        }
    }
    app.log("logout", "Sesión cerrada");
    Json(serde_json::json!({ "ok": true })).into_response()
}

async fn revoke_all(State(app): State<Shared>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    app.sessions.lock().unwrap().clear();
    app.log("sesiones_revocadas", "Todas las sesiones cerradas");
    Json(serde_json::json!({ "ok": true })).into_response()
}

/// 2FA opcional — paso 1: genera un secreto pendiente (aún NO se exige al entrar).
async fn twofa_enable(State(app): State<Shared>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    let mut secret = [0u8; 20];
    rand::thread_rng().fill_bytes(&mut secret);
    let pending = mipc::base32_encode(&secret);
    let snap = {
        let mut g = app.config.lock().unwrap();
        let Some(cfg) = g.as_mut() else {
            return err(StatusCode::PRECONDITION_FAILED, "Sin configurar.");
        };
        if totp_required(cfg) {
            return err(StatusCode::CONFLICT, "El doble factor ya está activado.");
        }
        cfg.totp_pending_secret = pending.clone();
        cfg.clone()
    };
    if app.save_config(&snap).is_err() {
        return err(StatusCode::INTERNAL_SERVER_ERROR, "No se pudo guardar la configuración.");
    }
    app.log("2fa_inicio", "Activación de 2FA iniciada");
    Json(serde_json::json!({
        "totp_secret": pending,
        "otpauth": format!("otpauth://totp/MiPC:pc?secret={pending}&issuer=MiPC")
    }))
    .into_response()
}

#[derive(Deserialize)]
struct TotpCodeReq {
    #[serde(default)]
    code: String,
}

/// 2FA opcional — paso 2: confirma el código del secreto pendiente y lo activa.
async fn twofa_confirm(State(app): State<Shared>, headers: HeaderMap, Json(req): Json<TotpCodeReq>) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    if req.code.len() > 10 {
        return err(StatusCode::BAD_REQUEST, "Código no válido.");
    }
    let snap = {
        let mut g = app.config.lock().unwrap();
        let Some(cfg) = g.as_mut() else {
            return err(StatusCode::PRECONDITION_FAILED, "Sin configurar.");
        };
        if cfg.totp_pending_secret.is_empty() {
            return err(StatusCode::BAD_REQUEST, "Primero activa el 2FA para obtener el secreto.");
        }
        if !mipc::totp_verify(&cfg.totp_pending_secret, &req.code, now()) {
            return err(StatusCode::UNAUTHORIZED, "Código incorrecto.");
        }
        cfg.totp_secret = std::mem::take(&mut cfg.totp_pending_secret);
        cfg.two_factor_enabled = true;
        cfg.clone()
    };
    if app.save_config(&snap).is_err() {
        return err(StatusCode::INTERNAL_SERVER_ERROR, "No se pudo guardar la configuración.");
    }
    // El código de confirmación no se puede reutilizar para entrar.
    *app.last_totp_step.lock().unwrap() = now() / 30;
    app.log("2fa_activado", "Doble factor activado");
    Json(serde_json::json!({ "ok": true })).into_response()
}

#[derive(Deserialize)]
struct TwofaDisableReq {
    #[serde(default)]
    password: String,
}

/// Quita el 2FA: exige la contraseña, apaga el interruptor y borra el secreto.
async fn twofa_disable(State(app): State<Shared>, headers: HeaderMap, Json(req): Json<TwofaDisableReq>) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    if req.password.len() > 128 {
        return err(StatusCode::BAD_REQUEST, "Datos no válidos.");
    }
    let snap = {
        let mut g = app.config.lock().unwrap();
        let Some(cfg) = g.as_mut() else {
            return err(StatusCode::PRECONDITION_FAILED, "Sin configurar.");
        };
        if !password_ok(cfg, &req.password) {
            return err(StatusCode::UNAUTHORIZED, "Contraseña incorrecta.");
        }
        cfg.two_factor_enabled = false;
        cfg.totp_secret = String::new();
        cfg.totp_pending_secret = String::new();
        cfg.clone()
    };
    if app.save_config(&snap).is_err() {
        return err(StatusCode::INTERNAL_SERVER_ERROR, "No se pudo guardar la configuración.");
    }
    app.log("2fa_desactivado", "Doble factor desactivado");
    Json(serde_json::json!({ "ok": true })).into_response()
}

async fn state(State(app): State<Shared>, headers: HeaderMap) -> Response {
    let configured = app.config.lock().unwrap().is_some();
    Json(serde_json::json!({
        "configured": configured,
        "authenticated": app.authed(&headers),
        "version": env!("CARGO_PKG_VERSION"), "hostname": app.config.lock().unwrap().as_ref().filter(|c|!c.pc_name.is_empty()).map(|c|c.pc_name.clone()).unwrap_or_else(||System::host_name().unwrap_or_else(||"Mi PC".into())), "mac": app.config.lock().unwrap().as_ref().map(|c|c.mac.clone()).unwrap_or_default(), "onboarded": app.config.lock().unwrap().as_ref().map(|c|c.onboarded).unwrap_or(false), "two_factor_enabled": app.config.lock().unwrap().as_ref().map(|c|c.two_factor_enabled).unwrap_or(false), "two_factor_required": app.config.lock().unwrap().as_ref().map(|c|totp_required(c)).unwrap_or(false),
    }))
    .into_response()
}

#[optimize(speed)]
async fn status(State(app): State<Shared>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    let mut sys = System::new_all();
    sys.refresh_cpu_usage();
    tokio::time::sleep(Duration::from_millis(200)).await;
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut seen = std::collections::HashSet::new();
    let disks: Vec<_> = Disks::new_with_refreshed_list()
        .iter()
        // Fuera montajes raros de contenedores (/etc/hosts…) y duplicados.
        .filter(|d| {
            let m = d.mount_point().to_string_lossy().to_string();
            d.total_space() > 0 && !m.starts_with("/etc") && !m.starts_with("/proc")
                && !m.starts_with("/sys") && seen.insert(m)
        })
        .map(|d| {
            serde_json::json!({
                "name": d.mount_point().to_string_lossy(),
                "total": d.total_space(),
                "available": d.available_space(),
            })
        })
        .collect();
    let mut procs: Vec<_> = sys
        .processes()
        .values()
        .map(|p| {
            serde_json::json!({
                "pid": p.pid().as_u32(),
                "name": p.name().to_string_lossy(),
                "cpu": p.cpu_usage(),
                "memory": p.memory(),
            })
        })
        .collect();
    procs.sort_by(|a, b| {
        b["cpu"].as_f64().unwrap_or(0.0).partial_cmp(&a["cpu"].as_f64().unwrap_or(0.0)).unwrap()
    });
    procs.truncate(20);
    { let mut h=app.history.lock().unwrap(); h.push(serde_json::json!({"time":now(),"cpu":sys.global_cpu_usage(),"ram":if sys.total_memory()>0{sys.used_memory() as f64/sys.total_memory() as f64*100.0}else{0.0}})); if h.len()>720{h.drain(0..120);} }
    Json(serde_json::json!({
        "cpu_percent": sys.global_cpu_usage(),
        "cpu_cores": sys.cpus().len(),
        "ram_total": sys.total_memory(),
        "ram_used": sys.used_memory(),
        "uptime_secs": System::uptime(),
        "os": System::long_os_version().unwrap_or_default(),
        "disks": disks,
        "processes": procs,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct PowerReq {
    action: String,
    #[serde(default)]
    delay_secs: u64,
    #[serde(default)]
    minutes: u64,
    confirm: bool,
}

async fn power(State(app): State<Shared>, headers: HeaderMap, Json(req): Json<PowerReq>) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    if !req.confirm {
        return err(StatusCode::BAD_REQUEST, "Falta la confirmación.");
    }
    let Some(action) = mipc::PowerAction::parse(&req.action) else {
        return err(StatusCode::BAD_REQUEST, "Acción no válida.");
    };
    if req.delay_secs.max(req.minutes*60) > 24 * 3600 {
        return err(StatusCode::BAD_REQUEST, "El temporizador máximo es 24 horas.");
    }
    // Cancela cualquier acción programada anterior.
    if let Some((_, _, _, _, handle)) = app.scheduled.lock().unwrap().take() {
        handle.abort();
    }
    let app2 = app.clone();
    let delay = if req.delay_secs>0 {req.delay_secs} else {req.minutes*60};
    let handle = tokio::spawn(async move {
        if delay > 0 {
            tokio::time::sleep(Duration::from_secs(delay)).await;
        }
        let (cmd, args) = mipc::power_command(action);
        app2.log("energia", &format!("Ejecutando {} ({cmd})", action.label()));
        let _ = std::process::Command::new(cmd).args(&args).spawn();
        let mut g=app2.scheduled.lock().unwrap(); if g.as_ref().map(|x|x.2<=now()).unwrap_or(false){*g=None;}
    });
    let label = format!("{} en {} s", action.label(), delay);
    *app.scheduled.lock().unwrap() = Some((label.clone(), req.action.clone(), now() + delay, delay, handle));
    app.log("energia_programada", &label);
    Json(serde_json::json!({ "ok": true, "scheduled": label })).into_response()
}

async fn power_cancel(State(app): State<Shared>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    let taken = app.scheduled.lock().unwrap().take();
    match taken {
        Some((label, _, _, _, handle)) => {
            handle.abort();
            app.log("energia_cancelada", &label);
            Json(serde_json::json!({ "ok": true, "cancelled": label })).into_response()
        }
        None => Json(serde_json::json!({ "ok": true, "cancelled": null })).into_response(),
    }
}

async fn power_pending(State(app): State<Shared>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    let pending = app.scheduled.lock().unwrap().as_ref().map(|(l, a, at, delay, _)| {
        serde_json::json!({ "label": l, "action": a, "execute_at": at, "delay_secs": delay, "remaining_secs": at.saturating_sub(now()) })
    });
    Json(serde_json::json!({ "pending": pending })).into_response()
}

async fn programs(State(app): State<Shared>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    let cfg = app.config.lock().unwrap().clone();
    let list: Vec<_> = cfg
        .map(|c| {
            c.programs
                .iter()
                .map(|p| serde_json::json!({ "id": p.id, "name": p.name }))
                .collect()
        })
        .unwrap_or_default();
    Json(serde_json::json!({ "programs": list })).into_response()
}

#[derive(Deserialize)]
struct ProgramReq {
    name: String,
    command: String,
    #[serde(default)]
    args: Vec<String>,
}

async fn program_add(State(app): State<Shared>, headers: HeaderMap, Json(req): Json<ProgramReq>) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    let mut guard = app.config.lock().unwrap();
    let Some(cfg) = guard.as_mut() else {
        return err(StatusCode::PRECONDITION_FAILED, "Sin configurar.");
    };
    if req.name.trim().is_empty()||req.name.len()>60||req.command.trim().is_empty()||req.command.len()>500||req.args.len()>10||cfg.programs.len()>=50{return err(StatusCode::BAD_REQUEST,"Programa no válido o límite alcanzado.");}
    let id = random_token()[..8].to_string();
    cfg.programs.push(Program { id: id.clone(), name: req.name, command: req.command, args: req.args });
    let snapshot = cfg.clone();
    drop(guard);
    let _ = app.save_config(&snapshot);
    app.log("programa_añadido", &id);
    Json(serde_json::json!({ "ok": true, "id": id })).into_response()
}

async fn program_delete(State(app):State<Shared>,headers:HeaderMap,AxPath(id):AxPath<String>)->Response{
 if let Err(r)=require(&app,&headers){return r;}
 let mut guard=app.config.lock().unwrap(); let Some(cfg)=guard.as_mut() else{return err(StatusCode::PRECONDITION_FAILED,"Sin configurar.")};
 let before=cfg.programs.len(); cfg.programs.retain(|p|p.id!=id); if cfg.programs.len()==before{return err(StatusCode::NOT_FOUND,"Programa no encontrado.");}
 let snap=cfg.clone(); drop(guard); let _=app.save_config(&snap); app.log("programa_borrado",&id); Json(serde_json::json!({"ok":true})).into_response()}
async fn program_launch(
    State(app): State<Shared>,
    headers: HeaderMap,
    AxPath(id): AxPath<String>,
) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    let cfg = app.config.lock().unwrap().clone();
    let Some(program) = cfg.and_then(|c| c.programs.into_iter().find(|p| p.id == id)) else {
        return err(StatusCode::NOT_FOUND, "Programa no configurado.");
    };
    match std::process::Command::new(&program.command).args(&program.args).spawn() {
        Ok(child) => {
            app.log("programa_abierto", &program.name);
            Json(serde_json::json!({ "ok": true, "pid": child.id() })).into_response()
        }
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &format!("No se pudo abrir: {e}")),
    }
}

#[derive(Deserialize)]
struct KillReq {
    pid: u32,
    confirm: bool,
}

async fn process_kill(State(app): State<Shared>, headers: HeaderMap, Json(req): Json<KillReq>) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    if !req.confirm {
        return err(StatusCode::BAD_REQUEST, "Falta la confirmación.");
    }
    if req.pid<=4 || req.pid==std::process::id(){return err(StatusCode::FORBIDDEN,"Ese proceso está protegido.");}
    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let Some(proc_) = sys.process(sysinfo::Pid::from_u32(req.pid)) else {
        return err(StatusCode::NOT_FOUND, "Proceso no encontrado.");
    };
    let name = proc_.name().to_string_lossy().to_string();
    if proc_.kill() {
        app.log("proceso_cerrado", &format!("{name} ({})", req.pid));
        Json(serde_json::json!({ "ok": true })).into_response()
    } else {
        err(StatusCode::INTERNAL_SERVER_ERROR, "No se pudo cerrar el proceso.")
    }
}

fn roots(app: &Shared) -> Vec<PathBuf> {
    app.config
        .lock()
        .unwrap()
        .as_ref()
        .map(|c| c.roots.iter().map(PathBuf::from).collect())
        .unwrap_or_default()
}

#[derive(Deserialize)]
struct FileQuery {
    #[serde(default)]
    root: usize,
    #[serde(default)]
    path: String,
}

async fn files_list(State(app): State<Shared>, headers: HeaderMap, Query(q): Query<FileQuery>) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    let roots = roots(&app);
    let Some(root) = roots.get(q.root) else {
        return err(StatusCode::BAD_REQUEST, "Raíz no válida.");
    };
    let Some(dir) = mipc::safe_join(root, &q.path) else {
        return err(StatusCode::FORBIDDEN, "Ruta fuera de la carpeta permitida.");
    };
    let mut entries = Vec::new();
    match std::fs::read_dir(&dir) {
        Ok(rd) => {
            for e in rd.flatten() {
                let meta = e.metadata().ok();
                entries.push(serde_json::json!({
                    "name": e.file_name().to_string_lossy(),
                    "is_dir": meta.as_ref().map(|m| m.is_dir()).unwrap_or(false),
                    "size": meta.map(|m| m.len()).unwrap_or(0),
                }));
            }
        }
        Err(e) => return err(StatusCode::INTERNAL_SERVER_ERROR, &format!("{e}")),
    }
    entries.sort_by(|a, b| {
        b["is_dir"].as_bool().cmp(&a["is_dir"].as_bool()).then(
            a["name"].as_str().unwrap_or("").to_lowercase().cmp(&b["name"].as_str().unwrap_or("").to_lowercase()),
        )
    });
    Json(serde_json::json!({
        "roots": roots.iter().map(|r| r.to_string_lossy()).collect::<Vec<_>>(),
        "path": q.path,
        "entries": entries,
    }))
    .into_response()
}

async fn files_download(State(app): State<Shared>, headers: HeaderMap, Query(q): Query<FileQuery>) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    let roots = roots(&app);
    let Some(root) = roots.get(q.root) else {
        return err(StatusCode::BAD_REQUEST, "Raíz no válida.");
    };
    let Some(path) = mipc::safe_join(root, &q.path) else {
        return err(StatusCode::FORBIDDEN, "Ruta fuera de la carpeta permitida.");
    };
    if !path.is_file() {
        return err(StatusCode::NOT_FOUND, "No es un archivo.");
    }
    match tokio::fs::read(&path).await {
        Ok(bytes) => {
            app.log("descarga", &path.to_string_lossy()); app.notifications.lock().unwrap().push(serde_json::json!({"title":"Descarga lista","body":path.file_name().unwrap_or_default().to_string_lossy(),"time":now()}));
            let name = path.file_name().unwrap_or_default().to_string_lossy().replace(['"','\r','\n'],"_");
            (
                [
                    (header::CONTENT_TYPE, "application/octet-stream".to_string()),
                    (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")),
                ],
                bytes,
            )
                .into_response()
        }
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &format!("{e}")),
    }
}

async fn files_upload(
    State(app): State<Shared>,
    headers: HeaderMap,
    Query(q): Query<FileQuery>,
    mut multipart: Multipart,
) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    let roots = roots(&app);
    let Some(root) = roots.get(q.root) else {
        return err(StatusCode::BAD_REQUEST, "Raíz no válida.");
    };
    let mut saved = Vec::new();
    while let Ok(Some(field)) = multipart.next_field().await {
        let Some(filename) = field.file_name().map(|s| s.to_string()) else { continue };
        let safe_name = Path::new(&filename)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "archivo".into());
        let rel = if q.path.is_empty() {
            safe_name.clone()
        } else {
            format!("{}/{safe_name}", q.path.trim_end_matches('/'))
        };
        let Some(dest) = mipc::safe_join(root, &rel) else {
            return err(StatusCode::FORBIDDEN, "Ruta fuera de la carpeta permitida.");
        };
        let dest = if dest.exists() { dest.with_file_name(format!("{}-{}", now(), safe_name)) } else { dest };
        let tmp = dest.with_extension("mipc-part");
        let mut field = field; let mut total:u64=0; let mut ok=true;
        { use tokio::io::AsyncWriteExt;
          match tokio::fs::File::create(&tmp).await { Ok(mut f)=>{ loop { match field.chunk().await { Ok(Some(chunk))=>{ total+=chunk.len() as u64; if total>512*1024*1024 || f.write_all(&chunk).await.is_err(){ok=false;break;} } Ok(None)=>break, Err(_)=>{ok=false;break;} } } } Err(_)=>ok=false } }
        if ok && tokio::fs::rename(&tmp,&dest).await.is_ok() { app.log("subida",&dest.to_string_lossy()); saved.push(dest.file_name().unwrap_or_default().to_string_lossy().to_string()); }
        else { let _=tokio::fs::remove_file(&tmp).await; return err(StatusCode::PAYLOAD_TOO_LARGE,"Subida rechazada (máximo 512 MB) o error de escritura."); }
    }
    Json(serde_json::json!({ "ok": true, "saved": saved })).into_response()
}

async fn screenshot(State(app): State<Shared>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    let tmp = std::env::temp_dir().join(format!("mipc-shot-{}.png", &random_token()[..16]));
    let ok = capture_screen(&tmp);
    if !ok {
        return err(
            StatusCode::NOT_IMPLEMENTED,
            "No se pudo capturar la pantalla en este sistema.",
        );
    }
    match tokio::fs::read(&tmp).await {
        Ok(bytes) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            app.log("captura", "Captura de pantalla solicitada");
            ([(header::CONTENT_TYPE, "image/png")], bytes).into_response()
        }
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, &format!("{e}")),
    }
}

#[optimize(size)]
fn capture_screen(dest: &Path) -> bool {
    let dest_s = dest.to_string_lossy().to_string();
    if cfg!(target_os = "windows") {
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
             $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; \
             $bmp=New-Object System.Drawing.Bitmap $b.Width,$b.Height; \
             $g=[System.Drawing.Graphics]::FromImage($bmp); \
             $g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); \
             $bmp.Save('{dest_s}',[System.Drawing.Imaging.ImageFormat]::Png)"
        );
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .status()
            .map(|s| s.success() && dest.exists())
            .unwrap_or(false)
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("screencapture")
            .args(["-x", &dest_s])
            .status()
            .map(|s| s.success() && dest.exists())
            .unwrap_or(false)
    } else {
        for (cmd, args) in [
            ("grim", vec![dest_s.as_str()]),
            ("scrot", vec![dest_s.as_str()]),
            ("import", vec!["-window", "root", dest_s.as_str()]),
        ] {
            if std::process::Command::new(cmd)
                .args(&args)
                .status()
                .map(|s| s.success() && dest.exists())
                .unwrap_or(false)
            {
                return true;
            }
        }
        false
    }
}

#[derive(Deserialize)]
struct WolReq {
    mac: String,
    #[serde(default = "default_broadcast")]
    broadcast: String,
}
fn default_broadcast() -> String {
    "255.255.255.255".into()
}

async fn wol(State(app): State<Shared>, headers: HeaderMap, Json(req): Json<WolReq>) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    match mipc::send_wol(&req.mac, &req.broadcast) {
        Ok(()) => {
            app.log("wol", &req.mac);
            Json(serde_json::json!({ "ok": true })).into_response()
        }
        Err(e) => err(StatusCode::BAD_REQUEST, &format!("{e}")),
    }
}

async fn activity(State(app): State<Shared>, headers: HeaderMap) -> Response {
    if let Err(r) = require(&app, &headers) {
        return r;
    }
    let log = app.log.lock().unwrap().clone();
    Json(serde_json::json!({ "entries": log.iter().rev().take(100).collect::<Vec<_>>() })).into_response()
}


#[derive(Deserialize)] struct TextReq{#[serde(default)] text:String,#[serde(default)] title:String,#[serde(default)] body:String,#[serde(default)] url:String,#[serde(default)] action:String,#[serde(default)] value:i64}
fn spawn_cmd(cmd:&str,args:&[&str])->bool{std::process::Command::new(cmd).args(args).spawn().is_ok()}
async fn history(State(app):State<Shared>,headers:HeaderMap)->Response{if let Err(r)=require(&app,&headers){return r;} Json(serde_json::json!({"points":app.history.lock().unwrap().clone()})).into_response()}
async fn clipboard_get(State(app):State<Shared>,headers:HeaderMap)->Response{if let Err(r)=require(&app,&headers){return r;} Json(serde_json::json!({"text":app.clipboard.lock().unwrap().clone()})).into_response()}
async fn clipboard_set(State(app):State<Shared>,headers:HeaderMap,Json(req):Json<TextReq>)->Response{if let Err(r)=require(&app,&headers){return r;} if req.text.len()>20000{return err(StatusCode::BAD_REQUEST,"Texto demasiado largo.");}
 // Intenta portapapeles del sistema sin shell: PowerShell Set-Clipboard / xclip / pbcopy vía stdin.
 let mut os_ok=false;
 let (cmd,args):(&str,Vec<&str>)=if cfg!(windows){("powershell",vec!["-NoProfile","-Command","$input|Set-Clipboard"])}else if cfg!(target_os="macos"){("pbcopy",vec![])}else{("xclip",vec!["-selection","clipboard"])};
 if let Ok(mut child)=std::process::Command::new(cmd).args(&args).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn(){use std::io::Write; if let Some(mut si)=child.stdin.take(){let _=si.write_all(req.text.as_bytes());} os_ok=child.wait().map(|s|s.success()).unwrap_or(false);}
 *app.clipboard.lock().unwrap()=req.text; app.log("portapapeles","Texto compartido actualizado"); Json(serde_json::json!({"ok":true,"os_clipboard":os_ok})).into_response()}
async fn open_url(State(app):State<Shared>,headers:HeaderMap,Json(req):Json<TextReq>)->Response{if let Err(r)=require(&app,&headers){return r;}
 if !(req.url.starts_with("https://")||req.url.starts_with("http://"))||req.url.len()>2000||req.url.contains([' ','"','\n']){return err(StatusCode::BAD_REQUEST,"Enlace no válido (solo http/https).");}
 let ok=if cfg!(windows){spawn_cmd("rundll32",&["url.dll,FileProtocolHandler",&req.url])}else if cfg!(target_os="macos"){spawn_cmd("open",&[&req.url])}else{spawn_cmd("xdg-open",&[&req.url])};
 app.log("enlace_abierto",&req.url); Json(serde_json::json!({"ok":ok})).into_response()}
async fn notify(State(app):State<Shared>,headers:HeaderMap,Json(req):Json<TextReq>)->Response{if let Err(r)=require(&app,&headers){return r;}
 let title=if req.title.is_empty(){"MiPC".into()}else{req.title.chars().take(80).collect::<String>()}; let body=req.body.chars().take(240).collect::<String>();
 let esc=|x:&str|x.replace('\'',"''");
 let os_ok=if cfg!(windows){let script=format!("[Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]>$null;$x=[Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent(1);$x.GetElementsByTagName('text')[0].InnerText='{}';$x.GetElementsByTagName('text')[1].InnerText='{}';[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('MiPC').Show([Windows.UI.Notifications.ToastNotification]::new($x))",esc(&title),esc(&body)); spawn_cmd("powershell",&["-NoProfile","-Command",&script])}else if cfg!(target_os="macos"){spawn_cmd("osascript",&["-e",&format!("display notification \"{}\" with title \"{}\"",body.replace('"',""),title.replace('"',""))])}else{spawn_cmd("notify-send",&[&title,&body])};
 let mut n=app.notifications.lock().unwrap(); n.push(serde_json::json!({"time":now(),"title":title,"body":body})); if n.len()>100{n.drain(0..20);}
 app.log("notificacion",&title); Json(serde_json::json!({"ok":true,"os_notification":os_ok})).into_response()}
async fn notifications(State(app):State<Shared>,headers:HeaderMap)->Response{if let Err(r)=require(&app,&headers){return r;} Json(serde_json::json!({"entries":app.notifications.lock().unwrap().iter().rev().cloned().collect::<Vec<_>>()})).into_response()}
#[derive(Deserialize)] struct SearchQuery{q:String}
#[optimize(size)]
async fn files_search(State(app):State<Shared>,headers:HeaderMap,Query(q):Query<SearchQuery>)->Response{if let Err(r)=require(&app,&headers){return r;}
 let needle=q.q.trim().to_lowercase(); if needle.len()<2{return err(StatusCode::BAD_REQUEST,"Busca al menos 2 caracteres.");}
 let mut out=Vec::new();
 fn walk(dir:&Path,rel:&str,needle:&str,depth:usize,out:&mut Vec<serde_json::Value>){if depth>6||out.len()>=100{return;} if let Ok(rd)=std::fs::read_dir(dir){for e in rd.flatten(){let name=e.file_name().to_string_lossy().to_string(); if name.starts_with('.'){continue;} let r=if rel.is_empty(){name.clone()}else{format!("{rel}/{name}")}; let is_dir=e.metadata().map(|m|m.is_dir()).unwrap_or(false); if name.to_lowercase().contains(needle){out.push(serde_json::json!({"name":name,"path":r,"is_dir":is_dir})); if out.len()>=100{return;}} if is_dir{walk(&e.path(),&r,needle,depth+1,out);}}}}
 for (i,root) in roots(&app).iter().enumerate(){let mut v=Vec::new(); walk(root,"",&needle,0,&mut v); for mut x in v{x["root"]=serde_json::json!(i); out.push(x);} if out.len()>=100{break;}}
 Json(serde_json::json!({"results":out})).into_response()}
async fn media(State(app):State<Shared>,headers:HeaderMap,Json(req):Json<TextReq>)->Response{if let Err(r)=require(&app,&headers){return r;}
 let a=req.action.as_str(); if !["volume_up","volume_down","mute","play_pause","next","prev","brightness"].contains(&a){return err(StatusCode::BAD_REQUEST,"Acción no válida.");}
 let ok=if cfg!(windows){
   if a=="brightness"{let v=req.value.clamp(0,100); let script=format!("(Get-WmiObject -Namespace root/wmi -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1,{v})"); spawn_cmd("powershell",&["-NoProfile","-Command",&script])}
   else{let code=match a{"volume_up"=>175,"volume_down"=>174,"mute"=>173,"play_pause"=>179,"next"=>176,_=>177}; let script=format!("$w=New-Object -ComObject WScript.Shell;$w.SendKeys([char]{code})"); spawn_cmd("powershell",&["-NoProfile","-Command",&script])}
 } else if a.starts_with("volume")||a=="mute"{spawn_cmd("pactl",&["set-sink-volume","@DEFAULT_SINK@",match a{"volume_up"=>"+5%","volume_down"=>"-5%",_=>"0%"}])||spawn_cmd("amixer",&["set","Master",match a{"volume_up"=>"5%+","volume_down"=>"5%-",_=>"toggle"}])}
 else if a=="brightness"{spawn_cmd("brightnessctl",&["set",&format!("{}%",req.value.clamp(0,100))])}
 else{spawn_cmd("playerctl",&[match a{"play_pause"=>"play-pause","next"=>"next",_=>"previous"}])};
 app.log("media",a); Json(serde_json::json!({"ok":ok,"action":a})).into_response()}

#[optimize(size)]
async fn config_export(State(app):State<Shared>,headers:HeaderMap)->Response{if let Err(r)=require(&app,&headers){return r;}
 let cfg=app.config.lock().unwrap().clone(); let Some(cfg)=cfg else{return err(StatusCode::PRECONDITION_FAILED,"Sin configurar.")};
 // Copia SIN secretos: ni contraseña, ni TOTP, ni webhook.
 Json(serde_json::json!({"app":"MiPC","version":env!("CARGO_PKG_VERSION"),"pc_name":cfg.pc_name,"mac":cfg.mac,"roots":cfg.roots,"programs":cfg.programs})).into_response()}
#[derive(Deserialize)] struct ConfigImport{#[serde(default)]pc_name:String,#[serde(default)]mac:String,#[serde(default)]roots:Vec<String>,#[serde(default)]programs:Vec<Program>}
#[optimize(size)]
async fn config_import(State(app):State<Shared>,headers:HeaderMap,Json(req):Json<ConfigImport>)->Response{if let Err(r)=require(&app,&headers){return r;}
 if req.roots.len()>20||req.programs.len()>100{return err(StatusCode::BAD_REQUEST,"Demasiadas carpetas o programas.");}
 let snapshot={let mut g=app.config.lock().unwrap(); let Some(cfg)=g.as_mut() else{return err(StatusCode::PRECONDITION_FAILED,"Sin configurar.")};
  if !req.pc_name.is_empty(){cfg.pc_name=req.pc_name.chars().take(60).collect();}
  if !req.mac.is_empty(){cfg.mac=req.mac.chars().take(17).collect();}
  if !req.roots.is_empty(){cfg.roots=req.roots;}
  if !req.programs.is_empty(){cfg.programs=req.programs;}
  cfg.clone()};
 if app.save_config(&snapshot).is_err(){return err(StatusCode::INTERNAL_SERVER_ERROR,"No se pudo guardar.");}
 app.log("config_importada","Copia de configuración restaurada (sin secretos)");
 Json(serde_json::json!({"ok":true})).into_response()}
async fn alerts(State(app):State<Shared>,headers:HeaderMap)->Response{if let Err(r)=require(&app,&headers){return r;}
 let mut sys=System::new(); sys.refresh_cpu_usage(); std::thread::sleep(Duration::from_millis(200)); sys.refresh_cpu_usage();
 let cpu=sys.global_cpu_usage();
 let comps=Components::new_with_refreshed_list();
 let temp=comps.iter().filter_map(|c|c.temperature()).fold(0.0f32,f32::max);
 let mut list=Vec::new();
 if temp>=80.0{list.push(serde_json::json!({"kind":"calor","level":"alta","message":format!("Temperatura {temp:.0} °C: tu PC va caliente.")}));}
 else if cpu>=85.0{list.push(serde_json::json!({"kind":"calor","level":"media","message":format!("CPU al {cpu:.0}%: tu PC va cargado/caliente.")}));}
 if let Some(p)=app.scheduled.lock().unwrap().as_ref(){list.push(serde_json::json!({"kind":"energia","level":"info","message":format!("Acción programada: {}",p.0)}));}
 Json(serde_json::json!({"cpu_percent":cpu,"temp_c":if temp>0.0{Some(temp)}else{None},"alerts":list})).into_response()}
async fn widget(State(app):State<Shared>,headers:HeaderMap)->Response{if let Err(r)=require(&app,&headers){return r;}
 let mut sys=System::new(); sys.refresh_cpu_usage(); sys.refresh_memory();
 Json(serde_json::json!({"hostname":System::host_name().unwrap_or_default(),"cpu":sys.global_cpu_usage(),"ram_percent":if sys.total_memory()>0{sys.used_memory() as f64/sys.total_memory() as f64*100.0}else{0.0},"uptime_secs":System::uptime(),"pending":app.scheduled.lock().unwrap().as_ref().map(|x|x.0.clone())})).into_response()}


#[optimize(size)]
fn detect_pc() -> serde_json::Value {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
    let folders: Vec<String> = ["Documentos","Documents","Descargas","Downloads","Imágenes","Pictures","Vídeos","Videos","Escritorio","Desktop","Música","Music"]
        .iter().map(|f| format!("{home}/{f}")).filter(|f| PathBuf::from(f).is_dir()).collect();
    let mut nets = Vec::new();
    let networks = sysinfo::Networks::new_with_refreshed_list();
    for (name, data) in &networks {
        let mac = data.mac_address().to_string();
        let ips: Vec<String> = data.ip_networks().iter().map(|n| n.addr.to_string()).collect();
        if mac != "00:00:00:00:00:00" { nets.push(serde_json::json!({"name":name,"mac":mac,"ips":ips})); }
    }
    let known: &[(&str,&[&str])] = &[
        ("Chrome",&["C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe","/usr/bin/google-chrome","/usr/bin/chromium"]),
        ("Spotify",&["C:\\Users\\Public\\Spotify.exe","/usr/bin/spotify"]),
        ("Explorador",&["C:\\Windows\\explorer.exe","/usr/bin/nautilus"]),
        ("VS Code",&["C:\\Program Files\\Microsoft VS Code\\Code.exe","/usr/bin/code"]),
        ("Discord",&["/usr/bin/discord"]),("Steam",&["C:\\Program Files (x86)\\Steam\\steam.exe","/usr/bin/steam"]),
        ("OBS",&["C:\\Program Files\\obs-studio\\bin\\64bit\\obs64.exe","/usr/bin/obs"]),
        ("Firefox",&["C:\\Program Files\\Mozilla Firefox\\firefox.exe","/usr/bin/firefox"]),
        ("Edge",&["C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe"]),
        ("VLC",&["C:\\Program Files\\VideoLAN\\VLC\\vlc.exe","/usr/bin/vlc"]),
    ];
    let programs: Vec<_> = known.iter().filter_map(|(n,paths)| paths.iter().find(|p| PathBuf::from(p).exists()).map(|p| serde_json::json!({"name":n,"command":p}))).collect();
    serde_json::json!({"hostname":System::host_name().unwrap_or_else(||"Mi PC".into()),"home":home,"folders":folders,"networks":nets,"programs":programs,"os":std::env::consts::OS})
}
async fn onboard_get(State(app):State<Shared>,headers:HeaderMap)->Response{
    if let Err(r)=require(&app,&headers){return r;}
    let cfg=app.config.lock().unwrap().clone();
    Json(serde_json::json!({"detected":detect_pc(),"saved":{"pc_name":cfg.as_ref().map(|c|c.pc_name.clone()).unwrap_or_default(),"mac":cfg.as_ref().map(|c|c.mac.clone()).unwrap_or_default(),"roots":cfg.as_ref().map(|c|c.roots.clone()).unwrap_or_default(),"onboarded":cfg.as_ref().map(|c|c.onboarded).unwrap_or(false)}})).into_response()
}
#[derive(Deserialize)] struct OnboardReq{#[serde(default)]pc_name:String,#[serde(default)]mac:String,#[serde(default)]roots:Vec<String>,#[serde(default)]programs:Vec<Program>}
#[optimize(size)]
async fn onboard_post(State(app):State<Shared>,headers:HeaderMap,Json(req):Json<OnboardReq>)->Response{
    if let Err(r)=require(&app,&headers){return r;}
    if req.pc_name.len()>60||req.mac.len()>20||req.roots.len()>20||req.programs.len()>50{return err(StatusCode::BAD_REQUEST,"Datos no válidos.");}
    let roots:Vec<String>=req.roots.into_iter().filter(|r|PathBuf::from(r).is_dir()).collect();
    {
        let mut guard=app.config.lock().unwrap();
        let Some(cfg)=guard.as_mut() else {return err(StatusCode::BAD_REQUEST,"Sin configurar.")};
        cfg.pc_name=req.pc_name.trim().to_string(); cfg.mac=req.mac.trim().to_uppercase();
        if !roots.is_empty(){cfg.roots=roots;}
        for mut pr in req.programs{ if pr.id.is_empty(){pr.id=random_token()[..8].to_string();} if !cfg.programs.iter().any(|x|x.name==pr.name){cfg.programs.push(pr);} }
        cfg.onboarded=true;
        let snap=cfg.clone(); drop(guard); let _=app.save_config(&snap);
    }
    app.log("onboarding","PC configurado por el usuario");
    Json(serde_json::json!({"ok":true})).into_response()
}


fn valid_discord_webhook(u:&str)->bool{ u.starts_with("https://discord.com/api/webhooks/")||u.starts_with("https://discordapp.com/api/webhooks/") }
#[derive(Deserialize)] struct DiscordCfg{#[serde(default)]webhook:String}
async fn discord_config(State(app):State<Shared>,headers:HeaderMap,Json(req):Json<DiscordCfg>)->Response{
    if let Err(r)=require(&app,&headers){return r;}
    if !req.webhook.is_empty()&&!valid_discord_webhook(&req.webhook){return err(StatusCode::BAD_REQUEST,"Webhook de Discord no válido.");}
    let snap={let mut g=app.config.lock().unwrap(); let Some(c)=g.as_mut() else {return err(StatusCode::BAD_REQUEST,"Sin configurar.")}; c.discord_webhook=req.webhook.trim().to_string(); c.clone()};
    let _=app.save_config(&snap); app.log("discord","Webhook actualizado");
    Json(serde_json::json!({"ok":true,"configured":!snap.discord_webhook.is_empty()})).into_response()
}
#[derive(Deserialize)] struct DiscordShare{#[serde(default)]kind:String}
#[optimize(size)]
async fn discord_share(State(app):State<Shared>,headers:HeaderMap,Json(req):Json<DiscordShare>)->Response{
    if let Err(r)=require(&app,&headers){return r;}
    let (webhook,pc_name)={let g=app.config.lock().unwrap(); let Some(c)=g.as_ref() else {return err(StatusCode::BAD_REQUEST,"Sin configurar.")}; (c.discord_webhook.clone(),c.pc_name.clone())};
    if !valid_discord_webhook(&webhook){return err(StatusCode::BAD_REQUEST,"Configura primero tu webhook de Discord en Más.");}
    let mut sys=System::new(); sys.refresh_cpu_usage(); sys.refresh_memory();
    let name=if pc_name.is_empty(){System::host_name().unwrap_or_else(||"Mi PC".into())}else{pc_name};
    let ram=if sys.total_memory()>0{sys.used_memory() as f64/sys.total_memory() as f64*100.0}else{0.0};
    let payload=serde_json::json!({"username":"MiPC","embeds":[{"title":format!("🖥️ {name}"),"description":format!("CPU {:.0}% · RAM {:.0}% · encendido {}h",sys.global_cpu_usage(),ram,System::uptime()/3600),"color":2278361,"footer":{"text":"MiPC · compartido por su dueño"}}]});
    let kind=req.kind.clone();
    let result=tokio::task::spawn_blocking(move||{
        if kind=="screenshot"{
            let dest=std::env::temp_dir().join(format!("mipc-discord-{}.png",random_token()[..8].to_string()));
            if capture_screen(&dest){
                let bytes=std::fs::read(&dest).unwrap_or_default(); let _=std::fs::remove_file(&dest);
                // multipart manual con ureq
                let boundary="mipc-boundary-42";
                let mut body=Vec::new();
                body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json\r\n\r\n{}\r\n",payload).as_bytes());
                body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"files[0]\" filename=\"mipc.png\"\r\nContent-Type: image/png\r\n\r\n").as_bytes());
                body.extend_from_slice(&bytes);
                body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
                return ureq::post(&webhook).set("Content-Type",&format!("multipart/form-data; boundary={boundary}")).send_bytes(&body).map(|_|()).map_err(|e|e.to_string());
            }
        }
        ureq::post(&webhook).send_json(payload).map(|_|()).map_err(|e|e.to_string())
    }).await;
    match result{Ok(Ok(()))=>{app.log("discord","Estado compartido en Discord");Json(serde_json::json!({"ok":true})).into_response()}
        _=>err(StatusCode::BAD_GATEWAY,"Discord no aceptó el envío. Revisa el webhook.")}
}


async fn mem_reduct(State(app):State<Shared>,headers:HeaderMap)->Response{
    if let Err(r)=require(&app,&headers){return r;}
    let mut sys=System::new(); sys.refresh_memory(); let before=sys.used_memory();
    #[cfg(windows)]
    {
        // Working-set trim seguro (estilo Mem Reduct): EmptyWorkingSet por proceso, sin matar nada.
        let script=r#"$sig='[DllImport("psapi.dll")] public static extern bool EmptyWorkingSet(IntPtr h);'; $t=Add-Type -MemberDefinition $sig -Name Mem -Namespace MiPC -PassThru; Get-Process | ForEach-Object { try { [void]$t::EmptyWorkingSet($_.Handle) } catch {} }"#;
        let _=std::process::Command::new("powershell").args(["-NoProfile","-Command",script]).output();
    }
    #[cfg(not(windows))]
    { let _=std::process::Command::new("sync").output(); }
    std::thread::sleep(std::time::Duration::from_millis(600));
    sys.refresh_memory(); let after=sys.used_memory();
    app.log("memoria", &format!("Liberar RAM: {} MB -> {} MB", before/1_000_000, after/1_000_000));
    Json(serde_json::json!({"ok":true,"before_mb":before/1_000_000,"after_mb":after/1_000_000,"freed_mb":(before as i64-after as i64)/1_000_000,"note":if cfg!(windows){"Working set recortado, sin cerrar procesos"}else{"En Linux solo sync; el recorte real es en Windows"}})).into_response()
}
async fn away_mode(State(app):State<Shared>,headers:HeaderMap)->Response{
    if let Err(r)=require(&app,&headers){return r;}
    app.log("fuera","Modo estoy fuera activado");
    Json(serde_json::json!({"ok":true,"hint":"Bloquea desde Energía y comparte estado en Discord con un toque"})).into_response()
}

async fn static_file(AxPath(path): AxPath<String>) -> Response {
    serve_static(&format!("assets/{path}"))
}

async fn index() -> Response {
    serve_static("index.html")
}

async fn activity_clear(State(app):State<Shared>,headers:HeaderMap)->Response{if let Err(r)=require(&app,&headers){return r;} app.log.lock().unwrap().clear(); app.log("actividad_borrada","Registro vaciado"); Json(serde_json::json!({"ok":true})).into_response()}
async fn security_headers(req:axum::extract::Request,next:middleware::Next)->Response{let mut r=next.run(req).await;let h=r.headers_mut();h.insert(header::X_CONTENT_TYPE_OPTIONS,"nosniff".parse().unwrap());h.insert(header::X_FRAME_OPTIONS,"DENY".parse().unwrap());h.insert(header::REFERRER_POLICY,"no-referrer".parse().unwrap());h.insert(header::CACHE_CONTROL,"no-store".parse().unwrap());h.insert("content-security-policy","default-src 'self'; img-src 'self' blob: data:; style-src 'self' 'unsafe-inline'; script-src 'self'; connect-src 'self'; frame-ancestors 'none'".parse().unwrap());r}
fn serve_static(rel: &str) -> Response {
    let exe=std::env::current_exe().ok().and_then(|p|p.parent().map(|x|x.to_path_buf())).unwrap_or_default();
    let base=[PathBuf::from("frontend/dist"),exe.join("frontend/dist"),exe.join("../frontend/dist")].into_iter().find(|p|p.join("index.html").exists()).unwrap_or_else(||PathBuf::from("frontend/dist"));
    let Some(path) = mipc::safe_join(&base, rel) else {
        return err(StatusCode::NOT_FOUND, "No encontrado.");
    };
    let path = if path.is_dir() { path.join("index.html") } else { path };
    match std::fs::read(&path) {
        Ok(bytes) => {
            let mime = match path.extension().and_then(|e| e.to_str()) {
                Some("html") => "text/html; charset=utf-8",
                Some("js") => "text/javascript",
                Some("css") => "text/css",
                Some("json") | Some("webmanifest") => "application/json",
                Some("svg") => "image/svg+xml",
                Some("png") => "image/png",
                _ => "application/octet-stream",
            };
            ([(header::CONTENT_TYPE, mime)], bytes).into_response()
        }
        Err(_) => (
            StatusCode::NOT_FOUND,
            "Frontend no compilado. Ejecuta: cd frontend && npm install && npm run build",
        )
            .into_response(),
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("wol") {
        // Uso: mipc wol AA:BB:CC:DD:EE:FF [broadcast]
        let mac = args.get(2).cloned().unwrap_or_default();
        let broadcast = args.get(3).cloned().unwrap_or_else(default_broadcast);
        match mipc::send_wol(&mac, &broadcast) {
            Ok(()) => println!("Paquete Wake on LAN enviado a {mac}"),
            Err(e) => {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
        }
        return;
    }

    let config_path = PathBuf::from(
        std::env::var("MIPC_CONFIG").unwrap_or_else(|_| "mipc-config.json".into()),
    );
    let config = std::fs::read_to_string(&config_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());
    let setup_code=std::env::var("MIPC_SETUP_CODE").unwrap_or_else(|_|random_token()[..8].to_uppercase());
    if config.is_none(){println!("Código de instalación (solo primera vez): {setup_code}");}
    let app: Shared = Arc::new(App {
        setup_code, last_totp_step: Mutex::new(0),
        config: Mutex::new(config),
        config_path,
        sessions: Mutex::new(HashMap::new()),
        login_fails: Mutex::new(Vec::new()),
        scheduled: Mutex::new(None),
        log: Mutex::new(Vec::new()), history: Mutex::new(Vec::new()), clipboard: Mutex::new(String::new()), notifications: Mutex::new(Vec::new()),
    });

    let router = Router::new()
        .route("/", get(index))
        .route("/assets/{*path}", get(static_file))
        .route("/manifest.webmanifest", get(|| async { serve_static("manifest.webmanifest") }))
        .route("/sw.js", get(|| async { serve_static("sw.js") }))
        .route("/icon.svg", get(|| async { serve_static("icon.svg") }))
        .route("/icon-192.png", get(|| async { serve_static("icon-192.png") }))
        .route("/icon-512.png", get(|| async { serve_static("icon-512.png") }))
        .route("/icons/{*path}", get(|AxPath(path): AxPath<String>| async move { serve_static(&format!("icons/{path}")) }))
        .route("/api/state", get(state))
        .route("/api/onboard", get(onboard_get).post(onboard_post))
        .route("/api/discord/config", post(discord_config))
        .route("/api/discord/share", post(discord_share))
        .route("/api/memory/reduct", post(mem_reduct))
        .route("/api/away", post(away_mode))
        .route("/api/setup", post(setup))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/sessions/revoke", post(revoke_all))
        .route("/api/auth/2fa/enable", post(twofa_enable))
        .route("/api/auth/2fa/confirm", post(twofa_confirm))
        .route("/api/auth/2fa/disable", post(twofa_disable))
        .route("/api/status", get(status))
        .route("/api/power", post(power))
        .route("/api/power/cancel", post(power_cancel))
        .route("/api/power/pending", get(power_pending))
        .route("/api/programs", get(programs).post(program_add))
        .route("/api/programs/{id}/launch", post(program_launch))
        .route("/api/programs/{id}", delete(program_delete))
        .route("/api/process/kill", post(process_kill))
        .route("/api/files", get(files_list))
        .route("/api/files/download", get(files_download))
        .route("/api/files/upload", post(files_upload).layer(DefaultBodyLimit::max(512*1024*1024)))
        .route("/api/screenshot", get(screenshot))
        .route("/api/wol", post(wol))
        .route("/api/activity", get(activity))
        .route("/api/activity/clear", delete(activity_clear))
        .route("/api/history", get(history))
        .route("/api/clipboard", get(clipboard_get).post(clipboard_set))
        .route("/api/open-url", post(open_url))
        .route("/api/notify", post(notify))
        .route("/api/notifications", get(notifications))
        .route("/api/files/search", get(files_search))
        .route("/api/media", post(media))
        .route("/api/widget", get(widget))
        .route("/api/config/export", get(config_export))
        .route("/api/config/import", post(config_import))
        .route("/api/alerts", get(alerts))
        .route("/api/health", get(|| async { Json(serde_json::json!({"ok":true,"app":"MiPC","version":env!("CARGO_PKG_VERSION")})) }))
        .layer(DefaultBodyLimit::max(1024*1024))
        .layer(middleware::from_fn(security_headers))
        .with_state(app);

    // Solo localhost: el acceso remoto va por Tailscale Serve, nunca directo.
    let port: u16 = std::env::var("MIPC_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(18081);
    let addr = format!("127.0.0.1:{port}");
    println!("MiPC escuchando en http://{addr}");
    println!("Acceso desde el móvil: tailscale serve --bg {port}");
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("bind");
    axum::serve(listener, router).await.expect("serve");
}
