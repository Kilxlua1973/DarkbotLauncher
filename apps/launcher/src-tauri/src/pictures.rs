//! Pictures from the disk for the window, over an own address: `dbl-bild://localhost/<what>/<profile>/<name>`
//! (on Windows `http://dbl-bild.localhost/…`). Only pictures the launcher itself lists can be reached
//! this way, never a path from the window.

use dbl_content::mods::Kind;
use dbl_content::shots::{self, mime};
use dbl_content::worlds;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Manager, UriSchemeContext, UriSchemeResponder, Wry};

use crate::content::{blocking, game_dir, icon, icon_place};
use crate::game::GameState;

pub const SCHEME: &str = "dbl-bild";
const MAX: u64 = 60 * 1024 * 1024;

/// `/<what>/<profile>/<name>` with `%20` and the like taken apart.
fn parts(path: &str) -> Option<(String, String, String)> {
    let mut it = path.trim_start_matches('/').splitn(3, '/').map(decode);
    Some((it.next()??, it.next()??, it.next()??))
}

fn decode(s: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok()
}

async fn load(app: &AppHandle, path: &str) -> Option<Vec<u8>> {
    let (what, id, name) = parts(path)?;
    let state = app.try_state::<GameState>()?;
    if what == "skin" {
        let dirs = state.dirs().clone();
        return blocking(move || Ok(crate::skins::file(&dirs, &name).and_then(|p| std::fs::read(p).ok())))
            .await
            .ok()?;
    }
    match what.as_str() {
        // `name` only makes the address new when the picture changes.
        "profil" => {
            let store = state.store().clone();
            let inst = state.load(&id).await.ok()?;
            blocking(move || Ok(store.picture(&inst).and_then(|p| std::fs::read(p).ok()))).await.ok()?
        }
        "welt" => {
            let (_, game) = game_dir(&state, &id).await.ok()?;
            let read = move || Ok(shots::read_picture(&worlds::folder(&game, &name)?.join("icon.png"), MAX)?.0);
            blocking(read).await.ok()
        }
        "klein" | "foto" => {
            let (_, game) = game_dir(&state, &id).await.ok()?;
            let cache = state.dirs().cache().join("shots");
            let read = move || {
                let path = shots::file(&game, &name)?;
                Ok(if what == "klein" { shots::small(&path, &cache)? } else { shots::read_picture(&path, MAX)?.0 })
            };
            blocking(read).await.ok()
        }
        "mod" | "paket" => {
            let kind = if what == "mod" { Kind::Mod } else { Kind::ResourcePack };
            let place = icon_place(&state, &id, kind).await?;
            blocking(move || Ok(icon(&place, &name))).await.ok()?
        }
        _ => None,
    }
}

fn answer(bytes: Option<Vec<u8>>) -> Response<Vec<u8>> {
    // What it is, the first bytes say: nothing but pictures leaves here.
    let found = bytes.and_then(|b| mime(&b).map(|kind| (kind, b)));
    let mut response = Response::new(Vec::new());
    let headers = response.headers_mut();
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, header::HeaderValue::from_static("nosniff"));
    match found {
        Some((kind, bytes)) => {
            headers.insert(header::CONTENT_TYPE, header::HeaderValue::from_static(kind));
            headers.insert(header::CACHE_CONTROL, header::HeaderValue::from_static("private, max-age=300"));
            *response.body_mut() = bytes;
        }
        None => *response.status_mut() = StatusCode::NOT_FOUND,
    }
    response
}

pub fn handle(ctx: UriSchemeContext<'_, Wry>, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let app = ctx.app_handle().clone();
    let path = request.uri().path().to_string();
    tauri::async_runtime::spawn(async move { responder.respond(answer(load(&app, &path).await)) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        let name = |p: &str| parts(p).map(|(_, _, n)| n);
        assert_eq!(name("/welt/abc/Neue%20Welt%20%C3%BC").as_deref(), Some("Neue Welt ü"));
        // A slash inside of the name stays one name; `names::is_plain` then refuses it.
        assert_eq!(name("/welt/abc/..%2F..%2Fx").as_deref(), Some("../../x"));
        for bad in ["", "/welt", "/welt/abc", "/welt/abc/%", "/welt/abc/%zz", "/welt/abc/%ff"] {
            assert_eq!(parts(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_pictures_leave() {
        let png = [&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a][..], b"x"].concat();
        let ok = answer(Some(png.clone()));
        assert_eq!((ok.status(), ok.headers()["content-type"].to_str().unwrap()), (StatusCode::OK, "image/png"));
        assert_eq!(ok.body(), &png);
        for bad in [Some(b"<svg onload=x>".to_vec()), Some(Vec::new()), None] {
            let r = answer(bad);
            assert!(r.status() == StatusCode::NOT_FOUND && r.body().is_empty());
        }
    }
}
