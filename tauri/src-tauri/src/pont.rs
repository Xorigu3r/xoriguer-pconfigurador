// Pont entre la pàgina i el programa (el que a Electron feia el preload):
// - window.xoriguerEscriptori { busca(idioma), idioma(idioma) }: botó «Busca actualitzacions» (config::PONT_ACTUALITZA).
// - window.natiu { obte(url), obre(url), so }: PConfigurador (config::PONT_BOTIGUES); obte només a les botigues permeses.
// - Fitxers oberts amb el programa (doble clic, «Obre amb»): window.<config::OBRE_FITXER>(nom, bytes) (Xoriguer FIT).
use crate::config;
use std::{path::Path, sync::Mutex};
use tauri::{AppHandle, Manager};

pub fn script() -> String {
    let mut s = String::from(
        "(() => { const crida = (o, a) => window.__TAURI_INTERNALS__.invoke(o, a);\n",
    );
    if config::PONT_ACTUALITZA {
        s.push_str(
            "Object.defineProperty(window, 'xoriguerEscriptori', { value: Object.freeze({
  busca: (l) => crida('busca', { idioma: l == null ? null : String(l) }),
  idioma: (l) => { crida('idioma', { idioma: l == null ? null : String(l) }).catch(() => {}); } }) });\n",
        );
    }
    if config::PONT_BOTIGUES {
        s.push_str(
            "const descodifica = (bytes, tipus) => { // com descodifica() de botigues.js: el joc de caràcters de la botiga
  let cs = ((tipus || '').match(/charset=([\\w-]+)/i) || [])[1];
  if (!cs) cs = (new TextDecoder('latin1').decode(bytes.slice(0, 2048)).match(/<meta[^>]+charset=[\"']?([\\w-]+)/i) || [])[1] || 'utf-8';
  try { return new TextDecoder(cs.toLowerCase()).decode(bytes); } catch { return new TextDecoder('utf-8').decode(bytes); } };
Object.defineProperty(window, 'natiu', { value: Object.freeze({
  obte: async (url) => { const r = await crida('obte', { url: String(url) }); return { text: descodifica(new Uint8Array(r.cos), r.tipus), url: r.url }; },
  obre: (url) => crida('obre', { url: String(url) }),
  so: 'win32' }) });\n",
        );
    }
    s.push_str("})();");
    s
}

// ---- PConfigurador: pàgines de les botigues (sense CORS) ----
const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";

#[derive(serde::Serialize)]
pub struct Pagina { cos: Vec<u8>, tipus: String, url: String }

#[tauri::command]
pub async fn obte(url: String) -> Result<Pagina, String> {
    if !config::PONT_BOTIGUES || !config::BOTIGUES.iter().any(|b| url.starts_with(b)) {
        return Err("URL no permesa".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        use ureq::ResponseExt;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(25)))
            .build()
            .into();
        let mut r = agent
            .get(&url)
            .header("User-Agent", UA)
            .header("Accept-Language", "es-ES,es;q=0.9")
            .call()
            .map_err(|e| e.to_string())?;
        let tipus = r.headers().get("content-type").and_then(|h| h.to_str().ok()).unwrap_or("").to_string();
        let fi = r.get_uri().to_string();
        let cos = r.body_mut().with_config().limit(20 << 20).read_to_vec().map_err(|e| e.to_string())?;
        Ok(Pagina { cos, tipus, url: fi })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn obre(url: String) {
    if config::PONT_BOTIGUES && url.starts_with("https://") {
        crate::obre_fora(&url);
    }
}

// ---- fitxers oberts amb el programa ----
static PENDENTS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static LLEST: Mutex<bool> = Mutex::new(false);

pub fn obre_fitxers(app: &AppHandle, args: &[String]) {
    if config::OBRE_FITXER.is_empty() {
        return;
    }
    let ok: Vec<String> = args
        .iter()
        .filter(|a| {
            let p = Path::new(a.as_str());
            p.is_file()
                && p.extension().and_then(|e| e.to_str()).map(|e| config::FITXERS.iter().any(|x| x.eq_ignore_ascii_case(e))).unwrap_or(false)
        })
        .cloned()
        .collect();
    if ok.is_empty() {
        return;
    }
    if !*LLEST.lock().unwrap() {
        PENDENTS.lock().unwrap().extend(ok);
        return;
    }
    envia(app, ok);
}

pub fn pagina_carregada(app: &AppHandle) {
    *LLEST.lock().unwrap() = true;
    let p = std::mem::take(&mut *PENDENTS.lock().unwrap());
    if !p.is_empty() {
        envia(app, p);
    }
}

fn envia(app: &AppHandle, fitxers: Vec<String>) {
    let Some(w) = app.get_webview_window("main") else { return };
    for f in fitxers {
        let Ok(bytes) = std::fs::read(&f) else { continue };
        let nom = Path::new(&f).file_name().and_then(|n| n.to_str()).unwrap_or("fitxer").to_string();
        let js = format!(
            "window.{}({}, Uint8Array.from(atob({}), c => c.charCodeAt(0)))",
            config::OBRE_FITXER,
            serde_json::to_string(&nom).unwrap(),
            serde_json::to_string(&base64(&bytes)).unwrap()
        );
        let _ = w.eval(&js);
    }
}

fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}
