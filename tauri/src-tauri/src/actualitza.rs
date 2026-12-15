// Versions noves (com xoriguer-actualitza-escriptori.js d'Electron).
// - En obrir el programa (com a molt un cop cada 20 h) mira https://xoriguer.dev/versions/<APP>/versio.json (si no respon,
//   el mirall de GitHub) i, si «versio» és més nova, pregunta si es vol actualitzar, amb «Què hi ha de nou» (camp «millores»).
// - «Actualitza ara»: baixa l'instal·lador («url»), en comprova el sha256, l'executa en silenci (/S /R: el torna a obrir) i es tanca.
//   Programa portable (config::PORTABLE, un sol .exe): baixa l'.exe nou, el posa al lloc del que s'està fent servir i el torna a obrir.
//   Si falla, ofereix la baixada al navegador.
// - El botó «Busca actualitzacions» de la web crida window.xoriguerEscriptori.busca(idioma) (ordre «busca»).
// - Proves: XORIGUER_VERSIO_PROVA=1.0.0 fa veure que el programa és d'aquesta versió; XORIGUER_NO_INSTAL=1 baixa i comprova però no instal·la.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::PathBuf, process::Command, sync::atomic::{AtomicBool, Ordering}, time::{Duration, SystemTime, UNIX_EPOCH}};
use tauri::{window::{ProgressBarState, ProgressBarStatus}, AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use crate::config;

static EN_CURS: AtomicBool = AtomicBool::new(false);

struct Txt { titol: &'static str, text: &'static str, det: &'static str, baixa: &'static str, tard: &'static str, darrera: &'static str,
             error: &'static str, ok: &'static str, nou: &'static str, baixant: &'static str, falla: &'static str, web: &'static str }

const CA: Txt = Txt { titol: "Hi ha una versió nova", text: "Hi ha la versió {v} de {n} (tu tens la {a}).", det: "S'instal·la per sobre: no es perd res. El programa es tancarà i es tornarà a obrir sol.", baixa: "Actualitza ara", tard: "Més tard",
    darrera: "Ja tens la darrera versió ({a}).", error: "No s'ha pogut comprovar. Tens connexió a Internet?", ok: "D'acord", nou: "Què hi ha de nou",
    baixant: "Baixant la versió {v}…", falla: "No s'ha pogut actualitzar ({e}).", web: "Baixa-la amb el navegador" };
const ES: Txt = Txt { titol: "Hay una versión nueva", text: "Hay la versión {v} de {n} (tú tienes la {a}).", det: "Se instala encima: no se pierde nada. El programa se cerrará y se volverá a abrir solo.", baixa: "Actualizar ahora", tard: "Más tarde",
    darrera: "Ya tienes la última versión ({a}).", error: "No se ha podido comprobar. ¿Tienes conexión a Internet?", ok: "Aceptar", nou: "Novedades",
    baixant: "Descargando la versión {v}…", falla: "No se ha podido actualizar ({e}).", web: "Descargarla con el navegador" };
const FR: Txt = Txt { titol: "Une nouvelle version est disponible", text: "La version {v} de {n} est disponible (vous avez la {a}).", det: "Elle s'installe par-dessus : rien n'est perdu. Le programme se fermera et se rouvrira tout seul.", baixa: "Mettre à jour", tard: "Plus tard",
    darrera: "Vous avez déjà la dernière version ({a}).", error: "Impossible de vérifier. Êtes-vous connecté à Internet ?", ok: "OK", nou: "Nouveautés",
    baixant: "Téléchargement de la version {v}…", falla: "Impossible de mettre à jour ({e}).", web: "La télécharger avec le navigateur" };
const EN: Txt = Txt { titol: "A new version is available", text: "Version {v} of {n} is available (you have {a}).", det: "It installs over the current one: nothing is lost. The program will close and reopen by itself.", baixa: "Update now", tard: "Later",
    darrera: "You already have the latest version ({a}).", error: "Couldn't check. Are you connected to the Internet?", ok: "OK", nou: "What's new",
    baixant: "Downloading version {v}…", falla: "Couldn't update ({e}).", web: "Download it with the browser" };

fn fitxer(app: &AppHandle) -> Option<PathBuf> { app.path().app_local_data_dir().ok().map(|d| d.join("xoriguer-actualitza.json")) }
fn llegeix(app: &AppHandle) -> Value {
    fitxer(app).and_then(|f| fs::read_to_string(f).ok()).and_then(|s| serde_json::from_str(&s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}
fn desa(app: &AppHandle, e: &Value) {
    if let Some(f) = fitxer(app) {
        if let Some(d) = f.parent() { let _ = fs::create_dir_all(d); }
        let _ = fs::write(f, e.to_string());
    }
}
fn idioma_de(app: &AppHandle) -> String {
    let l = llegeix(app)["idioma"].as_str().map(String::from).or_else(sys_locale::get_locale).unwrap_or_else(|| "ca".into());
    l.chars().take(2).collect::<String>().to_lowercase()
}
fn textos(app: &AppHandle) -> &'static Txt {
    match idioma_de(app).as_str() { "ca" => &CA, "es" => &ES, "fr" => &FR, _ => &EN }
}
fn versio(app: &AppHandle) -> String {
    std::env::var("XORIGUER_VERSIO_PROVA").unwrap_or_else(|_| app.package_info().version.to_string())
}
fn mes_nova(a: &str, b: &str) -> bool {
    let p = |v: &str| v.trim_start_matches(['v', 'V']).split(['.', ' ', '-']).map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (x, y) = (p(a), p(b));
    for i in 0..x.len().max(y.len()) {
        let (m, n) = (x.get(i).copied().unwrap_or(0), y.get(i).copied().unwrap_or(0));
        if m != n { return m > n; }
    }
    false
}
fn ara() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }
fn f(s: &str, app: &AppHandle, v: &str, e: &str) -> String {
    s.replace("{v}", v).replace("{n}", config::NOM).replace("{a}", &versio(app)).replace("{e}", e)
}
/// les millores de la versió nova en l'idioma del programa (si no n'hi ha, en català)
fn millores(app: &AppHandle, j: &Value) -> String {
    let m = &j["millores"];
    let v = if m[idioma_de(app)].is_null() { &m["ca"] } else { &m[idioma_de(app)] };
    let s = match v {
        Value::String(s) => s.trim().to_string(),
        Value::Array(a) => a.iter().filter_map(|x| x.as_str()).map(str::trim).filter(|x| !x.is_empty()).map(|x| format!("• {x}")).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    };
    s.chars().take(1500).collect()
}

fn agent(segons: u64) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(segons))).build().into()
}
fn baixa_json(url: &str) -> Result<Value, String> {
    agent(15).get(url).call().map_err(|e| e.to_string())?.body_mut().read_json::<Value>().map_err(|e| e.to_string())
}

