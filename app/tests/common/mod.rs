//! What every test program of the window needs. The core runs `lp` and `lpstat`
//! from PATH, in the same process: so before anything else runs, PATH begins with
//! the fake ones and every folder of the user is a temporary one. No test here
//! can print. The program names in `LATEST` the address that is asked for a
//! newer release, empty for none, and in `PRINTERS` the printers of the fake
//! `lpstat`, one in each line.

use std::collections::HashMap;
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::{Headless, MemoryStorage};

/// The temporary folder of this test program, with all the user's folders in it.
pub fn folder() -> PathBuf {
    std::env::temp_dir().join(format!("barchasb-test-{}", std::process::id()))
}

pub fn fake_lp() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/data/fake-lp")
}

/// Runs before `main`, while there is no other thread.
extern "C" fn make_safe() {
    let folder = folder();
    let own = |name: &str| {
        let path = folder.join(name);
        std::fs::create_dir_all(&path).expect("a temporary folder");
        path
    };
    let mut path = fake_lp()
        .canonicalize()
        .expect("the fake lp")
        .into_os_string();
    let cat = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|folder| folder.join("cat"))
        .find(|cat| cat.is_file())
        .expect("cat");
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap_or_default());
    // SAFETY: nothing else runs yet.
    unsafe {
        // The tools that build the command have their folders in HOME.
        if let Some(home) = std::env::var_os("HOME") {
            for (name, folder) in [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")] {
                if std::env::var_os(name).is_none() {
                    std::env::set_var(name, Path::new(&home).join(folder));
                }
            }
        }
        std::env::set_var("PATH", path);
        std::env::set_var("CUPS_SERVER", "127.0.0.1:1");
        std::env::set_var("FAKE_LP_DIR", own("lp"));
        std::env::set_var("FAKE_LP_CAT", cat);
        std::env::set_var("FAKE_LPSTAT_PRINTERS", crate::PRINTERS);
        std::env::set_var("HOME", own("home"));
        std::env::set_var("XDG_CONFIG_HOME", own("config"));
        std::env::set_var("XDG_DATA_HOME", own("data"));
        std::env::set_var("XDG_CACHE_HOME", own("cache"));
        std::env::set_var("BARCHASB_LATEST", crate::LATEST);
        std::env::remove_var("DISPLAY");
        std::env::remove_var("WAYLAND_DISPLAY");
        std::env::remove_var("FAKE_LP_FAIL");
        std::env::remove_var("FAKE_LPSTAT_FAIL");
    }
}

#[used]
#[unsafe(link_section = ".init_array")]
static MAKE_SAFE: extern "C" fn() = make_safe;

extern "C" fn remove_folder() {
    let _ = std::fs::remove_dir_all(folder());
}

#[used]
#[unsafe(link_section = ".fini_array")]
static REMOVE_FOLDER: extern "C" fn() = remove_folder;

/// Stops the test if `lp` or `lpstat` would not be the fake one.
pub fn assert_safe() {
    let fake = fake_lp().canonicalize().expect("the fake lp");
    for name in ["lp", "lpstat"] {
        let found = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .map(|folder| folder.join(name))
            .find(|program| program.is_file());
        assert_eq!(found, Some(fake.join(name)), "`{name}` is not the fake one");
    }
    assert_eq!(std::env::var("CUPS_SERVER").as_deref(), Ok("127.0.0.1:1"));
    assert!(
        std::env::var("XDG_DATA_HOME")
            .unwrap()
            .starts_with(folder().to_str().unwrap())
    );
}

/// Tests that print or read the log run one after another.
pub fn printing() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Forgets the jobs of the fake `lp`. Only under `printing()`.
pub fn nothing_sent() {
    for name in ["stdin", "args", "jobs"] {
        let _ = std::fs::remove_file(folder().join("lp").join(name));
    }
}

/// How often the fake `lp` was called since `nothing_sent`.
pub fn jobs() -> usize {
    let lines = std::fs::read_to_string(folder().join("lp/jobs")).unwrap_or_default();
    lines.lines().count()
}

pub fn settings_file() -> PathBuf {
    folder().join("config/barchasb/printers.json")
}

pub fn log_file() -> PathBuf {
    folder().join("data/barchasb/log.csv")
}

