// A stranger hands us a CBZ. What can it do? Attacks the opener, then tests the lock around it. Linux only.
use aws_lc_rs::digest; use miniz_oxide::{deflate::compress_to_vec, inflate::decompress_to_vec_with_limit}; use std::{io, panic, time::{Duration, Instant}};

const PAGES: usize = 2000; const PAGE: usize = 40 << 20; const TOTAL: usize = 400 << 20; const PIXELS: u64 = 100_000_000;
#[derive(Debug)] pub struct Page { pub kind: &'static str, pub hash: String }
#[derive(Debug, Default)] pub struct Opened { pub pages: Vec<Page>, pub ignored: usize }
type R<T> = Result<T, &'static str>;
fn at(b: &[u8], o: usize, n: usize) -> R<&[u8]> { b.get(o..o.checked_add(n).ok_or("too far")?).ok_or("points outside the file") }
fn u16(b: &[u8], o: usize) -> R<usize> { Ok(u16::from_le_bytes(at(b, o, 2)?.try_into().unwrap()) as usize) }
fn u32(b: &[u8], o: usize) -> R<usize> { Ok(u32::from_le_bytes(at(b, o, 4)?.try_into().unwrap()) as usize) }

/// What a file is comes from its bytes, never its name. Anything not on this list does not exist to Ferry.
fn kind(b: &[u8]) -> Option<&'static str> { if b.starts_with(b"\x89PNG\r\n\x1a\n") { Some("image/png") } else if b.starts_with(b"\xff\xd8\xff") { Some("image/jpeg") } else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") { Some("image/webp") } else { None } }
fn pixels(k: &str, b: &[u8]) -> R<u64> { let be = |o, n| -> R<u64> { Ok(at(b, o, n)?.iter().fold(0, |a, x| a << 8 | *x as u64)) };
    match k { "image/png" => be(16, 4)?.checked_mul(be(20, 4)?).ok_or("too many pixels"),
        "image/jpeg" => { let mut o = 2; loop { if at(b, o, 1)?[0] != 0xff { return Err("broken picture") } let m = at(b, o + 1, 1)?[0]; if m == 0xff { o += 1; continue } if (0xc0..=0xcf).contains(&m) && ![0xc4, 0xc8, 0xcc].contains(&m) { return Ok(be(o + 5, 2)? * be(o + 7, 2)?) } let n = be(o + 2, 2)? as usize; if n < 2 { return Err("broken picture") } o += 2 + n } }
        _ => Ok(0) } }

pub fn open(b: &[u8]) -> R<Opened> {
    let from = b.len().saturating_sub(65557); let end = b[from..].windows(4).rposition(|w| w == b"PK\x05\x06").ok_or("not an archive")? + from;
    let (count, mut o) = (u16(b, end + 10)?, u32(b, end + 16)?); if count > PAGES { return Err("too many files") }
    let (mut out, mut total, mut used) = (Opened::default(), 0usize, vec![]);
    for _ in 0..count {
        if at(b, o, 4)? != b"PK\x01\x02" { return Err("broken list") }
        let (flags, method, size, name, extra, note, head) = (u16(b, o + 8)?, u16(b, o + 10)?, u32(b, o + 20)?, u16(b, o + 28)?, u16(b, o + 30)?, u16(b, o + 32)?, u32(b, o + 42)?);
        o += 46 + name + extra + note; if flags & 1 != 0 { return Err("locked file") }
        if at(b, head, 4)? != b"PK\x03\x04" { return Err("broken file") }
        let start = head + 30 + u16(b, head + 26)? + u16(b, head + 28)?; let raw = at(b, start, size)?;
        if used.iter().any(|&(s, e)| head < e && s < start + size) { return Err("files overlap") } used.push((head, start + size));
        let data = match method { 0 => raw.to_vec(), 8 => decompress_to_vec_with_limit(raw, PAGE).map_err(|_| "too big or broken")?, _ => return Err("unknown packing") };
        total += data.len(); if data.len() > PAGE || total > TOTAL { return Err("too big") }
        let Some(k) = kind(&data) else { out.ignored += 1; continue }; if pixels(k, &data)? > PIXELS { return Err("too many pixels") }
        // The name inside the archive is dropped here. The only name a page ever gets is its fingerprint.
        out.pages.push(Page { kind: k, hash: digest::digest(&digest::SHA256, &data).as_ref().iter().map(|x| format!("{x:02x}")).collect() });
    } Ok(out) }

