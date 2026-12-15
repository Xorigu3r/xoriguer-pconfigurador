// Xoriguer · programa de Windows fet amb Tauri (Rust + WebView2), en lloc d'Electron (des del 15/12/2026).
// Original: Xoriguer-Eines/comu/tauri/plantilla/src (genera.py en fa la còpia a cada app; config.rs és de cada app).
//
// - Web publicada (config::WEB): carrega https://xoriguer.dev/<app>/ (sempre l'última versió) i, sense connexió,
//   la còpia de dins sota la mateixa adreça (webview.rs). App local (WEB buit): la còpia de dins (https://tauri.localhost/).
// - El primer cop passa les dades desades de la versió d'Electron (dades.rs).
// - Avís de versió nova i botó «Busca actualitzacions» (actualitza.rs).
// - Només els permisos del navegador de config::PERMISOS; enllaços de fora i finestres noves, al navegador normal.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actualitza;
mod config;
mod dades;
mod pont;
mod webview;

use tauri::{webview::PageLoadEvent, Manager, WebviewUrl, WebviewWindowBuilder};

/// adreça de la còpia de dins (useHttpsScheme)
pub const LOCAL: &str = "https://tauri.localhost/";

/// enllaços que s'obren al navegador normal (res de file:, ms-*, search-ms:...)
pub fn obre_fora(url: &str) {
    let u = url.to_ascii_lowercase();
    if ["https:", "http:", "mailto:", "tel:"].iter().any(|p| u.starts_with(p)) {
        let _ = tauri_plugin_opener::open_url(url, None::<&str>);
    }
}

/// adreces que es poden obrir dins del programa
fn nostra(url: &str) -> bool {
    if config::WEB.is_empty() { url.starts_with(LOCAL) } else { url.starts_with(config::WEB) }
}

fn main() {
    actualitza::neteja_portable();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
            pont::obre_fitxers(app, &argv[1..]);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![actualitza::busca, actualitza::idioma, pont::obte, pont::obre])
        .setup(|app| {
            let migracio = dades::migra(app.handle());
            let url = if config::WEB.is_empty() {
                WebviewUrl::App("index.html".into())
            } else {
                WebviewUrl::External(config::WEB.parse().unwrap())
            };
            let (mw, mh, nw, nh) = config::MIDA;
            let (r, g, b) = config::FONS;
            let mut wb = WebviewWindowBuilder::new(app, "main", url)
                // https://tauri.localhost: no es pot canviar mai, és l'adreça de les dades desades
                .use_https_scheme(true)
                .title(config::TITOL)
                .inner_size(mw, mh)
                .min_inner_size(nw, nh)
                .background_color(tauri::window::Color(r, g, b, 0xFF))
                .initialization_script(pont::script())
                .on_navigation(|url| {
                    let s = url.as_str();
                    if nostra(s) || s == "about:blank" {
                        true
                    } else {
                        obre_fora(s);
                        false
                    }
                })
                .on_page_load(|w, p| {
                    if p.event() == PageLoadEvent::Finished && nostra(p.url().as_str()) {
                        dades::pagina_carregada(w.app_handle());
                        pont::pagina_carregada(w.app_handle());
                    }
                });
            if let Some(s) = migracio {
                wb = wb.initialization_script(&s);
            }
            let w = wb.build()?;
            webview::posa(&w)?;
            pont::obre_fitxers(app.handle(), &std::env::args().skip(1).collect::<Vec<_>>());
            if config::ACTUALITZA {
                actualitza::en_obrir(app.handle().clone());
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("no s'ha pogut obrir el programa");
}
