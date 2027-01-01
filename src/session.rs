//! The helper program `ffxivk-session`: login, patches, Dalamud and starting the game.
use crate::{settings, xivlauncher};
use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, BufRead as _, BufReader, Read, Write as _},
    os::unix::process::CommandExt as _,
    path::{Path, PathBuf},
    process::{ChildStdin, Stdio},
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    thread,
    time::Duration,
};
use zeroize::{Zeroize as _, Zeroizing};

/// Text that must not be shown or logged. Overwritten when it is dropped.
#[derive(Clone, Default)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

#[derive(Clone, Debug)]
pub struct Play {
    pub game_dir: PathBuf,
    pub id: String,
    pub password: Secret,
    pub otp: Secret,
    pub steam: bool,
    pub proton: PathBuf,
    pub overlay: bool,
    pub game_performance: bool,
    pub dalamud: bool,
    /// Only checks and repairs the game's files. What is about starting the game does not count then.
    pub is_repair: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    BootCheck,
    PatchBoot,
    Login,
    PatchGame,
    Dalamud,
    Proton,
    Start,
    /// umu downloads the container that Proton runs in, before the game appears.
    Runtime,
    RepairCheck,
    RepairFix,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    WrongCredentials,
    WrongOtp,
    AccountLocked,
    NoSubscription,
    Terms,
    Maintenance,
    Network,
    SteamNotRunning,
    SteamWrongAccount,
    SteamNotLinked,
    GameOpen,
    NoSpace,
    GameMissing,
    FilesDamaged,
    PatchFailed,
    DalamudFailed,
    ProtonMissing,
    StartFailed,
    LoginChanged,
    RepairFailed,
    RepairUnsupported,
    Cancelled,
    #[serde(other)]
    Internal,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    Status {
        login_open: Option<bool>,
    },
    Step {
        step: Step,
        can_cancel: bool,
    },
    Progress {
        done: u64,
        total: u64,
        speed: u64,
        item: u32,
        items: u32,
    },
    /// The game is up to date, and the helper waits for `start_game`.
    Ready,
    Started,
    Exited {
        code: i32,
        seconds: u64,
    },
    /// All files are right now. So many were not before.
    Repaired {
        files: u32,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
}

impl Event {
    /// Whether the helper has nothing more to say.
    fn is_last(&self) -> bool {
        matches!(
            self,
            Self::Status { .. } | Self::Exited { .. } | Self::Repaired { .. } | Self::Error { .. }
        )
    }
}

#[derive(Serialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum Command<'a> {
    Status {
        storage: &'a Path,
        game_dir: &'a Path,
        log: &'a Path,
    },
    Play {
        storage: &'a Path,
        game_dir: &'a Path,
        log: &'a Path,
        id: &'a str,
        password: &'a str,
        otp: &'a str,
        steam: bool,
        proton: &'a Path,
        overlay: bool,
        game_performance: bool,
        dalamud: bool,
    },
    Repair {
        storage: &'a Path,
        game_dir: &'a Path,
        log: &'a Path,
        id: &'a str,
        password: &'a str,
        otp: &'a str,
        steam: bool,
    },
    Start {
        env: &'a BTreeMap<String, String>,
        player_env: &'a BTreeMap<String, String>,
    },
    Cancel,
}

/// A running helper. Dropping it closes its input, which stops it unless the game has started.
pub struct Session {
    /// Closes after the last event, which is `Status`, `Exited`, `Repaired` or `Error`.
    pub events: async_channel::Receiver<Event>,
    input: Mutex<ChildStdin>,
}

impl Session {
    pub fn play(play: &Play) -> Result<Self> {
        let log = log_file();
        let storage = xivlauncher::storage();
        let command = if play.is_repair {
            Command::Repair {
                storage: &storage,
                game_dir: &play.game_dir,
                log: &log,
                id: &play.id,
                password: &play.password.0,
                otp: &play.otp.0,
                steam: play.steam,
            }
        } else {
            Command::Play {
                storage: &storage,
                game_dir: &play.game_dir,
                log: &log,
                id: &play.id,
                password: &play.password.0,
                otp: &play.otp.0,
                steam: play.steam,
                proton: &play.proton,
                overlay: play.overlay,
                game_performance: play.game_performance,
                dalamud: play.dalamud,
            }
        };
        Self::start(&command, &log)
    }

    pub fn status(game_dir: &Path) -> Result<Self> {
        // A file of its own: a look at the version must not replace the log of a game that failed.
        let log = settings::data_dir().join("status.log");
        let command = Command::Status {
            storage: &xivlauncher::storage(),
            game_dir,
            log: &log,
        };
        Self::start(&command, &log)
    }

    /// The answer to `Ready`, with the environment for the game: ours, and what the player wants, which comes after ours.
    pub fn start_game(
        &self,
        env: &BTreeMap<String, String>,
        player_env: &BTreeMap<String, String>,
    ) {
        self.send(&Command::Start { env, player_env });
    }

    /// Asks the helper to stop. It answers with an error event, `Cancelled`.
    pub fn cancel(&self) {
        self.send(&Command::Cancel);
    }

