//! For tests only: the helper, except that it writes down when it would bring Ferry to the front or say something. The real
//! one takes the screen from whoever is using the computer. It writes in `KEEPER_SAYS`.
#![allow(clippy::unwrap_used)]
use ferry_renew::help;
use std::{env, fs::OpenOptions, io::Write};

fn main() {
    let to = env::var_os("KEEPER_SAYS").unwrap();
    help(env::args_os().skip(1), &mut |_, what| {
        let mut to = OpenOptions::new().create(true).append(true).open(&to).unwrap();
        writeln!(to, "{what:?}").unwrap();
    })
    .unwrap();
}
