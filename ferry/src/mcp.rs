//! Ferry for AI agents, over MCP. The person chooses a shelf. Both modes use the same reviewed shelf actions.
//!
//! It speaks 2026-07-28, answers apps on older versions, and has the Events extension (SEP-3415) for what's new.
use crate::short::{self, Back};
use ferry_engine::{
    R,
    actions::{Action, Asked, Does, Kind, for_agent, offered},
    shelf::{News, Shelf},
};
use serde_json::{Map, Value, json};
use std::{
    io::{BufRead, Write},
    path::Path,
};

const NOW: &str = "2026-07-28";
const OLD: [&str; 2] = ["2025-11-25", "2025-06-18"];
const EVENTS: &str = "io.modelcontextprotocol/events";
/// Every kind of news, and what it says.
const NEWS: [(&str, &str); 4] = [
    ("work.added", "A new work is on the shelf"),
    ("work.removed", "A work is gone from the shelf"),
    ("page.damaged", "Pages changed on the disk, and nobody edited them"),
    ("page.mended", "A damaged file is whole again"),
];

/// A JSON-RPC error: its number, its words, and anything a program needs to know.
struct Wrong(i64, String, Value);
impl Wrong {
    fn told(why: impl ToString) -> Wrong {
        Wrong(-32602, why.to_string(), Value::Null)
    }
}
type Said = Result<Value, Wrong>;

pub(crate) fn run(folder: &Path, home: &Path, few: bool) -> R<()> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let reply = match serde_json::from_str::<Value>(&line?) {
            Err(_) => json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Not JSON" } }),
            Ok(m) => {
                let Some(id) = m.get("id") else { continue };
                match answer(&m, folder, home, few) {
                    Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                    Err(Wrong(code, message, data)) => {
                        let mut error = json!({ "code": code, "message": message });
                        if !data.is_null() {
                            error["data"] = data;
                        }
                        json!({ "jsonrpc": "2.0", "id": id, "error": error })
                    }
                }
            }
        };
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}

fn about() -> Value {
    json!({ "name": "ferry", "version": crate::VERSION })
}
fn can() -> Value {
    json!({ "tools": {}, "extensions": { EVENTS: {} } })
}
fn done(mut result: Value) -> Said {
    result["resultType"] = "complete".into();
    result["_meta"] = json!({ "io.modelcontextprotocol/serverInfo": about() });
    Ok(result)
}
/// Says how long an answer stays true. These only change when the program does.
fn lasting(mut result: Value) -> Said {
    result["ttlMs"] = 3_600_000.into();
    result["cacheScope"] = "public".into();
    done(result)
}

fn answer(m: &Value, folder: &Path, home: &Path, few: bool) -> Said {
    let p = &m["params"];
    let version = &p["_meta"]["io.modelcontextprotocol/protocolVersion"];
    if !version.is_null() && version != NOW {
        let data = json!({ "supported": [NOW], "requested": version });
        return Err(Wrong(-32022, "Unsupported protocol version".into(), data));
    }
    let failed = |e: Box<dyn std::error::Error + Send + Sync>| Wrong(-32603, e.to_string(), Value::Null);
    match m["method"].as_str().unwrap_or("") {
        "initialize" => {
            let version = OLD.into_iter().find(|v| p["protocolVersion"] == *v).unwrap_or(OLD[0]);
            Ok(json!({ "protocolVersion": version, "capabilities": can(), "serverInfo": about() }))
        }
        "ping" => Ok(json!({})),
        "server/discover" => lasting(json!({ "supportedVersions": [NOW], "capabilities": can() })),
        "tools/list" => lasting(json!({ "tools": if few { short::tools() } else { offered().map(tool).collect() } })),
        "tools/call" => {
            let name = p["name"].as_str().unwrap_or("");
            let told = match p.get("arguments") {
                None => Map::new(),
                Some(Value::Object(told)) => told.clone(),
                Some(_) => return Err(Wrong::told("Tool arguments must be an object")),
            };
            let back = if few {
                short::answer(name, &told, folder, home).map_err(Wrong::told)?
            } else {
                let action = for_agent(name).map_err(Wrong::told)?;
                action.fits(&told).map_err(Wrong::told)?;
                action.run(&Asked { folder, home, told: &told, say: &|_| {} }).map(|a| Back::Data(a.data))
            };
            let (data, wrong) = match back {
                Ok(Back::Data(data)) => (data, false),
                Ok(Back::Picture(kind, bytes, name)) => {
                    let picture = json!({ "type": "image", "mimeType": kind, "data": short::base64(&bytes) });
                    return done(json!({ "content": [{ "type": "text", "text": name }, picture], "isError": false }));
                }
                Err(e) => (json!({ "error": e.to_string() }), true),
            };
            let text = data.to_string();
            done(json!({ "content": [{ "type": "text", "text": text }], "structuredContent": data, "isError": wrong }))
        }
        "events/list" => lasting(json!({ "events": NEWS.iter().map(|(name, says)| json!({
            "name": name, "description": says, "delivery": ["poll"],
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "payloadSchema": { "type": "object" }
        })).collect::<Vec<_>>() })),
        "events/poll" => poll(p, &Shelf::open(home, folder).map_err(failed)?),
        _ => Err(Wrong(-32601, "Method not found".into(), Value::Null)),
    }
}