fn avis(app: &AppHandle, missatge: String, tipus: MessageDialogKind, botons: MessageDialogButtons) -> bool {
    let mut d = app.dialog().message(missatge).title(config::NOM).kind(tipus).buttons(botons);
    if let Some(w) = app.get_webview_window("main") { d = d.parent(&w); }
    d.blocking_show()
}

pub fn en_obrir(app: AppHandle) {
    std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(3)); comprova(&app, false) });
}

#[tauri::command]
pub fn busca(app: AppHandle, idioma: Option<String>) {
    posa_idioma(&app, idioma);
    std::thread::spawn(move || comprova(&app, true));
}

#[tauri::command]
pub fn idioma(app: AppHandle, idioma: Option<String>) { posa_idioma(&app, idioma); }

fn posa_idioma(app: &AppHandle, l: Option<String>) {
    let Some(l) = l.filter(|l| !l.is_empty() && l.len() < 20) else { return };
    let mut e = llegeix(app);
    if e["idioma"].as_str() != Some(l.as_str()) { e["idioma"] = json!(l); desa(app, &e); }
}

fn comprova(app: &AppHandle, manual: bool) {
    let mut e = llegeix(app);
    if !manual && ara().saturating_sub(e["ultima"].as_u64().unwrap_or(0)) < 20 * 3600 * 1000 { return; }
    e["ultima"] = json!(ara());
    desa(app, &e);
    let t = textos(app);
    // xoriguer.dev, i si no respon (bloqueig de LaLiga), el mirall de GitHub
    let j = baixa_json(&format!("https://xoriguer.dev/versions/{}/versio.json?t={}", config::APP, ara()))
        .or_else(|_| baixa_json(&format!("https://xorigu3r.github.io/versions/{}/versio.json?t={}", config::APP, ara())));
    let Ok(j) = j else {
        if manual { avis(app, t.error.into(), MessageDialogKind::Warning, MessageDialogButtons::OkCustom(t.ok.into())); }
        return;
    };
    let nova = j["versio"].as_str().filter(|v| j["url"].is_string() && mes_nova(v, &versio(app))).map(String::from);
    let Some(v) = nova else {
        if manual { avis(app, f(t.darrera, app, "", ""), MessageDialogKind::Info, MessageDialogButtons::OkCustom(t.ok.into())); }
        return;
    };
    if !manual && e["tancada"].as_str() == Some(v.as_str()) { return; }
    let m = millores(app, &j);
    let text = format!("{}\n\n{}{}\n\n{}", t.titol, f(t.text, app, &v, ""), if m.is_empty() { String::new() } else { format!("\n\n{}:\n{}", t.nou, m) }, t.det);
    if avis(app, text, MessageDialogKind::Info, MessageDialogButtons::OkCancelCustom(t.baixa.into(), t.tard.into())) {
        actualitza(app, &j, &v);
    } else if !manual {
        e["tancada"] = json!(v);
        desa(app, &e);
    }
}

