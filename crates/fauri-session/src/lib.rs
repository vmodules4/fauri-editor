//! A project's session: what keeps a game project's files in step while people work on it.
//!
//! * [`game`]: the project folder and its files; [`tools`]: the programs the session runs (the
//!   converter, Blender, the project's editor) and where they are found;
//! * [`sources`]: the project's sources (`.blend` files of the import list); [`lock`]: which of
//!   them the converted assets are made of (`import.lock`, kept in git);
//! * [`import`]: one source -> the game's assets (Blender's export, then the converter);
//! * [`compiler`]: the Rust a project's code is built with, the machine's or the hub's own;
//!   [`desktop`]: the game built for this machine, as a folder that runs without Cargo;
//! * [`update`]: a newer hub taken from its releases, only the pieces that changed;
//! * [`service`]: the session itself - it watches the sources, imports the ones that changed
//!   (saved in Blender, or come with `git pull`), runs the jobs one at a time and keeps the
//!   problems; [`bus`]: the same over TCP on this machine, for the editor, Blender and the
//!   `fauri` command; [`check`]: is what is in git what the code and the sources make;
//!   [`texts`]: the errors of the game's translated texts, as problems and in `check`.
//!
//! The hub hosts a [`Service`]; `fauri serve` does without a window. A tool does one thing and
//! says so; what happens next is decided here.

pub mod bus;
pub mod check;
pub mod clone;
pub mod compiler;
pub mod create;
pub mod desktop;
pub mod devices;
pub mod follow;
pub mod blenders;
pub mod game;
pub mod import;
pub mod launch;
pub mod lock;
pub mod proto;
pub mod run;
pub mod service;
pub mod sources;
pub mod template;
pub mod texts;
mod state;
pub mod step;
pub mod toolchain;
pub mod tools;
pub mod topic;
pub mod update;
mod watch;
mod worker;
#[cfg(test)]
mod contract;

pub use game::Game;
pub use proto::{Event, Job, JobState, Problem, Request};
pub use topic::{Layout, Topic};
pub use service::Service;
pub use step::Step;
