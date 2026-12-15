//! `fauri serve`: the session without the hub's window. It watches the projects given, imports
//! what changes and says what it does, a line each, until it is stopped.

use std::path::Path;

use fauri_session::{Event, Service, bus};

use crate::Args;

pub fn serve(args: &Args) -> Result<bool, String> {
    if args.plain.is_empty() {
        return Err("fauri serve <game folder>...".to_owned());
    }
    let service = Service::start();
    let events = service.subscribe();
    bus::serve(&service)?;
    for dir in &args.plain {
        service.open(Path::new(dir))?;
        println!("serving {dir} on port {}", bus::port());
    }
    for envelope in events {
        match envelope.event {
            Event::Job(job) => println!("{:?}: {}{}", job.state, job.title, if job.text.is_empty() { String::new() } else { format!(" - {}", job.text.replace('\n', "\n    ")) }),
            Event::Problems(problems) => println!("{} problem(s){}", problems.len(), problems.iter().map(|problem| format!("\n  [{}] {}", problem.key, problem.title)).collect::<String>()),
            Event::Said { from, said } => println!("{from} says {}", said.name()),
            _ => {}
        }
    }
    Ok(true)
}
