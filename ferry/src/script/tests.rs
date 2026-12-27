use super::*;
use ferry_engine::actions::{ALL, Does, Kind};
use std::sync::atomic::{AtomicU32, Ordering};

// Functional checks include opening a fresh shelf. Give them the same deadline as a real script.
fn soon(code: &str) -> Result<Value, String> {
    within(code, Duration::from_secs(TIME))
}
fn within(code: &str, limit: Duration) -> Result<Value, String> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let home = std::env::temp_dir().join(format!("ferry-script-{}-{n}", std::process::id()));
    std::fs::create_dir_all(home.join("shelf")).unwrap();
    let said = run_for(code, &home.join("shelf"), &home.join("home"), limit);
    std::fs::remove_dir_all(home).unwrap();
    said.map(|(back, _)| back)
}
fn back(code: &str) -> Value {
    soon(code).unwrap()["result"].take()
}
fn why(code: &str) -> String {
    soon(code).unwrap_err()
}

#[test]
fn it_answers_with_what_it_returns() {
    assert_eq!(back("return 1 + 1"), json!(2));
    assert_eq!(back("return {b = {1, 2.5, 'x'}, a = true, c = {}}"), json!({ "a": true, "b": [1, 2.5, "x"], "c": [] }));
    assert_eq!(back("local t = {} t[3] = 'c' t[2] = 'b' t[1] = 'a' return t"), json!(["a", "b", "c"]));
    assert_eq!(back("local x = 1"), Value::Null);
    assert!(why("return {1, a = 2}").contains("not both"));
    assert!(why("return print").contains("can return"));
    assert!(why("local t = {} t.t = t return t").contains("circles"));
    assert!(why("local t = {} for i = 1, 40 do t = {t, t} end return t").contains("too much"));
    assert!(why("return string.rep('x', 40000)").contains("too much"));
    assert!(why("local x = = 1").contains("script:1"));
    assert!(why("local x\nx.y = 1").contains("script:2"));
}

#[test]
fn nothing_outside_can_be_reached() {
    let left =
        "local all = {} for name in _G do table.insert(all, name) end table.sort(all) return table.concat(all, ' ')";
    let known = "_G _VERSION assert error ferry getmetatable ipairs math next pairs pcall print rawequal rawget rawlen rawset \
                 select setmetatable string table tonumber tostring type typeof unpack utf8 xpcall";
    assert_eq!(back(left), json!(known), "a new version of Luau has something else in it. Is it safe?");
    for gone in ["io", "os", "debug", "package", "require", "loadstring", "load", "dofile", "getfenv", "collectgarbage"]
    {
        assert_eq!(back(&format!("return {gone} == nil")), json!(true), "{gone}");
    }
    assert!(why("print('hello')").contains("Return it instead"), "it would end up in the middle of what MCP says");
    assert!(why("return string.dump(function() end)").contains("nil"));
    assert!(why(&format!("--{}", "x".repeat(LONG))).contains("too long"));
}

/// Luau's own compiled code can do anything to this program, because Luau trusts it.
#[test]
fn only_text_is_a_script() {
    let made = mlua::Compiler::new().compile("return 41 + 1").unwrap();
    let lua = Lua::new();
    assert_eq!(lua.load(&made[..]).eval::<i64>().unwrap(), 42, "or this test isn't testing anything");
    assert!(lua.load(&made[..]).set_mode(ChunkMode::Text).eval::<i64>().is_err());
    // What arrives in JSON is a `str`, so most of it can't even get this far.
    let odd = String::from_utf8_lossy(&made).into_owned();
    assert!(soon(&odd).is_err());
}

#[test]
fn it_always_ends() {
    for code in [
        "while true do end",
        "while true do pcall(function() while true do end end) end",
        "return string.find(string.rep('a', 30000), string.rep('.-', 12) .. 'b')",
        "while true do pcall(string.find, string.rep('a', 30000), string.rep('.-', 12) .. 'b') end",
        "local t = {} for i = 1, 200000 do t[i] = i % 7 end while true do table.sort(t) end",
        "while true do pcall(ferry.series) end",
        "return setmetatable({}, {__index = function() while true do end end}).x",
    ] {
        let from = Instant::now();
        let e = within(code, Duration::from_secs(1)).unwrap_err();
        assert!(e.contains("out of time"), "{code}: {e}");
        assert!(from.elapsed() < Duration::from_secs(8), "{code} took {:?}", from.elapsed());
    }
}

