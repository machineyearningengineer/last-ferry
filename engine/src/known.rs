//! Whose shelves you've copied from. They're who to ask when a page of yours goes bad. The index can be thrown away, so
//! this is kept beside it, with the newest thing each of them has shown us, which of their keys it was signed with, and what lets
//! us in there.
use crate::{R, copy::link, disk, line::Place, ours, way::Way};
use ferry_core::{Print, PublicKey, format::Latest, http::Caller};
use serde_json::{Value, json};
use std::path::Path;

/// Enough for anybody, and it keeps asking all of them quick. Whoever invited you is kept as well, however many there are,
/// because their link is only shown once.
const MOST: usize = 50;
const FILE: &str = "sources.json";

fn rows(home: &Path) -> R<Vec<Value>> {
    disk::saved(&home.join(FILE), "source list", |s| {
        key(s).is_some()
            && s.get("shelf").is_none_or(|id| id.is_null() || id.as_str().and_then(Print::read).is_some())
            && s.get("invites").is_none_or(|all| {
                all.as_array().is_some_and(|items| {
                    items.iter().all(|one| {
                        one.as_array().is_some_and(|parts| matches!(parts.len(), 2 | 3))
                            && one[0].is_string()
                            && one[1].as_str().and_then(Print::read).is_some()
                            && one.get(2).is_none_or(Value::is_string)
                    })
                })
            })
            && s.get("key").is_none_or(|lock| lock.as_u64().is_some_and(|n| u8::try_from(n).is_ok()))
            && (s.get("number").is_none() && s.get("list").is_none()
                || s["number"].is_u64() && s["list"].as_str().and_then(Print::read).is_some())
    })
}
fn key(row: &Value) -> Option<PublicKey> {
    link(row["link"].as_str()?).ok().map(|place| place.by)
}
/// The invitations they've given us, with where each one was for. One person can share several shelves, and each has its own.
/// The one for `host` comes first, then the newest, because they may have moved.
fn invites<'a>(row: &'a Value, host: &str) -> impl Iterator<Item = (&'a str, Print, Option<&'a str>)> {
    let all = row["invites"].as_array().into_iter().flatten();
    let mut all: Vec<_> =
        all.filter_map(|one| Some((one[0].as_str()?, Print::read(one[1].as_str()?)?, one[2].as_str()))).collect();
    all.sort_by_key(|(at, ..)| *at != host);
    all.into_iter()
}
/// Where a link leads, with what we know about whoever's there: the newest of their keys, and what lets us in. If the link
/// says nothing about that, it's the invitation they gave us before, or that we're one of their devices.
pub(crate) fn place(home: &Path, text: &str) -> R<Place> {
    Ok(met(link(text)?, &rows(home)?, ours::way(home)?.as_ref()))
}
fn met(place: Place, rows: &[Value], ours: Option<&Way>) -> Place {
    let row = rows.iter().find(|s| key(s) == Some(place.by));
    let lock = row.and_then(|s| u8::try_from(s["key"].as_u64()?).ok()).unwrap_or(0);
    let kept = rows
        .iter()
        .filter(|s| key(s) == Some(place.by))
        .flat_map(|s| invites(s, &place.host))
        .min_by_key(|(at, ..)| *at != place.host);
    let guest = kept.map(|(_, key, _)| Way::new(Caller::Guest, key));
    let way = place.way.clone().or_else(|| guest.clone()).or_else(|| ours.cloned()).filter(|_| !place.plain);
    let fallback = kept
        .filter(|(at, ..)| *at == place.host && way.is_some() && way == guest)
        .and_then(|(_, _, other)| other)
        .map(String::from);
    Place { lock, way, fallback, ..place }
}
/// Everybody to ask, with whoever you chose first. A plain server is asked in the open, so it never hears about something
/// that came over a private line.
pub(crate) fn askable(home: &Path, chosen: Option<Place>) -> R<Vec<Place>> {
    let (rows, ours) = (rows(home)?, ours::way(home).ok().flatten());
    let open = chosen.as_ref().is_some_and(|place| place.plain);
    let known = rows.iter().filter_map(|s| link(s["link"].as_str()?).ok());
    let mut all: Vec<Place> = chosen.into_iter().chain(known).map(|to| met(to, &rows, ours.as_ref())).collect();
    if !open && all.iter().any(|place| !place.plain) {
        all.retain(|place| !place.plain);
    }
    Ok(all)
}
/// Where somebody puts what they publish, as a link to show. It's theirs alone, so who else you know makes no difference.
pub(crate) fn published(home: &Path, by: PublicKey) -> R<Option<String>> {
    let all = rows(home)?.into_iter().filter_map(|s| link(s["link"].as_str()?).ok());
    Ok(all.into_iter().find(|to| to.by == by && to.plain).map(|to| crate::web::link(&to.host, by)))
}
/// Key replacement applies to every shelf. Sequence numbers apply to just one.
fn check_rows(rows: &[Value], now: &(u8, Latest)) -> R<()> {
    let by = now.1.by;
    for row in rows.iter().filter(|s| key(s) == Some(by)) {
        let lock = u8::try_from(row["key"].as_u64().unwrap_or(0))?;
        if lock > now.0 {
            return Err(ferry_core::Fault::OldKey.into());
        }
        if !matches_shelf(row, &now.1) {
            continue;
        }
        if let (Some(number), Some(list)) = (row["number"].as_u64(), row["list"].as_str().and_then(Print::read)) {
            let old = Latest { by, number, list, shelf: now.1.shelf };
            ferry_core::verdict::follows(Some(&(lock, old)), now)?;
        }
    }
    Ok(())
}
pub(crate) fn check(home: &Path, now: &(u8, Latest)) -> R<()> {
    check_rows(&rows(home)?, now)
}
fn matches_shelf(row: &Value, now: &Latest) -> bool {
    key(row) == Some(now.by) && row["shelf"] == json!(now.shelf)
}
fn write(home: &Path, rows: &[Value]) -> R<()> {
    disk::secret(&home.join(FILE), &serde_json::to_vec_pretty(&rows)?)
}
/// Replace the address for this shelf alone. Save only after the publisher has
/// shown us who they are, so a link that doesn't work never replaces one that does.
pub(crate) fn remember(home: &Path, to: &Place, (lock, now): &(u8, Latest)) -> R<()> {
    let _turn = disk::turn(home, FILE)?;
    let mut rows = rows(home)?;
    check_rows(&rows, &(*lock, now.clone()))?;
    // The one that worked, before any others they gave us.
    let used = to
        .way
        .as_ref()
        .filter(|way| way.caller == Caller::Guest)
        .map(|way| (to.host.as_str(), way.key(), to.fallback.as_deref()));
    let had = rows.iter().find(|s| matches_shelf(s, now)).into_iter().flat_map(|s| invites(s, &to.host));
    let had = had.filter(|(at, key, _)| used.is_none_or(|(host, new, _)| *at != host && *key != new));
    let all: Vec<_> = used
        .into_iter()
        .chain(had)
        .map(|(at, key, other)| match other {
            Some(second) => json!([at, key.to_string(), second]),
            None => json!([at, key.to_string()]),
        })
        .collect();
    let row = json!({ "shelf": now.shelf, "link": to.link(), "invites": all, "key": lock, "number": now.number, "list": now.list.to_string() });
    if rows.first() == Some(&row) {
        return Ok(());
    }
    rows.retain(|s| !matches_shelf(s, now));
    rows.insert(0, row);
    let mut others = 0;
    rows.retain(|s| {
        let invited = invites(s, "").next().is_some();
        others += usize::from(!invited);
        invited || others <= MOST
    });
    write(home, &rows)
}
/// It turned out to be one of your own devices, so you aren't its guest any more.
pub(crate) fn not_a_guest(home: &Path, by: PublicKey) -> R<()> {
    let _turn = disk::turn(home, FILE)?;
    let mut rows = rows(home)?;
    let mut was = rows.iter_mut().filter(|s| key(s) == Some(by) && invites(s, "").next().is_some());
    let Some(row) = was.next() else { return Ok(()) };
    for one in std::iter::once(row).chain(was) {
        one["invites"] = json!([]);
    }
    write(home, &rows)
}

