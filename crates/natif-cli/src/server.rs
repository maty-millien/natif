use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;

use tiny_http::{Header, Request, Response};

use crate::Result;

pub struct Server {
    port: String,
    pages: Arc<Mutex<Vec<Request>>>,
}

impl Server {
    pub fn start(site: PathBuf) -> Result<Self> {
        let port = std::env::var("PORT").unwrap_or("8000".into());
        let server = tiny_http::Server::http(format!("127.0.0.1:{port}")).map_err(|error| {
            format!("could not use port {port}: {error}. Set PORT to use another one")
        })?;
        let pages = Arc::<Mutex<Vec<Request>>>::default();
        let waiting = pages.clone();
        thread::spawn(move || {
            for mut request in server.incoming_requests() {
                let (waiting, site) = (waiting.clone(), site.clone());
                thread::spawn(move || match request.url() {
                    "/natif/reload" => waiting.lock().unwrap().push(request),
                    "/natif/console" => {
                        let mut message = String::new();
                        let _ = request.as_reader().read_to_string(&mut message);
                        println!("{message}");
                        let _ = request.respond(Response::empty(204));
                    }
                    _ => {
                        let _ = answer(request, &site);
                    }
                });
            }
        });
        Ok(Self { port, pages })
    }

    pub fn reload(&self) {
        for page in self.pages.lock().unwrap().drain(..) {
            let _ = page.respond(Response::empty(204));
        }
        println!("Open http://localhost:{}", self.port);
    }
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