#[test]
fn memory_and_stack_limits_report_the_cause() {
    // On a busy runner, filling the heap can take longer than the short deadline above.
    for (code, says) in [
        ("local t = {} while true do t[#t + 1] = string.rep('x', 1000000) .. #t end", "memory"),
        ("local s = 'x' while true do s = s .. s end", "memory"),
        ("return #string.rep('x', 2000000000)", "resulting string too large"),
        ("local function f() return f() + 1 end return f()", "stack overflow"),
        ("return table.create(1e9, 1)", "table overflow"),
    ] {
        let from = Instant::now();
        let e = why(code);
        assert!(e.contains(says), "{code}: {e}");
        assert!(from.elapsed() < Duration::from_secs(8), "{code} took {:?}", from.elapsed());
    }
}

#[test]
fn a_mistake_can_be_caught_and_a_limit_cannot() {
    let caught = back("local fine, why = pcall(ferry.pages, {release = 'x'}) return {fine, why}");
    assert_eq!(caught[0], json!(false));
    assert!(caught[1].as_str().unwrap().contains("isn't from the list"), "{caught}");
    assert!(why("\nferry.pages{}").starts_with("script:2: pages needs release"));
    assert!(why("ferry.series(3)").contains("by name"));
    assert!(why("ferry.series{most = 1.5}").contains("wrong kind"));
    assert!(why("ferry.series{most = -1}").contains("wrong kind"));
    assert!(why("ferry.series{folder = '/'}").contains("doesn't take folder"));
    assert!(why("ferry.shelf{series = {}}").contains("wrong kind"));
    for caught in ["pcall(eat)", "xpcall(eat, tostring)", "pcall(pcall, eat)"] {
        let e = why(&format!(
            "local function eat() local s = 'x' while true do s = s .. s end end {caught} ferry.pause{{}}"
        ));
        assert!(e.contains("64 MB"), "{caught}: {e}");
    }
    assert_eq!(back("return {pcall(error, 'x')}"), json!([false, "x"]));
    assert_eq!(back("return {xpcall(function(a) return a, nil, 3 end, tostring, 1)}")[1], json!(1));
    // One long text, handed over again and again.
    assert!(
        why("local s, t = string.rep('x', 30000000), {} for i = 1, 40 do t['k' .. i] = s end ferry.series(t)")
            .contains("longer than 4000")
    );
    assert!(why("ferry.series{[string.rep('x', 30000000)] = 1}").contains("longer than"));
    assert!(why("local t = {} for i = 1, 100 do t['k' .. i] = 1 end ferry.series(t)").contains("more than 64"));
    let many = "for i = 1, 25 do pcall(ferry.pause) end return 'fine'";
    assert!(why(many).contains("more than 20"), "it carried on after a limit, and still nothing waits");
}

/// Whatever is added to Ferry later, a script gets none of what proves it's you.
#[test]
fn a_script_never_gets_what_a_person_has_to_do() {
    for action in ALL {
        let needs = action.needs.iter().filter(|n| n.must).map(|n| match n.kind {
            Kind::Text | Kind::Secret => format!("{} = '00'", n.name),
            Kind::Number => format!("{} = 1", n.name),
            Kind::Yes => format!("{} = true", n.name),
        });
        let with = needs.collect::<Vec<_>>().join(", ");
        for call in [format!("ferry[{:?}]{{{with}}}", action.name), format!("ferry[{:?}]()", action.name)] {
            let said = soon(&format!("return {call}"));
            let private = actions::for_agent(action.name).is_err();
            let refused = match action.does {
                _ if private => "Only a person can do that",
                Does::LooksFurther => "can take a while",
                Does::Stays => "keeps running",
                _ => continue,
            };
            // `call` comes last, so being told too little is the only thing that could come first.
            let e = said.unwrap_err();
            assert!(e.contains(refused) || (e.contains("needs") && !private), "{call}: {e}");
        }
    }
}
