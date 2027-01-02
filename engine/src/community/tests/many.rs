//! However much a host sends, one community never grows without an end, and never stops the others.
use super::*;
use crate::action::{Action, Answer};

const HINT: &[u8] = b"{\"series\":\"Night Garden\",\"label\":\"2\"}\n";

pub(super) fn run(home: &Path, action: &Action, told: Value) -> R<Answer> {
    let told = told.as_object().cloned().unwrap_or_default();
    action.run(&Asked { folder: home, home, told: &told, say: &|_| {} })
}
/// The same community in somebody else's Ferry.
pub(super) fn joins(home: &Path, here: PublicKey, name: &str) -> R<Folder> {
    let row = json!({ "community": here.to_string(), "name": name, "mine": false, "members": 3 });
    change(home, |all| {
        all.push(row);
        Ok(())
    })?;
    Folder::managed(home, here)
}
pub(super) fn decides(host: &Folder, member: &Folder) -> R<()> {
    let known = member.decisions()?.len();
    let new = host.decisions()?.into_iter().skip(known).map(|(_, at)| Folder::wrapped(&at)).collect::<R<Vec<_>>>()?;
    member.follow(&new, std::time::Instant::now() + std::time::Duration::from_secs(60))
}
fn lets_back(home: &Path, here: PublicKey, who: PublicKey) -> R<()> {
    let told = json!({ "group": here.to_string(), "action": "unban", "target": who.to_string() });
    run(home, &crate::discussion::MODERATE, told).map(|_| ())
}

