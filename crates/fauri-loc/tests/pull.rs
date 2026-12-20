//! `pull` from a server on this machine: a redirect, a CSV, a sign-in page instead of one.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

use fauri_loc::{Format, ImportOptions, Locales};

/// Answers `/sheet` with a redirect to `/real` (the CSV) and `/login` with a web page.
fn serve(csv: String) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            let mut header = String::new();
            while reader.read_line(&mut header).is_ok_and(|read| read > 2) {
                header.clear();
            }
            let (status, extra, body) = match request.split(' ').nth(1).unwrap_or_default() {
                "/sheet" => ("302 Found", "Location: /real\r\n", String::new()),
                "/real" => ("200 OK", "Content-Type: text/csv\r\n", csv.clone()),
                "/login" => ("200 OK", "Content-Type: text/html\r\n", "<!DOCTYPE html><html><body>Sign in</body></html>".to_owned()),
                _ => ("404 Not Found", "", String::new()),
            };
            let mut stream = stream;
            let _ = write!(stream, "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    port
}

fn with_sheet(dir: &std::path::Path, url: &str) {
    let manifest = dir.join("assets/locales/locales.ron");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, text.replace("    tables: [\"ui\"],", &format!("    tables: [\"ui\"],\n    sheet: \"{url}\","))).unwrap();
}

#[test]
fn a_published_sheet_is_downloaded_and_imported() {
    let dir = common::fixture("texts");
    let locales = Locales::find(&dir).unwrap();
    let file = fauri_loc::export(&locales, Format::Csv, None, &[]).unwrap().remove(0);
    let csv = std::fs::read_to_string(file).unwrap().replace(",Quit,Выйти\r\n", ",Quit,Выход\r\n");
    let port = serve(csv);
    with_sheet(&dir, &format!("http://127.0.0.1:{port}/sheet"));
    let done = fauri_loc::pull(&locales, &ImportOptions::default()).unwrap();
    assert_eq!(done.changed, [("ru".to_owned(), "menu-quit".to_owned())]);
    assert!(std::fs::read_to_string(dir.join("assets/locales/ru/ui.ftl")).unwrap().contains("menu-quit = Выход\n"));
    let page = fauri_loc::download(&format!("http://127.0.0.1:{port}/login")).unwrap_err();
    assert!(page.contains("gave a web page, not CSV"), "{page}");
    assert!(fauri_loc::download(&format!("http://127.0.0.1:{port}/none")).unwrap_err().contains("failed"));
}

#[test]
fn no_sheet_is_said_plainly() {
    let dir = common::fixture("texts");
    let error = fauri_loc::pull(&Locales::find(&dir).unwrap(), &ImportOptions::default()).unwrap_err();
    assert!(error.starts_with("locales.ron names no `sheet`"), "{error}");
}
