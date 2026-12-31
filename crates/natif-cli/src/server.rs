use std::fs::File;
use std::path::{Path, PathBuf};

use tiny_http::{Header, Request, Response, Server};

use crate::Result;

pub fn serve(site: &Path) -> Result {
    let port = std::env::var("PORT").unwrap_or("8000".into());
    let server = Server::http(format!("127.0.0.1:{port}")).map_err(|error| {
        format!("could not use port {port}: {error}. Set PORT to use another one")
    })?;
    println!("Open http://localhost:{port}");
    for request in server.incoming_requests() {
        let _ = answer(request, site);
    }
    Ok(())
}

fn answer(request: Request, site: &Path) -> std::io::Result<()> {
    let page = request
        .headers()
        .iter()
        .any(|header| header.field.equiv("Accept") && header.value.as_str().contains("text/html"));
    let Some(file) = find(site, request.url(), page) else {
        return request.respond(Response::empty(404));
    };
    let mut response = Response::from_file(File::open(&file)?);
    for header in [
        format!(
            "Content-Type: {}",
            mime_guess::from_path(&file).first_or_octet_stream()
        ),
        "Cache-Control: no-store".into(),
    ] {
        response.add_header(header.parse::<Header>().unwrap());
    }
    request.respond(response)
}

fn find(site: &Path, url: &str, page: bool) -> Option<PathBuf> {
    let path = url.split('?').next()?.trim_start_matches('/');
    let file = site.join(path);
    if !path.contains("..") && file.is_file() {
        return Some(file);
    }
    page.then(|| site.join("index.html"))
}
