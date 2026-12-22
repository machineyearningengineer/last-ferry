// Tries the kernel features Ferry wants, on real files and sockets. Linux only.
use std::{ffi::CString, fs::{self, File}, io::{self, Read, Write}, net::{TcpListener, TcpStream}, os::fd::{AsRawFd, FromRawFd}, sync::Arc, thread, time::Instant};
use aws_lc_rs::digest;
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer, ServerName};

const DIR: &str = "/store";
const PAGE: usize = 1 << 20;
fn sys(r: libc::c_long) -> io::Result<libc::c_long> { if r < 0 { Err(io::Error::last_os_error()) } else { Ok(r) } }
fn show<T>(name: &str, r: io::Result<T>, ok: impl Fn(T) -> String) { match r { Ok(v) => println!("{name}: {}", ok(v)), Err(e) => println!("{name}: FAILED {e}") } }
fn cpu() -> f64 { unsafe { let mut u: libc::rusage = std::mem::zeroed(); libc::getrusage(libc::RUSAGE_THREAD, &mut u); let s = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6; s(u.ru_utime) + s(u.ru_stime) } }

/// Write a file nobody can see, check it, make it durable, then give it its name in one step.
fn publish(bytes: &[u8], name: &str) -> io::Result<()> { unsafe {
    let dir = CString::new(DIR).unwrap();
    let mut f = File::from_raw_fd(sys(libc::open(dir.as_ptr(), libc::O_TMPFILE | libc::O_RDWR, 0o644) as _)? as i32);
    f.write_all(bytes)?; f.sync_all()?;
    let from = CString::new(format!("/proc/self/fd/{}", f.as_raw_fd())).unwrap(); let to = CString::new(format!("{DIR}/{name}")).unwrap();
    sys(libc::linkat(libc::AT_FDCWD, from.as_ptr(), libc::AT_FDCWD, to.as_ptr(), libc::AT_SYMLINK_FOLLOW) as _)?;
    File::open(DIR)?.sync_all() } }

/// fs-verity: the kernel keeps a hash tree for the file and checks every read against it.
fn seal(name: &str) -> io::Result<Vec<u8>> {
    let f = File::open(format!("{DIR}/{name}"))?; let mut arg = [0u8; 128];
    arg[0] = 1; arg[4] = 1; arg[8..12].copy_from_slice(&4096u32.to_ne_bytes());
    sys(unsafe { libc::ioctl(f.as_raw_fd(), 0x40806685u32 as _, arg.as_ptr()) } as _)?;
    let mut d = [0u8; 36]; d[2..4].copy_from_slice(&32u16.to_ne_bytes());
    sys(unsafe { libc::ioctl(f.as_raw_fd(), 0xc0046686u32 as _, d.as_mut_ptr()) } as _)?; Ok(d[4..].to_vec()) }

/// Landlock: this process gives up every file except the store, and cannot get them back.
fn lock() -> io::Result<()> { unsafe {
    let read: u64 = 1 << 2 | 1 << 3; let all: u64 = (1 << 13) - 1;
    let rules = sys(libc::syscall(444, &all as *const u64, 8usize, 0u32))? as i32;
    let dir = File::open(DIR)?; let mut a = [0u8; 12]; a[..8].copy_from_slice(&read.to_ne_bytes()); a[8..].copy_from_slice(&dir.as_raw_fd().to_ne_bytes());
    sys(libc::syscall(445, rules, 1u32, a.as_ptr(), 0u32))?;
    sys(libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) as _)?; sys(libc::syscall(446, rules, 0u32))?; Ok(()) } }

