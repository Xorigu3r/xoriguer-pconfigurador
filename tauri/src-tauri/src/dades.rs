// El primer cop que s'obre la versió de Tauri, passa les dades desades de la d'Electron (%APPDATA%\<config::ELECTRON>).
// La carpeta d'Electron no es toca mai (si cal, es pot tornar enrere).
//
// a) Web publicada (config::ORIGEN_ELECTRON buit): Electron i Tauri obren la mateixa adreça (https://xoriguer.dev/...),
//    així que es copien les carpetes «Local Storage» i «IndexedDB» al perfil del WebView2 (EBWebView\Default).
// b) App local: a Electron l'adreça era file:// o app://<app>, i ara és https://tauri.localhost. Es llegeix el
//    localStorage de l'adreça antiga a la base de dades LevelDB d'Electron i, en la primera càrrega, un script
//    l'escriu a la nova (només les claus que no hi siguin). Quan la pàgina ha carregat es posa la marca.
use crate::config;
use std::{fs, io, path::Path, sync::atomic::{AtomicBool, Ordering}};
use tauri::{AppHandle, Manager};

const CARPETES: [&str; 2] = ["Local Storage", "IndexedDB"];
const MARCA: &str = "migrat-electron";
static PENDENT: AtomicBool = AtomicBool::new(false);

/// Retorna l'script que escriu les dades antigues a la pàgina (cas b), si n'hi ha.
pub fn migra(app: &AppHandle) -> Option<String> {
    let (Ok(local), Ok(roaming)) = (app.path().app_local_data_dir(), app.path().data_dir()) else { return None };
    if local.join(MARCA).exists() {
        return None;
    }
    let _ = fs::create_dir_all(&local);
    let vell = roaming.join(config::ELECTRON);
    // l'estat de l'avís de versions (idioma, «Més tard»...)
    let _ = fs::copy(vell.join("xoriguer-actualitza.json"), local.join("xoriguer-actualitza.json"));

    if config::ORIGEN_ELECTRON.is_empty() {
        let perfil = local.join("EBWebView").join("Default");
        // si el WebView2 ja té dades seves, no les trepitgem
        if vell.is_dir() && !CARPETES.iter().any(|c| perfil.join(c).exists()) {
            for c in CARPETES {
                if vell.join(c).is_dir() {
                    let _ = copia(&vell.join(c), &perfil.join(c));
                }
            }
        }
        let _ = fs::write(local.join(MARCA), "fet");
        return None;
    }

    let claus = llegeix_local_storage(&vell.join("Local Storage").join("leveldb"), config::ORIGEN_ELECTRON, &local);
    if claus.is_empty() {
        let _ = fs::write(local.join(MARCA), "res");
        return None;
    }
    PENDENT.store(true, Ordering::SeqCst);
    let obj: serde_json::Map<String, serde_json::Value> = claus.into_iter().map(|(k, v)| (k, v.into())).collect();
    Some(format!(
        "(() => {{ try {{ if (location.origin !== {origen}) return; const d = {dades};
  for (const k in d) {{ if (localStorage.getItem(k) === null) localStorage.setItem(k, d[k]); }} }} catch (e) {{}} }})();",
        origen = serde_json::to_string(crate::LOCAL.trim_end_matches('/')).unwrap(),
        dades = serde_json::Value::Object(obj)
    ))
}

/// La primera pàgina ja ha carregat amb les dades antigues: no cal tornar-ho a fer.
pub fn pagina_carregada(app: &AppHandle) {
    if PENDENT.swap(false, Ordering::SeqCst) {
        if let Ok(local) = app.path().app_local_data_dir() {
            let _ = fs::write(local.join(MARCA), "fet");
        }
    }
}

/// Claus i valors del localStorage d'un origen («file://», «app://padel») a la LevelDB de Chromium.
/// Clau: "_" + origen + "\0" + text; text i valor: 1r byte 0 = UTF-16LE, 1 = Latin-1.
fn llegeix_local_storage(db: &Path, origen: &str, tmp: &Path) -> Vec<(String, String)> {
    if !db.is_dir() {
        return Vec::new();
    }
    // es llegeix una còpia (Electron pot estar obert, i obrir la base de dades l'escriu)
    let copia_db = tmp.join("migra-leveldb");
    let _ = fs::remove_dir_all(&copia_db);
    if copia(db, &copia_db).is_err() {
        return Vec::new();
    }
    let mut fora = Vec::new();
    let opt = rusty_leveldb::Options { create_if_missing: false, ..Default::default() };
    if let Ok(mut d) = rusty_leveldb::DB::open(&copia_db, opt) {
        if let Ok(mut it) = d.new_iter() {
            use rusty_leveldb::LdbIterator;
            while let Some((k, v)) = it.next() {
                let Some(rest) = k.strip_prefix(b"_") else { continue };
                let Some(zero) = rest.iter().position(|&b| b == 0) else { continue };
                let o = String::from_utf8_lossy(&rest[..zero]);
                let o = o.split('^').next().unwrap_or("").trim_end_matches('/');
                if o != origen.trim_end_matches('/') {
                    continue;
                }
                if let (Some(c), Some(val)) = (text(&rest[zero + 1..]), text(&v)) {
                    fora.push((c, val));
                }
            }
        }
    }
    let _ = fs::remove_dir_all(&copia_db);
    fora
}

fn text(b: &[u8]) -> Option<String> {
    let (&tipus, cos) = b.split_first()?;
    match tipus {
        0 => {
            let u: Vec<u16> = cos.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            Some(String::from_utf16_lossy(&u))
        }
        1 => Some(cos.iter().map(|&c| c as char).collect()),
        _ => None,
    }
}

fn copia(de: &Path, a: &Path) -> io::Result<()> {
    fs::create_dir_all(a)?;
    for e in fs::read_dir(de)? {
        let e = e?;
        let nom = e.file_name();
        if nom == "LOCK" {
            continue; // el bloqueig de LevelDB és del procés que l'obre
        }
        let (o, d) = (e.path(), a.join(&nom));
        if e.file_type()?.is_dir() {
            copia(&o, &d)?;
        } else {
            fs::copy(&o, &d)?;
        }
    }
    Ok(())
}
