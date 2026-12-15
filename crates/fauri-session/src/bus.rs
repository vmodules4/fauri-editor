//! The session over TCP on this machine (`127.0.0.1:15703`, or `FAURI_SESSION_PORT`): the
//! editor, Blender's add-on and the `fauri` command are its clients. A line is a JSON value
//! ([`crate::proto`]); a client says `hello` with its project folder and then hears that
//! project's jobs and problems and what the other clients say.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::channel;

use crate::game::{clean, same};
use crate::import::From;
use crate::proto::{Envelope, Event, Request};
use crate::topic::Topic;
use crate::service::Service;

pub fn port() -> u16 {
    std::env::var("FAURI_SESSION_PORT").ok().and_then(|text| text.parse().ok()).unwrap_or(15703)
}

/// Serves the session to this machine's programs; an error when the port is taken (another
/// hub or `fauri serve` runs).
pub fn serve(service: &Service) -> Result<(), String> {
    let listener = TcpListener::bind(("127.0.0.1", port())).map_err(|error| format!("port {} is taken (another hub?): {error}", port()))?;
    let service = service.clone();
    std::thread::spawn(move || {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        for stream in listener.incoming().flatten() {
            let (service, id) = (service.clone(), NEXT.fetch_add(1, Ordering::Relaxed));
            std::thread::spawn(move || {
                let _ = client(&service, stream, id);
            });
        }
    });
    Ok(())
}

fn write(stream: &mut TcpStream, event: &Event) -> std::io::Result<()> {
    let mut line = serde_json::to_string(event)?;
    line.push('\n');
    stream.write_all(line.as_bytes())
}

fn client(service: &Service, mut stream: TcpStream, id: u64) -> std::io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?).lines();
    let hello = lines.next().transpose()?.and_then(|line| serde_json::from_str::<Request>(&line).ok());
    let Some(Request::Hello { role, project, version }) = hello else {
        return write(&mut stream, &Event::Refused { why: "say hello first".into() });
    };
    if version != fauri_contract::SESSION_VERSION {
        let why = format!("this {role} speaks version {version} of the project's session, the hub {}: update the older one (Blender's add-on comes with the hub)", fauri_contract::SESSION_VERSION);
        return write(&mut stream, &Event::Refused { why });
    }
    let project = clean(&project);
    if !service.knows(&project) {
        return write(&mut stream, &Event::Refused { why: format!("{} is not open in this session", project.display()) });
    }
    // One writer: the session's events for this project and the answers to this client.
    let (send, events) = channel::<Envelope>();
    service.listen(send.clone());
    let mut out = stream.try_clone()?;
    let own = project.clone();
    std::thread::spawn(move || {
        let _ = write(&mut out, &Event::Welcome);
        for envelope in events {
            if envelope.origin != id && same(&envelope.project, &own) && write(&mut out, &envelope.event).is_err() {
                break;
            }
        }
    });
    service.state().clients.push(crate::state::Client { id, project: project.clone(), role: role.clone(), file: None });
    for line in lines.map_while(Result::ok) {
        match serde_json::from_str::<Request>(&line) {
            Ok(request) => handle(service, &project, id, &role, request, &send),
            // Said back, so a misspelt topic or field shows where it was said.
            Err(error) => {
                let _ = send.send(Envelope { project: project.clone(), origin: 0, event: Event::Refused { why: format!("not understood ({error}): {line}") } });
            }
        }
    }
    service.state().clients.retain(|client| client.id != id);
    Ok(())
}

fn handle(service: &Service, project: &Path, id: u64, role: &str, request: Request, answer: &std::sync::mpsc::Sender<Envelope>) {
    let reply = |event: Event| {
        let _ = answer.send(Envelope { project: project.to_path_buf(), origin: 0, event });
    };
    match request {
        Request::Hello { .. } => {}
        Request::Import { blend, exported, links, force, push } => {
            let from = if exported { From::Exported { links: links.iter().map(|link| clean(link)).collect() } } else { From::Blend };
            match service.import(project, blend.as_deref(), from, force, push) {
                Ok(ids) => reply(Event::Accepted { ids }),
                Err(why) => reply(Event::Refused { why }),
            }
        }
        Request::New { kind, name } => match service.create(project, kind, &name) {
            Ok(id) => reply(Event::Accepted { ids: vec![id] }),
            Err(why) => reply(Event::Refused { why }),
        },
        Request::Install => match service.install(project) {
            Ok(id) => reply(Event::Accepted { ids: vec![id] }),
            Err(why) => reply(Event::Refused { why }),
        },
        Request::Choose { blender } => match service.choose(project, &blender) {
            Ok(id) => reply(Event::Accepted { ids: vec![id] }),
            Err(why) => reply(Event::Refused { why }),
        },
        Request::Run { action, args } => match service.run(project, &action, &args) {
            Ok(id) => reply(Event::Accepted { ids: vec![id] }),
            Err(why) => reply(Event::Refused { why }),
        },
        Request::Report { blend, problem } => service.report_source(project, &blend, (!problem.is_empty()).then_some(problem)),
        Request::Status => {
            let view = service.view();
            let jobs = view.jobs.into_iter().filter(|job| same(&job.project, project)).collect();
            let problems = view.problems.into_iter().filter(|(of, _)| same(of, project)).map(|(_, problem)| problem).collect();
            reply(Event::Status { jobs, problems, clients: service.clients(project) });
        }
        Request::Edit { file, ids } => {
            if let Err(why) = service.edit(project, &file, ids) {
                reply(Event::Refused { why });
            }
        }
        Request::Say(said) => {
            if let Topic::File { target: Some(target), .. } = &said {
                service.opened(project, id, target);
            }
            service.say(project, id, role, said);
        }
    }
}

fn send(stream: &mut TcpStream, request: &Request) -> std::io::Result<()> {
    let mut line = serde_json::to_string(request)?;
    line.push('\n');
    stream.write_all(line.as_bytes())
}

/// The sending end of a [`Client`].
pub struct Sender(TcpStream);

impl Sender {
    pub fn send(&mut self, request: &Request) -> std::io::Result<()> {
        send(&mut self.0, request)
    }
}

/// A client of a running session.
pub struct Client {
    lines: std::io::Lines<BufReader<TcpStream>>,
    stream: TcpStream,
}

impl Client {
    /// Connects for `project`; none when no session runs here or it does not have the project.
    pub fn connect(role: &str, project: &Path) -> Option<Self> {
        let stream = TcpStream::connect(("127.0.0.1", port())).ok()?;
        let mut client = Self { lines: BufReader::new(stream.try_clone().ok()?).lines(), stream };
        client.send(&Request::Hello { role: role.to_owned(), project: PathBuf::from(project), version: fauri_contract::SESSION_VERSION }).ok()?;
        matches!(client.event(), Some(Event::Welcome)).then_some(client)
    }

    pub fn send(&mut self, request: &Request) -> std::io::Result<()> {
        send(&mut self.stream, request)
    }

    /// A second end to send from, for a thread other than the one that reads.
    pub fn sender(&self) -> std::io::Result<Sender> {
        Ok(Sender(self.stream.try_clone()?))
    }

    /// The next event; none when the session is gone.
    pub fn event(&mut self) -> Option<Event> {
        loop {
            let line = self.lines.next()?.ok()?;
            if let Ok(event) = serde_json::from_str(&line) {
                return Some(event);
            }
        }
    }
}