    fn send(&self, command: &Command) {
        // This only fails if the helper has ended, and `events` says so.
        let _ = line(command).and_then(|line| Ok(lock(&self.input).write_all(&line)?));
    }

    fn start(command: &Command, log: &Path) -> Result<Self> {
        settings::create_dir(&settings::data_dir())?;
        let line = line(command)?;
        let program = helper()?;
        no_core_dumps();
        let mut child = std::process::Command::new(&program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // What .NET prints when it crashes could contain secrets.
            .stderr(Stdio::null())
            // .NET can write its own core dump, whatever the limit for core dumps is.
            .env("DOTNET_DbgEnableMiniDump", "0")
            .env_remove("COMPlus_DbgEnableMiniDump")
            // Ctrl+C in the launcher's terminal must not reach the game.
            .process_group(0)
            .spawn()
            .with_context(|| format!("{} cannot be started", program.display()))?;
        let mut input = child.stdin.take().context("no input")?;
        let output = child.stdout.take().context("no output")?;
        let (sender, events) = async_channel::unbounded();
        let sender = Arc::new(Mutex::new(Some(sender)));
        let (reading, read) = mpsc::channel();
        thread::Builder::new().spawn({
            let sender = sender.clone();
            move || forward(output, &sender, reading)
        })?;
        let log = log.to_path_buf();
        thread::Builder::new().spawn(move || {
            let end = match child.wait() {
                Ok(status) => status.to_string(),
                Err(error) => error.to_string(),
            };
            // The game can hold the other end of the pipe, so its end is not certain to come.
            let _ = read.recv_timeout(Duration::from_secs(1));
            if let Some(sender) = lock(&sender).take() {
                let message = format!("ffxivk-session ended without a last event: {end}");
                note(&log, &message);
                let code = ErrorCode::Internal;
                let _ = sender.send_blocking(Event::Error { code, message });
            }
        })?;
        // If the helper has ended already, the thread above reports it.
        if let Err(error) = input.write_all(&line)
            && error.kind() != io::ErrorKind::BrokenPipe
        {
            return Err(error).context("The helper does not take its command");
        }
        Ok(Self {
            events,
            input: Mutex::new(input),
        })
    }
}

/// The system writes a crashed program's memory to a file, and ours can hold the password.
/// This also holds for everything that this program starts from now on.
pub fn no_core_dumps() {
    use rustix::process::{Resource, getrlimit, setrlimit};
    let mut limit = getrlimit(Resource::Core);
    limit.current = Some(0);
    if let Err(error) = setrlimit(Resource::Core, limit) {
        eprintln!("Core dumps cannot be turned off: {error}");
    }
}

/// Passes the events on. Reads on after the last one, so that nobody waits for a full pipe.
/// `reading` is dropped when no more events can come.
fn forward(
    output: impl Read,
    sender: &Mutex<Option<async_channel::Sender<Event>>>,
    reading: mpsc::Sender<()>,
) {
    const LONGEST_LINE: u64 = 1 << 16;
    let mut reading = Some(reading);
    let mut output = BufReader::new(output);
    let mut line = Vec::new();
    loop {
        line.clear();
        match output
            .by_ref()
            .take(LONGEST_LINE)
            .read_until(b'\n', &mut line)
        {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        // Wine and Proton can print to the same pipe.
        let Ok(event) = serde_json::from_slice::<Event>(&line) else {
            continue;
        };
        let last = event.is_last();
        let mut sender = lock(sender);
        if let Some(sender) = &*sender {
            let _ = sender.send_blocking(event);
        }
        if last {
            sender.take();
            reading.take();
        }
    }
}

/// The command as one line. It is overwritten when it is dropped.
fn line(command: &Command) -> Result<Zeroizing<Vec<u8>>> {
    // Large enough that it does not have to move, which would leave a copy behind.
    let mut line = Zeroizing::new(Vec::with_capacity(1 << 16));
    serde_json::to_writer(&mut *line, command).context("The command cannot be written")?;
    line.push(b'\n');
    Ok(line)
}

/// `$FFXIVK_SESSION`, then the folder `helper` next to this program, then `helper/dist` in the source folder.
fn helper() -> Result<PathBuf> {
    const NAME: &str = "ffxivk-session";
    if let Some(path) = env::var_os("FFXIVK_SESSION").map(PathBuf::from) {
        ensure!(path.is_file(), "{} is not there", path.display());
        return Ok(path);
    }
    let program = env::current_exe()?;
    let source = program
        .ancestors()
        .find(|dir| dir.join("Cargo.toml").is_file());
    [
        Some(program.with_file_name("helper").join(NAME)),
        source.map(|dir| dir.join("helper/dist").join(NAME)),
    ]
    .into_iter()
    .flatten()
    .find(|path| path.is_file())
    .with_context(|| format!("{NAME} is not installed with {}", program.display()))
}

/// The helper's log, for "Open log".
pub fn log_file() -> PathBuf {
    settings::data_dir().join("session.log")
}

fn note(log: &Path, text: &str) {
    let file = fs::OpenOptions::new().create(true).append(true).open(log);
    if let Err(error) = file.and_then(|mut file| writeln!(file, "{text}")) {
        eprintln!("{text}\nThe log cannot be written: {error}");
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
