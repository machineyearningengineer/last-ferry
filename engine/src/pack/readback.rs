//! Re-read each file from the synced pack before publishing it. The pack and its index stay in place.
use super::{File, Packed, R};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

/// Only fixed local storage. Darwin's sys/mount.h labels local and removable volumes separately.
#[cfg(target_os = "macos")]
fn local(out: &File) -> bool {
    const LOCAL: u32 = 0x1000;
    const REMOVABLE: u32 = 0x0200;
    rustix::fs::fstatfs(out).is_ok_and(|s| s.f_flags & (LOCAL | REMOVABLE) == LOCAL)
}

#[cfg(target_os = "linux")]
fn local(out: &File) -> bool {
    use std::{fs, os::linux::fs::MetadataExt};
    let Ok(m) = out.metadata() else { return false };
    let device = format!("/sys/dev/block/{}:{}", rustix::fs::major(m.st_dev()), rustix::fs::minor(m.st_dev()));
    let Ok(path) = fs::canonicalize(device) else { return false };
    // A partition shares the queue of its parent. Skip virtual devices and unknown queues.
    let disk = if path.join("partition").exists() { path.parent().unwrap_or(&path) } else { &path };
    disk.starts_with("/sys/devices")
        && !disk.starts_with("/sys/devices/virtual")
        && fs::read_to_string(disk.join("queue/rotational")).is_ok_and(|s| s.trim() == "0")
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn local(_: &File) -> bool {
    false
}

/// Include sync time. Small samples and slow transfers don't justify concurrent seeks.
pub(super) fn hands(out: &File, packed: &[Packed], small: bool, bytes: u64, elapsed: Duration) -> usize {
    count(packed, small, bytes, elapsed, || {
        if local(out) { thread::available_parallelism().map_or(1, |n| n.get()) } else { 1 }
    })
}

fn count(packed: &[Packed], small: bool, bytes: u64, elapsed: Duration, available: impl FnOnce() -> usize) -> usize {
    if small
        || packed.len() < 2
        || bytes < 8 << 20
        || elapsed.is_zero()
        || elapsed.as_secs_f64() * (400 << 20) as f64 > bytes as f64
        || packed.iter().any(|p| p.small)
    {
        return 1;
    }
    available().min(4).min(packed.len())
}

pub(super) fn check(out: &File, packed: &[Packed], hands: usize, mut show: impl FnMut(usize)) -> R<()> {
    let verify = |p: &Packed| {
        p.out(out, &mut |_| Ok(())).map_err(|_| "It wasn't written properly, so it was deleted. Try another disk")
    };
    if hands == 1 {
        for (n, p) in packed.iter().enumerate() {
            show(n + 1);
            verify(p)?;
        }
        return Ok(());
    }
    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        // The caller owns progress. Dropping the receiver on a failure stops workers after their current file.
        let (send, receive) = mpsc::sync_channel(hands);
        for _ in 0..hands {
            let (send, next) = (send.clone(), &next);
            thread::Builder::new().spawn_scoped(scope, move || {
                while let Some(p) = packed.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if send.send(verify(p)).is_err() {
                        break;
                    }
                }
            })?;
        }
        drop(send);
        for n in 1..=packed.len() {
            receive.recv()??;
            show(n);
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        entry::tests::Home,
        pack::{open, staging::Stage},
    };
    use serde_json::json;
    use std::{fs, io::Write, os::unix::fs::FileExt};

    #[test]
    fn only_fast_local_plain_packs_use_up_to_four_readers() -> R<()> {
        let source = Home::new("pack-readers");
        for n in 0..9 {
            source.put(&format!("{n}.cbz"), n);
        }
        let to = source.0.join("shelf.ferry");
        source.ask("pack", json!({"to":to}))?;
        let file = File::open(to)?;
        let (mut files, _) = open(&file)?;
        let fast = Duration::from_millis(10);
        let bytes = 8 << 20;
        assert_eq!(count(&files, false, bytes, fast, || 32), 4);
        assert_eq!(count(&files[..2], false, bytes, fast, || 32), 2);
        assert_eq!(count(&files[..1], false, bytes, fast, || 32), 1);
        assert_eq!(count(&files, true, bytes, fast, || 32), 1);
        assert_eq!(count(&files, false, bytes, fast, || 1), 1);
        assert_eq!(count(&files, false, bytes - 1, fast, || 32), 1);
        assert_eq!(count(&files, false, bytes, Duration::from_secs(1), || 32), 1);
        for hands in 1..=4 {
            let mut steps = vec![];
            check(&file, &files, hands, |n| steps.push(n))?;
            assert_eq!(steps, (1..=9).collect::<Vec<_>>());
        }
        files[8].small = true;
        assert_eq!(count(&files, false, bytes, fast, || 32), 1);
        Ok(())
    }

    #[test]
    fn damage_or_a_short_read_anywhere_discards_the_stage() -> R<()> {
        let source = Home::new("pack-read-failure");
        for n in 0..9 {
            source.put(&format!("{n}.cbz"), n);
        }
        let to = source.0.join("shelf.ferry");
        source.ask("pack", json!({"to":to}))?;
        let saved = fs::read(&to)?;
        fs::remove_file(&to)?;
        let before = fs::read_dir(&source.0)?.count();
        for n in 0..9 {
            for short in [false, true] {
                let mut stage = Stage::new(&source.0)?;
                stage.file.write_all(&saved)?;
                stage.file.sync_all()?;
                let (mut files, _) = open(&stage.file)?;
                if short {
                    // Reading just this entry now runs out of bytes after the first one.
                    files[n].start = saved.len() as u64 - 1;
                } else {
                    let at = files[n].start;
                    stage.file.write_all_at(&[saved[at as usize] ^ 1], at)?;
                }
                let result = check(&stage.file, &files, 4, |_| {}).and_then(|()| Ok(stage.publish(&to)?));
                assert_eq!(
                    result.err().ok_or("published a broken pack")?.to_string(),
                    "It wasn't written properly, so it was deleted. Try another disk"
                );
                drop(stage);
                assert!(!to.exists());
                assert_eq!(fs::read_dir(&source.0)?.count(), before);
            }
        }
        Ok(())
    }
}