fn zip(files: &[(&str, &[u8])], flag: u16) -> Vec<u8> { let (mut b, mut list) = (vec![], vec![]); for (n, d) in files { let c = compress_to_vec(d, 1); let h = b.len() as u32;
        b.extend(b"PK\x03\x04\x14\0"); b.extend(flag.to_le_bytes()); b.extend([8, 0, 0, 0, 0, 0, 0, 0, 0, 0]); b.extend((c.len() as u32).to_le_bytes()); b.extend((d.len() as u32).to_le_bytes()); b.extend((n.len() as u16).to_le_bytes()); b.extend([0, 0]); b.extend(n.as_bytes()); b.extend(&c);
        list.extend(b"PK\x01\x02\x14\0\x14\0"); list.extend(flag.to_le_bytes()); list.extend([8, 0, 0, 0, 0, 0, 0, 0, 0, 0]); list.extend((c.len() as u32).to_le_bytes()); list.extend((d.len() as u32).to_le_bytes()); list.extend((n.len() as u16).to_le_bytes()); list.extend([0; 12]); list.extend(h.to_le_bytes()); list.extend(n.as_bytes()); }
    let o = b.len() as u32; let n = (files.len().min(65535) as u16).to_le_bytes(); b.extend(&list); b.extend(b"PK\x05\x06\0\0\0\0"); b.extend(n); b.extend(n); b.extend((list.len() as u32).to_le_bytes()); b.extend(o.to_le_bytes()); b.extend([0, 0]); b }
fn png(w: u32, h: u32, more: usize) -> Vec<u8> { let mut p = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec(); p.extend(w.to_be_bytes()); p.extend(h.to_be_bytes()); p.resize(p.len() + more, 0); p }

/// Landlock with no folders at all, then a short list of allowed kernel calls. Everything else fails.
fn lock() -> io::Result<()> { unsafe {
    let ok = |r: i64| if r < 0 { Err(io::Error::last_os_error()) } else { Ok(r) };
    let all: u64 = (1 << 13) - 1; let rules = ok(libc::syscall(444, &all as *const u64, 8usize, 0u32))?; ok(libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) as i64)?; ok(libc::syscall(446, rules, 0u32))?;
    let allow = [libc::SYS_read, libc::SYS_write, libc::SYS_brk, libc::SYS_mmap, libc::SYS_munmap, libc::SYS_mremap, libc::SYS_madvise, libc::SYS_futex, libc::SYS_exit, libc::SYS_exit_group, libc::SYS_rt_sigreturn, libc::SYS_sigaltstack, libc::SYS_clock_gettime];
    let f = |code: u16, jt: u8, jf: u8, k: u32| libc::sock_filter { code, jt, jf, k }; let n = allow.len();
    let mut p = vec![f(0x20, 0, 0, 4), f(0x15, 1, 0, 0xC00000B7), f(0x06, 0, 0, 0x80000000), f(0x20, 0, 0, 0)];
    for (i, s) in allow.iter().enumerate() { p.push(f(0x15, (n - i) as u8, 0, *s as u32)) } p.push(f(0x06, 0, 0, 0x00050000 | libc::EPERM as u32)); p.push(f(0x06, 0, 0, 0x7fff0000));
    let prog = libc::sock_fprog { len: p.len() as u16, filter: p.as_mut_ptr() }; ok(libc::prctl(libc::PR_SET_SECCOMP, 2, &prog as *const _, 0, 0) as i64)?; Ok(()) } }

