// Ajustos del WebView2 que Tauri no té:
// 1) Web publicada sense connexió (com xoriguer-sensexarxa.js d'Electron): si la pàgina no carrega (no hi ha internet,
//    no respon en 8 s o dona error), les peticions a config::WEB es responen amb la còpia de dins, SOTA LA MATEIXA
//    ADREÇA: les dades desades són les mateixes amb connexió i sense.
// 2) Permisos del navegador: només els de config::PERMISOS.
// 3) Finestres noves (target=_blank, window.open): al navegador normal.
// 4) F11: pantalla completa (config::F11).
use crate::config;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;
use tauri::{Manager, WebviewWindow};
use webview2_com::{
    take_pwstr, AcceleratorKeyPressedEventHandler, Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler, WebResourceRequestedEventHandler,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows_core::{Interface, HSTRING, PWSTR};

const ESPERA_PAGINA: Duration = Duration::from_secs(8);

fn permes(k: COREWEBVIEW2_PERMISSION_KIND) -> bool {
    let nom = match k {
        COREWEBVIEW2_PERMISSION_KIND_CAMERA => "camera",
        COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => "microfon",
        COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => "ubicacio",
        COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS => "notificacions",
        COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ => "portapapers",
        _ => return false,
    };
    config::PERMISOS.contains(&nom)
}

pub fn posa(w: &WebviewWindow) -> tauri::Result<()> {
    let local = Arc::new(AtomicBool::new(false)); // un cop ha fallat la xarxa, la resta de la sessió va a la còpia
    let carregada = Arc::new(AtomicBool::new(false));
    let app = w.app_handle().clone();
    let (l1, l2, c1) = (local.clone(), local.clone(), carregada.clone());
    let finestra = w.clone();

    w.with_webview(move |pv| unsafe {
        let ctl = pv.controller();
        let Ok(wv) = ctl.CoreWebView2() else { return };
        let mut tok = 0i64;

        if !config::WEB.is_empty() {
            let Ok(env) = wv.cast::<ICoreWebView2_2>().and_then(|w2| w2.Environment()) else { return };
            let _ = wv.AddWebResourceRequestedFilter(&HSTRING::from(format!("{}*", config::WEB)), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL);
            let _ = wv.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                    if !l1.load(Ordering::SeqCst) {
                        return Ok(());
                    }
                    let Some(args) = args else { return Ok(()) };
                    let mut uri = PWSTR::null();
                    args.Request()?.Uri(&mut uri)?;
                    let uri = take_pwstr(uri);
                    let (cos, mime, codi) = match cami(&uri).and_then(|r| app.asset_resolver().get(r)) {
                        Some(a) => (a.bytes, a.mime_type, 200),
                        None => (Vec::new(), "text/plain".to_string(), 404),
                    };
                    let flux = SHCreateMemStream(Some(&cos));
                    let resp = env.CreateWebResourceResponse(
                        flux.as_ref(),
                        codi,
                        &HSTRING::from(if codi == 200 { "OK" } else { "Not Found" }),
                        &HSTRING::from(format!("Content-Type: {mime}")),
                    )?;
                    args.SetResponse(&resp)?;
                    Ok(())
                })),
                &mut tok,
            );

            let _ = wv.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |wv, args| {
                    let (Some(wv), Some(args)) = (wv, args) else { return Ok(()) };
                    let mut ok = windows_core::BOOL::default();
                    args.IsSuccess(&mut ok)?;
                    let mut estat = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                    args.WebErrorStatus(&mut estat)?;
                    let mut http = 0i32;
                    if let Ok(a2) = args.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
                        let _ = a2.HttpStatusCode(&mut http);
                    }
                    let cancel = estat == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED;
                    if (!ok.as_bool() && !cancel) || http >= 400 {
                        if !l2.swap(true, Ordering::SeqCst) {
                            wv.Navigate(&HSTRING::from(config::WEB))?;
                        }
                    } else if ok.as_bool() {
                        c1.store(true, Ordering::SeqCst);
                    }
                    Ok(())
                })),
                &mut tok,
            );
        }

        let _ = wv.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(a) = args {
                    let mut k = COREWEBVIEW2_PERMISSION_KIND::default();
                    a.PermissionKind(&mut k)?;
                    a.SetState(if permes(k) { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY })?;
                }
                Ok(())
            })),
            &mut tok,
        );

        let _ = wv.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                if let Some(a) = args {
                    a.SetHandled(true)?;
                    let mut uri = PWSTR::null();
                    a.Uri(&mut uri)?;
                    crate::obre_fora(&take_pwstr(uri));
                }
                Ok(())
            })),
            &mut tok,
        );

        // el títol de la finestra segueix el de la pàgina (com a Electron)
        let f2 = finestra.clone();
        let _ = wv.add_DocumentTitleChanged(
            &webview2_com::DocumentTitleChangedEventHandler::create(Box::new(move |wv, _| {
                if let Some(wv) = wv {
                    let mut t = PWSTR::null();
                    wv.DocumentTitle(&mut t)?;
                    let t = take_pwstr(t);
                    if !t.trim().is_empty() && !t.starts_with("http") {
                        let _ = f2.set_title(&t);
                    }
                }
                Ok(())
            })),
            &mut tok,
        );

        if config::F11 {
            let _ = ctl.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                    let Some(a) = args else { return Ok(()) };
                    let mut tipus = COREWEBVIEW2_KEY_EVENT_KIND::default();
                    a.KeyEventKind(&mut tipus)?;
                    let mut tecla = 0u32;
                    a.VirtualKey(&mut tecla)?;
                    if tipus == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && tecla == 0x7A {
                        a.SetHandled(true)?;
                        let f = finestra.clone();
                        std::thread::spawn(move || {
                            let ara = f.is_fullscreen().unwrap_or(false);
                            let _ = f.set_fullscreen(!ara);
                        });
                    }
                    Ok(())
                })),
                &mut tok,
            );
        }
    })?;

    if !config::WEB.is_empty() {
        // la web no respon en 8 s: la còpia
        let w2 = w.clone();
        std::thread::spawn(move || {
            std::thread::sleep(ESPERA_PAGINA);
            if !carregada.load(Ordering::SeqCst) && !local.swap(true, Ordering::SeqCst) {
                let _ = w2.navigate(config::WEB.parse().unwrap());
            }
        });
    }
    Ok(())
}

/// https://xoriguer.dev/<app>/img/a.png?x=1  ->  "img/a.png" (index.html si acaba en /)
fn cami(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix(config::WEB)?;
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let mut r = desescapa(rest);
    if r.is_empty() || r.ends_with('/') {
        r.push_str("index.html");
    }
    if r.split('/').any(|p| p == "..") {
        return None;
    }
    Some(r)
}

fn desescapa(s: &str) -> String {
    let b = s.as_bytes();
    let mut v = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                v.push(x);
                i += 3;
                continue;
            }
        }
        v.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&v).into_owned()
}