#[test]
fn nothing_a_host_lists_twice_is_heard_twice() -> R<()> {
    let (one, two) = (Print::of(b"one").to_string(), Print::of(b"two").to_string());
    let said = json!({ "messages": [one, one, two, one, two] });
    assert_eq!(swap::ids(&said, "messages", 2).iter().map(Print::to_string).collect::<Vec<_>>(), [one, two]);
    let home = Home::new("twice")?;
    let here = home.community("One")?;
    let (talk, ben, eve) =
        (Folder::managed(&home.0, here)?, SecretKey::from_bytes([[7; 32]; 2]), SecretKey::from_bytes([[8; 32]; 2]));
    talk.ban(eve.public(), None)?;
    let mut kept = talk.kept()?;
    let size = || -> R<u64> { Ok(std::fs::metadata(dir(&home.0, here).join("talk/kept.txt"))?.len()) };
    for (who, new) in [(&ben, true), (&eve, false)] {
        let (said, raw) = says(here, who, b"one", 1)?;
        let sent = [b"{}\n", &raw[..]].concat();
        assert_eq!(talk.hear(&mut kept, said.id, &sent)?, new);
        let once = size()?;
        assert!(!talk.hear(&mut kept, said.id, &sent)? && size()? == once, "it's here already");
    }
    Ok(())
}
#[test]
fn one_community_that_cannot_be_read_never_stops_the_others() -> R<()> {
    let home = Home::new("unreadable")?;
    let other = Home::new("elsewhere")?;
    let mine = home.community("Mine")?;
    let (bad, good) = (other.community("Bad")?, other.community("Good")?);
    joins(&home.0, bad, "Bad")?;
    joins(&home.0, good, "Good")?;
    for broken in [mine, bad] {
        let talk = dir(&home.0, broken).join("talk");
        std::fs::remove_dir_all(&talk)?;
        std::fs::write(&talk, b"")?;
    }
    // What somebody sent the host is in a file of its own.
    let gone = other.community("Gone")?;
    joins(&home.0, gone, "Gone")?;
    set(&home.0, gone, |row| row["removed"] = json!({ "decision": Print::of(b"ban") }))?;
    std::fs::write(dir(&home.0, gone).join("notes.json"), b"{")?;
    let states = |all: &Value| -> Vec<(Option<String>, String)> {
        let all = all.as_array().into_iter().flatten();
        all.map(|row| (row["community"].as_str().map(str::to_owned), word(row, "state").to_owned())).collect()
    };
    let is = |key: PublicKey, state: &str| (Some(key.to_string()), state.to_owned());
    let all = run(&home.0, &COMMUNITIES, json!({}))?;
    let rows = &all.data["communities"];
    assert_eq!(
        states(rows),
        [is(mine, "unreadable"), is(bad, "unreadable"), is(good, "never"), is(gone, "unreadable")],
        "{}",
        all.text
    );
    assert!(rows[1]["waiting"] == 0 && rows[1]["refused"] == 0 && rows[1]["members"] == 3, "the shape is the same");
    let synced = run(&home.0, &SYNC, json!({}))?;
    assert_eq!(
        states(&synced.data["synced"]),
        [is(bad, "unreadable"), is(good, "away"), is(gone, "unreadable")],
        "{}",
        synced.text
    );
    Ok(())
}
#[test]
fn whoever_is_let_back_in_has_everything_at_once_however_much_it_is() -> R<()> {
    let (host, home) = (Home::new("unbans")?, Home::new("returns")?);
    let here = host.community("One")?;
    let (keeps, talk) = (Folder::managed(&host.0, here)?, joins(&home.0, here, "One")?);
    decides(&keeps, &talk)?;
    let (me, folder) = (talk.key()?, dir(&home.0, here).join("talk"));
    let (hint, _) = managed::open(HINT).ok_or("it has words")?;
    let (mut all, mut back) = (vec![], vec![]);
    for n in 1..=12 {
        let (said, raw) = says(here, &me, b"one", 2 * n)?;
        talk.store(&said, &raw)?;
        talk.note(said.release, said.id, &hint)?;
        talk.waits(said.id, true)?;
        all.push(said.id);
        // Every other one was taken back before it was sent.
        if n % 2 == 0 {
            let (no, raw) = does(&said, here, &me, 2 * n + 1, "retract")?;
            talk.store(&no, &raw)?;
            std::fs::write(folder.join(format!("{}.back", said.id)), no.id.to_string())?;
            all.push(no.id);
            back.push(said);
        }
    }
    assert_eq!(talk.waiting()?, (6, 0));
    keeps.ban(me.public(), None)?;
    decides(&keeps, &talk)?;
    assert!(talk.kept()?.all().count() == 0 && talk.messages()?.is_empty() && talk.waiting()? == (0, 0));
    lets_back(&host.0, here, me.public())?;
    decides(&keeps, &talk)?;
    let aside = || std::fs::read_dir(folder.join("aside").join(me.public().to_string())).map_or(0, |all| all.count());
    let first = talk.kept()?;
    assert!(aside() > 0, "only some are moved each time");
    for _ in 0..5 {
        let kept = talk.kept()?;
        assert!(all.iter().all(|id| kept.has(*id)) && kept.all().count() == all.len(), "and yet all of it is here");
        assert!(talk.messages()?.len() == all.len() && talk.waiting()? == (6, 0));
        assert!(back.iter().all(|m| talk.taken_back(m.release, m.id)), "what was taken back is never sent");
        // Somebody who was told about them before still gets each one, with the words beside it.
        for (m, path) in first.all() {
            let sent = Folder::wrapped(path)?;
            let (words, raw) = managed::open(&sent).ok_or("it has words")?;
            assert!(Message::read(raw, here).is_some_and(|sent| sent.id == m.id));
            assert!(m.answers.is_some() || words == hint);
            assert!(m.answers.is_some() || Folder::words(path).is_some(), "its words are found too");
        }
    }
    assert_eq!(aside(), 0, "it ends");
    Ok(())
}
#[test]
fn a_banned_member_hears_their_own_words_and_not_how_many_are_here() -> R<()> {
    let home = Home::new("counts")?;
    let here = home.community("One")?;
    let ben = SecretKey::from_bytes([[7; 32]; 2]).public();
    members::add(&home.0, here, "Ben", way(1).key(), false)?;
    members::with(&home.0, way(1).key(), |row| {
        row["by"] = json!(ben.to_string());
        Ok(())
    })?;
    let row = members::one(&home.0, way(1).key())?.ok_or("Ben is here")?;
    let hears = || host::about(&home.0, here, Print::of(b"line"), &row, Some(ben), &mut host::Seat::default());
    assert_eq!(hears()?["members"], 1);
    Folder::managed(&home.0, here)?.ban(ben, None)?;
    let said = hears()?;
    assert!(said.get("members").is_none() && said["decisions"].as_array().is_some_and(|all| all.len() == 2), "{said}");
    Ok(())
}
