//! Asks for something nobody else should see. It's typed or piped in, never part of the command, because every program on
//! this computer can read those and the terminal remembers them.
use ferry_engine::R;
use rustix::termios::{LocalModes, OptionalActions, Termios, tcgetattr, tcsetattr};
use std::io::{self, BufRead, IsTerminal, Write};

/// Shows what's typed again, whatever happens in between.
struct Quiet(Termios);
impl Drop for Quiet {
    fn drop(&mut self) {
        let _ = tcsetattr(io::stdin(), OptionalActions::Now, &self.0);
        eprintln!();
    }
}
pub(crate) fn ask(name: &str) -> R<String> {
    let mut quiet = None;
    if io::stdin().is_terminal() {
        let was = tcgetattr(io::stdin())?;
        let mut hidden = was.clone();
        hidden.local_modes.remove(LocalModes::ECHO);
        quiet = Some(Quiet(was));
        tcsetattr(io::stdin(), OptionalActions::Now, &hidden)?;
        eprint!("Type or paste the {name}. It isn't shown: ");
        io::stderr().flush()?;
    }
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    drop(quiet);
    let said = line.trim_end_matches(['\r', '\n']);
    if said.is_empty() { Err(format!("Ferry needs the {name}. Nothing was changed").into()) } else { Ok(said.into()) }
}
