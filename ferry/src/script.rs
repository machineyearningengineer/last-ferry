//! One script from an agent, in Luau. All it can reach is `ferry`, which has the same actions as everywhere else, checked the
//! same way. It has no files, no network and no other programs, and nothing it asks for is done until a person says so.
//!
//! The script is only ever what the agent sent with this one call. Nothing in a comic, a list or a note is run.
//!
//! It runs in a process of its own. A search through a long text is one step inside Luau, and nothing in the same process
//! can stop it halfway. A process can always be ended, and if it crashes, the agent's connection doesn't.
use ferry_engine::{
    R, actions,
    shelf::Shelf,
    trial::{self, TOLD, Trial},
};
use mlua::{ChunkMode, Error, Function, Lua, LuaOptions, StdLib, Table, VmState, prelude::LuaValue};
use serde_json::{Map, Number, Value, json};
use std::{
    cell::RefCell,
    env,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio, exit},
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

/// Longer than two thousand looks at a big shelf take. The clock stops it, not a count of steps.
const TIME: u64 = 20;
/// How long after that its process is ended, whatever it's doing. Until then it can still say why it stopped.
const GRACE: u64 = 5;
/// How its process is started. Nobody types this.
pub(crate) const ALONE: &str = "--script";
/// What its process says when it had to be ended.
const LATE: u8 = 3;
const TOO_LONG: &str = "The script ran out of time";
/// Ten thousand chapters fit in it, and a phone or a small server can spare it.
const MEMORY: usize = 64 << 20;
/// A script is a page or two. More than this is data, and data comes from `ferry`.
const LONG: usize = 64 << 10;
/// About eight thousand tokens. Keeping what an agent has to read short is the point of a script.
const BACK: usize = 32 << 10;
const DEEP: usize = 64;
/// Whole numbers past this aren't exact in Luau.
const EXACT: f64 = 9_007_199_254_740_991.0;
/// The parts of Luau that load code, look at who called them, or write somewhere.
const GONE: [&str; 9] =
    ["collectgarbage", "gcinfo", "getfenv", "setfenv", "loadstring", "newproxy", "print", "require", "load"];
/// More than any action takes, and longer than any of their names.
const INPUTS: usize = 64;
/// Makes each action raise ordinary text that says which line it was on, so `pcall` gives a script something it can read.
/// Running out of memory is the end, even inside `pcall`.
const EACH: &str = "local call, full = ...
local error, try, trying = error, pcall, xpcall
local function seen(fine, why, ...)
    if not fine and why == 'not enough memory' then full() end
    return fine, why, ...
end
function pcall(...) return seen(try(...)) end
function xpcall(what, how, ...)
    return trying(what, function(why) seen(false, why) return how(why) end, ...)
end
return function(name)
    return function(with)
        local fine, back = call(name, with)
        if fine then return back end
        error(back, 2)
    end
end";