fn main() {
    let good = png(800, 1200, 3000); let jpg = b"\xff\xd8\xff\xc0\0\x11\x08\x04\xb0\x03\x20\x03".iter().copied().chain([0; 400]).collect::<Vec<u8>>();
    let huge = { let mut p = png(800, 1200, 0); p.resize(300 << 20, 0); p }; let many: Vec<(String, Vec<u8>)> = (0..50_000).map(|i| (i.to_string(), vec![1])).collect();
    let mut overlap = zip(&[("a", &good), ("b", &good)], 0); { let l = overlap.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap(); overlap[l + 42..l + 46].fill(0); }
    let mut outside = zip(&[("a", &good)], 0); { let l = outside.windows(4).rposition(|w| w == b"PK\x01\x02").unwrap(); outside[l + 42..l + 46].copy_from_slice(&0xfffffff0u32.to_le_bytes()); }
    let mut poly = jpg.clone(); poly.extend(b"<script>alert(1)</script>");
    let page = b"<html><script>steal()</script>"; let svg = b"<svg xmlns='http://www.w3.org/2000/svg'><script>steal()</script></svg>";
    let show = |n: &str, b: &[u8]| { let t = Instant::now(); let r = open(b); println!("{n} | {} KB | {} | {} ms", b.len().div_ceil(1024), match r { Err(e) => format!("refused: {e}"), Ok(o) => format!("{} kept, {} ignored", o.pages.len(), o.ignored) }, t.elapsed().as_millis()) };
    show("normal chapter", &zip(&[("1.png", &good), ("2.jpg", &jpg)], 0));
    show("name is ../../etc/passwd", &zip(&[("../../../../etc/passwd", &good)], 0)); show("web page named 1.jpg", &zip(&[("1.jpg", page)], 0)); show("SVG with a script", &zip(&[("1.svg", svg)], 0));
    show("300 MB page squeezed small", &zip(&[("1.png", &huge)], 0)); show("picture claiming 100,000 x 100,000", &zip(&[("1.png", &png(100_000, 100_000, 50))], 0));
    show("two files sharing the same bytes", &overlap); show("list points outside the file", &outside); show("50,000 files", &zip(&many.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect::<Vec<_>>(), 0)); show("password-locked file", &zip(&[("1.png", &good)], 1)); show("real picture with a script glued on", &zip(&[("1.jpg", &poly)], 0));

    let seed = zip(&[("1.png", &good), ("2.jpg", &jpg), ("3.txt", page)], 0); let mut s = 99u64; let mut r = move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s as usize };
    panic::set_hook(Box::new(|_| {})); let (t, mut n, mut crash, mut kept) = (Instant::now(), 0u64, 0, 0u64);
    while t.elapsed() < Duration::from_secs(20) { let mut b = seed.clone(); for _ in 0..1 + r() % 8 { let l = b.len(); if l == 0 { break } match r() % 6 { 0 => { b.truncate(r() % l) } 1 => { let i = r() % l; b[i] = 255 } 2 => { let i = r() % l; b.insert(i, r() as u8) } 3 => { let i = l - 1 - r() % l.min(200); b[i] = r() as u8 } _ => { let i = r() % l; b[i] ^= 1 << (r() % 8) } } }
        n += 1; match panic::catch_unwind(|| open(&b)) { Err(_) => crash += 1, Ok(Ok(_)) => kept += 1, _ => {} } }
    println!("damaged archives tried: {n}, crashes: {crash}, still opened as something: {kept}");

    println!("before the lock | file {} | network {}", std::fs::File::open("/etc/passwd").is_ok(), std::net::UdpSocket::bind("127.0.0.1:0").is_ok());
    lock().expect("lock"); let e = |r: io::Result<()>| match r { Ok(_) => "WORKED".to_string(), Err(e) => format!("refused, {e}") };
    println!("opener still works: {}", open(&seed).is_ok()); println!("read a file: {}", e(std::fs::File::open("/etc/passwd").map(|_| ()))); println!("write a file: {}", e(std::fs::write("/tmp/x", "x"))); println!("reach the network: {}", e(std::net::UdpSocket::bind("127.0.0.1:0").map(|_| ())));
    println!("start a program: {}", e(unsafe { let p = c"/bin/sh".as_ptr(); if libc::execve(p, [p, std::ptr::null()].as_ptr(), std::ptr::null()) < 0 { Err(io::Error::last_os_error()) } else { Ok(()) } })); println!("make memory runnable: {}", e(unsafe { let m = libc::mmap(std::ptr::null_mut(), 4096, 3, 0x22, -1, 0); if libc::mprotect(m, 4096, 5) < 0 { Err(io::Error::last_os_error()) } else { Ok(()) } }));
}
