//! Asks for something nobody else should see. It's typed or piped in, never part of the command, because every program on
//! this computer can read those and the terminal remembers them.
use ferry_engine::R;
use rustix::termios::{LocalModes, OptionalActions, Termios, tcgetattr, tcsetattr};
use std::io::{self, BufRead, IsTerminal, Read, Write};

/// Shows what's typed again, whatever happens in between.
struct Quiet(Termios);
impl Drop for Quiet {
    fn drop(&mut self) {
        let _ = tcsetattr(io::stdin(), OptionalActions::Now, &self.0);
        eprintln!();
    }
}
pub(crate) fn ask(name: &str, question: Option<&str>) -> R<String> {
    let mut quiet = None;
    if io::stdin().is_terminal() {
        let was = tcgetattr(io::stdin())?;
        let mut hidden = was.clone();
        hidden.local_modes.remove(LocalModes::ECHO);
        quiet = Some(Quiet(was));
        tcsetattr(io::stdin(), OptionalActions::Now, &hidden)?;
        if let Some(prompt) = question {
            eprint!("{prompt} (hidden while typing): ");
        } else {
            eprint!("Type or paste the {name}. It isn't shown: ");
        }
        io::stderr().flush()?;
    }
    let mut line = String::new();
    if question.is_some() {
        // Up to 1,000 four-byte characters and a CRLF. Never truncate a longer answer into the next field.
        io::stdin().lock().take(4003).read_line(&mut line)?;
        if line.len() > 4002 {
            return Err("Keep each answer to 1,000 characters or fewer".into());
        }
    } else {
        io::stdin().lock().read_line(&mut line)?;
    }
    drop(quiet);
    let said = line.trim_end_matches(['\r', '\n']);
    if !said.is_empty() {
        Ok(said.into())
    } else if let Some(prompt) = question {
        Err(format!("Missing answer: {prompt}").into())
    } else {
        Err(format!("Ferry needs the {name}. Nothing was changed").into())
    }
}