/// Tries a script. The answer is what it returned, and the changes that wait for a person.
pub(crate) fn run(code: &str, folder: &Path, home: &Path) -> Result<Value, String> {
    check(code)?;
    // This program may have been replaced by a newer one since it started. Linux still knows which one it is.
    let me = if cfg!(target_os = "linux") { Ok(PathBuf::from("/proc/self/exe")) } else { env::current_exe() };
    let mut its = Command::new(me.map_err(|e| e.to_string())?);
    its.arg(ALONE).arg(folder).arg(home).arg(TIME.to_string()).stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut its = its.spawn().map_err(|e| format!("I couldn't start the script: {e}"))?;
    let id = its.id();
    if let Some(mut to) = its.stdin.take() {
        let _ = to.write_all(code.as_bytes()); // if it's gone already, it says why below
    }
    let done = its.wait_with_output().map_err(|e| e.to_string())?;
    let said: Option<Value> = serde_json::from_slice(&done.stdout).ok().filter(|_| done.status.success());
    let Some(mut said) = said else {
        trial::clear(home, id);
        let late = done.status.code() == Some(LATE.into());
        return Err(if late { TOO_LONG } else { "The script broke off, and nothing was changed" }.into());
    };
    if let Some(why) = said["wrong"].as_str() {
        return Err(why.into());
    }
    // The list is left from here. If this program was stopped, or said the script broke off, there is none.
    if let Some(list) = said["list"].as_str() {
        trial::wait(folder, home, list).map_err(|e| e.to_string())?;
    }
    Ok(said["right"].take())
}
/// The process of one script: the folder, Ferry's home and the seconds it has. The script comes in, and one answer goes out.
pub(crate) fn alone(mut words: impl Iterator<Item = String>) -> R<ExitCode> {
    let mut word = || words.next().ok_or("Nobody types this. An agent's scripts start with it");
    let (folder, home, time) = (word()?, word()?, word()?.parse::<u64>()?);
    // It ends by itself, so it can't go on alone if whoever started it is gone.
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(time.saturating_add(GRACE)));
        exit(LATE.into());
    });
    let mut code = String::new();
    std::io::stdin().lock().take(LONG as u64 + 1).read_to_string(&mut code)?;
    Shelf::keep_open(true);
    let said = run_for(&code, Path::new(&folder), Path::new(&home), Duration::from_secs(time));
    Shelf::keep_open(false);
    let said = said.map_or_else(|why| json!({ "wrong": why }), |(back, list)| json!({ "right": back, "list": list }));
    writeln!(std::io::stdout(), "{said}")?;
    Ok(ExitCode::SUCCESS)
}
fn check(code: &str) -> Result<(), String> {
    if code.len() > LONG {
        return Err(format!("The script is too long. {} KB is the most", LONG >> 10));
    }
    Ok(())
}
fn run_for(code: &str, folder: &Path, home: &Path, time: Duration) -> Result<(Value, Option<String>), String> {
    check(code)?;
    let until = Instant::now() + time;
    let trial = Rc::new(RefCell::new(Trial::new(folder, home, until)));
    let back = started(code, &trial, until);
    // Whatever stopped it is the reason, even if the script caught it and went on.
    if let Some(why) = trial.borrow().over() {
        return Err(why.into());
    }
    let back = back.map_err(|e| says(&e))?;
    let trial = Rc::into_inner(trial).ok_or("The script didn't end")?.into_inner();
    let (mut out, mut waits) = (json!({ "result": back }), None);
    if let Some((changes, list)) = trial.finish().map_err(|e| e.to_string())? {
        (out["changes"], waits) = (changes, Some(list));
    }
    Ok((out, waits))
}
fn started(code: &str, trial: &Rc<RefCell<Trial>>, until: Instant) -> mlua::Result<Value> {
    let lua = Lua::new_with(StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8, LuaOptions::new())?;
    lua.set_memory_limit(MEMORY)?;
    let late = move || Instant::now() >= until;
    lua.set_interrupt(move |_| if late() { Err(Error::runtime(TOO_LONG)) } else { Ok(VmState::Continue) });
    let (trial, stopped) = (Rc::clone(trial), Rc::clone(trial));
    let full = lua.create_function(move |_, ()| -> mlua::Result<()> {
        let mut trial = stopped.try_borrow_mut().map_err(Error::external)?;
        let why = trial.stop(says(&Error::MemoryError(String::new()))).err();
        Err(Error::runtime(why.unwrap_or_default()))
    })?;
    let call = lua.create_function(move |lua, (name, with): (String, LuaValue)| {
        let told = match with {
            LuaValue::Nil => Ok(Map::new()),
            LuaValue::Table(with) => told(&with),
            _ => Err(format!("Give `{name}` its inputs by name, as in ferry.{name}{{ … }}")),
        };
        match told.and_then(|told| trial.try_borrow_mut().map_err(|e| e.to_string())?.call(&name, told)) {
            Ok(data) => Ok((true, given(lua, &data)?)),
            Err(why) => Ok((false, LuaValue::String(lua.create_string(why)?))),
        }
    })?;
    let each: Function = lua.load(EACH).set_name("=ferry").set_mode(ChunkMode::Text).call((call, full))?;
    let ferry = lua.create_table()?;
    // All of them, so one that only a person can do says so. `Trial::call` decides.
    for action in actions::ALL {
        ferry.set(action.name, each.call::<Function>(action.name)?)?;
    }
    let globals = lua.globals();
    GONE.iter().try_for_each(|name| globals.set(*name, LuaValue::Nil))?;
    let quiet = lua.create_function(|_, ()| -> mlua::Result<()> {
        Err(Error::runtime("Nobody would see what you print. Return it instead"))
    })?;
    globals.set("print", quiet)?;
    globals.set("ferry", ferry)?;
    // Luau's own compiled code isn't checked, so a script is always text.
    let back: LuaValue = lua.load(code).set_name("=script").set_mode(ChunkMode::Text).eval()?;
    let mut room = BACK;
    kept(&back, DEEP, &mut room).map_err(Error::runtime)
}
/// Why it stopped, without the parts that are about our own program.
fn says(e: &Error) -> String {
    let text = match e {
        Error::MemoryError(_) => format!("The script used more than {} MB of memory", MEMORY >> 20),
        Error::CallbackError { cause, .. } => return says(cause),
        e => e.to_string(),
    };
    let text = text.split("\nstack traceback").next().unwrap_or_default();
    text.trim_start_matches("runtime error: ").trim_start_matches("syntax error: ").chars().take(1000).collect()
}