fn pair() -> (TcpStream, TcpStream) { let l = TcpListener::bind("127.0.0.1:0").unwrap(); let c = TcpStream::connect(l.local_addr().unwrap()).unwrap(); (l.accept().unwrap().0, c) }
fn drain(mut c: impl Read + Send + 'static) -> thread::JoinHandle<u64> { thread::spawn(move || { let mut b = vec![0; 1 << 18]; let mut n = 0; while let Ok(k) = c.read(&mut b) { if k == 0 { break } n += k as u64 } n }) }
fn timed(name: &str, pages: usize, server: impl FnOnce() -> thread::JoinHandle<u64>) {
    let (t, c) = (Instant::now(), cpu()); let j = server(); let used = cpu() - c; let got = j.join().unwrap(); let wall = t.elapsed().as_secs_f64();
    assert!(got as usize == pages * PAGE, "{name}: got {got}"); let gb = got as f64 / 1e9; println!("{name}: {:.0} ms of processor per GB, {:.1} GB/s", used * 1e3 / gb, gb / wall) }
fn page(i: usize) -> File { File::open(format!("{DIR}/p{}", i % 64)).unwrap() }

fn main() {
    let kernel = fs::read_to_string("/proc/version").unwrap(); println!("kernel: {}", kernel.split(' ').nth(2).unwrap());
    let mut seed = 7u64; let mut rnd = |n: usize| (0..n).map(|_| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed as u8 }).collect::<Vec<u8>>();
    for i in 0..64 { let b = rnd(PAGE); if let Err(e) = publish(&b, &format!("p{i}")) { println!("publish: FAILED {e}"); return } }
    println!("publish: 64 pages written unseen, made durable, then named");
    show("seal", seal("p0"), |d| format!("kernel fingerprint {}…", d[..6].iter().map(|b| format!("{b:02x}")).collect::<String>()));
    show("write to a sealed page", Ok::<_, io::Error>(File::options().write(true).open(format!("{DIR}/p0"))), |r| match r { Err(e) => format!("refused, {e}"), Ok(_) => "ALLOWED".into() });
    let b = fs::read(format!("{DIR}/p1")).unwrap(); let t = Instant::now(); for _ in 0..512 { std::hint::black_box(digest::digest(&digest::SHA256, &b)); } println!("SHA-256: {:.1} GB/s on one core", 512.0 * PAGE as f64 / 1e9 / t.elapsed().as_secs_f64());

    let n = 6000; for i in 0..64 { io::copy(&mut page(i), &mut io::sink()).unwrap(); }
    let cert = CertificateDer::from_pem_file("/tmp/c.pem").unwrap(); let key = PrivateKeyDer::from_pem_file("/tmp/k.pem").unwrap();
    let sc = Arc::new(rustls::ServerConfig::builder_with_provider(rustls::crypto::aws_lc_rs::default_provider().into()).with_protocol_versions(&[&rustls::version::TLS13]).unwrap().with_no_client_auth().with_single_cert(vec![cert.clone()], key).unwrap());
    let mut roots = rustls::RootCertStore::empty(); roots.add(cert).unwrap(); let cc = Arc::new(rustls::ClientConfig::builder_with_provider(rustls::crypto::aws_lc_rs::default_provider().into()).with_safe_default_protocol_versions().unwrap().with_root_certificates(roots).with_no_client_auth());
    for round in 1..=3 { println!("round {round}");
        timed("  read then write", n, || { let (mut s, c) = pair(); let j = drain(c); let mut b = vec![0; 1 << 16]; for i in 0..n { let mut f = page(i); loop { let k = f.read(&mut b).unwrap(); if k == 0 { break } s.write_all(&b[..k]).unwrap() } } j });
        timed("  sendfile", n, || { let (s, c) = pair(); let j = drain(c); for i in 0..n { let f = page(i); let mut left = PAGE; while left > 0 { left -= sys(unsafe { libc::sendfile(s.as_raw_fd(), f.as_raw_fd(), std::ptr::null_mut(), left) } as _).unwrap() as usize } } j });
        timed("  HTTPS in our program", n, || { let (s, c) = pair(); let cc = cc.clone(); let c = rustls::StreamOwned::new(rustls::ClientConnection::new(cc, ServerName::try_from("localhost").unwrap()).unwrap(), c); let j = drain(c);
            let mut s = rustls::StreamOwned::new(rustls::ServerConnection::new(sc.clone()).unwrap(), s); let mut b = vec![0; 1 << 16]; for i in 0..n { let mut f = page(i); loop { let k = f.read(&mut b).unwrap(); if k == 0 { break } s.write_all(&b[..k]).unwrap() } } s.conn.send_close_notify(); s.flush().unwrap(); j });
    }
    let (s, _c) = pair(); show("kernel TLS", sys(unsafe { libc::setsockopt(s.as_raw_fd(), 6, 31, c"tls".as_ptr() as _, 3) } as _), |_| "available".into());
    show("QUIC socket", sys(unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 261) } as _), |_| "available".into());
    let mut p = [0u8; 120]; show("io_uring", sys(unsafe { libc::syscall(425, 8, p.as_mut_ptr()) }), |_| "available".into());
    println!("before the lock, /etc/passwd: {}", if File::open("/etc/passwd").is_ok() { "opens" } else { "refused" });
    show("lock", lock(), |_| "on".into());
    println!("after the lock, /etc/passwd: {}", match File::open("/etc/passwd") { Ok(_) => "OPENS".into(), Err(e) => format!("refused, {e}") });
    println!("after the lock, a page: {}", if File::open(format!("{DIR}/p2")).is_ok() { "opens" } else { "REFUSED" });
    println!("after the lock, new file: {}", match File::create(format!("{DIR}/evil")) { Ok(_) => "CREATED".into(), Err(e) => format!("refused, {e}") });
}