/// One test that prints at a time, with no job, log, printer settings or state of
/// another. It leaves none behind, also when it fails.
pub struct Alone(#[allow(dead_code)] MutexGuard<'static, ()>);

impl Drop for Alone {
    fn drop(&mut self) {
        clean();
    }
}

pub fn alone() -> Alone {
    let one = printing();
    clean();
    Alone(one)
}

fn clean() {
    let _ = std::fs::remove_file(settings_file());
    let _ = std::fs::remove_file(log_file());
    let _ = std::fs::remove_dir(log_file());
    // The jobs, and the files that make `lp` and `lpstat` fail or be slow.
    for file in std::fs::read_dir(folder().join("lp")).into_iter().flatten() {
        let _ = std::fs::remove_file(file.expect("a file of the fake lp").path());
    }
}

/// The folder of the whole repository.
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// An EAN-13 barcode, from its first twelve digits.
pub fn ean(twelve: &str) -> String {
    let sum: u32 = twelve
        .chars()
        .enumerate()
        .map(|(i, digit)| digit.to_digit(10).unwrap() * if i % 2 == 0 { 1 } else { 3 })
        .sum();
    format!("{twelve}{}", (10 - sum % 10) % 10)
}

/// What the last print gave to the fake `lp`.
pub fn sent() -> Option<Vec<u8>> {
    std::fs::read(folder().join("lp/stdin")).ok()
}

/// What the last print gave to the fake `lp` as its arguments.
pub fn sent_to() -> String {
    std::fs::read_to_string(folder().join("lp/args")).unwrap_or_default()
}

/// Takes a printer job apart: its start, and the picture and copies of each
/// label. Fails on any byte that does not belong there.
pub fn job(bytes: &[u8]) -> (Vec<u8>, Vec<(Vec<u8>, u32)>) {
    let find =
        |from: usize, what: &[u8]| (from..bytes.len()).find(|&at| bytes[at..].starts_with(what));
    let first = find(0, b"CLS\r\n").expect("a label in the job");
    let start = bytes[..first].to_vec();
    let mut labels = Vec::new();
    let mut at = first;
    let number = |part: &[u8]| -> usize { std::str::from_utf8(part).unwrap().parse().unwrap() };
    while at < bytes.len() {
        let head = b"CLS\r\nBITMAP 0,0,";
        assert!(bytes[at..].starts_with(head), "unknown bytes at {at}");
        let mut here = at + head.len();
        let mut fields = Vec::new();
        for _ in 0..3 {
            let comma = find(here, b",").unwrap();
            fields.push(number(&bytes[here..comma]));
            here = comma + 1;
        }
        let length = fields[0] * fields[1];
        let dots = bytes[here..here + length].to_vec();
        here += length;
        assert!(
            bytes[here..].starts_with(b"\r\nPRINT 1,"),
            "no PRINT after the picture"
        );
        here += b"\r\nPRINT 1,".len();
        let end = find(here, b"\r\n").unwrap();
        labels.push((dots, number(&bytes[here..end]) as u32));
        at = end + 2;
    }
    (start, labels)
}

type Job = Box<dyn FnOnce() + Send>;
static JOBS: LazyLock<Mutex<HashMap<u64, Job>>> = LazyLock::new(Default::default);

#[derive(Clone, PartialEq, Props)]
struct ScriptProps {
    #[prop(default)]
    job: u64,
}

#[component]
fn Script(props: ScriptProps) -> impl IntoElement {
    let job = JOBS.lock().unwrap().remove(&props.job);
    if let Some(job) = job {
        job();
    }
    view()
}

/// A future that gives the panic of a test instead of losing it on the engine's thread.
struct Caught<T>(Pin<Box<dyn Future<Output = T>>>);

impl<T> Future for Caught<T> {
    type Output = std::thread::Result<T>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        match catch_unwind(AssertUnwindSafe(|| self.0.as_mut().poll(context))) {
            Ok(Poll::Ready(value)) => Poll::Ready(Ok(value)),
            Ok(Poll::Pending) => Poll::Pending,
            Err(panic) => Poll::Ready(Err(panic)),
        }
    }
}

/// Runs a test on the thread of an engine, where signals and tasks live. The
/// test fails if the script panics or does not end within 60 seconds.
pub fn run<F, Fut>(script: F)
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = ()> + 'static,
{
    assert_safe();
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let job = NEXT.fetch_add(1, Ordering::Relaxed);
    let (done, result) = channel();
    let report: Sender<std::thread::Result<()>> = done;
    JOBS.lock().unwrap().insert(
        job,
        Box::new(move || {
            let future = catch_unwind(AssertUnwindSafe(script));
            match future {
                Ok(future) => {
                    let future = Caught(Box::pin(future));
                    spawn(async move {
                        let _ = report.send(future.await);
                    });
                }
                Err(panic) => {
                    let _ = report.send(Err(panic));
                }
            }
        }),
    );
    let mut engine = Headless::start(EngineConfig {
        viewport: Size::new(Points(1280.0), Points(800.0)),
        storage: Some(MemoryStorage::new(Vec::<(String, String)>::new())),
        ..EngineConfig::new(Root::new::<Script>(move || ScriptProps { job }))
    })
    .expect("the engine starts");
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        match result.try_recv() {
            Ok(Ok(())) => return,
            Ok(Err(panic)) => resume_unwind(panic),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                panic!("the script was dropped before it ended")
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
        assert!(Instant::now() < end, "the script did not end");
        engine
            .wait(Duration::from_millis(5))
            .expect("the engine runs");
    }
}