fn actualitza(app: &AppHandle, j: &Value, v: &str) {
    if EN_CURS.swap(true, Ordering::SeqCst) { return; }
    let t = textos(app);
    let url = j["url"].as_str().unwrap_or_default().to_string();
    let w = app.get_webview_window("main");
    let titol = w.as_ref().and_then(|w| w.title().ok()).unwrap_or_default();
    let progres = |fr: Option<f64>| {
        if let Some(w) = &w {
            match fr {
                Some(fr) => {
                    let pc = (fr * 100.0).round() as u64;
                    let _ = w.set_title(&format!("{} {} %", f(t.baixant, app, v, ""), pc));
                    let _ = w.set_progress_bar(ProgressBarState { status: Some(ProgressBarStatus::Normal), progress: Some(pc) });
                }
                None => {
                    let _ = w.set_title(&titol);
                    let _ = w.set_progress_bar(ProgressBarState { status: Some(ProgressBarStatus::None), progress: None });
                }
            }
        }
    };
    let dest = std::env::temp_dir().join(format!("{}-{}-instalador.exe", config::APP, v));
    let r = baixa(&url, j["sha256"].as_str(), &dest, &progres);
    match r {
        Ok(()) if std::env::var_os("XORIGUER_NO_INSTAL").is_some() => {
            eprintln!("XORIGUER_NO_INSTAL: baixat i comprovat {}", dest.display());
            progres(None);
            EN_CURS.store(false, Ordering::SeqCst);
        }
        Ok(()) if config::PORTABLE => match substitueix(&dest) {
            Ok(exe) => match Command::new(&exe).spawn() {
                Ok(_) => { std::thread::sleep(Duration::from_millis(300)); app.exit(0); }
                Err(e) => falla(app, t, &url, &e.to_string(), &progres),
            },
            Err(e) => falla(app, t, &url, &e, &progres),
        },
        Ok(()) => {
            // instal·lació en silenci per sobre de l'actual; /R torna a obrir el programa en acabar
            match Command::new(&dest).args(["/S", "/R"]).spawn() {
                Ok(_) => { std::thread::sleep(Duration::from_millis(600)); app.exit(0); }
                Err(e) => falla(app, t, &url, &e.to_string(), &progres),
            }
        }
        Err(e) => falla(app, t, &url, &e, &progres),
    }
}

fn falla(app: &AppHandle, t: &Txt, url: &str, e: &str, progres: &dyn Fn(Option<f64>)) {
    progres(None);
    EN_CURS.store(false, Ordering::SeqCst);
    if avis(app, f(t.falla, app, "", e), MessageDialogKind::Warning, MessageDialogButtons::OkCancelCustom(t.web.into(), t.ok.into())) {
        crate::obre_fora(url);
    }
}

fn baixa(url: &str, sha: Option<&str>, dest: &PathBuf, progres: &dyn Fn(Option<f64>)) -> Result<(), String> {
    if !url.starts_with("https://") { return Err("url".into()); }
    let mut r = agent(600).get(url).call().map_err(|e| e.to_string())?;
    let total = r.headers().get("content-length").and_then(|h| h.to_str().ok()).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
    let mut rd = r.body_mut().with_config().limit(1 << 30).reader();
    let mut h = Sha256::new();
    let mut cos = Vec::with_capacity(total as usize);
    let mut buf = vec![0u8; 1 << 16];
    let mut darrer = 0u64;
    loop {
        let n = rd.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        h.update(&buf[..n]);
        cos.extend_from_slice(&buf[..n]);
        if total > 0 {
            let pc = cos.len() as u64 * 100 / total;
            if pc != darrer { darrer = pc; progres(Some((cos.len() as f64 / total as f64).min(0.99))); }
        }
    }
    if let Some(sha) = sha {
        let fet = h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>();
        if !fet.eq_ignore_ascii_case(sha) { return Err("sha256".into()); }
    }
    fs::write(dest, cos).map_err(|e| e.to_string())
}

/// Portable: l'.exe que s'està fent servir es pot canviar de nom (no esborrar): passa a <nom>.vell i el nou ocupa el seu lloc.
fn substitueix(nou: &PathBuf) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let vell = exe.with_extension("exe.vell");
    let _ = fs::remove_file(&vell);
    fs::rename(&exe, &vell).map_err(|e| e.to_string())?;
    if let Err(e) = fs::copy(nou, &exe) {
        let _ = fs::rename(&vell, &exe);
        return Err(e.to_string());
    }
    let _ = fs::remove_file(nou);
    Ok(exe)
}

/// En obrir el programa portable, esborra l'.exe de la versió anterior (si n'hi ha).
pub fn neteja_portable() {
    if config::PORTABLE {
        if let Ok(exe) = std::env::current_exe() {
            let _ = fs::remove_file(exe.with_extension("exe.vell"));
        }
    }
}