/// Try the named publisher first. Other addresses qualify only through their own signed listings.
pub(crate) fn routes(home: &Path, by: PublicKey, release: Option<Print>) -> R<impl Iterator<Item = String> + '_> {
    let sources = rows(home)?;
    let direct: Vec<_> =
        sources.iter().filter(|s| key(s) == Some(by)).filter_map(|s| s["link"].as_str().map(str::to_owned)).collect();
    let private = direct.first().and_then(|s| link(s).ok()).is_some_and(|p| !p.plain);
    // A working publisher should cost no reads of other shelves, however large they are.
    Ok(direct.into_iter().filter(move |s| !private || link(s).is_ok_and(|p| !p.plain)).chain(
        sources.into_iter().filter_map(move |source| {
            let id = release?;
            let text = source["link"].as_str()?;
            let place = link(text).ok()?;
            (place.by != by && !(private && place.plain) && crate::catalogue::offers(home, place.by, by, id))
                .then(|| text.to_owned())
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferry_core::SecretKey;
    use std::fs;

    /// An older Ferry says the whole list is damaged if one link in it isn't `http://` or `ferry://`.
    #[test]
    fn a_web_host_is_kept_as_something_an_older_ferry_can_read() {
        let home = std::env::temp_dir().join(format!("ferry-known-web-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let by = SecretKey::from_bytes([[8; 32]; 2]).public();
        let to = link(&format!("https://boats.example/ann/#{by}")).unwrap();
        remember(&home, &to, &(0, Latest { shelf: None, by, number: 1, list: Print::of(b"list") })).unwrap();
        let rows = rows(&home).unwrap();
        assert!(rows[0]["link"].as_str().unwrap().starts_with("http://"), "{}", rows[0]);
        assert!(askable(&home, None).unwrap() == [to]);
        // A friend with a private line changes who's asked, and not where she publishes.
        let friend = SecretKey::from_bytes([[9; 32]; 2]).public();
        let friend = link(&format!("http://10.0.0.1:7077/#{friend}")).unwrap();
        remember(&home, &friend, &(0, Latest { shelf: None, by: friend.by, number: 1, list: Print::of(b"list") }))
            .unwrap();
        assert_eq!(published(&home, by).unwrap().unwrap(), format!("https://boats.example/ann/#{by}"));
        assert!(published(&home, friend.by).unwrap().is_none());
        fs::remove_dir_all(home).unwrap();
    }
    /// An invitation is shown once, so it can't be the thing that makes room.
    #[test]
    fn shelf_numbers_are_independent_but_replacement_keys_are_shared() {
        let by = SecretKey::from_bytes([[17; 32]; 2]).public();
        let old = Print::of(b"first");
        let row = json!({"link": format!("http://127.0.0.1:7/#{by}"), "shelf": old, "key": 1,
                         "number": 20, "list": Print::of(b"known")});
        let check = |lock, id, number| {
            check_rows(
                std::slice::from_ref(&row),
                &(lock, Latest { by, shelf: Some(id), number, list: Print::of(b"new") }),
            )
        };
        let other = Print::of(b"second");
        assert!(check(1, other, 1).is_ok());
        assert!(check(1, old, 19).is_err());
        assert!(check(1, old, 20).is_err());
        assert!(check(1, old, 21).is_ok());
        assert!(check(0, other, 100).is_err());
    }
    #[test]
    fn an_invitation_is_never_dropped_to_make_room() {
        let home = std::env::temp_dir().join(format!("ferry-known-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let link = |n: u8| format!("http://10.0.0.{n}:7077/#{}", SecretKey::from_bytes([[n; 32]; 2]).public());
        let met = |n: u8, way| {
            let to = Place { way, ..super::link(&link(n)).unwrap() };
            let now = Latest { shelf: None, by: to.by, number: 1, list: Print::of(b"list") };
            remember(&home, &to, &(0, now)).unwrap();
        };
        let way = Way::from_link(Caller::Guest, Print::of(b"secret"));
        met(1, Some(way.clone()));
        for n in 2..60 {
            met(n, None);
        }
        assert_eq!(rows(&home).unwrap().len(), MOST + 1);
        assert!(place(&home, &link(1)).unwrap().way == Some(way));
        assert!(place(&home, &link(2)).unwrap().way.is_none());
        not_a_guest(&home, super::link(&link(1)).unwrap().by).unwrap();
        assert!(place(&home, &link(1)).unwrap().way.is_none());
        fs::remove_dir_all(home).unwrap();
    }
    #[test]
    fn a_second_address_belongs_only_to_the_original_invitation() {
        let home = std::env::temp_dir().join(format!("ferry-known-routes-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let by = SecretKey::from_bytes([[9; 32]; 2]).public();
        let original = format!("ferry://127.0.0.1:1/?invite={}#{by}", Print::of(b"one"));
        let second = format!("ferry://127.0.0.1:2/?invite={}#{by}", Print::of(b"two"));
        let first = Place { fallback: Some("127.0.0.1:3".into()), ..link(&original).unwrap() };
        let save = |to: &Place| {
            remember(&home, to, &(0, Latest { shelf: None, by, number: 1, list: Print::of(b"list") })).unwrap()
        };
        save(&first);
        save(&link(&second).unwrap());
        let other = original.replace(&Print::of(b"one").to_string(), &Print::of(b"new").to_string());
        assert_eq!(place(&home, &first.link()).unwrap().fallback, first.fallback);
        for text in [second, other.clone(), first.link().replace("/#", "/?plain#"), first.link().replace(":1/", ":4/")]
        {
            assert!(place(&home, &text).unwrap().fallback.is_none());
        }
        save(&link(&other).unwrap());
        assert!(place(&home, &first.link()).unwrap().fallback.is_none());
        fs::remove_dir_all(home).unwrap();
    }
    /// One person's shelves have one key between them, and an invitation for each.
    #[test]
    fn each_shelf_keeps_its_own_invitation() {
        let home = std::env::temp_dir().join(format!("ferry-known-each-{}", std::process::id()));
        fs::create_dir_all(&home).unwrap();
        let by = SecretKey::from_bytes([[7; 32]; 2]).public();
        let went = |at: &str, way| {
            let to = Place { way, ..link(&format!("http://{at}#{by}")).unwrap() };
            remember(&home, &to, &(0, Latest { shelf: None, by, number: 1, list: Print::of(b"list") })).unwrap();
        };
        let way = |secret: &[u8]| Some(Way::from_link(Caller::Guest, Print::of(secret)));
        let kept = |at: &str| place(&home, &format!("http://{at}#{by}")).unwrap().way;
        went("10.0.0.1:1/", way(b"manga"));
        went("10.0.0.1:2/", way(b"comics"));
        assert!(kept("10.0.0.1:1/") == way(b"manga") && kept("10.0.0.1:2/") == way(b"comics"));
        assert!(kept("10.0.0.9:2/") == way(b"comics"), "they moved, so it's the last one that worked");
        went("files.example/?plain", None);
        assert!(kept("files.example/?plain").is_none());
        assert!(kept("10.0.0.1:1/") == way(b"manga"), "a copy on a plain server changes nothing");
        went("10.0.0.1:1/", way(b"manga again"));
        assert!(kept("10.0.0.1:1/") == way(b"manga again"));
        fs::remove_dir_all(home).unwrap();
    }
}