pub(crate) fn tool(a: &Action) -> Value {
    let mut properties = Map::new();
    for need in a.needs {
        let kind = match need.kind {
            Kind::Text if a.name == "marks" && need.name == "before" => {
                json!({ "type": ["string", "integer"], "minimum": 0, "description": need.says })
            }
            Kind::Text | Kind::Secret => json!({ "type": "string", "description": need.says }),
            Kind::Number => json!({ "type": "integer", "minimum": 0, "description": need.says }),
            Kind::Yes => json!({ "type": "boolean", "description": need.says }),
        };
        properties.insert(need.name.into(), kind);
    }
    let must: Vec<&str> = a.needs.iter().filter(|n| n.must).map(|n| n.name).collect();
    json!({
        "name": a.name,
        "description": a.says,
        "inputSchema": { "type": "object", "properties": properties, "required": must, "additionalProperties": false },
        "annotations": { "readOnlyHint": matches!(a.does, Does::Looks | Does::LooksFurther), "destructiveHint": matches!(a.name, "repair" | "remove" | "empty"), "openWorldHint": a.name == "resume" }
    })
}
/// News of one kind since a cursor. The cursor is the number of the last news seen, so nothing is remembered here.
fn poll(p: &Value, shelf: &Shelf) -> Said {
    let failed = |e: Box<dyn std::error::Error + Send + Sync>| Wrong(-32603, e.to_string(), Value::Null);
    let name = p["name"].as_str().unwrap_or("");
    if !NEWS.iter().any(|(n, _)| *n == name) {
        return Err(Wrong(-32023, format!("There is no event called {name}"), json!({ "kind": "event" })));
    }
    let (first, last) = shelf.news_ends().map_err(failed)?;
    let after = match &p["cursor"] {
        Value::Null => last,
        c => c.as_str().and_then(|c| c.parse().ok()).ok_or_else(|| Wrong::told("That cursor isn't one of ours"))?,
    };
    // Older news than we keep, or a cursor from an index that was thrown away.
    let truncated = after.saturating_add(1) < first || after > last;
    let after = if after > last { last } else { after };
    let most = p["maxEvents"].as_u64().map_or(50, |n| n.clamp(1, 500) as usize);
    let all = shelf.news(after, most).map_err(failed)?;
    let cursor = all.last().map_or(after, |n| n.id);
    let event = |n: &News| json!({ "eventId": n.id.to_string(), "name": n.kind, "timestamp": n.at, "data": n.about });
    let events: Vec<Value> = all.iter().filter(|n| n.kind == name).map(event).collect();
    done(json!({
        "events": events, "cursor": cursor.to_string(), "truncated": truncated, "hasMore": cursor < last, "nextPollMs": 30_000
    }))
}