fn whole(n: f64) -> Option<i64> {
    (n.fract() == 0.0 && n.abs() <= EXACT).then_some(n as i64)
}
/// What a script tells an action: words, whole numbers, and yes or no.
fn told(with: &Table) -> Result<Map<String, Value>, String> {
    // Looked at before it's copied. A script has one long text once, and could hand it over a thousand times.
    let text = |text: &mlua::String, most| {
        let long = text.as_bytes().len() > most;
        if long { Err(format!("An input can't be longer than {most} letters")) } else { Ok(text.to_string_lossy()) }
    };
    let mut all = Map::new();
    for pair in with.pairs::<LuaValue, LuaValue>() {
        let (name, value) = pair.map_err(|e| says(&e))?;
        let LuaValue::String(name) = name else { return Err("Each input needs its name".into()) };
        if all.len() == INPUTS {
            return Err(format!("No action takes more than {INPUTS} inputs"));
        }
        let value = match value {
            LuaValue::Boolean(yes) => yes.into(),
            LuaValue::Integer(n) => n.into(),
            LuaValue::Number(n) => whole(n).map_or(Value::Null, Value::from),
            LuaValue::String(words) => text(&words, TOLD)?.into(),
            _ => Value::Null,
        };
        all.insert(text(&name, INPUTS)?, value);
    }
    all.sort_keys();
    Ok(all)
}
/// What an action answered. Nothing at all is `nil`, so its name is simply missing.
fn given(lua: &Lua, v: &Value) -> mlua::Result<LuaValue> {
    Ok(match v {
        Value::Null => LuaValue::Nil,
        Value::Bool(yes) => LuaValue::Boolean(*yes),
        Value::Number(n) => LuaValue::Number(n.as_f64().unwrap_or_default()),
        Value::String(text) => LuaValue::String(lua.create_string(text)?),
        Value::Array(all) => {
            let table = lua.create_table_with_capacity(all.len(), 0)?;
            all.iter().try_for_each(|one| table.raw_push(given(lua, one)?))?;
            LuaValue::Table(table)
        }
        Value::Object(all) => {
            let table = lua.create_table_with_capacity(0, all.len())?;
            all.iter().try_for_each(|(name, one)| table.raw_set(name.as_str(), given(lua, one)?))?;
            LuaValue::Table(table)
        }
    })
}
/// What a script returned, if it isn't too much.
fn kept(v: &LuaValue, deep: usize, room: &mut usize) -> Result<Value, String> {
    const MIXED: &str = "Return a list, or a table with names, not both in one";
    let long = if let LuaValue::String(text) = v { text.as_bytes().len() } else { 0 };
    *room = room.checked_sub(long + 4).ok_or("The script returned too much. Return only what you need")?;
    Ok(match v {
        LuaValue::Nil => Value::Null,
        LuaValue::Boolean(yes) => (*yes).into(),
        LuaValue::Integer(n) => (*n).into(),
        LuaValue::Number(n) => {
            whole(*n).map(Value::from).or(Number::from_f64(*n).map(Value::Number)).unwrap_or_default()
        }
        LuaValue::String(text) => text.to_string_lossy().into(),
        LuaValue::Table(table) => {
            let deep = deep.checked_sub(1).ok_or("What the script returned goes round in circles")?;
            let count = table.raw_len();
            let mut list = vec![];
            for n in 1..=count {
                list.push(kept(&table.raw_get(n).map_err(|e| says(&e))?, deep, room)?);
            }
            let mut named = Map::new();
            for pair in table.pairs::<LuaValue, LuaValue>() {
                let (name, value) = pair.map_err(|e| says(&e))?;
                match name {
                    LuaValue::String(name) if count == 0 => {
                        let name = kept(&LuaValue::String(name), deep, room)?;
                        named.insert(name.as_str().unwrap_or_default().into(), kept(&value, deep, room)?);
                    }
                    LuaValue::Integer(_) | LuaValue::Number(_) if count > 0 => {}
                    _ => return Err(MIXED.into()),
                }
            }
            named.sort_keys();
            if named.is_empty() { list.into() } else { named.into() }
        }
        _ => return Err("A script can return words, numbers, yes or no, and tables of those".into()),
    })
}

#[cfg(test)]
mod tests;
